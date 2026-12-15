//! Real subprocess and Unix socket tests for the read-only development service.
//! Run only in a permitted test environment; permission failures remain visible.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use lardos_controller::private_channel::{
    LAUNCHER_ACK, LAUNCHER_RECEIPT, LAUNCH_TOKEN_BYTES, MAX_SESSION_REQUESTS,
};
use lardos_core::{
    lifecycle::Mode,
    protocol::{Operation, Request, VERSION},
    reply_wire::{decode_reply, REPLY_BYTES},
    wire::{encode, REQUEST_BYTES},
};
use std::{
    io::{Read, Write},
    net::Shutdown,
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(5);
const TEST_TOKEN: [u8; LAUNCH_TOKEN_BYTES] = [1; LAUNCH_TOKEN_BYTES];

struct SessionChild(Child);

impl SessionChild {
    fn finish(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(start.elapsed() < TIMEOUT, "status subprocess did not exit");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for SessionChild {
    fn drop(&mut self) {
        // Only our own test subprocess can be stopped here.
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn launch_with_bootstrap(credential: &[u8]) -> (UnixStream, UnixStream, SessionChild) {
    launch_with_args(credential, &["--serve-private-status"])
}

fn launch_with_args(
    credential: &[u8],
    args: &[&str],
) -> (UnixStream, UnixStream, SessionChild) {
    let (client, server) = UnixStream::pair().expect("private Unix socket pair");
    let (mut provision, bootstrap) = UnixStream::pair().expect("bootstrap Unix socket pair");
    client.set_read_timeout(Some(TIMEOUT)).unwrap();
    client.set_write_timeout(Some(TIMEOUT)).unwrap();
    provision.set_read_timeout(Some(TIMEOUT)).unwrap();
    provision.set_write_timeout(Some(TIMEOUT)).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_lardos-controller"))
        .args(args)
        .stdin(Stdio::from(OwnedFd::from(server)))
        .stdout(Stdio::from(OwnedFd::from(bootstrap)))
        .spawn()
        .expect("launch isolated read-only controller subprocess");
    provision.write_all(credential).unwrap();
    provision.shutdown(Shutdown::Write).unwrap();
    (client, provision, SessionChild(child))
}

fn launch() -> (UnixStream, UnixStream, SessionChild) {
    let (mut client, provision, child) = launch_with_bootstrap(&TEST_TOKEN);
    client.write_all(&TEST_TOKEN).unwrap();
    (client, provision, child)
}

fn request(id: u64) -> [u8; REQUEST_BYTES] {
    encode(Request {
        version: VERSION,
        id,
        operation: Operation::Status,
    })
}

fn exchange(stream: &mut UnixStream, launcher: &mut UnixStream, id: u64) {
    stream.write_all(&request(id)).unwrap();
    let mut receipt = [0];
    launcher.read_exact(&mut receipt).unwrap();
    assert_eq!(receipt, [LAUNCHER_RECEIPT]);
    stream.write_all(&[LAUNCHER_ACK]).unwrap();
    let mut bytes = [0; REPLY_BYTES];
    stream.read_exact(&mut bytes).unwrap();
    let reply = decode_reply(&bytes).unwrap();
    assert_eq!(reply.id, id);
    assert_eq!(reply.mode, Mode::Initializing);
    assert!(!reply.execution_enabled);
    assert!(!reply.live_providers_enabled);
}

#[test]
fn subprocess_serves_multiple_requests_then_clean_eof() {
    let (mut client, mut launcher, mut child) = launch();
    exchange(&mut client, &mut launcher, 1);
    exchange(&mut client, &mut launcher, 2);
    client.shutdown(Shutdown::Write).unwrap();
    let mut byte = [0; 1];
    assert_eq!(client.read(&mut byte).unwrap(), 0);
    assert_eq!(launcher.read(&mut byte).unwrap(), 0);
    assert!(child.finish().success());
}

#[test]
fn subprocess_retains_replay_history_between_requests() {
    let (mut client, mut launcher, mut child) = launch();
    exchange(&mut client, &mut launcher, 7);
    client.write_all(&request(7)).unwrap();
    let mut byte = [0; 1];
    assert_eq!(client.read(&mut byte).unwrap(), 0);
    assert_eq!(launcher.read(&mut byte).unwrap(), 0);
    assert_eq!(child.finish().code(), Some(1));
}

#[test]
fn subprocess_closes_at_request_limit() {
    let (mut client, mut launcher, mut child) = launch();
    for id in 1..=MAX_SESSION_REQUESTS as u64 {
        exchange(&mut client, &mut launcher, id);
    }
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
    assert!(child.finish().success());
}

#[test]
fn launcher_disconnect_closes_status_even_if_client_stays_connected() {
    let (mut client, mut launcher, mut child) = launch();
    exchange(&mut client, &mut launcher, 1);
    drop(launcher);
    client.write_all(&request(2)).unwrap();
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(child.finish().code(), Some(1));
}

#[test]
fn refuses_status_reply_without_launcher_acknowledgement() {
    let (mut client, mut launcher, mut child) = launch();
    client.write_all(&request(1)).unwrap();
    let mut receipt = [0];
    launcher.read_exact(&mut receipt).unwrap();
    assert_eq!(receipt, [LAUNCHER_RECEIPT]);
    client.write_all(&[0]).unwrap();
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(launcher.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(child.finish().code(), Some(1));
}

#[test]
fn refuses_wrong_or_truncated_launch_token() {
    let wrong_token = [2; LAUNCH_TOKEN_BYTES];
    for token in [
        wrong_token.as_slice(),
        &TEST_TOKEN[..LAUNCH_TOKEN_BYTES - 1],
    ] {
        let (mut client, _launcher, mut child) = launch_with_bootstrap(&TEST_TOKEN);
        client.write_all(token).unwrap();
        if token.len() < LAUNCH_TOKEN_BYTES {
            client.shutdown(Shutdown::Write).unwrap();
        }
        assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(child.finish().code(), Some(1));
    }
}

#[test]
fn refuses_absent_or_oversized_bootstrap_record() {
    for credential in [&[][..], &[1; LAUNCH_TOKEN_BYTES + 1][..]] {
        let (mut client, _launcher, mut child) = launch_with_bootstrap(credential);
        assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(child.finish().code(), Some(1));
    }
}

#[test]
fn refuses_status_descriptor_reused_for_bootstrap() {
    let (mut client, server) = UnixStream::pair().unwrap();
    client.set_read_timeout(Some(TIMEOUT)).unwrap();
    let mut child = SessionChild(
        Command::new(env!("CARGO_BIN_EXE_lardos-controller"))
            .arg("--serve-private-status")
            .stdin(Stdio::from(OwnedFd::from(server.try_clone().unwrap())))
            .stdout(Stdio::from(OwnedFd::from(server)))
            .spawn()
            .unwrap(),
    );
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(child.finish().code(), Some(1));
}

#[test]
fn refuses_non_socket_standard_input() {
    let result = Command::new(env!("CARGO_BIN_EXE_lardos-controller"))
        .arg("--serve-private-status")
        .stdin(Stdio::null())
        .output()
        .expect("launch read-only controller with invalid endpoint");
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
}

#[test]
fn manual_probe_requires_two_replies_and_successful_exit() {
    let result = Command::new(env!("CARGO_BIN_EXE_lardos-controller"))
        .arg("--probe-private-status")
        .stdin(Stdio::null())
        .output()
        .expect("launch manual status probe");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = String::from_utf8(result.stdout).unwrap();
    assert!(report.contains("private_status_probe=ok; replies=2; child_exit=success"));
    assert!(report.contains("execution=disabled"));
    assert!(report.contains("live_providers=disabled"));
    assert!(report.contains("security_acceptance=not_tested"));
}

#[test]
fn authenticated_persisted_session_rejects_unsupported_storage() {
    let (mut client, mut launcher, mut child) =
        launch_with_args(&TEST_TOKEN, &["--serve-private-status-root", "/proc/self"]);
    client.write_all(&TEST_TOKEN).unwrap();
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(launcher.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(child.finish().code(), Some(1));
}
