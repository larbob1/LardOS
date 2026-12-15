//! Filesystem-backed stop records for the Phase 1 controller.
//!
//! This store uses fixed names, bounded records, file synchronization and
//! same-directory replacement. It does not establish a trusted storage root,
//! exclude concurrent writers, or detect restoration of an older disk image.
//! It must not be used to authorize workload execution until those properties
//! have independently been enforced.

#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use lardos_core::stop_gate::{Latch, StopRecord, RECORD_BYTES};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const RECORD_NAME: &str = "stop.record";
const PENDING_NAME: &str = "stop.next";
const MAX_READ: u64 = (RECORD_BYTES + 1) as u64;

#[derive(Debug)]
pub enum StoreError {
    InvalidRoot,
    MissingRecord,
    InvalidRecord,
    InterruptedWrite,
    GenerationMismatch,
    AlreadyInitialized,
    Io(io::Error),
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Single-writer record store rooted at an existing absolute directory.
/// Callers must verify the storage root before constructing this store.
#[derive(Debug, Clone)]
pub struct StopStore {
    root: PathBuf,
}

impl StopStore {
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        if !root.is_absolute() {
            return Err(StoreError::InvalidRoot);
        }
        let metadata = fs::symlink_metadata(root)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(StoreError::InvalidRoot);
        }
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    /// Read one exact, bounded record. A leftover staged write is an
    /// interrupted transaction and always requires recovery review.
    pub fn load(&self) -> Result<StopRecord, StoreError> {
        if self.exists(PENDING_NAME)? {
            return Err(StoreError::InterruptedWrite);
        }
        let mut bytes = Vec::with_capacity(RECORD_BYTES + 1);
        match File::open(self.root.join(RECORD_NAME)) {
            Ok(file) => file.take(MAX_READ).read_to_end(&mut bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(StoreError::MissingRecord)
            }
            Err(error) => return Err(error.into()),
        };
        StopRecord::decode(&bytes).map_err(|_| StoreError::InvalidRecord)
    }

    /// Explicitly create the initial stopped record. This never runs on open
    /// or startup, and refuses to replace any existing record or pending file.
    pub fn initialize_stopped(&self) -> Result<StopRecord, StoreError> {
        if self.exists(RECORD_NAME)? || self.exists(PENDING_NAME)? {
            return Err(StoreError::AlreadyInitialized);
        }
        let record = StopRecord {
            generation: 1,
            latch: Latch::Stopped,
        };
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.root.join(RECORD_NAME))?;
        file.write_all(&record.encode())?;
        file.sync_all()?;
        self.sync_root()?;
        Ok(record)
    }

    /// Persist exactly the next generation. The caller must block work in
    /// memory before calling this and remain blocked if this returns an error.
    pub fn commit(&self, record: StopRecord) -> Result<(), StoreError> {
        let current = self.load()?;
        if current.generation.checked_add(1) != Some(record.generation) {
            return Err(StoreError::GenerationMismatch);
        }

        let mut staged = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.root.join(PENDING_NAME))?;
        staged.write_all(&record.encode())?;
        staged.sync_all()?;
        drop(staged);

        fs::rename(self.root.join(PENDING_NAME), self.root.join(RECORD_NAME))?;
        self.sync_root()?;
        Ok(())
    }

    fn exists(&self, name: &str) -> Result<bool, StoreError> {
        match fs::symlink_metadata(self.root.join(name)) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn sync_root(&self) -> Result<(), StoreError> {
        File::open(&self.root)?.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let test_dir = std::env::current_exe()
                .unwrap()
                .parent()
                .expect("Cargo test binary has a parent directory")
                .to_path_buf();
            let root = test_dir.join(format!(
                "lardos-stop-store-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn store(&self) -> StopStore {
            StopStore::open(&self.0).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in [RECORD_NAME, PENDING_NAME] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    fn record(generation: u64, latch: Latch) -> StopRecord {
        StopRecord { generation, latch }
    }

    #[test]
    fn initialization_is_explicit_and_durable_record_round_trips() {
        let fixture = Fixture::new();
        let store = fixture.store();
        assert!(matches!(store.load(), Err(StoreError::MissingRecord)));
        let initial = store.initialize_stopped().unwrap();
        assert_eq!(initial, record(1, Latch::Stopped));
        assert_eq!(store.load().unwrap(), initial);
        assert!(matches!(
            store.initialize_stopped(),
            Err(StoreError::AlreadyInitialized)
        ));
    }

    #[test]
    fn commits_next_generation_using_synced_replacement() {
        let fixture = Fixture::new();
        let store = fixture.store();
        store.initialize_stopped().unwrap();
        let armed = record(2, Latch::Armed);
        store.commit(armed).unwrap();
        assert_eq!(store.load().unwrap(), armed);
        let stopped = record(3, Latch::Stopped);
        store.commit(stopped).unwrap();
        assert_eq!(store.load().unwrap(), stopped);
    }

    #[test]
    fn rejects_stale_generation_and_preserves_current_record() {
        let fixture = Fixture::new();
        let store = fixture.store();
        let initial = store.initialize_stopped().unwrap();
        assert!(matches!(
            store.commit(record(3, Latch::Armed)),
            Err(StoreError::GenerationMismatch)
        ));
        assert_eq!(store.load().unwrap(), initial);
    }

    #[test]
    fn interrupted_staging_blocks_load_and_future_commits() {
        let fixture = Fixture::new();
        let store = fixture.store();
        let initial = store.initialize_stopped().unwrap();
        File::create(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(store.load(), Err(StoreError::InterruptedWrite)));
        assert!(matches!(
            store.commit(record(2, Latch::Armed)),
            Err(StoreError::InterruptedWrite)
        ));
        assert_eq!(
            StopRecord::decode(&fs::read(fixture.0.join(RECORD_NAME)).unwrap()),
            Ok(initial)
        );
    }

    #[test]
    fn missing_oversized_and_corrupt_records_fail_closed() {
        let fixture = Fixture::new();
        let store = fixture.store();
        assert!(matches!(store.load(), Err(StoreError::MissingRecord)));
        fs::write(fixture.0.join(RECORD_NAME), [0; RECORD_BYTES + 1]).unwrap();
        assert!(matches!(store.load(), Err(StoreError::InvalidRecord)));
        fs::write(fixture.0.join(RECORD_NAME), [0; RECORD_BYTES]).unwrap();
        assert!(matches!(store.load(), Err(StoreError::InvalidRecord)));
    }

    #[test]
    fn refuses_relative_or_symlink_roots() {
        assert!(matches!(
            StopStore::open(Path::new("relative-root")),
            Err(StoreError::InvalidRoot)
        ));
        let fixture = Fixture::new();
        let link = fixture.0.with_extension("link");
        std::os::unix::fs::symlink(&fixture.0, &link).unwrap();
        assert!(matches!(
            StopStore::open(&link),
            Err(StoreError::InvalidRoot)
        ));
        fs::remove_file(link).unwrap();
    }
}
