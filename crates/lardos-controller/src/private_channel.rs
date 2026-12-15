//! Experimental one-shot and bounded-session exchanges over private Unix endpoints.
//! No listener, filesystem socket, credentials or caller authentication.
//! A connected stream alone is not proof of authority.
use crate::{Controller, SubmitError};
use lardos_core::{
    reply_wire::{encode_reply, ReplyError},
    wire::REQUEST_BYTES,
};
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    Io(io::ErrorKind),
    WrongLength,
    Rejected(SubmitError),
    MissingReply,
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

/// Experimental only: consume one already-connected endpoint and handle exactly
/// one read-only status request. Caller must supply an isolated test endpoint.
/// The request sender must half-close its write side after sending the frame.
/// This function owns and closes the endpoint; no persistent service is exposed.
pub fn serve_private_status_once(stream: UnixStream) -> Result<(), SessionError> {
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
    let mut written = 0;
    while written < encoded.len() {
        stream.set_write_timeout(Some(remaining(start, budget)?))?;
        match stream.write(&encoded[written..]) {
            Ok(0) => return Err(SessionError::Io(io::ErrorKind::WriteZero)),
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Maximum requests and wall-clock budget of the read-only development session.
/// Each frame also has its own two-second read/write budget.
pub const MAX_SESSION_REQUESTS: usize = 256;
const SESSION_BUDGET: Duration = Duration::from_secs(60);

/// Handle successive fixed-size requests with one controller and bounded memory.
/// Only unnamed, connected Unix endpoints supplied by a trusted launcher are
/// supported. Endpoint possession is not production caller authentication.
/// No filesystem listener, workload dispatch, provider or lifecycle command.
pub fn serve_private_status_session(mut stream: UnixStream) -> Result<(), SessionError> {
    if !stream.local_addr()?.is_unnamed() || !stream.peer_addr()?.is_unnamed() {
        return Err(SessionError::Io(io::ErrorKind::InvalidInput));
    }
    stream.set_nonblocking(false)?;
    let session_start = Instant::now();
    let mut controller = Controller::default();
    for _ in 0..MAX_SESSION_REQUESTS {
        let budget = BUDGET.min(remaining(session_start, SESSION_BUDGET)?);
        let start = Instant::now();
        let mut frame = [0; REQUEST_BYTES];
        let mut used = 0;
        while used < frame.len() {
            stream.set_read_timeout(Some(remaining(start, budget)?))?;
            match stream.read(&mut frame[used..]) {
                Ok(0) if used == 0 => return Ok(()),
                Ok(0) => return Err(SessionError::WrongLength),
                Ok(count) => used += count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            }
        }
        controller
            .submit_status_frame(&frame)
            .map_err(SessionError::Rejected)?;
        let reply = controller.next_status().ok_or(SessionError::MissingReply)?;
        let encoded = encode_reply(reply).map_err(SessionError::Encode)?;
        let mut written = 0;
        while written < encoded.len() {
            stream.set_write_timeout(Some(remaining(start, budget)?))?;
            match stream.write(&encoded[written..]) {
                Ok(0) => return Err(SessionError::Io(io::ErrorKind::WriteZero)),
                Ok(count) => written += count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            }
        }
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
