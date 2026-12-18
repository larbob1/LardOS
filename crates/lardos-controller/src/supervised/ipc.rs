//! Single inherited channel, no listening endpoint. The GUI may ask for
//! fixture operations, never submit test results, approval evidence, roles,
//! clocks, commands, recovery records or integration requests. The sole path\n//! input is an owner-selected disposable fixture repository directory.
use super::{Engine, LocalModel, Mode, Snapshot, Stage, LOCKED};
use crate::local_model::{quote, Json, Reader};
use nix::{
    fcntl::{fcntl, FcntlArg, OFlag},
    unistd::{geteuid, getppid, pipe2},
};
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::fs::{FileTypeExt, MetadataExt},
    },
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(3);
const PROTOCOL: &str = "fixture-v1";
const BAD: &str = "Invalid or disconnected fixture controller channel. Work locked.";
const SERVICE: &str = "--fixture-controller-v1";

// Anonymous unidirectional pipes cannot address a host service. The UI
// inherits no controller handle, and the child sees no GUI environment.
struct Channel {
    rx: fs::File,
    tx: fs::File,
}

fn nonblocking(file: &fs::File, enabled: bool) -> io::Result<()> {
    let flags = if enabled {
        OFlag::O_NONBLOCK
    } else {
        OFlag::empty()
    };
    fcntl(file, FcntlArg::F_SETFL(flags))?;
    Ok(())
}

fn pair() -> io::Result<(Channel, Channel)> {
    let (a, b) = pipe2(OFlag::O_CLOEXEC)?;
    let (c, d) = pipe2(OFlag::O_CLOEXEC)?;
    let client = Channel {
        rx: a.into(),
        tx: d.into(),
    };
    let server = Channel {
        rx: c.into(),
        tx: b.into(),
    };
    Ok((client, server))
}

fn bounded(mut io_op: impl FnMut() -> io::Result<usize>, end: Instant) -> io::Result<usize> {
    while Instant::now() < end {
        match io_op() {
            Ok(0) => return Err(io::Error::other(BAD)),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2))
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => return result,
        }
    }
    Err(io::Error::new(io::ErrorKind::TimedOut, BAD))
}

