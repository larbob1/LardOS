//! Owner-driven, single-project fixture. No integration or activation API.
//! Only the controller may move the journal between states. A desktop click
//! records a fixture decision, never authenticated production approval.
mod ipc;
pub use ipc::{handle_service_request, Supervisor};
mod isolation;
mod checkout_identity;
mod review_diff;
mod journal;
pub mod providers;
mod repository;
pub use repository::{fixture_source, source_proposal};
mod state;

use crate::application::{ApplicationController, MockRole, Mode as AppMode};
use crate::local_model::{self, LocalModel};
use journal::Journal;
use state::{Action, Event, State};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Rehearsal,
    Imported(String),
    BuildCheck(String),
    Local(LocalModel),
}

impl Mode {
    fn validated(self) -> Result<Self, &'static str> {
        match self {
            Self::BuildCheck(raw) => repository::normalize(&raw).map(Self::BuildCheck),
            Self::Imported(raw) => repository::normalize(&raw).map(Self::Imported),
            Self::Local(ref m)
                if !local_model::valid_name(&m.name) || !local_model::valid_digest(&m.digest) =>
            {
                Err("Invalid local model identity.")
            }
            other => Ok(other),
        }
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Idle,
    Selected,
    Approved,
    Running,
    Review,
    Verifying,
    Accepted,
    Rejected,
    Blocked,
    Stopped,
    Incident,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: u64,
    pub stage: Stage,
    pub mode: Option<Mode>,
    pub summary: String,
    pub detail: String,
    pub revision: String,
}

const STALE: &str = "Revoked or stale job. No result accepted.";
const LOCKED: &str = "Controller unavailable. Fixture actions locked.";
const CHANGED: &str = "Fixture changed or no longer verifiable. Locked for incident review.";
const ABORTED: &str =
    "Job interrupted. No replay. Check the generated repository and process cleanup.";

#[derive(Clone)]
struct Candidate {
    job: u64,
    project: i64,
    path: String,
    original: String,
    source: String,
    approved: bool,
    result: Option<String>,
}

struct Controller {
    // The journal owns replay. This synthetic lifecycle never grants host authority.
    app: ApplicationController,
    portable_root: PathBuf,
    candidate: Option<Candidate>,
    // Session-only admission. The journal owns execution and review.
    admission: Option<(u64, i64, i64)>,
    foreground_context: Option<(u64, u64, lardos_core::project_context::ProjectContext)>,
    foreground_sequence: u64,
    preflight: Option<(i64, i64)>,
    journal: Journal,
    state: State,
    active: Option<Arc<AtomicBool>>,
}

fn now() -> Result<u64, &'static str> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| "Clock unavailable.")
}

