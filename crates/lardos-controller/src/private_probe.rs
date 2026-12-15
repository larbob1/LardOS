//! Manually invoked read-only probe of the controller subprocess.
//! No arbitrary executable, shell, network connection or workload is accepted.
use lardos_controller::private_channel::{LAUNCHER_RECEIPT, LAUNCH_TOKEN_BYTES};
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
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const PROBE_BUDGET: Duration = Duration::from_secs(5);

/// Own only the specific child created for this probe. No PID-based discovery.
struct ProbeChild(Child);

impl ProbeChild {
    fn finish(&mut self, start: Instant) -> io::Result<()> {
        loop {
            if let Some(status) = self.0.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("controller exited with {status}")))
                };
            }
            thread::sleep(remaining(start)?.min(Duration::from_millis(10)));
        }
    }
}

impl Drop for ProbeChild {
    fn drop(&mut self) {
        // Best-effort cleanup of this owned subprocess, never an arbitrary PID.
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn remaining(start: Instant) -> io::Result<Duration> {
    PROBE_BUDGET
        .checked_sub(start.elapsed())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "private status probe deadline"))
}

fn write_within(stream: &mut UnixStream, bytes: &[u8], start: Instant) -> io::Result<()> {
    let mut written = 0;
    while written < bytes.len() {
        stream.set_write_timeout(Some(remaining(start)?))?;
        match stream.write(&bytes[written..]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn read_within(stream: &mut UnixStream, bytes: &mut [u8], start: Instant) -> io::Result<()> {
    let mut used = 0;
    while used < bytes.len() {
        stream.set_read_timeout(Some(remaining(start)?))?;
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
    start: Instant,
) -> io::Result<()> {
    let frame = wire::encode(Request {
        version: VERSION,
        id,
        operation: Operation::Status,
    });
    write_within(stream, &frame, start)?;
    let mut receipt = [0];
    read_within(launcher, &mut receipt, start)?;
    if receipt != [LAUNCHER_RECEIPT] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid private status launcher receipt",
        ));
    }

    let mut reply_bytes = [0; REPLY_BYTES];
    read_within(stream, &mut reply_bytes, start)?;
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
    let start = Instant::now();
    let executable = env::current_exe()?;
    let (mut client, server) = UnixStream::pair()?;
    let (mut provision, bootstrap) = UnixStream::pair()?;
    let mut token = [0; LAUNCH_TOKEN_BYTES];
    File::open("/dev/urandom")?.read_exact(&mut token)?;
    let mut child = ProbeChild(
        Command::new(executable)
            .arg("--serve-private-status")
            .env_clear()
            .stdin(Stdio::from(OwnedFd::from(server)))
            .stdout(Stdio::from(OwnedFd::from(bootstrap)))
            .stderr(Stdio::null())
            .spawn()?,
    );

    write_within(&mut provision, &token, start)?;
    provision.shutdown(Shutdown::Write)?;
    write_within(&mut client, &token, start)?;

    exchange(&mut client, &mut provision, 1, start)?;
    exchange(&mut client, &mut provision, 2, start)?;
    client.shutdown(Shutdown::Write)?;
    let mut extra = [0; 1];
    loop {
        client.set_read_timeout(Some(remaining(start)?))?;
        match client.read(&mut extra) {
            Ok(0) => break,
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
    child.finish(start)
}
