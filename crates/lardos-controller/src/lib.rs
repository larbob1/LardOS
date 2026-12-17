//! Linux development controller and disposable supervised fixture service.
//! No production authorization or unattended execution.
#![forbid(unsafe_code)]

// Approved disposable SQLite fixture boundary; no production authority.
#[cfg(target_os = "linux")]
mod application_controller;
#[cfg(target_os = "linux")]
mod application_store;
#[cfg(target_os = "linux")]
mod fixture_disk;
#[cfg(target_os = "linux")]
mod task_proposal;

#[cfg(target_os = "linux")]
pub mod application {
    pub use crate::application_controller::{
        ApplicationController, ControllerError, DraftReview, FixtureStatus, Result, ReviewStage,
    };
    pub use crate::application_store::{
        Assignment, AttemptState, HistoryEntry, MemoryKind, MemoryRecord, Outcome, Project,
        StoreError, Task, Worker,
    };
    pub use crate::fixture_disk::DisposableFixture;
    pub use crate::task_proposal::{PendingProposal, ProposalHistoryEntry, TaskProposal};
    pub use lardos_core::{authorization::MockRole, lifecycle::Mode};
}

pub mod local_projects;
pub mod development_loop;
pub mod local_model;
#[cfg(target_os = "linux")]
pub mod local_ui;
#[cfg(target_os = "linux")]
pub mod supervised;
#[cfg(target_os = "linux")]
pub mod repository_reader;
pub mod tool_proposal;
pub mod repository_sync;

#[cfg(target_os = "linux")]
pub mod cgroup_probe;
#[cfg(target_os = "linux")]
pub mod private_channel;
#[cfg(target_os = "linux")]
pub mod resource_probe;
#[cfg(target_os = "linux")]
pub mod stop_store;
#[cfg(target_os = "linux")]
pub mod storage_probe;

use lardos_core::{
    lifecycle::Lifecycle,
    protocol::{Reject, StatusQueue, StatusReply},
    wire::{self, DecodeError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    Decode(DecodeError),
    Queue(Reject),
}

#[derive(Debug, Default)]
pub struct Controller {
    lifecycle: Lifecycle,
    status_queue: StatusQueue,
}

impl Controller {
    pub fn submit_status_frame(&mut self, frame: &[u8]) -> Result<(), SubmitError> {
        let request = wire::decode(frame).map_err(SubmitError::Decode)?;
        self.status_queue
            .submit(request)
            .map_err(SubmitError::Queue)
    }

    pub fn next_status(&mut self) -> Option<StatusReply> {
        self.status_queue.next_reply(self.lifecycle.mode())
    }
}

#[cfg(target_os = "linux")]
use lardos_core::{
    authorization::{MockRequest, MockRole, ProjectLease},
    mock_controller::{GateError, MockController},
    platform::{Evidence, Filesystem, MockBudget, PlatformFixture},
    stop_gate::{RestartChecks, StopRecord},
};

/// Errors from the provisional filesystem-backed controller.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub enum PersistedControllerError {
    Store(stop_store::StoreError),
    Gate(GateError),
}

/// One composed synthetic policy, lifecycle and stop gate with a real store.
/// The public mock methods are fixtures, not authenticated production commands.
/// The existing CLI and private status service do not dispatch these methods.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct PersistedController {
    core: MockController,
    store: stop_store::StopStore,
    expected_record: StopRecord,
    status_queue: StatusQueue,
}

