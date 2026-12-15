//! Experimental one-shot and bounded-session exchanges over private Unix endpoints.
//! The subprocess session requires a launch credential on the status stream.
use crate::{stop_store::StopStore, storage_probe, Controller, PersistedController, SubmitError};
use lardos_core::{
    protocol::StatusReply,
    reply_wire::{encode_reply, ReplyError},
    wire::REQUEST_BYTES,
};
use nix::{
    sys::socket::{getsockopt, sockopt, UnixCredentials},
    unistd::{getegid, geteuid, getppid},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{fs::MetadataExt, net::UnixStream},
    },
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    Io(io::ErrorKind),
    Unauthorized,
    WrongLength,
    Rejected(SubmitError),
    MissingReply,
    StorageUnavailable,
    Encode(ReplyError),
}

impl From<io::Error> for SessionError {
    fn from(error: io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::WouldBlock => io::ErrorKind::TimedOut,
            other => other,
        };
        Self::Io(kind)
    }
}

fn remaining(start: Instant, budget: Duration) -> Result<Duration, SessionError> {
    budget
        .checked_sub(start.elapsed())
        .filter(|duration| !duration.is_zero())
        .ok_or(SessionError::Io(io::ErrorKind::TimedOut))
}

fn write_within(
    stream: &mut UnixStream,
    bytes: &[u8],
    start: Instant,
    budget: Duration,
) -> Result<(), SessionError> {
    let mut written = 0;
    while written < bytes.len() {
        stream.set_write_timeout(Some(remaining(start, budget)?))?;
        match stream.write(&bytes[written..]) {
            Ok(0) => return Err(SessionError::Io(io::ErrorKind::WriteZero)),
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn peer_credentials(stream: &UnixStream) -> Result<UnixCredentials, SessionError> {
    getsockopt(stream, sockopt::PeerCredentials).map_err(|_| SessionError::Unauthorized)
}

fn credentials_match_launcher(
    peer: UnixCredentials,
    expected_pid: i32,
    expected_uid: u32,
    expected_gid: u32,
) -> bool {
    expected_pid > 0
        && peer.pid() == expected_pid
        && peer.uid() == expected_uid
        && peer.gid() == expected_gid
}

/// Experimental only: consume one already-connected endpoint and handle exactly
/// one read-only status request. Caller must supply an isolated test endpoint.
/// The request sender must half-close its write side after sending the frame.
/// This function owns and closes the endpoint; no persistent service is exposed.
pub fn serve_private_status_once(stream: UnixStream) -> Result<(), SessionError> {
    let peer = peer_credentials(&stream)?;
    if peer.pid() <= 0 || peer.uid() != geteuid().as_raw() {
        return Err(SessionError::Unauthorized);
    }
    serve_with_budget(stream, BUDGET)
}

fn serve_with_budget(mut stream: UnixStream, budget: Duration) -> Result<(), SessionError> {
    let start = Instant::now();
    stream.set_nonblocking(false)?;
    let mut frame = [0; REQUEST_BYTES + 1];
    let mut used = 0;
    loop {
        stream.set_read_timeout(Some(remaining(start, budget)?))?;
        match stream.read(&mut frame[used..]) {
            Ok(0) => break,
            Ok(count) => {
                used += count;
                if used > REQUEST_BYTES {
                    return Err(SessionError::WrongLength);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    if used != REQUEST_BYTES {
        return Err(SessionError::WrongLength);
    }
    let mut controller = Controller::default();
    controller
        .submit_status_frame(&frame[..used])
        .map_err(SessionError::Rejected)?;
    let reply = controller.next_status().ok_or(SessionError::MissingReply)?;
    let encoded = encode_reply(reply).map_err(SessionError::Encode)?;
    write_within(&mut stream, &encoded, start, budget)
}

/// Maximum requests and wall-clock budget of the read-only development session.
/// Each frame also has its own two-second read/write budget.
pub const MAX_SESSION_REQUESTS: usize = 256;
pub const LAUNCH_TOKEN_BYTES: usize = 32;
pub const LAUNCHER_RECEIPT: u8 = 1;
pub const LAUNCHER_ACK: u8 = 2;
const SESSION_BUDGET: Duration = Duration::from_secs(60);

fn configure_endpoint(stream: &UnixStream) -> Result<(), SessionError> {
    if !stream.local_addr()?.is_unnamed() || !stream.peer_addr()?.is_unnamed() {
        return Err(SessionError::Io(io::ErrorKind::InvalidInput));
    }
    stream.set_nonblocking(false)?;
    Ok(())
}

fn read_until_full_or_eof(
    stream: &mut UnixStream,
    buffer: &mut [u8],
    start: Instant,
    budget: Duration,
) -> Result<usize, SessionError> {
    let mut used = 0;
    while used < buffer.len() {
        stream.set_read_timeout(Some(remaining(start, budget)?))?;
        match stream.read(&mut buffer[used..]) {
            Ok(0) => break,
            Ok(count) => used += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(used)
}

/// Serve a read-only session on two distinct connected unnamed Unix sockets
/// inherited from a trusted launcher. Bootstrap carries exactly one fresh
/// token followed by a write half-close. The status peer gets one attempt to
/// present it. For each status reply, the launcher must receive a receipt and
/// acknowledge it on the status stream before the controller sends the reply.
pub fn serve_private_status_session(
    status: OwnedFd,
    bootstrap: OwnedFd,
) -> Result<(), SessionError> {
    serve_session(status, bootstrap, || {
        Ok(StatusBackend::Bootstrap(Controller::default()))
    })
}

/// Read-only persisted status session. The explicitly selected storage root
/// is opened only after the inherited endpoints and launch token are verified.
/// This exposes no stop, restart, or workload operation over IPC.
pub fn serve_private_status_session_with_root(
    status: OwnedFd,
    bootstrap: OwnedFd,
    root: &std::path::Path,
) -> Result<(), SessionError> {
    serve_session(status, bootstrap, || {
        let root = storage_probe::open_verified(root)
            .map_err(|_| SessionError::StorageUnavailable)?;
        let store = StopStore::open(root).map_err(|_| SessionError::StorageUnavailable)?;
        let controller =
            PersistedController::restore(store).map_err(|_| SessionError::StorageUnavailable)?;
        Ok(StatusBackend::Persisted(Box::new(controller)))
    })
}

enum StatusBackend {
    Bootstrap(Controller),
    Persisted(Box<PersistedController>),
}

impl StatusBackend {
    fn submit(&mut self, frame: &[u8]) -> Result<(), SubmitError> {
        match self {
            Self::Bootstrap(controller) => controller.submit_status_frame(frame),
            Self::Persisted(controller) => controller.submit_status_frame(frame),
        }
    }

    fn next_status(&mut self) -> Option<StatusReply> {
        match self {
            Self::Bootstrap(controller) => controller.next_status(),
            Self::Persisted(controller) => controller.next_status(),
        }
    }
}

fn serve_session(
    status: OwnedFd,
    bootstrap: OwnedFd,
    initialize: impl FnOnce() -> Result<StatusBackend, SessionError>,
) -> Result<(), SessionError> {
    let session_start = Instant::now();
    let status = File::from(status);
    let bootstrap = File::from(bootstrap);
    let status_identity = status.metadata()?;
    let bootstrap_identity = bootstrap.metadata()?;
    if (status_identity.dev(), status_identity.ino())
        == (bootstrap_identity.dev(), bootstrap_identity.ino())
    {
        return Err(SessionError::Unauthorized);
    }
    let mut stream = UnixStream::from(OwnedFd::from(status));
    let mut bootstrap = UnixStream::from(OwnedFd::from(bootstrap));
    configure_endpoint(&stream)?;
    configure_endpoint(&bootstrap)?;
    let expected_parent = getppid().as_raw();
    let expected_uid = geteuid().as_raw();
    let expected_gid = getegid().as_raw();
    let status_peer = peer_credentials(&stream)?;
    let bootstrap_peer = peer_credentials(&bootstrap)?;
    if !credentials_match_launcher(status_peer, expected_parent, expected_uid, expected_gid)
        || !credentials_match_launcher(bootstrap_peer, expected_parent, expected_uid, expected_gid)
        || status_peer.pid() != bootstrap_peer.pid()
        || status_peer.uid() != bootstrap_peer.uid()
        || status_peer.gid() != bootstrap_peer.gid()
    {
        return Err(SessionError::Unauthorized);
    }
    let mut expected = [0; LAUNCH_TOKEN_BYTES + 1];
    if read_until_full_or_eof(&mut bootstrap, &mut expected, session_start, BUDGET)?
        != LAUNCH_TOKEN_BYTES
    {
        return Err(SessionError::Unauthorized);
    }
    let mut supplied = [0; LAUNCH_TOKEN_BYTES];
    if read_until_full_or_eof(&mut stream, &mut supplied, session_start, BUDGET)?
        != LAUNCH_TOKEN_BYTES
        || supplied != expected[..LAUNCH_TOKEN_BYTES]
    {
        return Err(SessionError::Unauthorized);
    }

    if getppid().as_raw() != expected_parent {
        return Err(SessionError::Unauthorized);
    }
    let mut controller = initialize()?;
    for _ in 0..MAX_SESSION_REQUESTS {
        let start = Instant::now();
        let budget = BUDGET.min(remaining(session_start, SESSION_BUDGET)?);
        let mut frame = [0; REQUEST_BYTES];
        match read_until_full_or_eof(&mut stream, &mut frame, start, budget)? {
            0 => return Ok(()),
            REQUEST_BYTES => {}
            _ => return Err(SessionError::WrongLength),
        }
        controller.submit(&frame).map_err(SessionError::Rejected)?;
        write_within(&mut bootstrap, &[LAUNCHER_RECEIPT], start, budget)?;
        let mut acknowledgement = [0];
        if read_until_full_or_eof(&mut stream, &mut acknowledgement, start, budget)? != 1
            || acknowledgement != [LAUNCHER_ACK]
        {
            return Err(SessionError::Unauthorized);
        }
        if getppid().as_raw() != expected_parent {
            return Err(SessionError::Unauthorized);
        }
        // Observe the latest state only after the launcher acknowledges the request.
        let reply = controller.next_status().ok_or(SessionError::MissingReply)?;
        let encoded = encode_reply(reply).map_err(SessionError::Encode)?;
        if getppid().as_raw() != expected_parent {
            return Err(SessionError::Unauthorized);
        }
        write_within(&mut stream, &encoded, start, budget)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lardos_core::{
        lifecycle::Mode,
        protocol::{Operation, Reject, Request, VERSION},
        reply_wire::{decode_reply, REPLY_BYTES},
        wire::{encode, DecodeError},
    };
    use std::net::Shutdown;

    fn request() -> [u8; REQUEST_BYTES] {
        encode(Request {
            version: VERSION,
            id: 42,
            operation: Operation::Status,
        })
    }

    fn exchange(frame: &[u8]) -> (Result<(), SessionError>, Vec<u8>) {
        let (mut client, server) = UnixStream::pair().unwrap();
        client.set_read_timeout(Some(BUDGET)).unwrap();
        client.write_all(frame).unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let result = serve_private_status_once(server);
        let mut response = Vec::new();
        client.read_to_end(&mut response).unwrap();
        (result, response)
    }

    #[test]
    fn private_stream_returns_correlated_disabled_status() {
        let (result, response) = exchange(&request());
        assert_eq!(result, Ok(()));
        assert_eq!(response.len(), REPLY_BYTES);
        let reply = decode_reply(&response).unwrap();
        assert_eq!(reply.id, 42);
        assert_eq!(reply.mode, Mode::Initializing);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
    }

    #[test]
    fn launcher_identity_requires_matching_process_and_current_user() {
        let (client, server) = UnixStream::pair().unwrap();
        let peer = peer_credentials(&server).unwrap();
        assert!(peer.pid() > 0);
        assert_eq!(peer.uid(), geteuid().as_raw());
        let uid = geteuid().as_raw();
        let gid = getegid().as_raw();
        assert!(credentials_match_launcher(peer, peer.pid(), uid, gid));
        assert!(!credentials_match_launcher(peer, peer.pid() + 1, uid, gid));
        assert!(!credentials_match_launcher(
            peer,
            peer.pid(),
            uid.wrapping_add(1),
            gid
        ));
        assert!(!credentials_match_launcher(
            peer,
            peer.pid(),
            uid,
            gid.wrapping_add(1)
        ));
        assert!(!credentials_match_launcher(peer, 0, uid, gid));
        drop(client);
    }

    #[test]
    fn truncated_or_oversized_request_produces_no_reply() {
        let frame = request();
        let (result, response) = exchange(&frame[..REQUEST_BYTES - 1]);
        assert_eq!(result, Err(SessionError::WrongLength));
        assert!(response.is_empty());
        let mut extra = frame.to_vec();
        extra.push(0);
        let (result, response) = exchange(&extra);
        assert_eq!(result, Err(SessionError::WrongLength));
        assert!(response.is_empty());
    }

    #[test]
    fn invalid_version_and_opcode_produce_no_reply() {
        let mut frame = request();
        frame[1] = 2;
        let (result, response) = exchange(&frame);
        assert_eq!(
            result,
            Err(SessionError::Rejected(SubmitError::Queue(
                Reject::UnsupportedVersion
            )))
        );
        assert!(response.is_empty());
        frame = request();
        frame[2] = 0;
        let (result, response) = exchange(&frame);
        assert_eq!(
            result,
            Err(SessionError::Rejected(SubmitError::Decode(
                DecodeError::UnknownOperation
            )))
        );
        assert!(response.is_empty());
    }

    #[test]
    fn complete_frame_without_half_close_times_out() {
        let (mut client, server) = UnixStream::pair().unwrap();
        client.write_all(&request()).unwrap();
        assert_eq!(
            serve_with_budget(server, Duration::from_millis(50)),
            Err(SessionError::Io(io::ErrorKind::TimedOut))
        );
    }

    #[test]
    fn disconnected_peer_is_rejected() {
        let (client, server) = UnixStream::pair().unwrap();
        drop(client);
        assert_eq!(
            serve_private_status_once(server),
            Err(SessionError::WrongLength)
        );
    }
}
