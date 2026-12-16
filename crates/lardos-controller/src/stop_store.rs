//! Filesystem-backed stop records for the Phase 1 controller.
//!
//! This store uses fixed names, bounded records, file synchronization and
//! same-directory replacement. Mutable access serializes writes within one
//! instance; an advisory lock excludes other cooperating instances. It does
//! not establish a trusted storage root or detect disk-image rollback.
//! It must not be used to authorize workload execution until those properties
//! have independently been enforced.

#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use lardos_core::{
    authorization::MockRole,
    stop_gate::{Latch, MockStopGate, RestartChecks, StopError, StopRecord, RECORD_BYTES},
};
use nix::{
    errno::Errno,
    fcntl::{openat, renameat, Flock, FlockArg, OFlag},
    sys::stat::Mode,
    unistd::geteuid,
};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
};

const RECORD_NAME: &str = "stop.record";
const PENDING_NAME: &str = "stop.next";
const MAX_READ: u64 = (RECORD_BYTES + 1) as u64;
const FILE_MODE: Mode = Mode::from_bits_truncate(0o600);

#[derive(Debug)]
pub enum StoreError {
    MissingRecord,
    InvalidRecord,
    InterruptedWrite,
    GenerationMismatch,
    AlreadyInitialized,
    WriterActive,
    UnsafeEntry,
    UnsafeRoot,
    SyntheticRestartDenied,
    Root(crate::storage_probe::StorageError),
    Io(io::Error),
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Single-writer record store rooted at a verified Linux ext4 directory.
/// Every entry operation stays relative to the pinned directory descriptor.
#[derive(Debug)]
pub struct StopStore {
    root: Flock<File>,
    verified: Option<crate::storage_probe::VerifiedStorageRoot>,
}

impl StopStore {
    pub fn open(root: crate::storage_probe::VerifiedStorageRoot) -> Result<Self, StoreError> {
        root.revalidate().map_err(StoreError::Root)?;
        let directory = root.duplicate_directory()?;
        let mut store = Self::lock_directory(directory)?;
        store.verified = Some(root);
        store.revalidate_root()?;
        Ok(store)
    }

    #[cfg(test)]
    fn from_directory(directory: File) -> Result<Self, StoreError> {
        Self::lock_directory(directory)
    }

    fn lock_directory(directory: File) -> Result<Self, StoreError> {
        let root =
            Flock::lock(directory, FlockArg::LockExclusiveNonblock).map_err(|(_, error)| {
                if error == Errno::EWOULDBLOCK {
                    StoreError::WriterActive
                } else {
                    Self::io_error(error)
                }
            })?;
        Ok(Self {
            root,
            verified: None,
        })
    }

    pub(crate) fn has_verified_root(&self) -> bool {
        self.verified.is_some()
    }

    /// Recheck the original directory and mount, not just the pinned handle.
    /// The owner/mode check is defense in depth, not workload confinement.
    pub(crate) fn revalidate_root(&self) -> Result<(), StoreError> {
        if let Some(root) = &self.verified {
            root.revalidate().map_err(StoreError::Root)?;
            let metadata = self.root.metadata()?;
            if !private_root_mode(metadata.uid(), metadata.mode(), geteuid().as_raw()) {
                return Err(StoreError::UnsafeRoot);
            }
        }
        Ok(())
    }

    pub(crate) fn observe_capacity(
        &self,
    ) -> Result<Option<crate::storage_probe::StorageCapacity>, StoreError> {
        self.revalidate_root()?;
        self.verified
            .as_ref()
            .map(|root| root.observe_capacity().map_err(StoreError::Root))
            .transpose()
    }

