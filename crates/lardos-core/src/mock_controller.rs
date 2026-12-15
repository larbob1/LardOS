//! Inert composition of Phase 1 models. No real effects or production authority.
//! All observations, identities, time and write acknowledgements are fixtures.
use crate::{
    authorization::{MockRequest, MockRole, ProjectLease},
    lifecycle::{Event, InvalidTransition, Mode},
    mock_workflow::{MockWorkflow, WorkflowError},
    platform::{check_fixture, Blocker, MockBudget, PlatformFixture},
    stop_gate::{MockStopGate, RestartChecks, StopError, StopRecord},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateError {
    NotReady,
    Platform(Blocker),
    Stop(StopError),
    Workflow(WorkflowError),
    Lifecycle(InvalidTransition),
}

/// Owns a synthetic platform observation, fixed budget and single mock workflow.
/// Readiness is a conjunction, never an execution permission.
#[derive(Debug)]
pub struct MockController {
    platform: PlatformFixture,
    budget: MockBudget,
    stop_gate: MockStopGate,
    workflow: MockWorkflow,
}

impl MockController {
    pub fn restore(bytes: Option<&[u8]>, platform: PlatformFixture, budget: MockBudget) -> Self {
        Self {
            platform,
            budget,
            stop_gate: MockStopGate::restore(bytes),
            workflow: MockWorkflow::default(),
        }
    }

    pub fn mock_ready(&self) -> bool {
        self.require_ready().is_ok()
    }

    /// Report synthetic readiness from the same gate that authorizes mock work.
    /// An operational status here never enables actual execution.
    pub fn status_mode(&self) -> Mode {
        if self.stop_gate.lockdown_required() {
            Mode::SecurityLockdown
        } else if self.mock_ready() {
            Mode::Operational
        } else {
            Mode::EmergencyStopped
        }
    }

    pub fn request_restart(
        &mut self,
        actor: MockRole,
        checks: RestartChecks,
    ) -> Result<StopRecord, GateError> {
        check_fixture(&self.platform, self.budget).map_err(GateError::Platform)?;
        self.stop_gate
            .request_restart(actor, checks)
            .map_err(GateError::Stop)
    }

    pub fn confirm_write(&mut self, record: StopRecord) -> Result<(), GateError> {
        if let Err(error) = self.stop_gate.confirm_write(record) {
            self.workflow.invalidate();
            self.stop_gate.storage_failed();
            return Err(GateError::Stop(error));
        }
        if !self.stop_gate.mock_ready() {
            return Ok(());
        }
        self.workflow.bind_session(record.generation);
        if self.workflow.mode() == Mode::Initializing {
            if let Err(error) = self
                .workflow
                .apply_internal_event(Event::InitializationComplete)
            {
                self.storage_failed();
                return Err(GateError::Lifecycle(error));
            }
        }
        Ok(())
    }

    /// Revoke all synthetic work before staging the stop record.
    pub fn stop(&mut self, incident: bool) -> Result<StopRecord, GateError> {
        self.workflow.invalidate();
        self.stop_gate.stop(incident).map_err(GateError::Stop)
    }

    /// Replace the synthetic observation from the trusted test harness.
    /// Any failed required check invalidates work and permanently closes this
    /// instance, including an outstanding restart write. No automatic resume.
    pub fn update_platform_fixture(&mut self, platform: PlatformFixture) -> Result<(), GateError> {
        self.platform = platform;
        if let Err(blocker) = check_fixture(&self.platform, self.budget) {
            self.storage_failed();
            return Err(GateError::Platform(blocker));
        }
        Ok(())
    }

    /// A storage or observation fault cannot be cleared in this instance.
    pub fn storage_failed(&mut self) {
        self.workflow.invalidate();
        self.stop_gate.storage_failed();
    }

    pub fn activate(&mut self, actor: MockRole, project: u64) -> Result<ProjectLease, GateError> {
        self.require_ready()?;
        self.workflow
            .activate(actor, project)
            .map_err(GateError::Workflow)
    }

    pub fn revoke(&mut self, actor: MockRole) -> Result<(), GateError> {
        self.workflow.revoke(actor).map_err(GateError::Workflow)
    }

    pub fn approve(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.require_ready()?;
        self.workflow
            .approve(actor, request, now)
            .map_err(GateError::Workflow)
    }

    pub fn begin(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.require_ready()?;
        self.workflow
            .begin(actor, request, now)
            .map_err(GateError::Workflow)
    }

    pub fn complete(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), GateError> {
        self.require_ready()?;
        self.workflow
            .complete(actor, request, now)
            .map_err(GateError::Workflow)
    }

    fn require_ready(&self) -> Result<(), GateError> {
        if !self.stop_gate.mock_ready() || self.workflow.mode() != Mode::Operational {
            return Err(GateError::NotReady);
        }
        check_fixture(&self.platform, self.budget).map_err(GateError::Platform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authorization::{Denial, MockOperation},
        platform::{Evidence, Filesystem, Requirement, STORAGE_RESERVE_BYTES},
        stop_gate::Latch,
    };

    fn platform() -> PlatformFixture {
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
        }
    }

    fn budget() -> MockBudget {
        MockBudget {
            cpu_millicores: 500,
            memory_bytes: 128 * 1024 * 1024,
            processes: 8,
            gpu_memory_bytes: None,
            storage_headroom_bytes: 1024,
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

    fn stopped(platform: PlatformFixture) -> MockController {
        let record = StopRecord {
            generation: 1,
            latch: Latch::Stopped,
        };
        MockController::restore(Some(&record.encode()), platform, budget())
    }

    fn arm(controller: &mut MockController) {
        let record = controller
            .request_restart(MockRole::Owner, checks())
            .unwrap();
        controller.confirm_write(record).unwrap();
        assert!(controller.mock_ready());
    }

    fn request(lease: ProjectLease, id: u64) -> MockRequest {
        MockRequest {
            id,
            lease,
            operation: MockOperation::Draft,
            candidate: None,
            expires_at: 100,
        }
    }

    #[test]
    fn startup_requires_both_platform_and_stop_gate() {
        let mut controller = stopped(platform());
        assert_eq!(
            controller.activate(MockRole::Owner, 1),
            Err(GateError::NotReady)
        );
        let armed = controller
            .request_restart(MockRole::Owner, checks())
            .unwrap();
        assert!(!controller.mock_ready());
        controller.confirm_write(armed).unwrap();
        assert!(controller.mock_ready());

        let bad = PlatformFixture {
            root_available: false,
            ..platform()
        };
        let mut blocked = stopped(bad);
        assert_eq!(
            blocked.request_restart(MockRole::Owner, checks()),
            Err(GateError::Platform(Blocker::RootUnavailable))
        );
        assert!(!blocked.mock_ready());
    }

    #[test]
    fn stop_invalidates_work_even_before_acknowledgement() {
        let mut controller = stopped(platform());
        arm(&mut controller);
        let lease = controller.activate(MockRole::Owner, 1).unwrap();
        let old = request(lease, 1);
        controller.begin(MockRole::Lead, old, 1).unwrap();
        let stop = controller.stop(false).unwrap();
        assert!(!controller.mock_ready());
        assert_eq!(
            controller.complete(MockRole::Lead, old, 2),
            Err(GateError::NotReady)
        );
        controller.confirm_write(stop).unwrap();
        arm(&mut controller);
        let new_lease = controller.activate(MockRole::Owner, 1).unwrap();
        assert_ne!(lease, new_lease);
        assert_eq!(
            controller.begin(MockRole::Lead, old, 2),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::StaleLease
            )))
        );
    }

    #[test]
    fn restoring_after_an_unclean_stop_rejects_prior_session_leases() {
        let mut prior = stopped(platform());
        let armed = prior.request_restart(MockRole::Owner, checks()).unwrap();
        prior.confirm_write(armed).unwrap();
        let old_lease = prior.activate(MockRole::Owner, 1).unwrap();
        let old = request(old_lease, 1);
        prior.begin(MockRole::Lead, old, 1).unwrap();

        let mut restored = MockController::restore(Some(&armed.encode()), platform(), budget());
        assert_eq!(
            restored.request_restart(MockRole::Owner, checks()),
            Err(GateError::Stop(StopError::ReviewRequired))
        );
        let reviewed = RestartChecks {
            incident_reviewed: true,
            ..checks()
        };
        let next = restored.request_restart(MockRole::Owner, reviewed).unwrap();
        restored.confirm_write(next).unwrap();
        let new_lease = restored.activate(MockRole::Owner, 1).unwrap();
        let new = request(new_lease, 1);
        assert_eq!(
            restored.begin(MockRole::Lead, old, 2),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::StaleLease
            )))
        );
        restored.begin(MockRole::Lead, new, 2).unwrap();
        assert_eq!(
            restored.complete(MockRole::Lead, old, 3),
            Err(GateError::Workflow(WorkflowError::MismatchedRequest))
        );
        restored.complete(MockRole::Lead, new, 3).unwrap();
    }

    #[test]
    fn protection_and_one_use_completion_survive_composition() {
        let mut controller = stopped(platform());
        arm(&mut controller);
        let lease = controller.activate(MockRole::Owner, 1).unwrap();
        let req = MockRequest {
            operation: MockOperation::MainMerge,
            candidate: Some([1; 32]),
            ..request(lease, 1)
        };
        assert_eq!(
            controller.begin(MockRole::Lead, req, 1),
            Err(GateError::Workflow(WorkflowError::Policy(
                Denial::MissingExactApproval
            )))
        );
        controller.approve(MockRole::Owner, req, 1).unwrap();
        controller.begin(MockRole::Lead, req, 1).unwrap();
        controller.complete(MockRole::Lead, req, 2).unwrap();
        assert_eq!(
            controller.complete(MockRole::Lead, req, 2),
            Err(GateError::Workflow(WorkflowError::NoPendingRequest))
        );
    }

    #[test]
    fn storage_loss_and_late_ack_leave_gate_closed() {
        let mut controller = stopped(platform());
        let record = controller
            .request_restart(MockRole::Owner, checks())
            .unwrap();
        controller.storage_failed();
        assert_eq!(
            controller.confirm_write(record),
            Err(GateError::Stop(StopError::StorageFault))
        );
        assert!(!controller.mock_ready());
        assert_eq!(
            controller.activate(MockRole::Owner, 1),
            Err(GateError::NotReady)
        );
    }

    #[test]
    fn incident_requires_review_even_with_valid_platform() {
        let mut controller = stopped(platform());
        arm(&mut controller);
        let incident = controller.stop(true).unwrap();
        controller.confirm_write(incident).unwrap();
        assert_eq!(
            controller.request_restart(MockRole::Owner, checks()),
            Err(GateError::Stop(StopError::ReviewRequired))
        );
        assert!(!controller.mock_ready());
    }

    #[test]
    fn missing_stop_record_never_passes_platform_only() {
        let mut controller = MockController::restore(None, platform(), budget());
        assert_eq!(
            controller.request_restart(MockRole::Owner, checks()),
            Err(GateError::Stop(StopError::StorageFault))
        );
        assert!(!controller.mock_ready());
    }

    #[test]
    fn root_loss_revokes_work_and_restoration_does_not_rearm() {
        let mut controller = stopped(platform());
        arm(&mut controller);
        let lease = controller.activate(MockRole::Owner, 1).unwrap();
        let req = request(lease, 1);
        controller.begin(MockRole::Lead, req, 1).unwrap();
        let lost = PlatformFixture {
            root_available: false,
            ..platform()
        };
        assert_eq!(
            controller.update_platform_fixture(lost),
            Err(GateError::Platform(Blocker::RootUnavailable))
        );
        assert!(!controller.mock_ready());
        assert_eq!(
            controller.complete(MockRole::Lead, req, 2),
            Err(GateError::NotReady)
        );
        assert_eq!(controller.update_platform_fixture(platform()), Ok(()));
        assert!(!controller.mock_ready());
        assert_eq!(
            controller.request_restart(MockRole::Owner, checks()),
            Err(GateError::Stop(StopError::StorageFault))
        );
    }

    #[test]
    fn capability_loss_during_restart_blocks_late_ack() {
        let mut controller = stopped(platform());
        let armed = controller
            .request_restart(MockRole::Owner, checks())
            .unwrap();
        let lost = PlatformFixture {
            root_confinement: Evidence::Unknown,
            ..platform()
        };
        assert_eq!(
            controller.update_platform_fixture(lost),
            Err(GateError::Platform(Blocker::NotEnforced(
                Requirement::RootConfinement,
                Evidence::Unknown
            )))
        );
        assert_eq!(controller.update_platform_fixture(platform()), Ok(()));
        assert_eq!(
            controller.confirm_write(armed),
            Err(GateError::Stop(StopError::StorageFault))
        );
        assert!(!controller.mock_ready());
    }

    #[test]
    fn storage_pressure_and_enforcement_loss_close_admission() {
        for (observation, expected) in [
            (
                PlatformFixture {
                    free_bytes: Some(STORAGE_RESERVE_BYTES),
                    ..platform()
                },
                Blocker::InsufficientStorage,
            ),
            (
                PlatformFixture {
                    memory_limit: Evidence::Observed,
                    ..platform()
                },
                Blocker::NotEnforced(Requirement::MemoryLimit, Evidence::Observed),
            ),
        ] {
            let mut controller = stopped(platform());
            arm(&mut controller);
            let lease = controller.activate(MockRole::Owner, 1).unwrap();
            assert_eq!(
                controller.update_platform_fixture(observation),
                Err(GateError::Platform(expected))
            );
            assert_eq!(
                controller.begin(MockRole::Lead, request(lease, 1), 1),
                Err(GateError::NotReady)
            );
        }
    }

    #[test]
    fn valid_observation_refresh_preserves_pending_work() {
        let mut controller = stopped(platform());
        arm(&mut controller);
        let lease = controller.activate(MockRole::Owner, 1).unwrap();
        let req = request(lease, 1);
        controller.begin(MockRole::Lead, req, 1).unwrap();
        let refreshed = PlatformFixture {
            free_bytes: Some(STORAGE_RESERVE_BYTES + 4096),
            ..platform()
        };
        assert_eq!(controller.update_platform_fixture(refreshed), Ok(()));
        assert!(controller.mock_ready());
        assert_eq!(controller.complete(MockRole::Lead, req, 2), Ok(()));
    }
}