#[cfg(target_os = "linux")]
impl PersistedController {
    /// Restore with no asserted platform enforcement. Mock restart is denied
    /// unless an explicit synthetic fixture supplies the required observations.
    pub fn restore(store: stop_store::StopStore) -> Result<Self, PersistedControllerError> {
        Self::restore_inner(
            store,
            PlatformFixture {
                filesystem: Filesystem::Unknown,
                root_identity_verified: false,
                root_available: false,
                free_bytes: None,
                root_confinement: Evidence::Unknown,
                owned_process_cleanup: Evidence::Unknown,
                controller_loss_cleanup: Evidence::Unknown,
                cpu_limit: Evidence::Unknown,
                memory_limit: Evidence::Unknown,
                process_limit: Evidence::Unknown,
                gpu_memory_limit: Evidence::Unknown,
            },
            MockBudget {
                cpu_millicores: 0,
                memory_bytes: 0,
                processes: 0,
                gpu_memory_bytes: None,
                storage_headroom_bytes: 0,
            },
        )
    }

    /// Synthetic harness only. No actual platform capability is attested.
    pub fn restore_mock_fixture(
        store: stop_store::StopStore,
        platform: PlatformFixture,
        budget: MockBudget,
    ) -> Result<Self, PersistedControllerError> {
        if store.has_verified_root() {
            return Err(PersistedControllerError::Gate(GateError::NotReady));
        }
        Self::restore_inner(store, platform, budget)
    }

    fn restore_inner(
        store: stop_store::StopStore,
        platform: PlatformFixture,
        budget: MockBudget,
    ) -> Result<Self, PersistedControllerError> {
        let record = store.load().map_err(PersistedControllerError::Store)?;
        Ok(Self {
            core: MockController::restore(Some(&record.encode()), platform, budget),
            store,
            expected_record: record,
            status_queue: StatusQueue::default(),
        })
    }

    pub fn submit_status_frame(&mut self, frame: &[u8]) -> Result<(), SubmitError> {
        let request = wire::decode(frame).map_err(SubmitError::Decode)?;
        self.status_queue
            .submit(request)
            .map_err(SubmitError::Queue)
    }

    pub fn next_status(&mut self) -> Option<StatusReply> {
        if self.store.has_verified_root() && self.check_live_storage().is_err() {
            self.core.storage_failed();
        }
        self.status_queue.next_reply(self.core.status_mode())
    }

    /// The core revokes leases and pending work before the store is touched.
    /// A failed or uncertain transaction permanently locks this instance.
    pub fn stop(&mut self, incident: bool) -> Result<StopRecord, PersistedControllerError> {
        let record = self
            .core
            .stop(incident)
            .map_err(PersistedControllerError::Gate)?;
        self.persist(record)
    }

    /// Only a synthetic owner with passing fixture checks may request restart.
    /// No mock admission occurs until the exact armed record is synced.
    pub fn request_mock_restart(
        &mut self,
        actor: MockRole,
        checks: RestartChecks,
    ) -> Result<StopRecord, PersistedControllerError> {
        if self.store.has_verified_root() {
            return Err(PersistedControllerError::Gate(GateError::NotReady));
        }
        let record = self
            .core
            .request_restart(actor, checks)
            .map_err(PersistedControllerError::Gate)?;
        self.persist(record)
    }

    pub fn activate_mock(
        &mut self,
        actor: MockRole,
        project: u64,
    ) -> Result<ProjectLease, GateError> {
        self.core.activate(actor, project)
    }

    pub fn revoke_mock(&mut self, actor: MockRole) -> Result<(), GateError> {
        self.core.revoke(actor)
    }

    pub fn approve_mock(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.core.approve(actor, request, now)
    }

    pub fn begin_mock(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.core.begin(actor, request, now)
    }

    pub fn complete_mock(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.core.complete(actor, request, now)
    }

    pub fn update_mock_platform(&mut self, platform: PlatformFixture) -> Result<(), GateError> {
        if self.store.has_verified_root() {
            return Err(GateError::NotReady);
        }
        self.core.update_platform_fixture(platform)
    }

