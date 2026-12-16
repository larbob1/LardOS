//! Disposable, process-local test directory. This is not a production sandbox.
use std::{
    fs::{self, DirBuilder, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Inner {
    path: PathBuf,
    busy: AtomicBool,
    directory: File,
    // Each restored copy lives under the same disposable root.
    _parent: Option<Arc<Inner>>,
    checkpoint: OnceLock<Checkpoint>,
    database: OnceLock<File>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if self.validate().is_ok() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

impl Inner {
    fn validate(&self) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let pinned = self.directory.metadata()?;
            let visible = fs::symlink_metadata(&self.path)?;
            if visible.is_dir()
                && visible.mode() & 0o077 == 0
                && (visible.dev(), visible.ino()) == (pinned.dev(), pinned.ino())
                && self.path.canonicalize()? == self.path
            {
                return Ok(());
            }
        }
        Err(io::Error::other("disposable root changed"))
    }
}

// Only this live fixture can restore its own immutable checkpoint. Keep
// exact reference bytes in process, never rely on an untrusted checksum file.
struct Checkpoint {
    file: File,
    bytes: Vec<u8>,
}

/// Owns a newly created private temporary directory. No caller-supplied paths.
pub struct DisposableFixture(Arc<Inner>);

pub(crate) struct FixtureLease(Arc<Inner>, File);

impl Drop for FixtureLease {
    fn drop(&mut self) {
        let _ = self.1.unlock();
        self.0.busy.store(false, Ordering::Release);
    }
}

impl FixtureLease {
    // Absence after first use is a storage fault. A new name or another
    // otherwise valid database must never confer a fresh recovery session.
    pub(crate) fn prepare_database(&self) -> io::Result<(PathBuf, bool)> {
        self.0.validate()?;
        let path = self.0.path.join("fixture.sqlite");
        let fresh = self.0.database.get().is_none();
        if fresh {
            let mut options = File::options();
            options.read(true).write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let file = options.open(&path)?;
            file.sync_all()?;
            self.0.directory.sync_all()?;
            self.0
                .database
                .set(file)
                .map_err(|_| io::Error::other("duplicate database"))?;
        }
        self.verify_database()?;
        Ok((path, fresh))
    }

    pub(crate) fn verify_database(&self) -> io::Result<()> {
        self.0.validate()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let visible = fs::symlink_metadata(self.0.path.join("fixture.sqlite"))?;
            let pin = self
                .0
                .database
                .get()
                .ok_or_else(|| io::Error::other("missing database"))?
                .metadata()?;
            if visible.is_file()
                && visible.nlink() == 1
                && visible.mode() & 0o077 == 0
                && visible.uid() == self.0.directory.metadata()?.uid()
                && (visible.dev(), visible.ino()) == (pin.dev(), pin.ino())
            {
                return Ok(());
            }
        }
        Err(io::Error::other("fixture database identity changed"))
    }

    #[cfg(unix)]
    fn read_checkpoint(&self, file: &File) -> io::Result<Vec<u8>> {
        use std::os::unix::fs::{FileExt, MetadataExt};
        self.0.validate()?;
        let path = self.0.path.join("checkpoint.sqlite");
        let visible = fs::symlink_metadata(path)?;
        let meta = file.metadata()?;
        if !visible.is_file()
            || meta.nlink() != 1
            || meta.mode() & 0o077 != 0
            || (visible.dev(), visible.ino()) != (meta.dev(), meta.ino())
            || !(1..=16 * 1024 * 1024).contains(&meta.len())
        {
            return Err(io::Error::other("invalid disposable checkpoint"));
        }
        let mut bytes = vec![0; meta.len() as usize];
        file.read_exact_at(&mut bytes, 0)?;
        Ok(bytes)
    }

    #[cfg(unix)]
    pub(crate) fn checkpoint(
        &self,
        store: &crate::application_store::ApplicationStore,
    ) -> crate::application_store::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        self.verify_database()?;
        let path = self.0.path.join("checkpoint.sqlite");
        // Never overwrite an earlier snapshot or follow a substituted link.
        let file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        store.copy_checkpoint(&path)?;
        file.sync_all()?;
        self.0.directory.sync_all()?;
        let bytes = self.read_checkpoint(&file)?;
        self.0
            .checkpoint
            .set(Checkpoint { file, bytes })
            .map_err(|_| crate::application_store::StoreError::NotAvailable)
    }

    #[cfg(unix)]
    pub(crate) fn restore(&self) -> io::Result<DisposableFixture> {
        use std::os::unix::fs::OpenOptionsExt;
        let snapshot = self
            .0
            .checkpoint
            .get()
            .ok_or_else(|| io::Error::other("no checkpoint"))?;
        let bytes = self.read_checkpoint(&snapshot.file)?;
        if bytes != snapshot.bytes {
            return Err(io::Error::other("checkpoint content changed"));
        }
        let copy = DisposableFixture::create(Some(self.0.clone()))?;
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(copy.directory().join("fixture.sqlite"))?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        copy.0
            .database
            .set(file)
            .map_err(|_| io::Error::other("duplicate restored database"))?;
        copy.0.directory.sync_all()?;
        self.0.directory.sync_all()?;
        Ok(copy)
    }
}

impl DisposableFixture {
    pub fn new() -> io::Result<Self> {
        Self::create(None)
    }

    fn create(parent: Option<Arc<Inner>>) -> io::Result<Self> {
        #[cfg(not(unix))]
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "private Unix fixture required",
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let root = match &parent {
                Some(inner) => {
                    inner.validate()?;
                    inner.path.clone()
                }
                None => std::env::temp_dir().canonicalize()?,
            };
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos();
            for _ in 0..32 {
                let id = NEXT.fetch_add(1, Ordering::Relaxed);
                let path = root.join(format!(
                    "lardos-fixture-{}-{stamp}-{id}",
                    std::process::id()
                ));
                match DirBuilder::new().mode(0o700).create(&path) {
                    Ok(()) => {
                        return Ok(Self(Arc::new(Inner {
                            directory: File::open(&path)?,
                            path,
                            busy: AtomicBool::new(false),
                            _parent: parent,
                            checkpoint: OnceLock::new(),
                            database: OnceLock::new(),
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
        self.0.validate()?;
        let lock = File::open(&self.0.path)?;
        lock.try_lock().map_err(io::Error::from)?;
        self.0
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, "fixture already open"))?;
        Ok(FixtureLease(Arc::clone(&self.0), lock))
    }

    /// Location for fixed synthetic demonstration files only.
    pub fn directory(&self) -> &Path {
        &self.0.path
    }
}
