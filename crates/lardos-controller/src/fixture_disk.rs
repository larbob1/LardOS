//! Disposable, process-local test directory. This is not a production sandbox.
use std::{
    fs::DirBuilder,
    io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Inner {
    path: PathBuf,
    busy: AtomicBool,
}

impl Drop for Inner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Owns a newly created private temporary directory. No caller-supplied paths.
pub struct DisposableFixture(Arc<Inner>);

pub(crate) struct FixtureLease(Arc<Inner>);

impl Drop for FixtureLease {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

impl FixtureLease {
    pub(crate) fn database(&self) -> PathBuf {
        self.0.path.join("fixture.sqlite")
    }
}

impl DisposableFixture {
    pub fn new() -> io::Result<Self> {
        #[cfg(not(unix))]
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "private Unix fixture required",
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos();
            for _ in 0..32 {
                let id = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "lardos-fixture-{}-{stamp}-{id}",
                    std::process::id()
                ));
                match DirBuilder::new().mode(0o700).create(&path) {
                    Ok(()) => {
                        return Ok(Self(Arc::new(Inner {
                            path,
                            busy: AtomicBool::new(false),
                        })))
                    }
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e),
                }
            }
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "fixture name exhausted",
            ))
        }
    }

    pub(crate) fn acquire(&self) -> io::Result<FixtureLease> {
        self.0
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, "fixture already open"))?;
        Ok(FixtureLease(Arc::clone(&self.0)))
    }

    /// Location for fixed synthetic demonstration files only.
    pub fn directory(&self) -> &Path {
        &self.0.path
    }
}