    /// Read one exact, bounded record. A leftover staged write is an
    /// interrupted transaction and always requires recovery review.
    pub fn load(&self) -> Result<StopRecord, StoreError> {
        self.revalidate_root()?;
        if self.exists(PENDING_NAME)? {
            return Err(StoreError::InterruptedWrite);
        }
        let mut bytes = Vec::with_capacity(RECORD_BYTES + 1);
        match self.open_at(RECORD_NAME, OFlag::O_RDONLY | OFlag::O_NONBLOCK) {
            Ok(file) => {
                let metadata = file.metadata()?;
                if !metadata.is_file() {
                    return Err(StoreError::InvalidRecord);
                }
                if metadata.nlink() != 1
                    || metadata.uid() != geteuid().as_raw()
                    || metadata.mode() & 0o077 != 0
                {
                    return Err(StoreError::UnsafeEntry);
                }
                file.take(MAX_READ).read_to_end(&mut bytes)?
            }
            Err(StoreError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                return Err(StoreError::MissingRecord)
            }
            Err(error) => return Err(error),
        };
        let record = StopRecord::decode(&bytes).map_err(|_| StoreError::InvalidRecord)?;
        self.revalidate_root()?;
        Ok(record)
    }

    /// Explicitly create the initial stopped record. This never runs on open
    /// or startup, and refuses to replace any existing record or pending file.
    pub fn initialize_stopped(&mut self) -> Result<StopRecord, StoreError> {
        self.revalidate_root()?;
        if self.exists(RECORD_NAME)? || self.exists(PENDING_NAME)? {
            return Err(StoreError::AlreadyInitialized);
        }
        let record = StopRecord {
            generation: 1,
            latch: Latch::Stopped,
        };
        let mut file = match self.open_new(RECORD_NAME) {
            Ok(file) => file,
            Err(StoreError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(StoreError::AlreadyInitialized)
            }
            Err(error) => return Err(error),
        };
        file.write_all(&record.encode())?;
        file.sync_all()?;
        self.sync_root()?;
        self.revalidate_root()?;
        Ok(record)
    }

    /// Persist exactly the next generation. The caller must block work in
    /// memory before calling this and remain blocked if this returns an error.
    /// Exclusive access prevents concurrent transactions through this instance.
    pub fn commit(&mut self, record: StopRecord) -> Result<(), StoreError> {
        if self.has_verified_root() && record.latch == Latch::Armed {
            return Err(StoreError::SyntheticRestartDenied);
        }
        let current = self.load()?;
        if current.generation.checked_add(1) != Some(record.generation) {
            return Err(StoreError::GenerationMismatch);
        }

        let mut staged = self.open_new(PENDING_NAME)?;
        staged.write_all(&record.encode())?;
        staged.sync_all()?;
        drop(staged);
        self.revalidate_root()?;

        renameat(&*self.root, PENDING_NAME, &*self.root, RECORD_NAME).map_err(Self::io_error)?;
        self.sync_root()?;
        self.revalidate_root()?;
        Ok(())
    }

    fn exists(&self, name: &str) -> Result<bool, StoreError> {
        match openat(
            &*self.root,
            name,
            OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        ) {
            Ok(_) => Ok(true),
            Err(Errno::ENOENT) => Ok(false),
            Err(error) => Err(Self::io_error(error)),
        }
    }

    fn open_at(&self, name: &str, flags: OFlag) -> Result<File, StoreError> {
        let fd = openat(
            &*self.root,
            name,
            flags | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|error| {
            if error == Errno::ELOOP {
                StoreError::UnsafeEntry
            } else {
                Self::io_error(error)
            }
        })?;
        Ok(File::from(fd))
    }

    fn open_new(&self, name: &str) -> Result<File, StoreError> {
        let fd = openat(
            &*self.root,
            name,
            OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            FILE_MODE,
        )
        .map_err(Self::io_error)?;
        Ok(File::from(fd))
    }

    fn io_error(error: Errno) -> StoreError {
        StoreError::Io(io::Error::from_raw_os_error(error as i32))
    }