impl Controller {
    fn retire(&mut self, id: u64, cancel: &Arc<AtomicBool>) -> Result<(), &'static str> {
        if !self.active.as_ref().is_some_and(|f| Arc::ptr_eq(f, cancel)) {
            return Err(STALE);
        }
        self.active = None;
        if cancel.load(Ordering::Acquire) {
            if self.state.stage == Stage::Stopped && self.state.draining {
                self.record(id, Action::Drained)?;
            }
            return Err(STALE);
        }
        Ok(())
    }

    fn lock_down(&mut self, reason: &'static str) {
        if let Some(flag) = &self.active {
            flag.store(true, Ordering::Release);
        }
        let _ = self.app.stop(MockRole::Owner, true);
        self.foreground_context = None;
        self.state.stage = Stage::Incident;
        self.state.reason = reason.into();
    }

    fn record(&mut self, id: u64, action: Action) -> Result<(), &'static str> {
        let mut next = self.state.clone();
        let event = Event {
            id,
            at: now()?,
            action,
        };
        next.apply(event.clone())?;
        // Validate first. Hold the controller lock until both transitions succeed.
        // A stale reset must never reach the application controller.
        let transition = match next.stage {
            Stage::Incident => self.app.stop(MockRole::Owner, true),
            Stage::Stopped if self.state.stage != Stage::Stopped => {
                self.app.stop(MockRole::Owner, false)
            }
            Stage::Idle if self.state.stage == Stage::Stopped => {
                self.app.restart_fixture(MockRole::Owner, false)
            }
            Stage::Idle if self.state.stage == Stage::Incident => {
                // Only Engine::recover can emit this transition after an
                // explicit foreground acknowledgement and cleanup preflight.
                self.app.restart_fixture(MockRole::Owner, true)
            }
            _ => Ok(()),
        };
        if transition.is_err() && next.stage == Stage::Idle {
            self.lock_down(LOCKED);
            return Err(LOCKED);
        }
        if let Err(reason) = self.journal.append(&event) {
            self.lock_down(reason);
            return Err(reason);
        }
        if transition.is_err() {
            self.lock_down(LOCKED);
            return Err(LOCKED);
        }
        if next.stage != Stage::Approved {
            self.admission = None;
            self.foreground_context = None;
            self.candidate = None;
        }
        self.state = next;
        Ok(())
    }

    fn incident(&mut self) {
        if let Some(cancel) = &self.active {
            cancel.store(true, Ordering::Release);
        }
        if self.record(self.state.id, Action::Incident(LOCKED.into())).is_err() {
            self.lock_down(LOCKED);
        }
    }

    fn schedule(&mut self, id: u64) -> crate::application::Result<()> {
        let owner = MockRole::Owner;
        // One recurring readiness check for the single disposable workspace.
        let (project, task) = match self.preflight {
            Some(pair) => pair,
            None => {
                let project = self.app.create_project(owner, "Supervised fixture", "")?;
                let task = self.app.create_task(
                    owner,
                    project,
                    "Supervised fixture preflight",
                    "Require current owner approval and exact job identity",
                    10,
                )?;
                self.preflight = Some((project, task));
                (project, task)
            }
        };
        if self.app.active_project() != Some(project) {
            self.app.select_project(owner, project)?;
        }
        self.foreground_context = None;
        self.admission = Some((id, project, task));
        Ok(())
    }

    fn validate(&mut self) -> Result<(), &'static str> {
        if let Err(e) = self.journal.check() {
            self.lock_down(e);
            return Err(e);
        }
        let consistent = match self.state.stage {
            Stage::Incident => true,
            Stage::Stopped => self.app.mode() == AppMode::EmergencyStopped,
            _ => self.app.mode() == AppMode::Operational,
        };
        if !consistent {
            self.incident();
        }
        if self.state.stage == Stage::Incident {
            return Err(LOCKED);
        }
        Ok(())
    }

    fn check_approval(&mut self, id: u64, stage: Stage, limit: u64) -> Result<(), &'static str> {
        self.validate()?;
        if self.state.stage != stage || self.state.id != id {
            return Err(STALE);
        }
        if !now()?
            .checked_sub(self.state.since)
            .is_some_and(|age| age < limit)
        {
            self.record(
                id,
                Action::Block(
                    "Approval expired or clock changed. Select the project again.".into(),
                ),
            )?;
            return Err(STALE);
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Engine(Arc<Mutex<Controller>>);

impl Engine {
    /// Only the parent of a new fixed-name synthetic store can be selected.
    /// There is no API to import a repository or select an arbitrary file.
    pub fn open_in(parent: &Path) -> Result<Self, String> {
        let (journal, state) = Journal::open(parent)?;
        // The same journal lock protects a fixed-name persistent SQLite
        // registry. Active leases remain ephemeral across a restart.
        let mut app = ApplicationController::open_supervised_fixture(parent)
            .map_err(|_| LOCKED)?;
        // An armed latch on disk is evidence of an interrupted process.
        // Never auto-resume or silently assert that a human reviewed it.
        let needs_review = match state.stage {
            Stage::Stopped => false,
            Stage::Incident => {
                app.stop(MockRole::Owner, true).map_err(|_| LOCKED)?;
                false
            }
            _ => {
                if app.restart_fixture(MockRole::Owner, false).is_ok() {
                    false
                } else {
                    app.stop(MockRole::Owner, true).map_err(|_| LOCKED)?;
                    true
                }
            }
        };
        let mut c = Controller {
            app,
            portable_root: parent.to_path_buf(),
            candidate: None,
            admission: None,
            foreground_context: None,
            foreground_sequence: 0,
            preflight: None,
            journal,
            state,
            active: None,
        };
        let id = c.state.id;
        if needs_review {
            c.record(id, Action::Incident(
                "Interrupted portable session. Inspect cleanup, then explicitly acknowledge recovery.".into(),
            ))?;
        }
        match c.state.stage {
            Stage::Stopped if c.state.draining => c.record(id, Action::Incident(ABORTED.into()))?,
            Stage::Running | Stage::Verifying => c.record(id, Action::Incident(ABORTED.into()))?,
            Stage::Approved => c.record(
                id,
                Action::Block("Previous session ended. Approve a fresh task.".into()),
            )?,
            Stage::Blocked if c.state.evidence.is_none() => {}
            Stage::Review | Stage::Accepted | Stage::Blocked => {
                let evidence = c.state.evidence.as_ref().ok_or(CHANGED)?;
                if repository::verify(&c.journal.job(id), evidence, &AtomicBool::new(false))
                    .is_err()
                {
                    c.record(id, Action::Incident(CHANGED.into()))?;
                }
            }
            _ => {}
        }
        Ok(Self(Arc::new(Mutex::new(c))))
    }

    fn controller(&self) -> MutexGuard<'_, Controller> {
        self.0.lock().unwrap_or_else(|e| {
            let mut c = e.into_inner();
            c.lock_down(LOCKED);
            c
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut c = self.controller();
        let _ = c.validate();
        c.state.snapshot()
    }

    pub fn select(&self) -> Result<(), String> {
        let mut c = self.controller();
        c.validate()?;
        c.journal.headroom()?;
        let id = c.state.id.checked_add(1).ok_or(LOCKED)?;
        c.record(id, Action::Select)?;
        Ok(())
    }

    pub fn approve(&self, id: u64, mode: Mode) -> Result<(), String> {
        let mut c = self.controller();
        c.validate()?;
        c.journal.headroom()?;
        c.record(id, Action::Approve(mode.validated()?))?;
        if c.schedule(id).is_err() {
            c.incident();
            return Err(LOCKED.into());
        }
        Ok(())
    }

    /// Owner-selected fixture root. The channel caller supplies the directory,
    /// never the model. This fixture does not authenticate a real user.
    fn bind_fixture_repository(&self, id: u64, path: &Path) -> Result<(), String> {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        if !path.is_absolute() || path.canonicalize().map_err(|_| LOCKED)? != path {
            return Err(LOCKED.into());
        }
        let root = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags((nix::fcntl::OFlag::O_DIRECTORY | nix::fcntl::OFlag::O_NOFOLLOW).bits())
            .open(path).map_err(|_| LOCKED)?;
        let pinned = root.metadata().map_err(|_| LOCKED)?;
        let visible = std::fs::symlink_metadata(path).map_err(|_| LOCKED)?;
        if !pinned.is_dir() || pinned.uid() != nix::unistd::geteuid().as_raw()
            || (pinned.dev(), pinned.ino()) != (visible.dev(), visible.ino())
        {
            return Err(LOCKED.into());
        }
        let (_, project, _) = c.admission.ok_or(LOCKED)?;
        c.app.authorize_fixture_repository(MockRole::Owner, project, root)
            .map_err(|_| LOCKED.to_owned())
    }

    /// Resolve a registered repository without ever accepting a model-supplied
    /// absolute path. Each directory component is opened with O_NOFOLLOW.
    fn portable_repository(root: &Path, relative: &str) -> Result<std::fs::File, String> {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        use nix::fcntl::{openat, OFlag};
        use nix::sys::stat::Mode as FileMode;
        use std::path::Component;
        if !relative.starts_with("repositories/") {
            return Err("Registered repositories must live in portable repositories/".into());
        }
        let mut current = std::fs::OpenOptions::new().read(true)
            .custom_flags((OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW).bits())
            .open(root).map_err(|_| LOCKED.to_owned())?;
        for component in Path::new(relative).components() {
            let Component::Normal(name) = component else { return Err(LOCKED.into()); };
            current = std::fs::File::from(openat(
                &current, name,
                OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                FileMode::empty(),
            ).map_err(|_| "Registered repository directory missing or unsafe".to_owned())?);
            let meta = current.metadata().map_err(|_| LOCKED.to_owned())?;
            if !meta.is_dir() || meta.uid() != nix::unistd::geteuid().as_raw()
                || meta.mode() & 0o022 != 0 {
                return Err("Registered repository directory is not private and owned".into());
            }
        }
        // Only real local Git clones qualify as registered repositories.
        // Worktrees and bare repositories need a separately reviewed policy.
        let git = std::fs::File::from(openat(
            &current, ".git",
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            FileMode::empty(),
        ).map_err(|_| "Registered location is not a standalone Git clone".to_owned())?);
        let metadata = git.metadata().map_err(|_| LOCKED.to_owned())?;
        if !metadata.is_dir() || metadata.uid() != nix::unistd::geteuid().as_raw() {
            return Err("Git metadata directory ownership invalid".into());
        }
        Ok(current)
    }

    fn registered_row(
        c: &Controller, project: i64,
    ) -> Result<crate::local_projects::LocalProject, String> {
        if project <= 0 { return Err("Invalid registered project ID".into()); }
        c.app.registered_fixture_projects_after(MockRole::Owner, project - 1)
            .map_err(|_| LOCKED.to_owned())?.into_iter().next()
            .filter(|row| row.id == project)
            .ok_or("Registered project not found".into())
    }

    /// Recheck the actual pinned active checkout and the registry's Git HEAD
    /// before accepting reads, candidate proposals or isolated check evidence.
    fn verify_active_repository(c: &Controller, project: i64) -> Result<(), String> {
        let row = Self::registered_row(c, project)?;
        let context = c.app.fixture_project_context(MockRole::Lead, project)
            .map_err(|_| "Project context revoked".to_owned())?;
        let directory = c.app.pinned_fixture_context_repository(MockRole::Lead, &context)
            .map_err(|_| "Pinned repository unavailable".to_owned())?;
        checkout_identity::verify(&directory, &row.repository)
    }

    /// A lost or replaced checkout invalidates the entire foreground lease,
    /// not only the individual file request that happened to notice it.
    fn verify_live_or_lock(c: &mut Controller, project: i64) -> Result<(), String> {
        if let Err(reason) = Self::verify_active_repository(c, project) {
            c.incident();
            return Err(reason);
        }
        Ok(())
    }

    /// A foreground owner click may activate one already registered repository
    /// for a bounded read-only fixture session. Model messages cannot call this.
    pub fn approve_registered(&self, id: u64, project: i64, observed_revision: u64) -> Result<(), String> {
        let mut c = self.controller();
        c.validate()?;
        c.journal.headroom()?;
        if project <= 0 || c.state.stage != Stage::Selected || c.state.id != id
            || observed_revision == 0
            || c.app.registered_fixture_revision(MockRole::Owner)
                .map_err(|_| LOCKED.to_owned())? != observed_revision {
            return Err(STALE.into());
        }
        let row = Self::registered_row(&c, project)?;
        row.repository.validate_syntax().map_err(|_| LOCKED.to_owned())?;
        let directory = Self::portable_repository(&c.portable_root, &row.repository.relative_path)?;
        checkout_identity::verify(&directory, &row.repository)?;
        if c.app.registered_fixture_revision(MockRole::Owner)
            .map_err(|_| LOCKED.to_owned())? != observed_revision {
            return Err(STALE.into());
        }
        c.record(id, Action::Approve(Mode::Rehearsal))?;
        if c.app.select_fixture_project_context(
            MockRole::Owner, project, directory,
            row.repository.branch, row.repository.revision,
        ).is_err() {
            c.incident();
            return Err("Registered project activation rejected".into());
        }
        // A foreground read-only activation is not a runnable scheduler task.
        // A zero task marker ensures the fixture execution path cannot mistake
        // this authorization for an approved build job.
        c.admission = Some((id, project, 0));
        c.foreground_context = None;
        if let Err(reason) = Self::verify_active_repository(&c, project) {
            c.incident();
            return Err(reason);
        }
        Ok(())
    }

    /// Owner-selected registration metadata for an existing portable repository.
    /// This records metadata but never implicitly opens a project or starts work.
    pub fn register_portable_repository(&self, metadata: &crate::local_projects::RepositoryMetadata)
        -> Result<i64, String> {
        let mut c = self.controller();
        c.validate()?;
        if matches!(c.state.stage, Stage::Stopped | Stage::Incident | Stage::Running | Stage::Verifying) {
            return Err("Controller must be idle to register a project".into());
        }
        metadata.validate_syntax().map_err(|_| "Invalid repository metadata".to_owned())?;
        if metadata.revision.bytes().all(|value| value == b'0')
            || metadata.branch.as_ref().is_some_and(|branch|
                branch.len() > 255 || branch.chars().any(char::is_whitespace)
            ) {
            return Err("Invalid Git branch or revision for active project context".into());
        }
        let root = Self::portable_repository(&c.portable_root, &metadata.relative_path)?;
        checkout_identity::verify(&root, metadata)?;
        let timestamp = i64::try_from(now()?).map_err(|_| LOCKED.to_owned())?;
        c.app.register_fixture_repository(MockRole::Owner, metadata, timestamp)
            .map_err(|_| "Repository registration denied or duplicate".to_owned())
    }

    /// Register an existing portable Git clone from its real checkout HEAD.
    /// No caller-selected revision is trusted and no Git process is launched.
    pub fn register_discovered_repository(
        &self, name: &str, remote_url: &str, relative_path: &str,
    ) -> Result<i64, String> {
        let mut c = self.controller();
        c.validate()?;
        if matches!(c.state.stage, Stage::Stopped | Stage::Incident | Stage::Running | Stage::Verifying)
            || c.active.is_some() {
            return Err("Controller must be idle before registration".into());
        }
        let root = Self::portable_repository(&c.portable_root, relative_path)?;
        let (branch, revision) = checkout_identity::describe(&root)?;
        let metadata = crate::local_projects::RepositoryMetadata {
            name: name.to_owned(),
            remote_url: remote_url.to_owned(),
            relative_path: relative_path.to_owned(),
            branch,
            revision,
        };
        metadata.validate_syntax().map_err(|_| "Invalid discovered repository metadata".to_owned())?;
        let timestamp = i64::try_from(now()?).map_err(|_| LOCKED.to_owned())?;
        c.app.register_fixture_repository(MockRole::Owner, &metadata, timestamp)
            .map_err(|_| "Registration rejected or repository already exists".to_owned())
    }

    /// Read a candidate base through the same currently authorized bounded
    /// repository tool channel as local AI. Never trust a submitted base hash.
    fn candidate_base(c: &mut Controller, project: i64, path: &str) -> Result<String, String> {
        use crate::tool_proposal::{repository_request_json, ToolProposal};
        Self::verify_live_or_lock(c, project)?;
        let context = c.app.fixture_project_context(MockRole::Lead, project)
            .map_err(|_| "Project context revoked".to_owned())?;
        let request = repository_request_json(&ToolProposal::ReadFile { path: path.into() })
            .map_err(|_| "Candidate path invalid".to_owned())?;
        c.app.read_fixture_context_request(MockRole::Lead, &context, &request)
            .map_err(|_| "Original repository file unavailable".to_owned())
    }

    /// Store an inert model-generated replacement in controller memory, not
    /// in the original project. An owner must separately approve execution.
    pub fn stage_candidate(&self, job: u64, response: &str) -> Result<String, String> {
        use crate::tool_proposal::{parse, ToolProposal};
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() || c.candidate.is_some() {
            return Err("Finish or discard the existing candidate first".into());
        }
        let Some((id, project, _)) = c.admission else { return Err(LOCKED.into()); };
        if id != job { return Err(STALE.into()); }
        let ToolProposal::ProposePatch { path, patch } = parse(response)
            .map_err(|_| "Model did not provide a valid file proposal".to_owned())?
        else { return Err("Expected an inert propose_patch response".into()); };
        if !path.ends_with(".rs") || patch.len() > 4096 || patch.contains('\0') {
            return Err("Only single-file Rust candidates up to 4096 bytes are supported".into());
        }
        let original = Self::candidate_base(&mut c, project, &path)?;
        review_diff::replacement(&path, &original, &patch)?;
        let record = Self::registered_row(&c, project)?;
        let timestamp = i64::try_from(now()?).map_err(|_| LOCKED.to_owned())?;
        c.app.save_supervised_fixture_draft(
            MockRole::Owner, project, &path, &record.repository.revision,
            &original, &patch, timestamp,
        ).map_err(|_| "A saved draft exists or private storage is unavailable. Recover or discard the previous draft.".to_owned())?;
        c.candidate = Some(Candidate {
            job, project, path: path.clone(), original, source: patch.clone(),
            approved: false, result: None,
        });
        Ok(format!(
            "Candidate staged for review: {path} ({} UTF-8 bytes).\nOriginal repository unchanged.\n\nPROPOSED FILE:\n{patch}\n\nTo allow an isolated Rust test, enter /approve and then /build. To discard, use /discard.",
            patch.len()
        ))
    }

    /// Reopen only inert review text for the currently selected project.
    /// No old authorization, passing result, model session or process can be
    /// recovered automatically. The owner must approve a new isolated build.
    pub fn recover_candidate(&self, job: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() || c.candidate.is_some() {
            return Err("Finish or discard the current candidate".into());
        }
        let (id, project, _) = c.admission.ok_or(LOCKED)?;
        if id != job { return Err(STALE.into()); }
        let (path, revision, original, source) =
            c.app.supervised_fixture_draft(MockRole::Owner, project)
                .map_err(|_| "Cannot read saved draft".to_owned())?
                .ok_or("No saved draft for this project")?;
        if revision != Self::registered_row(&c, project)?.repository.revision {
            return Err("Saved draft revision no longer matches the registered project. Discard it before editing.".into());
        }
        if original != Self::candidate_base(&mut c, project, &path)? {
            return Err("Saved draft base file changed. Original code untouched; discard the obsolete draft.".into());
        }
        if source.is_empty() || source.len() > 4096 || !path.ends_with(".rs") {
            return Err("Saved draft was invalid; recovery denied".into());
        }
        c.candidate = Some(Candidate {
            job, project, path: path.clone(), original,
            source: source.clone(), approved: false, result: None,
        });
        Ok(format!(
            "Saved draft restored for review: {path}. Fresh owner approval is required; prior checks and approvals have expired.\n\nPROPOSED FILE:\n{source}\n\nUse /approve, /build, /result and /export, or /discard.",
        ))
    }

    pub fn approve_candidate(&self, job: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() { return Err("Candidate build is running".into()); }
        let candidate = c.candidate.as_mut().ok_or("No candidate to approve")?;
        if candidate.job != job || candidate.result.is_some() { return Err(STALE.into()); }
        candidate.approved = true;
        Ok(format!("Approved isolated test for {}. The original repository is unchanged.", candidate.path))
    }

    pub fn discard_candidate(&self, job: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() { return Err("Stop the build before discarding".into()); }
        let (id, project, _) = c.admission.ok_or(LOCKED)?;
        if id != job { return Err(STALE.into()); }
        // A stored draft can be discarded without reloading it into memory.
        if !c.app.discard_supervised_fixture_draft(MockRole::Owner, project)
            .map_err(|_| "Cannot persist draft discard".to_owned())? {
            return Err("No saved draft to discard".into());
        }
        c.candidate = None;
        Ok("Saved candidate discarded. Original repository files remain unchanged".into())
    }

    pub fn begin_candidate_build(&self, job: u64) -> Result<(Arc<AtomicBool>, String), String> {
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() { return Err("A controller job is already running".into()); }
        let candidate = c.candidate.clone().ok_or("No staged candidate")?;
        if !candidate.approved || candidate.job != job || candidate.result.is_some() {
            return Err("Fresh owner approval required".into());
        }
        if Self::candidate_base(&mut c, candidate.project, &candidate.path)? != candidate.original {
            c.candidate = None;
            return Err("Repository changed since staging; candidate discarded".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        c.active = Some(Arc::clone(&cancel));
        Ok((cancel, candidate.source))
    }

    pub fn finish_candidate_build(
        &self, job: u64, cancel: &Arc<AtomicBool>, result: Result<String, &'static str>,
    ) {
        let mut c = self.controller();
        if !c.active.as_ref().is_some_and(|value| Arc::ptr_eq(value, cancel)) {
            return;
        }
        c.active = None;
        if cancel.load(Ordering::Acquire) || c.state.stage != Stage::Approved
            || c.state.id != job { return; }
        let Some(candidate) = c.candidate.clone() else { return; };
        if candidate.job != job { return; }
        let report = match Self::candidate_base(&mut c, candidate.project, &candidate.path) {
            Ok(current) if current == candidate.original =>
                result.unwrap_or_else(|reason| format!("Isolated build blocked or failed: {reason}")),
            _ => "Repository changed during isolated build. Result discarded".into(),
        };
        if let Some(current) = c.candidate.as_mut().filter(|current| current.job == job) {
            current.result = Some(report);
        }
    }

    /// Export a tested and explicitly approved candidate to LardOS's private
    /// portable storage. Never overwrite or modify the selected Git checkout.
    /// This file is inert review material, not an executable or applied patch.
    pub fn export_candidate(&self, job: u64) -> Result<String, String> {
        use std::fs::{self, DirBuilder, OpenOptions};
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() { return Err("Wait for the isolated build to finish".into()); }
        let candidate = c.candidate.clone().ok_or("No staged candidate")?;
        if candidate.job != job || !candidate.approved
            || !candidate.result.as_ref().is_some_and(|result|
                result.starts_with("Isolated single-file Rust checks passed:"))
        {
            return Err("A passing owner-approved isolated check is required".into());
        }
        if Self::candidate_base(&mut c, candidate.project, &candidate.path)? != candidate.original {
            return Err("Original project changed; export denied".into());
        }
        c.journal.headroom()?;
        c.journal.check()?;
        let root = c.portable_root.join(".lardos-supervised");
        let name = format!("candidate-{job}");
        let destination = root.join(&name);
        DirBuilder::new().mode(0o700).create(&destination)
            .map_err(|_| "Candidate export exists or could not be created".to_owned())?;
        let patch = review_diff::replacement(
            &candidate.path, &candidate.original, &candidate.source,
        )?;
        let record = Self::registered_row(&c, candidate.project)?;
        let note = format!(
            "Project ID: {}\nRegistered Git revision: {}\nOriginal relative file: {}\nCandidate: candidate.rs\nOriginal: original.rs\nReview-only diff: change.patch\nOriginal checkout: unchanged\nIsolation result: {}\n",
            candidate.project, record.repository.revision, candidate.path,
            candidate.result.unwrap_or_default(),
        );
        let save = |name: &str, content: &str| -> Result<(), String> {
            let mut file = OpenOptions::new().write(true).create_new(true)
                .mode(0o600).open(destination.join(name))
                .map_err(|_| "Candidate export unavailable".to_owned())?;
            file.write_all(content.as_bytes())
                .and_then(|_| file.sync_all())
                .map_err(|_| "Candidate export durability unconfirmed".to_owned())
        };
        save("original.rs", &candidate.original)?;
        save("candidate.rs", &candidate.source)?;
        save("change.patch", &patch)?;
        save("review.txt", &note)?;
        fs::File::open(&destination).and_then(|file| file.sync_all())
            .and_then(|_| fs::File::open(&root)?.sync_all())
            .map_err(|_| "Candidate export durability unconfirmed".to_owned())?;
        Ok(format!("Approved candidate exported to .lardos-supervised/{name}/ with candidate.rs, original.rs, change.patch and review.txt. Original repository unchanged."))
    }

    pub fn candidate_report(&self, job: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(job, Stage::Approved, state::APPROVAL_SECONDS)?;
        let candidate = c.candidate.as_ref().filter(|candidate| candidate.job == job)
            .ok_or("No staged candidate")?;
        Ok(candidate.result.clone().unwrap_or_else(|| if c.active.is_some() {
            "Approved isolated candidate build running".into()
        } else if candidate.approved {
            "Approved candidate not yet built. Enter /build".into()
        } else {
            "Candidate requires owner review. Enter /approve or /discard".into()
        }))
    }

    /// Display-only page of registered fixture metadata. No paths or handles.
    fn registered_fixture_project_tiles(&self, after: u64) -> Result<String, String> {
        let after = i64::try_from(after).map_err(|_| LOCKED.to_owned())?;
        let c = self.controller();
        let revision = c.app.registered_fixture_revision(MockRole::Owner)
            .map_err(|_| LOCKED.to_owned())?;
        let rows = c.app.registered_fixture_projects_after(MockRole::Owner, after)
            .map_err(|_| LOCKED.to_owned())?;
        let mut result = format!("revision\t{revision}\n");
        for row in rows.into_iter().take(16) {
            if row.id <= after || row.repository.name.chars().any(char::is_control) {
                return Err(LOCKED.into());
            }
            use std::fmt::Write as _;
            writeln!(&mut result, "{}\t{}\t{:?}", row.id, row.repository.name, row.sync_status)
                .map_err(|_| LOCKED.to_owned())?;
        }
        Ok(result)
    }

    /// Read descriptive context only for an already bound candidate activation.
    /// This endpoint cannot select, register or authorize a repository.
    fn fixture_context_description(&self, id: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        let (_, project, _) = c.admission.ok_or(LOCKED)?;
        Self::verify_live_or_lock(&mut c, project)?;
        let context = c.app.fixture_project_context(MockRole::Lead, project)
            .map_err(|_| "Project context unavailable".to_owned())?;
        if c.foreground_context.is_some() {
            return Err("Foreground context already issued".into());
        }
        let description = context.model_description();
        let session = c.foreground_sequence.checked_add(1).ok_or(LOCKED)?;
        c.foreground_sequence = session;
        c.foreground_context = Some((id, session, context));
        Ok(format!("{session}\n{description}"))
    }

    /// Read only against the context retained when the foreground session began.
    fn read_fixture_context(&self, id: u64, session: u64, request: &str) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        let (issued_id, issued_session, issued) = c.foreground_context.clone().ok_or(LOCKED)?;
        if issued_id != id || issued_session != session {
            return Err(STALE.into());
        }
        let project = i64::try_from(issued.project_id()).map_err(|_| STALE.to_owned())?;
        Self::verify_live_or_lock(&mut c, project)?;
        let response = c.app.read_fixture_context_request(MockRole::Lead, &issued, request)
            .map_err(|_| "Scoped repository request denied".to_owned())?;
        Self::verify_live_or_lock(&mut c, project)?;
        Ok(response)
    }

    /// Consume the foreground session on completion; stale results are denied.
    fn finish_fixture_context(&self, id: u64, session: u64) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        let (issued_id, issued_session, issued) = c.foreground_context.as_ref().ok_or(LOCKED)?;
        if *issued_id != id || *issued_session != session {
            return Err(STALE.into());
        }
        c.app.validate_fixture_context(MockRole::Lead, issued)
            .map_err(|_| LOCKED.to_owned())?;
        let project = i64::try_from(issued.project_id()).map_err(|_| STALE.to_owned())?;
        Self::verify_live_or_lock(&mut c, project)?;
        c.foreground_context = None;
        Ok(String::new())
    }

    fn read_fixture_repository(&self, id: u64, request: &str) -> Result<String, String> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        let (_, project, _) = c.admission.ok_or(LOCKED)?;
        c.app.read_fixture_repository(MockRole::Lead, project, request)
            .map_err(|_| "Repository request denied".to_owned())
    }

    fn begin(&self, id: u64) -> Result<Job, &'static str> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Approved, state::APPROVAL_SECONDS)?;
        if c.active.is_some() {
            return Err(STALE);
        }
        c.journal.headroom()?;
        // Peek only. A scheduler draft lease cannot authorize a desktop job.
        let ready = matches!(
            (c.admission, c.app.active_project(), c.app.peek_ready_task(MockRole::Lead)),
            (Some((approved, project, task)), Some(active), Ok(Some(next)))
                if approved == id && project == active && task == next
        );
        if !ready {
            c.incident();
            return Err(LOCKED);
        }
        let (task, title, acceptance) = match c.app.peek_ready_context(MockRole::Lead) {
            Ok(Some(context)) => context,
            _ => {
                c.incident();
                return Err(LOCKED);
            }
        };
        if !matches!(c.admission, Some((_, _, approved_task)) if approved_task == task) {
            c.incident();
            return Err(LOCKED);
        }
        // The task text is data. The fixture output grammar remains authoritative.
        let task_context = format!("Task ID: {task}\nTitle: {title:?}\nAcceptance: {acceptance:?}");
        let mode = c.state.mode.clone().ok_or(STALE)?;
        let (_, project, _) = c.admission.ok_or(LOCKED)?;
        let job = Job {
            id,
            mode,
            project,
            task_context,
            root: c.journal.job(id),
            cancel: Arc::new(AtomicBool::new(false)),
        };
        // Durable intent before preflight, inference, directory creation or Git.
        c.record(id, Action::Start)?;
        c.active = Some(job.cancel.clone());
        Ok(job)
    }

    #[cfg(test)]
    pub fn start(&self, id: u64) -> Result<(), String> {
        let job = self.begin(id)?;
        let result = job.run(self);
        self.finish(&job, result).map_err(str::to_owned)
    }

    fn model_read_authority(&self, job: &Job) -> std::io::Result<std::fs::File> {
        let mut c = self.controller();
        c.check_approval(job.id, Stage::Running, state::APPROVAL_SECONDS)
            .map_err(std::io::Error::other)?;
        if job.cancel.load(Ordering::Acquire)
            || !c.active.as_ref().is_some_and(|flag| Arc::ptr_eq(flag, &job.cancel))
        {
            return Err(std::io::Error::other(STALE));
        }
        c.app.fixture_repository_handle(MockRole::Lead, job.project)
            .map_err(|_| std::io::Error::other("Repository request denied"))
    }

    fn read_model_request_with<F>(&self, job: &Job, read: F) -> std::io::Result<String>
    where F: FnOnce(&std::fs::File) -> std::io::Result<String> {
        use std::os::unix::fs::MetadataExt;
        let root = self.model_read_authority(job)?;
        let identity = root.metadata()?;
        // The controller lock is not held over filesystem I/O.
        let text = read(&root)?;
        let current = self.model_read_authority(job)?.metadata()?;
        if (identity.dev(), identity.ino()) != (current.dev(), current.ino()) {
            return Err(std::io::Error::other(STALE));
        }
        Ok(text)
    }

    fn read_model_request(
        &self, job: &Job, request: &crate::tool_proposal::ToolProposal,
    ) -> std::io::Result<String> {
        self.read_model_request_with(job, |root| {
            crate::repository_reader::read_structured_checked(root, request, &|| {
                if job.cancel.load(Ordering::Acquire) {
                    Err(std::io::Error::other(STALE))
                } else {
                    Ok(())
                }
            })
        })
    }

    fn finish(&self, job: &Job, result: Result<Outcome, &'static str>) -> Result<(), &'static str> {
        let mut c = self.controller();
        // Persist incident before retirement or approval checks can classify
        // an unresolved process as an ordinary stopped/blocked job.
        if isolation::cleanup_unconfirmed() {
            c.incident();
            return Err(isolation::CLEANUP_UNCONFIRMED);
        }
        c.retire(job.id, &job.cancel)?;
        c.check_approval(job.id, Stage::Running, state::APPROVAL_SECONDS)?;
        match result {
            Ok(outcome) => {
                let action = match outcome {
                    Outcome::Arithmetic(e) => Action::Tested(e),
                    Outcome::Unavailable(e, report) => Action::BuildDenied(e, report),
                };
                if let Err(reason) = c.record(job.id, action) {
                    if c.state.stage == Stage::Running {
                        c.record(job.id, Action::Block(reason.into()))?;
                    }
                    return Err(reason);
                }
                if c.state.stage == Stage::Blocked {
                    return Err("Compilation unavailable. See isolation report.");
                }
                Ok(())
            }
            Err(repository::STALE | repository::UNSAFE) => {
                c.record(job.id, Action::Incident(CHANGED.into()))?;
                Err(CHANGED)
            }
            Err(reason) => {
                c.record(job.id, Action::Block(reason.into()))?;
                Err(reason)
            }
        }
    }

    fn reject(&self, id: u64, revision: &str) -> Result<(), String> {
        let mut c = self.controller();
        c.validate()?;
        c.record(id, Action::Reject(revision.into()))?;
        Ok(())
    }

    fn begin_accept(&self, id: u64, revision: &str) -> Result<Verification, &'static str> {
        let mut c = self.controller();
        c.check_approval(id, Stage::Review, state::REVIEW_SECONDS)?;
        if c.active.is_some() || revision != c.state.revision() {
            return Err(STALE);
        }
        let check = Verification {
            id,
            evidence: c.state.evidence.clone().ok_or(STALE)?,
            root: c.journal.job(id),
            cancel: Arc::new(AtomicBool::new(false)),
        };
        c.record(id, Action::Verify(revision.into()))?;
        c.active = Some(check.cancel.clone());
        Ok(check)
    }

    fn verify_accept(&self, check: &Verification) -> Result<(), &'static str> {
        let verified = repository::verify(&check.root, &check.evidence, &check.cancel);
        let mut c = self.controller();
        c.retire(check.id, &check.cancel)?;
        c.check_approval(check.id, Stage::Verifying, state::REVIEW_SECONDS)?;
        if verified.is_err() || c.state.evidence.as_ref() != Some(&check.evidence) {
            c.record(check.id, Action::Incident(CHANGED.into()))?;
            return Err(CHANGED);
        }
        if let Err(reason) = c.record(check.id, Action::Accept(check.evidence.revision.clone())) {
            if c.state.stage == Stage::Verifying {
                c.record(check.id, Action::Block(reason.into()))?;
            }
            return Err(reason);
        }
        Ok(())
    }

    fn no_worker(&self) {
        let mut c = self.controller();
        c.active = None;
        let id = c.state.id;
        if c.record(
            id,
            Action::Block("Worker could not start. No retry.".into()),
        )
        .is_err()
        {
            c.lock_down(LOCKED);
        }
    }

    #[cfg(test)]
    fn decide(&self, id: u64, revision: &str, accept: bool) -> Result<(), String> {
        if !accept {
            return self.reject(id, revision);
        }
        self.verify_accept(&self.begin_accept(id, revision)?)
            .map_err(str::to_owned)
    }

    pub fn stop(&self) -> Result<(), String> {
        let mut c = self.controller();
        if let Some(cancel) = &c.active {
            cancel.store(true, Ordering::Release);
        }
        c.validate()?;
        let id = c.state.id;
        if c.state.stage != Stage::Stopped {
            if let Err(e) = c.record(id, Action::Stop) {
                c.lock_down(e);
                return Err(e.into());
            }
        }
        Ok(())
    }

    /// Owner acknowledgement of a previously interrupted session. Unlike a
    /// normal reset, this requires the journal to be in Incident and refuses
    /// to proceed until prior isolated process cleanup is confirmed.
    pub fn recover(&self, id: u64) -> Result<(), String> {
        let mut c = self.controller();
        if c.state.stage != Stage::Incident || c.state.id != id {
            return Err("No recoverable incident at this revision".into());
        }
        c.journal.check()?;
        if c.active.is_some() || isolation::cleanup_unconfirmed() {
            return Err("Cannot verify prior job cleanup".into());
        }
        c.journal.headroom()?;
        c.record(id, Action::Recover)?;
        Ok(())
    }

    pub fn reset(&self, id: u64) -> Result<(), String> {
        let mut c = self.controller();
        c.validate()?;
        if isolation::cleanup_unconfirmed() {
            c.incident();
            return Err(isolation::CLEANUP_UNCONFIRMED.into());
        }
        if c.active.is_some() {
            return Err("Wait for the stopped job to exit.".into());
        }
        c.journal.headroom()?;
        c.record(id, Action::Reset)?;
        Ok(())
    }
}