fn send(stream: &mut Channel, seq: u64, fields: &[&str]) -> io::Result<()> {
    let mut body = format!("[{},{}", quote(PROTOCOL), quote(&seq.to_string()));
    for field in fields {
        body.push(',');
        body.push_str(&quote(field));
    }
    body.push(']');
    if body.len() > 16384 {
        return Err(io::Error::other(BAD));
    }
    let mut data = (body.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(body.as_bytes());
    let end = Instant::now() + TIMEOUT;
    nonblocking(&stream.tx, true)?;
    let mut rest = &data[..];
    while !rest.is_empty() {
        let count = bounded(|| stream.tx.write(rest), end)?;
        rest = &rest[count..];
    }
    Ok(())
}

fn receive(
    stream: &mut Channel,
    seq: u64,
    max: usize,
    first: Option<u8>,
) -> io::Result<Vec<String>> {
    let end = Instant::now() + TIMEOUT;
    nonblocking(&stream.rx, true)?;
    let mut take = |mut buf: &mut [u8]| -> io::Result<()> {
        while !buf.is_empty() {
            let n = bounded(|| stream.rx.read(buf), end)?;
            buf = &mut buf[n..];
        }
        Ok(())
    };
    let mut len = [0; 4];
    if let Some(byte) = first {
        len[0] = byte;
        take(&mut len[1..])?;
    } else {
        take(&mut len)?;
    }
    let n = u32::from_be_bytes(len) as usize;
    if n == 0 || n > max {
        return Err(io::Error::other(BAD));
    }
    let mut data = vec![0; n];
    take(&mut data)?;
    let Json::Array(values) = Reader::parse(&data)? else {
        return Err(io::Error::other(BAD));
    };
    if values.len() < 3
        || values.len() > 14
        || values[0].string() != Some(PROTOCOL)
        || values[1].string() != Some(&seq.to_string())
    {
        return Err(io::Error::other(BAD));
    }
    values
        .into_iter()
        .skip(2)
        .map(|v| match v {
            Json::String(s) => Ok(s),
            _ => Err(io::Error::other(BAD)),
        })
        .collect()
}

fn send_report(
    stream: &mut Channel,
    seq: u64,
    engine: &Engine,
    error: Option<String>,
) -> io::Result<()> {
    let snap = engine.snapshot();
    let (kind, data, digest) = match &snap.mode {
        None => ("", "", ""),
        Some(Mode::Rehearsal) => ("rehearse", "", ""),
        Some(Mode::BuildCheck(raw)) => ("build-check", raw.as_str(), ""),
        Some(Mode::Imported(raw)) => ("import", raw.as_str(), ""),
        Some(Mode::Local(m)) => ("local", m.name.as_str(), m.digest.as_str()),
    };
    send(
        stream,
        seq,
        &[
            error.as_deref().unwrap_or(""),
            &snap.id.to_string(),
            &format!("{:?}", snap.stage),
            &snap.summary,
            &snap.detail,
            &snap.revision,
            kind,
            data,
            digest,
        ],
    )
}

fn decode_report(fields: Vec<String>) -> Option<(Snapshot, String)> {
    let [error, id, stage, summary, detail, revision, kind, data, digest]: [String; 9] =
        fields.try_into().ok()?;
    let stage = match stage.as_str() {
        "Idle" => Stage::Idle,
        "Selected" => Stage::Selected,
        "Approved" => Stage::Approved,
        "Running" => Stage::Running,
        "Review" => Stage::Review,
        "Verifying" => Stage::Verifying,
        "Accepted" => Stage::Accepted,
        "Rejected" => Stage::Rejected,
        "Blocked" => Stage::Blocked,
        "Stopped" => Stage::Stopped,
        "Incident" => Stage::Incident,
        _ => return None,
    };
    let mode = match kind.as_str() {
        "" if data.is_empty() && digest.is_empty() => None,
        "rehearse" if data.is_empty() && digest.is_empty() => Some(Mode::Rehearsal),
        "build-check" if digest.is_empty() => Some(Mode::BuildCheck(data).validated().ok()?),
        "import" if digest.is_empty() => Some(Mode::Imported(data).validated().ok()?),
        "local" => Some(
            Mode::Local(LocalModel { name: data, digest })
                .validated()
                .ok()?,
        ),
        _ => return None,
    };
    Some((
        Snapshot {
            id: id.parse().ok()?,
            stage,
            summary,
            detail,
            revision,
            mode,
        },
        error,
    ))
}

struct Connection {
    stream: Option<Channel>,
    seq: u64,
    child: Option<Child>,
    fixture_thread: Option<JoinHandle<()>>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        drop(self.stream.take());
        if let Some(worker) = self.fixture_thread.take() {
            let _ = worker.join();
        }
        if let Some(child) = &mut self.child {
            let deadline = Instant::now() + TIMEOUT;
            while Instant::now() < deadline {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            // Interrupted running or draining state will latch on recovery.
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Clone)]
pub struct Supervisor(Arc<Mutex<Connection>>);

impl Supervisor {
    pub fn open() -> Result<Self, String> {
        let mut cmd = Command::new("/proc/self/exe");
        cmd.env_clear().arg(SERVICE);
        Self::launch(cmd)
    }

    fn launch(mut cmd: Command) -> Result<Self, String> {
        let (stream, server) = pair().map_err(|_| BAD)?;
        let child = cmd
            .arg(stream.tx.as_raw_fd().to_string())
            .arg(stream.rx.as_raw_fd().to_string())
            .stdin(Stdio::from(server.rx))
            .stdout(Stdio::from(server.tx))
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| BAD)?;
        Self::connect(Connection {
            stream: Some(stream),
            seq: 0,
            child: Some(child),
            fixture_thread: None,
        })
    }

    /// Headless fixture harness. Uses the same bounded protocol with an
    /// in-process service and no externally supplied executable.
    pub fn open_in(parent: &Path) -> Result<Self, String> {
        let engine = Engine::open_in(parent)?;
        let (stream, server) = pair().map_err(|_| BAD)?;
        let worker = thread::Builder::new()
            .spawn(move || {
                let _ = serve(server, engine, None);
            })
            .map_err(|_| BAD)?;
        Self::connect(Connection {
            stream: Some(stream),
            seq: 0,
            child: None,
            fixture_thread: Some(worker),
        })
    }

    fn connect(conn: Connection) -> Result<Self, String> {
        let client = Self(Arc::new(Mutex::new(conn)));
        client.request(&["status"])?;
        Ok(client)
    }

    fn request(&self, args: &[&str]) -> Result<Snapshot, String> {
        let mut conn = self.0.lock().map_err(|_| BAD)?;
        let seq = conn.seq.checked_add(1).ok_or(BAD)?;
        conn.seq = seq;
        let stream = conn.stream.as_mut().ok_or(BAD)?;
        let frame = send(stream, seq, args)
            .and_then(|_| receive(stream, seq, 16384, None))
            .ok()
            .and_then(decode_report);
        match frame {
            Some((snap, reason)) if reason.is_empty() => Ok(snap),
            Some((_, reason)) => Err(reason),
            None => {
                drop(conn.stream.take());
                Err(BAD.into())
            }
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.request(&["status"]).unwrap_or_else(|error| Snapshot {
            stage: Stage::Incident,
            id: 0,
            mode: None,
            summary: "Controller locked".into(),
            detail: error,
            revision: String::new(),
        })
    }
    pub fn select(&self) -> Result<(), String> {
        self.request(&["select"]).map(drop)
    }
    pub fn approve(&self, id: u64, mode: Mode) -> Result<(), String> {
        let id = id.to_string();
        let reply = match mode.validated()? {
            Mode::Rehearsal => self.request(&["rehearse", &id]),
            Mode::BuildCheck(raw) => self.request(&["build-check", &id, &raw]),
            Mode::Imported(raw) => self.request(&["import", &id, &raw]),
            Mode::Local(model) => self.request(&["local", &id, &model.name, &model.digest]),
        };
        reply.map(drop)
    }
    /// Select a directory for the disposable supervised fixture.
    pub fn bind_fixture_repository(&self, id: u64, path: &Path) -> Result<(), String> {
        let path = path.to_str().ok_or(BAD)?;
        self.request(&["bind-fixture-repository", &id.to_string(), path]).map(drop)
    }
    /// An inert local-model response becomes an in-memory candidate, never a
    /// write to the selected repository. Execution requires a second owner act.
    pub fn stage_candidate(&self, id: u64, proposal: &str) -> Result<String, String> {
        self.repository_text_request("stage-candidate", id, proposal)
    }
    pub fn recover_candidate(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("recover-candidate", id, "")
    }
    pub fn approve_candidate(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("approve-candidate", id, "")
    }
    pub fn discard_candidate(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("discard-candidate", id, "")
    }
    pub fn begin_candidate_build(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("run-candidate", id, "")
    }
    pub fn candidate_report(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("candidate-report", id, "")
    }
    pub fn export_candidate(&self, id: u64) -> Result<String, String> {
        self.repository_text_request("export-candidate", id, "")
    }

    /// Activate an owner-selected registered ID after the controller has
    /// independently resolved and confined its stored repository path.
    pub fn activate_registered(
        &self, session: u64, project: i64, observed_revision: u64,
    ) -> Result<(), String> {
        if project <= 0 || observed_revision == 0 { return Err(BAD.into()); }
        self.repository_text_request(
            "activate-registered", session, &format!("{project}\n{observed_revision}"),
        ).map(drop)
    }

    /// Discover and persist the checked-out commit of an already local clone.
    /// Only an explicit foreground owner request may enter this endpoint.
    pub fn register_discovered_repository(
        &self, name: &str, remote_url: &str, relative_path: &str,
    ) -> Result<i64, String> {
        let payload = format!("{name}\n{remote_url}\n{relative_path}");
        self.repository_text_request("register-discovered", 0, &payload)?
            .parse::<i64>().map_err(|_| BAD.into())
    }

    /// Explicit owner registration. The model has no route to this method.
    pub fn register_portable_repository(
        &self, metadata: &crate::local_projects::RepositoryMetadata,
    ) -> Result<i64, String> {
        metadata.validate_syntax().map_err(|_| "Invalid registration fields".to_owned())?;
        let payload = format!("{}\n{}\n{}\n{}\n{}",
            metadata.name, metadata.remote_url, metadata.relative_path,
            metadata.branch.as_deref().unwrap_or(""), metadata.revision);
        self.repository_text_request("register-portable-repository", 0, &payload)?
            .parse::<i64>().map_err(|_| BAD.into())
    }

    /// Fetch bounded, display-only registered fixture project metadata.
    /// This is not a production authorization or activation endpoint.
    pub fn registered_fixture_project_tiles(&self, after: u64) -> Result<String, String> {
        self.repository_text_request("registered-fixture-project-tiles", after, "")
    }

    /// Obtain descriptive context without granting repository access.
    pub fn fixture_context_description(&self, id: u64) -> Result<(u64, String), String> {
        let reply = self.repository_text_request("fixture-context-description", id, "")?;
        let (session, description) = reply.split_once('\n').ok_or(BAD)?;
        let session = session.parse::<u64>().map_err(|_| BAD)?;
        if session == 0 { return Err(BAD.into()); }
        Ok((session, description.to_owned()))
    }

    pub fn read_fixture_context(&self, id: u64, session: u64, request: &str) -> Result<String, String> {
        self.repository_text_request("read-fixture-context", id, &format!("{session}\n{request}"))
    }

    pub fn finish_fixture_context(&self, id: u64, session: u64) -> Result<(), String> {
        self.repository_text_request("finish-fixture-context", id, &session.to_string()).map(drop)
    }

    /// Read one request through the private fixture controller channel.
    pub fn read_fixture_repository(&self, id: u64, request: &str) -> Result<String, String> {
        self.repository_text_request("read-fixture-repository", id, request)
    }

    fn repository_text_request(&self, action: &str, id: u64, request: &str) -> Result<String, String> {
        let mut conn = self.0.lock().map_err(|_| BAD)?;
        let seq = conn.seq.checked_add(1).ok_or(BAD)?;
        conn.seq = seq;
        let stream = conn.stream.as_mut().ok_or(BAD)?;
        let frame = send(stream, seq, &[action, &id.to_string(), request])
            .and_then(|_| receive(stream, seq, 16384, None));
        match frame.as_deref() {
            Ok([status, data]) if status == "ok" => Ok(data.clone()),
            Ok([status, reason]) if status == "error" => Err(reason.clone()),
            _ => {
                drop(conn.stream.take());
                Err(BAD.into())
            }
        }
    }

    /// Route a parsed read request through the fixture controller.
    pub fn read_fixture_model_request(
        &self, id: u64, proposal: &crate::tool_proposal::ToolProposal,
    ) -> Result<String, String> {
        let encoded = crate::tool_proposal::repository_request_json(proposal)
            .map_err(|_| "Invalid repository request".to_owned())?;
        self.read_fixture_repository(id, &encoded)
    }

    pub fn start(&self, id: u64) -> Result<(), String> {
        let reply = self.request(&["start", &id.to_string()])?;
        self.await_stage(id, reply, Stage::Running, Stage::Review)
    }
    fn await_stage(
        &self,
        id: u64,
        mut reply: Snapshot,
        busy: Stage,
        expected: Stage,
    ) -> Result<(), String> {
        let end = Instant::now() + Duration::from_secs(super::state::APPROVAL_SECONDS);
        while reply.id == id && reply.stage == busy {
            if Instant::now() >= end {
                self.stop()?;
                return Err("Fixture deadline exceeded.".into());
            }
            // Release the channel between polls so Stop does not queue behind a job.
            thread::sleep(Duration::from_millis(30));
            reply = self.request(&["status"])?;
        }
        if reply.id == id && reply.stage == expected {
            Ok(())
        } else {
            Err(reply.summary)
        }
    }
    pub fn decide(&self, id: u64, revision: &str, accept: bool) -> Result<(), String> {
        let reply = self.request(&[
            if accept { "accept" } else { "reject" },
            &id.to_string(),
            revision,
        ])?;
        if !accept {
            return Ok(());
        }
        self.await_stage(id, reply, Stage::Verifying, Stage::Accepted)
    }
    pub fn stop(&self) -> Result<(), String> {
        self.request(&["stop"]).map(drop)
    }
    pub fn recover(&self, id: u64) -> Result<(), String> {
        self.request(&["recover", &id.to_string()]).map(drop)
    }

    pub fn reset(&self, id: u64) -> Result<(), String> {
        self.request(&["reset", &id.to_string()]).map(drop)
    }
}

fn dispatch(
    engine: &Engine,
    fields: &[String],
    worker: &mut Option<JoinHandle<()>>,
) -> Result<(), String> {
    let args: Vec<_> = fields.iter().map(String::as_str).collect();
    let id = || args.get(1).and_then(|s| s.parse().ok()).ok_or(BAD);
    match *args.as_slice() {
        ["status"] => Ok(()),
        ["select"] => engine.select(),
        ["rehearse", _] => engine.approve(id()?, Mode::Rehearsal),
        ["build-check", _, raw] => engine.approve(id()?, Mode::BuildCheck(raw.into())),
        ["import", _, raw] => engine.approve(id()?, Mode::Imported(raw.into())),
        ["local", _, name, digest] => engine.approve(
            id()?,
            Mode::Local(LocalModel {
                name: name.into(),
                digest: digest.into(),
            }),
        ),
        ["bind-fixture-repository", _, path] if worker.is_none() =>
            engine.bind_fixture_repository(id()?, Path::new(path)),
        ["reject", _, revision] => engine.reject(id()?, revision),
        ["accept", _, revision] if worker.is_none() => {
            let check = engine.begin_accept(id()?, revision)?;
            let controller = engine.clone();
            *worker = Some(
                thread::Builder::new()
                    .spawn(move || {
                        let _ = controller.verify_accept(&check);
                    })
                    .map_err(|_| {
                        engine.no_worker();
                        LOCKED
                    })?,
            );
            Ok(())
        }
        ["stop"] => engine.stop(),
        ["reset", _] => engine.reset(id()?),
        ["recover", _] if worker.is_none() => engine.recover(id()?),
        ["start", _] if worker.is_none() => {
            let job = engine.begin(id()?)?;
            let controller = engine.clone();
            let thread = thread::Builder::new()
                .spawn(move || {
                    let result = job.run(&controller);
                    let _ = controller.finish(&job, result);
                })
                .map_err(|_| {
                    engine.no_worker();
                    LOCKED
                })?;
            *worker = Some(thread);
            Ok(())
        }
        _ => Err("Unknown, stale or unauthorized controller operation.".into()),
    }
}

fn serve(mut stream: Channel, engine: Engine, parent: Option<i32>) -> io::Result<()> {
    let mut worker: Option<JoinHandle<()>> = None;
    let result = (|| {
        for seq in 1..=u64::MAX {
            // Idle UI sessions may be long. A partial frame always has a deadline.
            nonblocking(&stream.rx, false)?;
            let mut header = [0; 1];
            if stream.rx.read(&mut header)? == 0 {
                break;
            }
            // A full-file edit proposal can legitimately exceed the old
            // 4 KiB read-only request cap. Keep the channel bounded while
            // allowing one 4 KiB replacement encoded as JSON.
            let fields = receive(&mut stream, seq, 16384, Some(header[0]))?;
            if parent.is_some_and(|pid| getppid().as_raw() != pid) {
                return Err(io::Error::other(BAD));
            }
            if worker.as_ref().is_some_and(JoinHandle::is_finished) {
                worker
                    .take()
                    .unwrap()
                    .join()
                    .map_err(|_| io::Error::other(LOCKED))?;
            }
            if let [action, id, request] = fields.as_slice() {
                if matches!(action.as_str(),
                    "read-fixture-repository" | "read-fixture-context" |
                    "finish-fixture-context" | "activate-registered" |
                    "register-portable-repository" | "register-discovered" | "stage-candidate")
                    || (matches!(action.as_str(),
                        "fixture-context-description" | "registered-fixture-project-tiles" |
                        "approve-candidate" | "discard-candidate" | "recover-candidate" |
                        "run-candidate" | "candidate-report" |
                        "export-candidate") && request.is_empty()) {
                    let answer = id.parse::<u64>().map_err(|_| BAD.to_owned())
                        .and_then(|id| {
                            if matches!(action.as_str(), "activate-registered" | "register-portable-repository" |
                                "register-discovered" | "stage-candidate" | "approve-candidate" | "discard-candidate" | "run-candidate")
                                && worker.is_some() {
                                Err("Controller job is already active".into())
                            } else if action == "stage-candidate" {
                                engine.stage_candidate(id, request)
                            } else if action == "approve-candidate" {
                                engine.approve_candidate(id)
                            } else if action == "recover-candidate" {
                                engine.recover_candidate(id)
                            } else if action == "discard-candidate" {
                                engine.discard_candidate(id)
                            } else if action == "candidate-report" {
                                engine.candidate_report(id)
                            } else if action == "export-candidate" {
                                engine.export_candidate(id)
                            } else if action == "run-candidate" {
                                let (cancel, source) = engine.begin_candidate_build(id)?;
                                let controller = engine.clone();
                                let owned = Arc::clone(&cancel);
                                match thread::Builder::new().spawn(move || {
                                    let outcome = super::isolation::check_candidate_rust(&source, &owned);
                                    controller.finish_candidate_build(id, &owned, outcome);
                                }) {
                                    Ok(handle) => {
                                        *worker = Some(handle);
                                        Ok("Isolated candidate build started; enter /result to inspect evidence.".into())
                                    }
                                    Err(_) => {
                                        cancel.store(true, std::sync::atomic::Ordering::Release);
                                        engine.finish_candidate_build(id, &cancel, Err("Launcher unavailable"));
                                        Err("Could not start isolated build".into())
                                    }
                                }
                            } else if action == "activate-registered" {
                                let (project, revision) = request.split_once('\n').ok_or(BAD)?;
                                let project: i64 = project.parse().map_err(|_| BAD)?;
                                let revision: u64 = revision.parse().map_err(|_| BAD)?;
                                engine.approve_registered(id, project, revision)?;
                                Ok("selected".into())
                            } else if action == "register-discovered" {
                                let parts: Vec<&str> = request.split('\n').collect();
                                if id != 0 || parts.len() != 3 { Err(BAD.into()) } else {
                                    engine.register_discovered_repository(
                                        parts[0], parts[1], parts[2],
                                    ).map(|id| id.to_string())
                                }
                            } else if action == "register-portable-repository" {
                                let parts: Vec<&str> = request.split('\n').collect();
                                if id != 0 || parts.len() != 5 { Err(BAD.into()) } else {
                                    let metadata = crate::local_projects::RepositoryMetadata {
                                        name: parts[0].into(),
                                        remote_url: parts[1].into(),
                                        relative_path: parts[2].into(),
                                        branch: (!parts[3].is_empty()).then(|| parts[3].into()),
                                        revision: parts[4].into(),
                                    };
                                    engine.register_portable_repository(&metadata).map(|id| id.to_string())
                                }
                            } else if action == "registered-fixture-project-tiles" {
                                engine.registered_fixture_project_tiles(id)
                            } else if action == "fixture-context-description" {
                                engine.fixture_context_description(id)
                            } else if action == "read-fixture-context" {
                                let (session, proposal) = request.split_once('\n').ok_or(BAD)?;
                                let session = session.parse::<u64>().map_err(|_| BAD)?;
                                engine.read_fixture_context(id, session, proposal)
                            } else if action == "finish-fixture-context" {
                                let session = request.parse::<u64>().map_err(|_| BAD)?;
                                engine.finish_fixture_context(id, session)
                            } else {
                                engine.read_fixture_repository(id, request)
                            }
                        })
                        .and_then(|text| {
                            if quote(&text).len() > 12000 {
                                Err("Repository response exceeds channel limit".into())
                            } else {
                                Ok(text)
                            }
                        });
                    match answer {
                        Ok(text) => send(&mut stream, seq, &["ok", &text])?,
                        Err(reason) => send(&mut stream, seq, &["error", &reason])?,
                    }
                    continue;
                }
            }
            let error = dispatch(&engine, &fields, &mut worker).err();
            send_report(&mut stream, seq, &engine, error)?;
        }
        Ok(())
    })();
    if !matches!(engine.snapshot().stage, Stage::Stopped | Stage::Incident) {
        // A clean transport close is a durable Stop even when no job was
        // running. Only a crash or interrupted write needs incident review.
        let _ = engine.stop();
    }
    if let Some(thread) = worker {
        let _ = thread.join();
    }
    result
}

fn service(parent_dir: &Path, fds: [u32; 2]) -> io::Result<()> {
    let stream = Channel {
        rx: io::stdin().as_fd().try_clone_to_owned()?.into(),
        tx: io::stdout().as_fd().try_clone_to_owned()?.into(),
    };
    let parent = getppid().as_raw();
    let this = fs::metadata("/proc/self/exe")?;
    let launcher = fs::metadata(format!("/proc/{parent}/exe"))?;
    if parent <= 1
        || this.dev() != launcher.dev()
        || this.ino() != launcher.ino()
        || stream.rx.metadata()?.ino() == stream.tx.metadata()?.ino()
    {
        return Err(io::Error::other(BAD));
    }
    for (end, fd) in [&stream.rx, &stream.tx].into_iter().zip(fds) {
        let local = end.metadata()?;
        let remote = fs::metadata(format!("/proc/{parent}/fd/{fd}"))?;
        let name = fs::read_link(format!("/proc/self/fd/{}", end.as_raw_fd()))?;
        if !local.file_type().is_fifo()
            || local.uid() != geteuid().as_raw()
            || name.to_str() != Some(&format!("pipe:[{}]", local.ino()))
            || local.dev() != remote.dev()
            || local.ino() != remote.ino()
        {
            return Err(io::Error::other(BAD));
        }
    }
    let engine = Engine::open_in(parent_dir).map_err(io::Error::other)?;
    serve(stream, engine, Some(parent))
}

/// Called before any window, model listing or graphical resources are opened.
pub fn handle_service_request() {
    let mut args = std::env::args_os().skip(1);
    if !args.next().is_some_and(|arg| arg == SERVICE) {
        return;
    }
    let result = (|| {
        let mut number = || {
            args.next()
                .and_then(|v| v.to_str()?.parse::<u32>().ok())
                .ok_or_else(|| io::Error::other(BAD))
        };
        let fds = [number()?, number()?];
        if args.next().is_some() {
            return Err(io::Error::other(BAD));
        }
        let exe = std::env::current_exe()?;
        service(exe.parent().ok_or_else(|| io::Error::other(BAD))?, fds)
    })();
    std::process::exit(if result.is_ok() { 0 } else { 1 });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    #[test]
    fn malformed_frames_and_response_replay_fail_closed() {
        for body in [
            r#"["fixture-v2","1","select"]"#,
            r#"["fixture-v1","2","select"]"#,
            r#"["fixture-v1","1","stop",true]"#,
            r#"["fixture-v1","1"]"#,
            r#"["fixture-v1","1","select"] trailing"#,
        ] {
            let (mut client, mut server) = pair().unwrap();
            client
                .tx
                .write_all(&(body.len() as u32).to_be_bytes())
                .unwrap();
            client.tx.write_all(body.as_bytes()).unwrap();
            assert!(receive(&mut server, 1, 4096, None).is_err());
        }
        let (mut client, mut server) = pair().unwrap();
        send(&mut client, 1, &["status"]).unwrap();
        assert_eq!(receive(&mut server, 1, 4096, None).unwrap(), ["status"]);
        send(&mut client, 1, &["select"]).unwrap();
        assert!(receive(&mut server, 2, 4096, None).is_err());
        client.tx.write_all(&4097u32.to_be_bytes()).unwrap();
        assert!(receive(&mut server, 3, 4096, None).is_err());
    }

    #[test]
    fn repository_read_crosses_channel_and_stop_revokes_access() {
        let root = std::env::current_exe().unwrap().parent().unwrap()
            .join(format!("fixture-repository-channel-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        fs::write(root.join("README.md"), "fixture content").unwrap();
        let client = Supervisor::open_in(&root).unwrap();
        client.select().unwrap();
        client.approve(1, Mode::Rehearsal).unwrap();
        let request = r#"{"tool":"read_file","path":"README.md"}"#;
        assert!(client.read_fixture_repository(1, request).is_err());
        client.bind_fixture_repository(1, &root).unwrap();
        assert!(client.fixture_context_description(1).is_err());
        assert!(client.read_fixture_context(1, 1, request).is_err());
        assert!(client.finish_fixture_context(1, 1).is_err());
        assert_eq!(client.read_fixture_repository(1, request).unwrap(), "fixture content");
        let mut generated = 0;
        let terminal = crate::tool_proposal::repository_dialog(
            "inspect fixture", &std::sync::atomic::AtomicBool::new(false),
            |prompt| {
                generated += 1;
                if generated == 1 {
                    Ok(crate::tool_proposal::ToolProposal::ReadFile { path: "README.md".into() })
                } else {
                    assert!(prompt.contains("fixture content"));
                    Ok(crate::tool_proposal::ToolProposal::ProposePatch {
                        path: "README.md".into(), patch: "candidate".into(),
                    })
                }
            },
            |proposal| client.read_fixture_model_request(1, proposal).map_err(std::io::Error::other),
        ).unwrap();
        assert!(matches!(terminal, crate::tool_proposal::ToolProposal::ProposePatch { .. }));
        assert_eq!(generated, 2);

        assert!(client.read_fixture_repository(1,
            r#"{"tool":"read_file","path":"../outside"}"#).is_err());
        assert!(client.read_fixture_repository(2, request).is_err());
        client.stop().unwrap();
        assert!(client.read_fixture_repository(1, request).is_err());
        drop(client);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_channel_never_accepts_evidence_roles_or_arbitrary_effects() {
        let path = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("fixture-authority-test-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let client = Supervisor::open_in(&path).unwrap();
        client.select().unwrap();
        for request in [
            &["tested", "1", "passed"][..],
            &["review", "1", "approved"],
            &["import", "1", r#"{"tool":"run_checks","suite":"tests"}"#],
            &["rehearse", "1", "owner"],
            &["approve", "1", "fixtures/elsewhere"],
            &["local", "1", "fixture:cloud", "invalid"],
            &["accept", "1", ""],
            &["start", "1"],
            &["merge", "1", "dev"],
            &["release", "1"],
            &["activate", "1"],
        ] {
            assert!(client.request(request).is_err());
            assert_eq!(client.snapshot().stage, Stage::Selected);
        }
        client.approve(1, Mode::Rehearsal).unwrap();
        // Close while a job is in flight. There is no GUI callback to finish it.
        let started = client.request(&["start", "1"]).unwrap();
        assert_eq!(started.stage, Stage::Running);
        drop(client);
        let reopened = Engine::open_in(&path).unwrap();
        assert_eq!(reopened.snapshot().stage, Stage::Stopped);
        assert!(reopened.snapshot().revision.is_empty());
        assert!(reopened.select().is_err());
        drop(reopened);
        fs::remove_dir_all(path).unwrap();
    }
}
