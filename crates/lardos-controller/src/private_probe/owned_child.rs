use std::{
    io,
    process::{Child, ExitStatus},
    thread,
    time::{Duration, Instant},
};

/// Supervises one direct subprocess through its owned process handle.
pub(super) struct OwnedChild {
    child: Child,
    cancellation_requested: bool,
}

impl OwnedChild {
    pub(super) fn new(child: Child) -> Self {
        Self {
            child,
            cancellation_requested: false,
        }
    }

    /// Confirm exit by reaping the child within the caller's deadline.
    pub(super) fn reap_until(&mut self, deadline: Instant) -> io::Result<ExitStatus> {
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "owned child exit was not confirmed before the deadline",
                ));
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        }
    }

    pub(super) fn cancel_and_reap(&mut self, deadline: Instant) -> io::Result<ExitStatus> {
        if let Some(status) = self.child.try_wait()? {
            return Ok(status);
        }
        if !self.cancellation_requested {
            if let Err(error) = self.child.kill() {
                // The child can exit between the status check and the kill.
                return self.child.try_wait().ok().flatten().ok_or(error);
            }
            // A successful kill request is not proof of exit. Retain ownership
            // and require reaping; subsequent calls continue waiting.
            self.cancellation_requested = true;
        }
        self.reap_until(deadline)
    }
}

impl Drop for OwnedChild {
    fn drop(&mut self) {
        // The normal path confirms reaping explicitly. On unwinding, make
        // a best-effort cancellation without blocking destruction.
        let _ = self.cancel_and_reap(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        env,
        ffi::OsStr,
        io::{Read, Write},
        os::{
            fd::{AsFd, OwnedFd},
            unix::net::UnixStream,
        },
        process::{Command, Stdio},
    };

    const TEST: &str = "private_probe::owned_child::tests::cancels_and_reaps_only_the_owned_child";
    const FIXTURE: &str = "LARDOS_OWNED_CHILD_FIXTURE";
    const TEST_BUDGET: Duration = Duration::from_secs(5);

    fn launch_waiting_child() -> (OwnedChild, UnixStream) {
        let (mut control, fixture) = UnixStream::pair().unwrap();
        control.set_read_timeout(Some(TEST_BUDGET)).unwrap();
        let child = OwnedChild::new(
            Command::new(env::current_exe().unwrap())
                .args(["--exact", TEST])
                .env_clear()
                .env(FIXTURE, "1")
                .stdin(Stdio::from(OwnedFd::from(fixture)))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let mut ready = [0];
        control.read_exact(&mut ready).unwrap();
        assert_eq!(ready, [1]);
        (child, control)
    }

    #[test]
    fn cancels_and_reaps_only_the_owned_child() {
        if env::var_os(FIXTURE).as_deref() == Some(OsStr::new("1")) {
            let mut control = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
            control.write_all(&[1]).unwrap();
            assert_eq!(control.read(&mut [0]).unwrap(), 0);
            return;
        }

        let (mut child, _child_control) = launch_waiting_child();
        let (mut witness, witness_control) = launch_waiting_child();
        let wait_error =
            super::super::finish_probe(&mut child, Ok(()), Instant::now()).unwrap_err();
        assert_eq!(wait_error.kind(), io::ErrorKind::TimedOut);

        let stopped = child.reap_until(Instant::now()).unwrap();
        assert!(!stopped.success());
        assert!(child.cancellation_requested);
        assert!(!witness.cancellation_requested);
        assert_eq!(child.cancel_and_reap(Instant::now()).unwrap(), stopped);

        let witness_error = witness.reap_until(Instant::now()).unwrap_err();
        assert_eq!(witness_error.kind(), io::ErrorKind::TimedOut);
        drop(witness_control);
        assert!(witness
            .reap_until(Instant::now() + TEST_BUDGET)
            .unwrap()
            .success());
    }
}