    fn sync_root(&self) -> Result<(), StoreError> {
        self.root.sync_all()?;
        Ok(())
    }
}

// Reject roots writable by group/other or owned by a different user.
fn private_root_mode(owner: u32, mode: u32, effective_user: u32) -> bool {
    owner == effective_user && mode & 0o022 == 0
}

/// Errors from the serialized synthetic gate and real filesystem adapter.
#[derive(Debug)]
pub enum PersistedGateError {
    Gate(StopError),
    Store(StoreError),
}

/// Owns the gate and its store so no external caller can acknowledge a write
/// or interleave stop/restart transactions. Restart checks remain synthetic;
/// this adapter is not a production authorization or workload admission gate.
#[derive(Debug)]
pub struct PersistedMockStopGate {
    gate: MockStopGate,
    store: StopStore,
}

impl PersistedMockStopGate {
    /// Never provisions a missing record or arms the gate on startup.
    pub fn restore(store: StopStore) -> Result<Self, StoreError> {
        Self::restore_with_record(store).map(|(gate, _)| gate)
    }

    /// Return the same record used to restore the gate, without a second read.
    pub(crate) fn restore_with_record(store: StopStore) -> Result<(Self, StopRecord), StoreError> {
        let record = store.load()?;
        let gate = MockStopGate::restore(Some(&record.encode()));
        Ok((Self { gate, store }, record))
    }

    pub fn mock_ready(&self) -> bool {
        self.gate.mock_ready()
    }

    /// Stop in memory first, then synchronously persist the stop record.
    pub fn stop(&mut self, incident: bool) -> Result<StopRecord, PersistedGateError> {
        let record = self.gate.stop(incident).map_err(PersistedGateError::Gate)?;
        self.persist(record)
    }

    /// Fixture-only restart. No trusted identity or platform enforcement is
    /// established by the caller's synthetic role and checks.
    pub fn request_mock_restart(
        &mut self,
        actor: MockRole,
        checks: RestartChecks,
    ) -> Result<StopRecord, PersistedGateError> {
        if self.store.has_verified_root() {
            return Err(PersistedGateError::Store(
                StoreError::SyntheticRestartDenied,
            ));
        }
        let record = self
            .gate
            .request_restart(actor, checks)
            .map_err(PersistedGateError::Gate)?;
        self.persist(record)
    }

    fn persist(&mut self, record: StopRecord) -> Result<StopRecord, PersistedGateError> {
        if let Err(error) = self.store.commit(record) {
            self.gate.storage_failed();
            return Err(PersistedGateError::Store(error));
        }
        if let Err(error) = self.gate.confirm_write(record) {
            self.gate.storage_failed();
            return Err(PersistedGateError::Gate(error));
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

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
            StopStore::from_directory(File::open(self.0.join(".")).unwrap()).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for directory in [self.0.clone(), self.0.with_extension("moved")] {
                for name in [RECORD_NAME, PENDING_NAME, "outside"] {
                    let _ = fs::remove_file(directory.join(name));
                }
                let _ = fs::remove_dir(&directory);
            }
        }
    }

    fn record(generation: u64, latch: Latch) -> StopRecord {
        StopRecord { generation, latch }
    }

    #[test]
    fn root_policy_rejects_other_writers_and_owners() {
        assert!(private_root_mode(1000, 0o700, 1000));
        assert!(private_root_mode(1000, 0o755, 1000));
        assert!(!private_root_mode(1000, 0o775, 1000));
        assert!(!private_root_mode(1000, 0o702, 1000));
        assert!(!private_root_mode(1001, 0o700, 1000));
    }

    #[test]
    fn initialization_is_explicit_and_durable_record_round_trips() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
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
        let mut store = fixture.store();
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
        let mut store = fixture.store();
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
        let mut store = fixture.store();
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
        let mut store = fixture.store();
        assert!(matches!(store.load(), Err(StoreError::MissingRecord)));
        store.initialize_stopped().unwrap();
        fs::write(fixture.0.join(RECORD_NAME), [0; RECORD_BYTES + 1]).unwrap();
        assert!(matches!(store.load(), Err(StoreError::InvalidRecord)));
        fs::write(fixture.0.join(RECORD_NAME), [0; RECORD_BYTES]).unwrap();
        assert!(matches!(store.load(), Err(StoreError::InvalidRecord)));
    }