struct Verification {
    id: u64,
    evidence: repository::Evidence,
    root: PathBuf,
    cancel: Arc<AtomicBool>,
}

struct Job {
    id: u64,
    mode: Mode,
    project: i64,
    task_context: String,
    root: PathBuf,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
enum Outcome {
    Arithmetic(repository::Evidence),
    Unavailable(repository::Evidence, isolation::Readiness),
}

impl Job {
    fn run(&self, engine: &Engine) -> Result<Outcome, &'static str> {
        let cancel = &*self.cancel;
        let check = || {
            if cancel.load(Ordering::Acquire) {
                Err(STALE)
            } else {
                Ok(())
            }
        };
        check()?;
        let proposal = match &self.mode {
            Mode::Rehearsal => providers::rehearse(self.id)?,
            Mode::BuildCheck(text) | Mode::Imported(text) => text.clone(),
            Mode::Local(model) => {
                isolation::capability_check()?;
                check()?;
                require_isolated_inference(model)?;
                isolation::preflight(cancel)?;
                let prompt = format!(
                    "Before the final proposal you may request one repository read as JSON: \
                     {{\"tool\":\"read_file\",\"path\":\"src/lib.rs\"}}, or a directory listing: \
                     {{\"tool\":\"list_files\",\"path\":\"src\"}}. After receiving data, continue.\n\n{}\n\nScheduled task data:\n{}",
                    repository::prompt(), self.task_context
                );
                if prompt.len() > local_model::MAX_PROMPT {
                    return Err("Scheduled task context exceeds the model prompt limit.");
                }
                let parsed = crate::tool_proposal::repository_dialog(
                    &prompt,
                    cancel,
                    |next| crate::tool_proposal::generate_proposal(model, next, cancel),
                    |request| engine.read_model_request(self, request),
                ).map_err(|_| "Local model or repository request failed or was stopped.")?;
                repository::normalize_structured(parsed)?
            }
        };
        check()?;
        // Normalize *again* at the effect boundary, independently of approval.
        let raw = repository::normalize(&proposal)?;
        let directory = {
            let mut c = engine.controller();
            check()?;
            c.check_approval(self.id, Stage::Running, state::APPROVAL_SECONDS)?;
            if !c
                .active
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
            {
                return Err(STALE);
            }
            c.journal.create_job(self.id)?
        };
        let evidence = repository::propose(&self.root, &directory, &raw, cancel)?;
        check()?;
        let report = match self.mode {
            Mode::BuildCheck(_) => Some(isolation::Readiness::observe()),
            // A model result must never enter the arithmetic-only review path.
            Mode::Local(_) => {
                let compiled = isolation::compile_revision(self.id, &self.root, &evidence, cancel)?;
                if !compiled.matches(self.id, &evidence) {
                    return Err(repository::STALE);
                }
                return Err("Compiled model evidence requires independent review and storage");
            }
            _ => None,
        };
        repository::verify(&self.root, &evidence, cancel)?;
        check()?;
        Ok(match report {
            Some(report) => Outcome::Unavailable(evidence, report),
            None => Outcome::Arithmetic(evidence),
        })
    }
}

// A pre-existing loopback server and an installed digest cannot establish
// outbound network denial, credential isolation, resource limits, artifact
// provenance or server-side cancellation. No owner or GUI override.
fn require_isolated_inference(_model: &LocalModel) -> Result<(), &'static str> {
    Err("Installed server lacks verified inference isolation, artifact provenance and owned cancellation. Local execution disabled.")
}

#[cfg(test)]
mod tests;
