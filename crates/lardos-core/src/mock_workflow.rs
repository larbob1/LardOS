//! Synthetic lifecycle/authorization composition, not a production boundary.
//! No real actions, OS calls, external transport or persistent state.
use crate::{
    authorization::{Denial, MockPolicy, MockRequest, MockRole, ProjectLease},
    lifecycle::{Event, InvalidTransition, Lifecycle, Mode},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowError {
    Policy(Denial),
    Busy,
    NoPendingRequest,
    MismatchedRequest,
}

/// Single pending mock action; independent of the actual CLI and IPC prototype.
#[derive(Debug, Default)]
pub struct MockWorkflow {
    lifecycle: Lifecycle,
    policy: MockPolicy,
    pending: Option<MockRequest>,
}

impl MockWorkflow {
    pub fn mode(&self) -> Mode {
        self.lifecycle.mode()
    }

    /// Only a trusted synthetic event source may invoke this method.
    pub fn apply_internal_event(&mut self, event: Event) -> Result<Mode, InvalidTransition> {
        let mode = self.lifecycle.transition(event)?;
        if mode != Mode::Operational {
            self.invalidate();
        }
        Ok(mode)
    }

    /// Invalidate synthetic work without resetting the lease generation.
    pub(crate) fn invalidate(&mut self) {
        self.policy.invalidate();
        self.pending = None;
    }

    pub(crate) fn bind_session(&mut self, generation: u64) {
        self.policy.bind_session(generation);
        self.pending = None;
    }

    pub fn activate(
        &mut self,
        actor: MockRole,
        project: u64,
    ) -> Result<ProjectLease, WorkflowError> {
        self.require_operational()?;
        self.policy
            .activate(actor, project)
            .map_err(WorkflowError::Policy)
    }

    pub fn revoke(&mut self, actor: MockRole) -> Result<(), WorkflowError> {
        self.policy.revoke(actor).map_err(WorkflowError::Policy)?;
        self.pending = None;
        Ok(())
    }

    pub fn approve(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), WorkflowError> {
        self.require_operational()?;
        self.policy
            .approve_mock(actor, request, now)
            .map_err(WorkflowError::Policy)
    }

    /// Admit one exact mock action, without dispatching any real work.
    pub fn begin(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), WorkflowError> {
        self.require_operational()?;
        if self.pending.is_some() {
            return Err(WorkflowError::Busy);
        }
        self.policy
            .authorize_mock(actor, self.lifecycle.mode(), request, now)
            .map_err(WorkflowError::Policy)?;
        self.pending = Some(request);
        Ok(())
    }

    /// Match a synthetic completion once; never perform or authorize an effect.
    pub fn complete(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), WorkflowError> {
        self.require_operational()?;
        if actor != MockRole::Lead {
            return Err(WorkflowError::Policy(Denial::WrongRole));
        }
        let pending = self.pending.ok_or(WorkflowError::NoPendingRequest)?;
        if pending != request {
            return Err(WorkflowError::MismatchedRequest);
        }
        self.pending = None;
        if now >= pending.expires_at {
            return Err(WorkflowError::Policy(Denial::Expired));
        }
        Ok(())
    }

    fn require_operational(&self) -> Result<(), WorkflowError> {
        if self.lifecycle.mode() == Mode::Operational {
            Ok(())
        } else {
            Err(WorkflowError::Policy(Denial::InactiveMode))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authorization::MockOperation;

    fn fixture() -> (MockWorkflow, ProjectLease) {
        let mut workflow = MockWorkflow::default();
        workflow
            .apply_internal_event(Event::InitializationComplete)
            .unwrap();
        let lease = workflow.activate(MockRole::Owner, 1).unwrap();
        (workflow, lease)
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
    fn cannot_activate_until_operational() {
        let mut workflow = MockWorkflow::default();
        assert_eq!(
            workflow.activate(MockRole::Owner, 1),
            Err(WorkflowError::Policy(Denial::InactiveMode))
        );
    }

    #[test]
    fn completion_is_exact_and_single_use() {
        let (mut workflow, lease) = fixture();
        let first = request(lease, 1);
        let second = request(lease, 2);
        workflow.begin(MockRole::Lead, first, 1).unwrap();
        assert_eq!(
            workflow.begin(MockRole::Lead, second, 1),
            Err(WorkflowError::Busy)
        );
        assert_eq!(
            workflow.complete(MockRole::Worker, first, 2),
            Err(WorkflowError::Policy(Denial::WrongRole))
        );
        assert_eq!(
            workflow.complete(MockRole::Lead, second, 2),
            Err(WorkflowError::MismatchedRequest)
        );
        assert_eq!(workflow.complete(MockRole::Lead, first, 2), Ok(()));
        assert_eq!(
            workflow.complete(MockRole::Lead, first, 2),
            Err(WorkflowError::NoPendingRequest)
        );
        assert_eq!(workflow.begin(MockRole::Lead, second, 3), Ok(()));
    }

    #[test]
    fn expiry_after_admission_denies_completion() {
        let (mut workflow, lease) = fixture();
        let req = request(lease, 1);
        workflow.begin(MockRole::Lead, req, 1).unwrap();
        assert_eq!(
            workflow.complete(MockRole::Lead, req, 100),
            Err(WorkflowError::Policy(Denial::Expired))
        );
        assert_eq!(
            workflow.complete(MockRole::Lead, req, 100),
            Err(WorkflowError::NoPendingRequest)
        );
    }

    #[test]
    fn revocation_and_project_switch_reject_old_completion() {
        let (mut workflow, lease) = fixture();
        let old = request(lease, 1);
        workflow.begin(MockRole::Lead, old, 1).unwrap();
        assert_eq!(
            workflow.revoke(MockRole::Worker),
            Err(WorkflowError::Policy(Denial::WrongRole))
        );
        workflow.revoke(MockRole::Owner).unwrap();
        let new_lease = workflow.activate(MockRole::Owner, 2).unwrap();
        let new = request(new_lease, 1);
        workflow.begin(MockRole::Lead, new, 2).unwrap();
        assert_eq!(
            workflow.complete(MockRole::Lead, old, 3),
            Err(WorkflowError::MismatchedRequest)
        );
        assert_eq!(workflow.complete(MockRole::Lead, new, 3), Ok(()));
    }

    #[test]
    fn stop_and_incident_invalidate_pending_work() {
        for event in [
            Event::EmergencyStop,
            Event::SecurityIncident,
            Event::Shutdown,
        ] {
            let (mut workflow, lease) = fixture();
            let req = request(lease, 1);
            workflow.begin(MockRole::Lead, req, 1).unwrap();
            workflow.apply_internal_event(event).unwrap();
            assert!(workflow.pending.is_none());
            assert_eq!(
                workflow.complete(MockRole::Lead, req, 2),
                Err(WorkflowError::Policy(Denial::InactiveMode))
            );
        }
    }

    #[test]
    fn cloud_recovery_does_not_restore_old_work_or_approval() {
        let (mut workflow, lease) = fixture();
        let old = request(lease, 1);
        workflow.begin(MockRole::Lead, old, 1).unwrap();
        let protected = MockRequest {
            operation: MockOperation::MainMerge,
            candidate: Some([7; 32]),
            ..request(lease, 2)
        };
        workflow.approve(MockRole::Owner, protected, 1).unwrap();
        workflow
            .apply_internal_event(Event::CloudUnavailable)
            .unwrap();
        workflow.apply_internal_event(Event::CloudRestored).unwrap();
        assert_eq!(
            workflow.complete(MockRole::Lead, old, 2),
            Err(WorkflowError::NoPendingRequest)
        );
        assert_eq!(
            workflow.begin(MockRole::Lead, protected, 2),
            Err(WorkflowError::Policy(Denial::StaleLease))
        );
        let new_lease = workflow.activate(MockRole::Owner, 1).unwrap();
        let new = MockRequest {
            lease: new_lease,
            ..protected
        };
        assert_eq!(
            workflow.begin(MockRole::Lead, new, 2),
            Err(WorkflowError::Policy(Denial::MissingExactApproval))
        );
    }
}