    #[test]
    fn pins_root_directory_and_serializes_writers() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        assert!(matches!(
            StopStore::from_directory(File::open(fixture.0.join(".")).unwrap()),
            Err(StoreError::WriterActive)
        ));
        store.initialize_stopped().unwrap();

        let moved = fixture.0.with_extension("moved");
        fs::rename(&fixture.0, &moved).unwrap();
        fs::create_dir(&fixture.0).unwrap();
        let armed = record(2, Latch::Armed);
        store.commit(armed).unwrap();
        assert_eq!(
            StopRecord::decode(&fs::read(moved.join(RECORD_NAME)).unwrap()),
            Ok(armed)
        );
        assert!(!fixture.0.join(RECORD_NAME).exists());
    }

    #[test]
    fn refuses_symlink_record_entries() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        fs::remove_file(fixture.0.join(RECORD_NAME)).unwrap();
        fs::write(
            fixture.0.join("outside"),
            record(1, Latch::Stopped).encode(),
        )
        .unwrap();
        std::os::unix::fs::symlink(fixture.0.join("outside"), fixture.0.join(RECORD_NAME)).unwrap();
        assert!(matches!(store.load(), Err(StoreError::UnsafeEntry)));
    }

    #[test]
    fn rejects_hard_linked_records() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        let initial = store.initialize_stopped().unwrap();
        fs::hard_link(fixture.0.join(RECORD_NAME), fixture.0.join("outside")).unwrap();
        assert!(matches!(store.load(), Err(StoreError::UnsafeEntry)));
        assert!(matches!(
            store.commit(record(2, Latch::Armed)),
            Err(StoreError::UnsafeEntry)
        ));
        assert_eq!(
            fs::read(fixture.0.join("outside")).unwrap(),
            initial.encode()
        );
        assert!(!fixture.0.join(PENDING_NAME).exists());
    }

    #[test]
    fn rejects_records_with_group_or_other_permissions() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        fs::set_permissions(
            fixture.0.join(RECORD_NAME),
            fs::Permissions::from_mode(0o640),
        )
        .unwrap();
        assert!(matches!(store.load(), Err(StoreError::UnsafeEntry)));
        assert!(matches!(
            store.commit(record(2, Latch::Armed)),
            Err(StoreError::UnsafeEntry)
        ));
        assert!(!fixture.0.join(PENDING_NAME).exists());
    }

    fn restart_checks() -> RestartChecks {
        RestartChecks {
            root_and_storage_verified: true,
            prior_work_quiesced: true,
            outstanding_effects_reconciled: true,
            authorization_revalidated: true,
            platform_revalidated: true,
            incident_reviewed: false,
        }
    }

    #[test]
    fn superseded_unsubmitted_restart_persists_the_exact_next_generation() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        let initial = store.initialize_stopped().unwrap();
        let mut gate = MockStopGate::restore(Some(&initial.encode()));
        let armed = gate
            .request_restart(MockRole::Owner, restart_checks())
            .unwrap();
        let incident = gate.stop(true).unwrap();
        assert_eq!(incident.generation, armed.generation);
        store.commit(incident).unwrap();
        gate.confirm_write(incident).unwrap();
        assert_eq!(store.load().unwrap(), record(2, Latch::Incident));
        assert!(!gate.mock_ready());
    }

    #[test]
    fn persisted_gate_serializes_restart_stop_and_restore() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut gate = PersistedMockStopGate::restore(store).unwrap();
        assert!(!gate.mock_ready());
        assert!(matches!(
            gate.request_mock_restart(MockRole::Lead, restart_checks()),
            Err(PersistedGateError::Gate(StopError::WrongRole))
        ));
        let armed = gate
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        assert_eq!(armed, record(2, Latch::Armed));
        assert!(gate.mock_ready());
        assert_eq!(gate.stop(true).unwrap(), record(3, Latch::Incident));
        assert!(!gate.mock_ready());
        drop(gate);

        let mut restored = PersistedMockStopGate::restore(fixture.store()).unwrap();
        assert!(!restored.mock_ready());
        assert!(matches!(
            restored.request_mock_restart(MockRole::Owner, restart_checks()),
            Err(PersistedGateError::Gate(StopError::ReviewRequired))
        ));
    }

    #[test]
    fn persisted_gate_never_rearms_after_storage_error() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut gate = PersistedMockStopGate::restore(store).unwrap();
        gate.request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        File::create(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            gate.stop(false),
            Err(PersistedGateError::Store(StoreError::InterruptedWrite))
        ));
        assert!(!gate.mock_ready());
        fs::remove_file(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            gate.request_mock_restart(MockRole::Owner, restart_checks()),
            Err(PersistedGateError::Gate(StopError::StorageFault))
        ));
        assert!(!gate.mock_ready());
        drop(gate);

        let mut restored = PersistedMockStopGate::restore(fixture.store()).unwrap();
        assert!(matches!(
            restored.request_mock_restart(MockRole::Owner, restart_checks()),
            Err(PersistedGateError::Gate(StopError::ReviewRequired))
        ));
    }

    fn controller_status(
        controller: &mut crate::PersistedController,
        id: u64,
    ) -> lardos_core::protocol::StatusReply {
        use lardos_core::{
            protocol::{Operation, Request, VERSION},
            wire,
        };

        controller
            .submit_status_frame(&wire::encode(Request {
                version: VERSION,
                id,
                operation: Operation::Status,
            }))
            .unwrap();
        let reply = controller.next_status().unwrap();
        assert_eq!(reply.id, id);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
        reply
    }

    #[test]
    fn controller_restores_every_latch_without_arming() {
        use lardos_core::lifecycle::Mode;

        for (latch, mode) in [
            (Latch::Stopped, Mode::EmergencyStopped),
            (Latch::Incident, Mode::SecurityLockdown),
            (Latch::Armed, Mode::SecurityLockdown),
        ] {
            let fixture = Fixture::new();
            let mut store = fixture.store();
            store.initialize_stopped().unwrap();
            store.commit(record(2, latch)).unwrap();
            let mut controller = crate::PersistedController::restore(store).unwrap();
            assert_eq!(controller_status(&mut controller, 1).mode, mode);
            drop(controller);
            assert_eq!(fixture.store().load().unwrap(), record(2, latch));
        }
    }

    #[test]
    fn controller_stop_persists_and_incident_cannot_be_downgraded() {
        use lardos_core::lifecycle::Mode;

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = crate::PersistedController::restore(store).unwrap();
        assert_eq!(controller.stop(false).unwrap(), record(2, Latch::Stopped));
        assert_eq!(
            controller_status(&mut controller, 1).mode,
            Mode::EmergencyStopped
        );
        assert_eq!(controller.stop(true).unwrap(), record(3, Latch::Incident));
        assert_eq!(controller.stop(false).unwrap(), record(4, Latch::Incident));
        assert_eq!(
            controller_status(&mut controller, 2).mode,
            Mode::SecurityLockdown
        );
        drop(controller);
        assert_eq!(fixture.store().load().unwrap(), record(4, Latch::Incident));
    }

    #[test]
    fn controller_storage_failure_escalates_and_stays_blocked() {
        use lardos_core::lifecycle::Mode;

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = crate::PersistedController::restore(store).unwrap();
        File::create(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            controller.stop(false),
            Err(crate::PersistedControllerError::Store(
                StoreError::InterruptedWrite
            ))
        ));
        assert_eq!(
            controller_status(&mut controller, 1).mode,
            Mode::SecurityLockdown
        );
        fs::remove_file(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            controller.stop(false),
            Err(crate::PersistedControllerError::Gate(
                lardos_core::mock_controller::GateError::Stop(StopError::StorageFault)
            ))
        ));
        assert_eq!(
            controller_status(&mut controller, 2).mode,
            Mode::SecurityLockdown
        );
    }

    #[test]
    fn controller_restore_rejects_missing_and_interrupted_records() {
        let fixture = Fixture::new();
        assert!(matches!(
            crate::PersistedController::restore(fixture.store()),
            Err(crate::PersistedControllerError::Store(
                StoreError::MissingRecord
            ))
        ));
        fixture.store().initialize_stopped().unwrap();
        File::create(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            crate::PersistedController::restore(fixture.store()),
            Err(crate::PersistedControllerError::Store(
                StoreError::InterruptedWrite
            ))
        ));
    }

    fn controller_fixture(store: StopStore) -> crate::PersistedController {
        use lardos_core::platform::{
            Evidence, Filesystem, MockBudget, PlatformFixture, STORAGE_RESERVE_BYTES,
        };

        crate::PersistedController::restore_mock_fixture(
            store,
            PlatformFixture {
                filesystem: Filesystem::NativeExt4,
                root_identity_verified: true,
                root_available: true,
                free_bytes: Some(STORAGE_RESERVE_BYTES + 1024),
                root_confinement: Evidence::Enforced,
                owned_process_cleanup: Evidence::Enforced,
                controller_loss_cleanup: Evidence::Enforced,
                cpu_limit: Evidence::Enforced,
                memory_limit: Evidence::Enforced,
                process_limit: Evidence::Enforced,
                gpu_memory_limit: Evidence::Unknown,
            },
            MockBudget {
                cpu_millicores: 500,
                memory_bytes: 128 * 1024 * 1024,
                processes: 8,
                gpu_memory_bytes: None,
                storage_headroom_bytes: 1024,
            },
        )
        .unwrap()
    }

    #[test]
    fn default_controller_cannot_restart_on_unknown_platform() {
        use lardos_core::{mock_controller::GateError, platform::Blocker};

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = crate::PersistedController::restore(store).unwrap();
        assert!(matches!(
            controller.request_mock_restart(MockRole::Owner, restart_checks()),
            Err(crate::PersistedControllerError::Gate(GateError::Platform(
                Blocker::RootUnavailable
            )))
        ));
        assert_eq!(
            controller.activate_mock(MockRole::Owner, 1),
            Err(GateError::NotReady)
        );
    }

    #[test]
    fn durable_controller_stop_revokes_pending_work_and_previous_lease() {
        use lardos_core::{
            authorization::{Denial, MockOperation, MockRequest},
            lifecycle::Mode,
            mock_controller::GateError,
            mock_workflow::WorkflowError,
        };

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = controller_fixture(store);
        assert_eq!(
            controller.activate_mock(MockRole::Owner, 1),
            Err(GateError::NotReady)
        );
        controller
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        assert_eq!(
            controller_status(&mut controller, 1).mode,
            Mode::Operational
        );
        let lease = controller.activate_mock(MockRole::Owner, 1).unwrap();
        let request = MockRequest {
            id: 1,
            lease,
            operation: MockOperation::Draft,
            candidate: None,
            expires_at: 100,
        };
        controller.begin_mock(MockRole::Lead, request, 1).unwrap();
        controller.stop(false).unwrap();
        assert_eq!(
            controller.complete_mock(MockRole::Lead, request, 2),
            Err(GateError::NotReady)
        );
        controller
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        let next = controller.activate_mock(MockRole::Owner, 1).unwrap();
        assert_ne!(lease, next);
        assert_eq!(
            controller.begin_mock(MockRole::Lead, request, 3),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::StaleLease
            )))
        );
        let fresh = MockRequest {
            lease: next,
            ..request
        };
        controller.begin_mock(MockRole::Lead, fresh, 3).unwrap();
        controller.complete_mock(MockRole::Lead, fresh, 4).unwrap();
    }

    #[test]
    fn durable_controller_write_failure_revokes_pending_work() {
        use lardos_core::{
            authorization::{MockOperation, MockRequest},
            lifecycle::Mode,
            mock_controller::GateError,
        };

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = controller_fixture(store);
        controller
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        let lease = controller.activate_mock(MockRole::Owner, 1).unwrap();
        let request = MockRequest {
            id: 1,
            lease,
            operation: MockOperation::Draft,
            candidate: None,
            expires_at: 100,
        };
        controller.begin_mock(MockRole::Lead, request, 1).unwrap();
        File::create(fixture.0.join(PENDING_NAME)).unwrap();
        assert!(matches!(
            controller.stop(true),
            Err(crate::PersistedControllerError::Store(
                StoreError::InterruptedWrite
            ))
        ));
        assert_eq!(
            controller.complete_mock(MockRole::Lead, request, 2),
            Err(GateError::NotReady)
        );
        assert_eq!(
            controller_status(&mut controller, 1).mode,
            Mode::SecurityLockdown
        );
    }

    #[test]
    fn durable_controller_clears_protected_approval_on_stop() {
        use lardos_core::{
            authorization::{Denial, MockOperation, MockRequest},
            mock_controller::GateError,
            mock_workflow::WorkflowError,
        };

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = controller_fixture(store);
        controller
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        let lease = controller.activate_mock(MockRole::Owner, 1).unwrap();
        let request = MockRequest {
            id: 1,
            lease,
            operation: MockOperation::MainMerge,
            candidate: Some([1; 32]),
            expires_at: 100,
        };
        assert_eq!(
            controller.approve_mock(MockRole::Lead, request, 1),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::WrongRole
            )))
        );
        controller
            .approve_mock(MockRole::Owner, request, 1)
            .unwrap();
        controller.stop(false).unwrap();
        controller
            .request_mock_restart(MockRole::Owner, restart_checks())
            .unwrap();
        let fresh = MockRequest {
            lease: controller.activate_mock(MockRole::Owner, 1).unwrap(),
            ..request
        };
        assert_eq!(
            controller.begin_mock(MockRole::Lead, fresh, 2),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::MissingExactApproval
            )))
        );
        controller.approve_mock(MockRole::Owner, fresh, 2).unwrap();
        controller.begin_mock(MockRole::Lead, fresh, 2).unwrap();
        controller.complete_mock(MockRole::Lead, fresh, 3).unwrap();
    }

    #[test]
    fn controller_refuses_changed_record_even_with_same_generation() {
        use lardos_core::lifecycle::Mode;

        let fixture = Fixture::new();
        let mut store = fixture.store();
        store.initialize_stopped().unwrap();
        let mut controller = crate::PersistedController::restore(store).unwrap();
        let changed = record(1, Latch::Incident);
        fs::write(fixture.0.join(RECORD_NAME), changed.encode()).unwrap();
        assert!(matches!(
            controller.stop(false),
            Err(crate::PersistedControllerError::Store(
                StoreError::GenerationMismatch
            ))
        ));
        assert_eq!(
            controller_status(&mut controller, 1).mode,
            Mode::SecurityLockdown
        );
        drop(controller);
        assert_eq!(fixture.store().load().unwrap(), changed);
    }

    #[test]
    fn synced_store_acknowledges_only_the_current_stop_gate_write() {
        let fixture = Fixture::new();
        let mut store = fixture.store();
        let initial = store.initialize_stopped().unwrap();
        let mut gate = MockStopGate::restore(Some(&initial.encode()));
        let checks = RestartChecks {
            root_and_storage_verified: true,
            prior_work_quiesced: true,
            outstanding_effects_reconciled: true,
            authorization_revalidated: true,
            platform_revalidated: true,
            incident_reviewed: false,
        };

        let armed = gate.request_restart(MockRole::Owner, checks).unwrap();
        assert!(!gate.mock_ready());
        store.commit(armed).unwrap();
        gate.confirm_write(armed).unwrap();
        assert!(gate.mock_ready());

        let incident = gate.stop(true).unwrap();
        assert_eq!(incident.latch, Latch::Incident);
        assert!(!gate.mock_ready());
        store.commit(incident).unwrap();
        gate.confirm_write(incident).unwrap();
        assert_eq!(store.load().unwrap(), incident);

        let mut restored = MockStopGate::restore(Some(&store.load().unwrap().encode()));
        assert!(!restored.mock_ready());
        assert_eq!(
            restored.request_restart(MockRole::Owner, checks),
            Err(StopError::ReviewRequired)
        );
    }
}
