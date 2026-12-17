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
    Reservation(crate::acquisition::ReservationError),
    Acquisition(crate::acquisition::AcquisitionDenial),
}

/// Owns a synthetic platform observation, fixed budget and single mock workflow.
/// Readiness is a conjunction, never an execution permission.
#[derive(Debug)]
pub struct MockController {
    platform: PlatformFixture,
    budget: MockBudget,
    stop_gate: MockStopGate,
    workflow: MockWorkflow,
    reservations: crate::acquisition::ReservationBook,
    acquisition_approval: crate::acquisition::AcquisitionApproval,
}

impl MockController {
    pub fn restore(bytes: Option<&[u8]>, platform: PlatformFixture, budget: MockBudget) -> Self {
        Self {
            platform,
            budget,
            stop_gate: MockStopGate::restore(bytes),
            workflow: MockWorkflow::default(),
            reservations: Default::default(),
            acquisition_approval: Default::default(),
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
            self.acquisition_approval.invalidate();
            self.reservations.invalidate();
            self.workflow.invalidate();
            self.stop_gate.storage_failed();
            return Err(GateError::Stop(error));
        }
        if !self.stop_gate.mock_ready() {
            return Ok(());
        }
        self.reservations.bind_session(record.generation);
        self.acquisition_approval.invalidate();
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
        self.acquisition_approval.invalidate();
        self.reservations.invalidate();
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
        self.acquisition_approval.invalidate();
        self.reservations.invalidate();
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
        self.workflow.revoke(actor).map_err(GateError::Workflow)?;
        self.acquisition_approval.invalidate();
        self.reservations.invalidate();
        Ok(())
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

    /// Build an inert clone specification only when the synthetic controller is ready.
    /// This does not authorize network access or start a process.
    pub fn plan_repository_clone(
        &self,
        request: &crate::acquisition::DownloadRequest,
    ) -> Result<crate::acquisition::ClonePlan, GateError> {
        self.require_ready()?;
        Ok(crate::acquisition::ClonePlan::from_request(request))
    }

    /// Synthetic owner approval for the exact repository and branch.
    pub fn approve_repository_acquisition(
        &mut self, actor: MockRole, request: &crate::acquisition::DownloadRequest,
        now: u64, expires: u64,
    ) -> Result<(), GateError> {
        self.require_ready()?;
        self.acquisition_approval.approve(actor, request, now, expires).map_err(GateError::Acquisition)
    }

    /// Fixture inventory only; production registration and filesystem checks are pending.
    pub fn reserve_repository_storage(
        &mut self,
        request: &crate::acquisition::DownloadRequest,
        existing: &[crate::acquisition::RepositoryIdentity],
        actor: MockRole,
        now: u64,
    ) -> Result<crate::acquisition::StorageReservation, GateError> {
        self.require_ready()?;
        self.acquisition_approval.consume(actor, request, now).map_err(GateError::Acquisition)?;
        self.reservations.reserve(request, existing).map_err(GateError::Reservation)
    }

    pub fn repository_acquisition_status(&self) -> Option<crate::acquisition::AcquisitionStatus> {
        self.reservations.status()
    }

    /// Synthetic terminal event only. No process is running or killed.
    pub fn finish_repository_reservation(
        &mut self,
        actor: MockRole,
        reservation: &crate::acquisition::StorageReservation,
        outcome: crate::acquisition::AcquisitionStatus,
    ) -> Result<(), GateError> {
        self.require_ready()?;
        if actor != MockRole::Owner {
            return Err(GateError::Acquisition(crate::acquisition::AcquisitionDenial::WrongRole));
        }
        self.reservations.finish(reservation, outcome).map_err(GateError::Reservation)
    }

    /// Accept model data for review only; does not approve or reserve storage.
    pub fn review_acquisition_proposal(
        &self, actor: MockRole, proposal: &crate::acquisition::AcquisitionProposal,
    ) -> Result<crate::acquisition::DownloadRequest, GateError> {
        self.require_ready()?;
        if actor != MockRole::Lead {
            return Err(GateError::Acquisition(crate::acquisition::AcquisitionDenial::WrongRole));
        }
        Ok(proposal.request().clone())
    }

    /// Synthetic review only; no completion or registration authority.
    pub fn review_repository_registration(
        &self, actor: MockRole, reservation: &crate::acquisition::StorageReservation,
        observation: crate::acquisition::AcquisitionObservation,
        location: crate::acquisition::ProjectStorageLocation,
    ) -> Result<crate::acquisition::RegistrationCandidate, GateError> {
        self.require_ready()?;
        if actor != MockRole::Owner {
            return Err(GateError::Acquisition(crate::acquisition::AcquisitionDenial::WrongRole));
        }
        self.reservations.review_registration(reservation, observation, location)
            .map_err(GateError::Reservation)
    }

    /// Owner-reviewed synthetic result only. No Git process or registration occurs.
    pub fn apply_repository_fixture_outcome(
        &mut self,
        actor: MockRole,
        reservation: &crate::acquisition::StorageReservation,
        outcome: crate::acquisition::FixtureCloneOutcome,
        location: crate::acquisition::ProjectStorageLocation,
    ) -> Result<Option<crate::acquisition::RegistrationCandidate>, GateError> {
        self.require_ready()?;
        if actor != MockRole::Owner {
            return Err(GateError::Acquisition(crate::acquisition::AcquisitionDenial::WrongRole));
        }
        self.reservations.apply_fixture_clone(reservation, outcome, location)
            .map_err(GateError::Reservation)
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
    fn clone_planning_respects_stop_gate_and_never_enables_execution() {
        let mut controller = stopped(platform());
        let request = crate::acquisition::DownloadRequest::new("https://github.com/a/b", None).unwrap();
        assert_eq!(controller.plan_repository_clone(&request), Err(GateError::NotReady));
        arm(&mut controller);
        assert!(!controller.plan_repository_clone(&request).unwrap().execution_enabled());
        controller.stop(false).unwrap();
        assert_eq!(controller.plan_repository_clone(&request), Err(GateError::NotReady));
    }

    #[test]
    fn fixture_outcome_requires_owner_and_rejects_after_stop() {
        use crate::acquisition::{AcquisitionDenial, DownloadRequest, FixtureCloneOutcome, ProjectStorageLocation};
        let mut controller = stopped(platform());
        arm(&mut controller);
        let request = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        controller.approve_repository_acquisition(MockRole::Owner, &request, 1, 10).unwrap();
        let reservation = controller.reserve_repository_storage(&request, &[], MockRole::Lead, 2).unwrap();
        let location = ProjectStorageLocation::new(42).unwrap();
        assert_eq!(
            controller.apply_repository_fixture_outcome(MockRole::Lead, &reservation, FixtureCloneOutcome::Cancelled, location),
            Err(GateError::Acquisition(AcquisitionDenial::WrongRole))
        );
        let record = controller.stop(false).unwrap();
        controller.confirm_write(record).unwrap();
        assert_eq!(
            controller.apply_repository_fixture_outcome(MockRole::Owner, &reservation, FixtureCloneOutcome::Cancelled, location),
            Err(GateError::NotReady)
        );
    }

    #[test]
    fn acquisition_review_does_not_grant_approval_and_stop_revokes_it() {
        use crate::acquisition::{AcquisitionProposal, AcquisitionDenial, AcquisitionStatus};
        let mut controller = stopped(platform());
        arm(&mut controller);
        let proposal = AcquisitionProposal::parse("https://github.com/a/b", None).unwrap();
        let request = controller.review_acquisition_proposal(MockRole::Lead, &proposal).unwrap();
        assert_eq!(controller.reserve_repository_storage(&request, &[], MockRole::Lead, 1),
            Err(GateError::Acquisition(AcquisitionDenial::Mismatch)));
        controller.approve_repository_acquisition(MockRole::Owner, &request, 1, 10).unwrap();
        controller.reserve_repository_storage(&request, &[], MockRole::Lead, 2).unwrap();
        assert_eq!(controller.repository_acquisition_status(), Some(AcquisitionStatus::Reserved));
        controller.stop(false).unwrap();
        assert_eq!(controller.repository_acquisition_status(), Some(AcquisitionStatus::Interrupted));
        assert_eq!(controller.reserve_repository_storage(&request, &[], MockRole::Lead, 3),
            Err(GateError::NotReady));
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
