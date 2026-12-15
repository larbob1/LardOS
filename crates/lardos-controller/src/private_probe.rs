//! Manually invoked read-only probe of the controller subprocess.
//! No arbitrary executable, shell, network connection or workload is accepted.
mod owned_child;

use self::owned_child::OwnedChild;
use lardos_controller::private_channel::{LAUNCHER_ACK, LAUNCHER_RECEIPT, LAUNCH_TOKEN_BYTES};
use lardos_core::{
    lifecycle::Mode,
    protocol::{Operation, Request, VERSION},
    reply_wire::{decode_reply, REPLY_BYTES},
    wire,
};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    net::Shutdown,
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const PROBE_BUDGET: Duration = Duration::from_secs(5);
const CLEANUP_BUDGET: Duration = Duration::from_secs(1);

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "private status probe deadline"))
}

fn write_within(stream: &mut UnixStream, bytes: &[u8], deadline: Instant) -> io::Result<()> {
    let mut written = 0;
    while written < bytes.len() {
        stream.set_write_timeout(Some(remaining(deadline)?))?;
        match stream.write(&bytes[written..]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn read_within(stream: &mut UnixStream, bytes: &mut [u8], deadline: Instant) -> io::Result<()> {
    let mut used = 0;
    while used < bytes.len() {
        stream.set_read_timeout(Some(remaining(deadline)?))?;
        match stream.read(&mut bytes[used..]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => used += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn exchange(
    stream: &mut UnixStream,
    launcher: &mut UnixStream,
    id: u64,
    deadline: Instant,
) -> io::Result<()> {
    let frame = wire::encode(Request {
        version: VERSION,
        id,
        operation: Operation::Status,
    });
    write_within(stream, &frame, deadline)?;
    let mut receipt = [0];
    read_within(launcher, &mut receipt, deadline)?;
    if receipt != [LAUNCHER_RECEIPT] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid private status launcher receipt",
        ));
    }
    write_within(stream, &[LAUNCHER_ACK], deadline)?;

    let mut reply_bytes = [0; REPLY_BYTES];
    read_within(stream, &mut reply_bytes, deadline)?;
    let reply = decode_reply(&reply_bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{error:?}")))?;
    if reply.id != id
        || reply.version != VERSION
        || reply.mode != Mode::Initializing
        || reply.execution_enabled
        || reply.live_providers_enabled
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected controller status",
        ));
    }
    Ok(())
}

/// Start this executable in its fixed read-only service mode, exchange two
/// correlated frames, then require clean EOF and a successful child exit.
/// The launcher provisions a one-use credential for this read-only session.
pub fn run() -> io::Result<()> {
    let deadline = Instant::now() + PROBE_BUDGET;
    let executable = env::current_exe()?;
    let (client, server) = UnixStream::pair()?;
    let (provision, bootstrap) = UnixStream::pair()?;
    let mut token = [0; LAUNCH_TOKEN_BYTES];
    File::open("/dev/urandom")?.read_exact(&mut token)?;
    let mut child = OwnedChild::new(
        Command::new(executable)
            .arg("--serve-private-status")
            .env_clear()
            .stdin(Stdio::from(OwnedFd::from(server)))
            .stdout(Stdio::from(OwnedFd::from(bootstrap)))
            .stderr(Stdio::null())
            .spawn()?,
    );

    let result = run_session(client, provision, &token, deadline);
    finish_probe(&mut child, result, deadline)
}

fn finish_probe(
    child: &mut OwnedChild,
    session: io::Result<()>,
    deadline: Instant,
) -> io::Result<()> {
    let result = session.and_then(|()| {
        let status = child.reap_until(deadline)?;
        if !status.success() {
            return Err(io::Error::other(format!("controller exited with {status}")));
        }
        Ok(())
    });
    if let Err(error) = result {
        if let Err(cleanup) = child.cancel_and_reap(Instant::now() + CLEANUP_BUDGET) {
            return Err(io::Error::new(
                error.kind(),
                format!("{error}. Controller cleanup failed ({cleanup})."),
            ));
        }
        return Err(error);
    }
    Ok(())
}

fn run_session(
    mut client: UnixStream,
    mut provision: UnixStream,
    token: &[u8; LAUNCH_TOKEN_BYTES],
    deadline: Instant,
) -> io::Result<()> {
    write_within(&mut provision, token, deadline)?;
    provision.shutdown(Shutdown::Write)?;
    write_within(&mut client, token, deadline)?;

    exchange(&mut client, &mut provision, 1, deadline)?;
    exchange(&mut client, &mut provision, 2, deadline)?;
    client.shutdown(Shutdown::Write)?;
    let mut extra = [0; 1];
    loop {
        client.set_read_timeout(Some(remaining(deadline)?))?;
        match client.read(&mut extra) {
            Ok(0) => return Ok(()),
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unexpected extra reply data",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}