    /// A live observation is never an enforced platform capability.
    /// Capacity shortage or storage loss closes the controller on status polling.
    fn check_live_storage(&self) -> Result<(), stop_store::StoreError> {
        if let Some(capacity) = self.store.observe_capacity()? {
            if capacity.available_bytes < lardos_core::platform::STORAGE_RESERVE_BYTES {
                return Err(stop_store::StoreError::Root(
                    storage_probe::StorageError::InsufficientCapacity,
                ));
            }
            if self.store.load()? != self.expected_record {
                return Err(stop_store::StoreError::GenerationMismatch);
            }
        }
        Ok(())
    }

    fn persist(&mut self, record: StopRecord) -> Result<StopRecord, PersistedControllerError> {
        let result = self.store.load().and_then(|current| {
            if current != self.expected_record {
                return Err(stop_store::StoreError::GenerationMismatch);
            }
            self.store.commit(record)
        });
        if let Err(error) = result {
            self.core.storage_failed();
            return Err(PersistedControllerError::Store(error));
        }
        self.expected_record = record;
        if let Err(error) = self.core.confirm_write(record) {
            self.core.storage_failed();
            return Err(PersistedControllerError::Gate(error));
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lardos_core::{
        lifecycle::{Event, Mode},
        protocol::{Operation, Request, MAX_PENDING, VERSION},
    };

    fn frame(id: u64, version: u16) -> [u8; wire::REQUEST_BYTES] {
        wire::encode(Request {
            version,
            id,
            operation: Operation::Status,
        })
    }

    #[test]
    fn status_is_read_only_and_correlated() {
        let mut controller = Controller::default();
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        let reply = controller.next_status().unwrap();
        assert_eq!(reply.id, 1);
        assert_eq!(reply.version, VERSION);
        assert_eq!(reply.mode, Mode::Initializing);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
        assert!(controller.next_status().is_none());
    }

    #[test]
    fn malformed_frames_do_not_consume_ids_or_change_state() {
        let mut controller = Controller::default();
        let mut bad = frame(1, VERSION);
        bad[2] = 0;
        assert_eq!(
            controller.submit_status_frame(&bad),
            Err(SubmitError::Decode(DecodeError::UnknownOperation))
        );
        assert_eq!(
            controller.submit_status_frame(&[]),
            Err(SubmitError::Decode(DecodeError::WrongLength))
        );
        assert_eq!(
            controller.submit_status_frame(&frame(1, VERSION + 1)),
            Err(SubmitError::Queue(Reject::UnsupportedVersion))
        );
        assert_eq!(
            controller.submit_status_frame(&frame(0, VERSION)),
            Err(SubmitError::Queue(Reject::InvalidId))
        );
        assert!(controller.next_status().is_none());
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        assert_eq!(controller.next_status().unwrap().mode, Mode::Initializing);
        assert_eq!(
            controller.submit_status_frame(&frame(1, VERSION)),
            Err(SubmitError::Queue(Reject::DuplicateOrOutOfOrderId))
        );
    }

    #[test]
    fn controller_queue_rejects_overflow_and_allows_retry_after_drain() {
        let mut controller = Controller::default();
        for id in 1..=MAX_PENDING as u64 {
            controller.submit_status_frame(&frame(id, VERSION)).unwrap();
        }
        let next = frame(MAX_PENDING as u64 + 1, VERSION);
        assert_eq!(
            controller.submit_status_frame(&next),
            Err(SubmitError::Queue(Reject::QueueFull))
        );
        assert_eq!(controller.next_status().unwrap().id, 1);
        controller.submit_status_frame(&next).unwrap();
        for id in 2..=MAX_PENDING as u64 + 1 {
            assert_eq!(controller.next_status().unwrap().id, id);
        }
        assert!(controller.next_status().is_none());
    }

    #[test]
    fn queued_status_observes_current_incident_state() {
        let mut controller = Controller::default();
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        controller
            .lifecycle
            .transition(Event::SecurityIncident)
            .unwrap();
        let reply = controller.next_status().unwrap();
        assert_eq!(reply.mode, Mode::SecurityLockdown);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
    }
}
