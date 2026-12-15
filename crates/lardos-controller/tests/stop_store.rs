//! Real filesystem exercises for the synthetic stop gate.
//! Test-only: Cargo-provided scratch space, never an application storage root.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use lardos_controller::stop_store::StopStore;
use lardos_core::{
    authorization::MockRole,
    stop_gate::{Latch, MockStopGate, RestartChecks, StopError, StopRecord, RECORD_BYTES},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

/// Fresh directory created exclusively by this test; no caller-selected paths.
/// This is not a production confinement or anti-rollback implementation.
struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        if !parent.is_absolute() || !parent.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Cargo test scratch directory unavailable",
            ));
        }
        let root = parent.join(format!(
            "lardos-stop-fixture-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        // Refuse to reuse an existing directory, including a symlink.
        fs::create_dir(&root)?;
        Ok(Self { root })
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::with_capacity(RECORD_BYTES + 1);
        File::open(self.root.join("stop.record"))?
            .take(RECORD_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn stage(&self, record: StopRecord) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.root.join("stop.next"))?;
        file.write_all(&record.encode())?;
        file.sync_all()
    }

    fn publish(&self) -> io::Result<()> {
        fs::rename(self.root.join("stop.next"), self.root.join("stop.record"))?;
        File::open(&self.root)?.sync_all()
    }

    fn commit(&self, record: StopRecord) -> io::Result<()> {
        self.stage(record)?;
        self.publish()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Remove only the two known fixture files and our empty directory.
        // Never recursively delete or use an alternate scratch root.
        for name in ["stop.next", "stop.record"] {
            let _ = fs::remove_file(self.root.join(name));
        }
        let _ = fs::remove_dir(&self.root);
    }
}

fn stopped() -> StopRecord {
    StopRecord {
        generation: 1,
        latch: Latch::Stopped,
    }
}

fn checks() -> RestartChecks {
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
fn record_round_trip_through_synced_replacement() {
    let fixture = Fixture::new().expect("create isolated Cargo fixture");
    fixture
        .commit(stopped())
        .expect("publish initial test record");
    let mut gate = MockStopGate::restore(Some(&fixture.read().unwrap()));
    assert!(!gate.mock_ready());
    let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
    assert!(!gate.mock_ready());
    fixture.commit(armed).expect("publish armed record");
    assert_eq!(StopRecord::decode(&fixture.read().unwrap()), Ok(armed));
    gate.confirm_write(armed).unwrap();
    assert!(gate.mock_ready());

    let stop = gate.stop(false).unwrap();
    assert!(!gate.mock_ready());
    fixture.commit(stop).expect("publish stopped record");
    gate.confirm_write(stop).unwrap();
    assert_eq!(StopRecord::decode(&fixture.read().unwrap()), Ok(stop));
    let restored = MockStopGate::restore(Some(&fixture.read().unwrap()));
    assert!(!restored.mock_ready());
}

#[test]
fn interrupted_stop_before_replacement_preserves_review_requirement() {
    let fixture = Fixture::new().unwrap();
    fixture.commit(stopped()).unwrap();
    let mut gate = MockStopGate::restore(Some(&fixture.read().unwrap()));
    let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
    fixture.commit(armed).unwrap();
    gate.confirm_write(armed).unwrap();

    let stop = gate.stop(true).unwrap();
    fixture.stage(stop).unwrap();
    assert!(!gate.mock_ready());
    // Simulated interruption: leave the staged file unpublished.
    let mut restored = MockStopGate::restore(Some(&fixture.read().unwrap()));
    assert_eq!(StopRecord::decode(&fixture.read().unwrap()), Ok(armed));
    assert_eq!(
        restored.request_restart(MockRole::Owner, checks()),
        Err(StopError::ReviewRequired)
    );
}

#[test]
fn missing_or_oversized_record_does_not_default_to_ready() {
    let fixture = Fixture::new().unwrap();
    assert_eq!(fixture.read().unwrap_err().kind(), io::ErrorKind::NotFound);
    let mut missing = MockStopGate::restore(None);
    assert_eq!(
        missing.request_restart(MockRole::Owner, checks()),
        Err(StopError::StorageFault)
    );

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(fixture.root.join("stop.record"))
        .unwrap();
    file.write_all(&[0; RECORD_BYTES + 2]).unwrap();
    file.sync_all().unwrap();
    let bytes = fixture.read().unwrap();
    assert_eq!(bytes.len(), RECORD_BYTES + 1);
    let mut invalid = MockStopGate::restore(Some(&bytes));
    assert_eq!(
        invalid.request_restart(MockRole::Owner, checks()),
        Err(StopError::StorageFault)
    );
}

#[test]
fn failed_stage_never_confirms_restart() {
    let fixture = Fixture::new().unwrap();
    fixture.commit(stopped()).unwrap();
    let mut gate = MockStopGate::restore(Some(&fixture.read().unwrap()));
    let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
    fixture.stage(armed).unwrap();
    // create_new must refuse an existing staged write.
    let error = fixture.stage(armed).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    gate.storage_failed();
    assert!(!gate.mock_ready());
    assert_eq!(gate.confirm_write(armed), Err(StopError::StorageFault));
    assert_eq!(StopRecord::decode(&fixture.read().unwrap()), Ok(stopped()));
}

#[test]
fn persistent_store_acknowledges_the_stop_gate_only_after_commit() {
    let fixture = Fixture::new().unwrap();
    fixture.commit(stopped()).unwrap();
    let store = StopStore::open(&fixture.root).unwrap();
    let mut gate = MockStopGate::restore(Some(&store.load().unwrap().encode()));

    let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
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
        restored.request_restart(MockRole::Owner, checks()),
        Err(StopError::ReviewRequired)
    );
}
