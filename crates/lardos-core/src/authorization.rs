//! Pure authorization model for synthetic tests. No actual effect dispatch.
//! Roles and time are trusted test inputs, not authenticated production values.
use crate::lifecycle::Mode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockRole {
    Owner,
    Lead,
    Worker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectLease {
    project: u64,
    session_generation: u64,
    generation: u64,
}

impl ProjectLease {
    pub fn project_id(self) -> u64 {
        self.project
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockOperation {
    Inspect,
    Draft,
    MainMerge,
    Release,
    Install,
    Unknown,
}

impl MockOperation {
    fn requires_approval(self) -> bool {
        matches!(self, Self::MainMerge | Self::Release | Self::Install)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MockRequest {
    pub id: u64,
    pub lease: ProjectLease,
    pub operation: MockOperation,
    pub candidate: Option<[u8; 32]>,
    pub expires_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    WrongRole,
    InvalidProject,
    ProjectAlreadyActive,
    GenerationExhausted,
    StaleLease,
    InactiveMode,
    UnknownOperation,
    InvalidId,
    Replay,
    Expired,
    InvalidCandidate,
    ApprovalNotRequired,
    ApprovalPending,
    MissingExactApproval,
}

/// A bounded single-project model with one exact, one-use approval slot.
/// No persistence, authentication, filesystem access or real permissions.
#[derive(Debug, Default)]
pub struct MockPolicy {
    active: Option<ProjectLease>,
    session_generation: u64,
    generation: u64,
    last_id: u64,
    approval: Option<MockRequest>,
}

impl MockPolicy {
    pub fn activate(&mut self, actor: MockRole, project: u64) -> Result<ProjectLease, Denial> {
        Self::owner_only(actor)?;
        if project == 0 {
            return Err(Denial::InvalidProject);
        }
        if self.active.is_some() {
            return Err(Denial::ProjectAlreadyActive);
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(Denial::GenerationExhausted)?;
        let lease = ProjectLease {
            project,
            session_generation: self.session_generation,
            generation,
        };
        self.generation = generation;
        self.active = Some(lease);
        self.last_id = 0;
        self.approval = None;
        Ok(lease)
    }

    /// Synthetic revocation only; real project switching must first quiesce work.
    pub fn revoke(&mut self, actor: MockRole) -> Result<(), Denial> {
        Self::owner_only(actor)?;
        self.invalidate();
        Ok(())
    }

    /// Trusted synthetic lifecycle invalidation, independent of owner approval.
    pub(crate) fn invalidate(&mut self) {
        self.active = None;
        self.approval = None;
        self.last_id = 0;
    }

    /// Bind subsequent leases to the acknowledged synthetic restart generation.
    pub(crate) fn bind_session(&mut self, generation: u64) {
        self.invalidate();
        self.session_generation = generation;
    }

    pub fn discard_approval(&mut self, actor: MockRole) -> Result<(), Denial> {
        Self::owner_only(actor)?;
        self.approval = None;
        Ok(())
    }

    pub fn approve_mock(
        &mut self,
        actor: MockRole,
        request: MockRequest,
        now: u64,
    ) -> Result<(), Denial> {
        Self::owner_only(actor)?;
        self.validate_request(request, now)?;
        if !request.operation.requires_approval() {
            return Err(Denial::ApprovalNotRequired);
        }
        if self.approval.is_some() {
            return Err(Denial::ApprovalPending);
        }
        self.approval = Some(request);
        Ok(())
    }

    /// Accept a synthetic request only. This performs no external operation.
    /// Mode and clock are supplied by the trusted test harness.
    pub fn authorize_mock(
        &mut self,
        actor: MockRole,
        mode: Mode,
        request: MockRequest,
        now: u64,
    ) -> Result<(), Denial> {
        if actor != MockRole::Lead {
            return Err(Denial::WrongRole);
        }
        if mode != Mode::Operational {
            return Err(Denial::InactiveMode);
        }
        self.validate_request(request, now)?;
        if request.operation.requires_approval() {
            if self.approval != Some(request) {
                return Err(Denial::MissingExactApproval);
            }
            self.approval = None;
        }
        self.last_id = request.id;
        // A newer admitted request makes an older pending approval stale.
        if self
            .approval
            .is_some_and(|approval| approval.id <= self.last_id)
        {
            self.approval = None;
        }
        Ok(())
    }

    fn owner_only(actor: MockRole) -> Result<(), Denial> {
        if actor == MockRole::Owner {
            Ok(())
        } else {
            Err(Denial::WrongRole)
        }
    }

    fn validate_request(&self, request: MockRequest, now: u64) -> Result<(), Denial> {
        if self.active != Some(request.lease) {
            return Err(Denial::StaleLease);
        }
        if request.id == 0 {
            return Err(Denial::InvalidId);
        }
        if request.id <= self.last_id {
            return Err(Denial::Replay);
        }
        if now >= request.expires_at {
            return Err(Denial::Expired);
        }
        if request.operation == MockOperation::Unknown {
            return Err(Denial::UnknownOperation);
        }
        if request.operation.requires_approval() != request.candidate.is_some() {
            return Err(Denial::InvalidCandidate);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (MockPolicy, ProjectLease) {
        let mut policy = MockPolicy::default();
        let lease = policy.activate(MockRole::Owner, 1).unwrap();
        (policy, lease)
    }

    fn request(lease: ProjectLease, id: u64, operation: MockOperation) -> MockRequest {
        MockRequest {
            id,
            lease,
            operation,
            candidate: operation.requires_approval().then_some([1; 32]),
            expires_at: 100,
        }
    }

    fn admit(policy: &mut MockPolicy, request: MockRequest) -> Result<(), Denial> {
        policy.authorize_mock(MockRole::Lead, Mode::Operational, request, 1)
    }

    #[test]
    fn only_owner_can_activate_or_revoke_and_only_one_project_is_active() {
        let (mut policy, lease) = fixture();
        assert_eq!(policy.activate(MockRole::Lead, 2), Err(Denial::WrongRole));
        assert_eq!(
            policy.activate(MockRole::Owner, 2),
            Err(Denial::ProjectAlreadyActive)
        );
        assert_eq!(policy.revoke(MockRole::Worker), Err(Denial::WrongRole));
        assert_eq!(
            admit(&mut policy, request(lease, 1, MockOperation::Inspect)),
            Ok(())
        );
        assert_eq!(policy.revoke(MockRole::Owner), Ok(()));
        assert_eq!(
            admit(&mut policy, request(lease, 2, MockOperation::Inspect)),
            Err(Denial::StaleLease)
        );
        assert_eq!(
            policy.activate(MockRole::Owner, 0),
            Err(Denial::InvalidProject)
        );
    }

    #[test]
    fn reactivation_invalidates_same_project_old_generation_and_approval() {
        let (mut policy, old) = fixture();
        let pending = request(old, 1, MockOperation::MainMerge);
        policy.approve_mock(MockRole::Owner, pending, 1).unwrap();
        policy.revoke(MockRole::Owner).unwrap();
        let new = policy.activate(MockRole::Owner, 1).unwrap();
        assert_ne!(old, new);
        assert_eq!(admit(&mut policy, pending), Err(Denial::StaleLease));
        assert_eq!(
            admit(&mut policy, request(new, 1, MockOperation::MainMerge)),
            Err(Denial::MissingExactApproval)
        );
    }

    #[test]
    fn wrong_project_and_unknown_operation_are_denied() {
        let (mut policy, lease) = fixture();
        let wrong = ProjectLease {
            project: 2,
            ..lease
        };
        assert_eq!(
            admit(&mut policy, request(wrong, 1, MockOperation::Inspect)),
            Err(Denial::StaleLease)
        );
        assert_eq!(
            admit(&mut policy, request(lease, 1, MockOperation::Unknown)),
            Err(Denial::UnknownOperation)
        );
        assert_eq!(
            admit(&mut policy, request(lease, 1, MockOperation::Inspect)),
            Ok(())
        );
    }

    #[test]
    fn workers_cannot_act_and_nonoperational_modes_deny_requests() {
        let (mut policy, lease) = fixture();
        let req = request(lease, 1, MockOperation::Draft);
        assert_eq!(
            policy.authorize_mock(MockRole::Worker, Mode::Operational, req, 1),
            Err(Denial::WrongRole)
        );
        for mode in [
            Mode::Initializing,
            Mode::LimitedMaintenance,
            Mode::Gaming,
            Mode::Paused,
            Mode::EmergencyStopped,
            Mode::SecurityLockdown,
            Mode::Shutdown,
        ] {
            assert_eq!(
                policy.authorize_mock(MockRole::Lead, mode, req, 1),
                Err(Denial::InactiveMode)
            );
        }
        assert_eq!(admit(&mut policy, req), Ok(()));
    }

    #[test]
    fn protected_approval_is_exact_and_one_use() {
        let (mut policy, lease) = fixture();
        let req = request(lease, 1, MockOperation::MainMerge);
        assert_eq!(admit(&mut policy, req), Err(Denial::MissingExactApproval));
        assert_eq!(
            policy.approve_mock(MockRole::Lead, req, 1),
            Err(Denial::WrongRole)
        );
        policy.approve_mock(MockRole::Owner, req, 1).unwrap();
        for changed in [
            MockRequest {
                candidate: Some([2; 32]),
                ..req
            },
            MockRequest {
                operation: MockOperation::Release,
                ..req
            },
            MockRequest {
                operation: MockOperation::Install,
                ..req
            },
            MockRequest { id: 2, ..req },
            MockRequest {
                expires_at: 101,
                ..req
            },
        ] {
            assert_eq!(
                admit(&mut policy, changed),
                Err(Denial::MissingExactApproval)
            );
        }
        assert_eq!(admit(&mut policy, req), Ok(()));
        assert_eq!(admit(&mut policy, req), Err(Denial::Replay));
        assert_eq!(
            admit(&mut policy, request(lease, 2, MockOperation::MainMerge)),
            Err(Denial::MissingExactApproval)
        );
    }

    #[test]
    fn expiry_and_invalid_ids_or_candidates_fail_closed() {
        let (mut policy, lease) = fixture();
        let req = request(lease, 1, MockOperation::Release);
        assert_eq!(
            policy.approve_mock(MockRole::Owner, req, 100),
            Err(Denial::Expired)
        );
        assert_eq!(
            admit(&mut policy, request(lease, 0, MockOperation::Inspect)),
            Err(Denial::InvalidId)
        );
        assert_eq!(
            admit(
                &mut policy,
                MockRequest {
                    candidate: None,
                    ..req
                }
            ),
            Err(Denial::InvalidCandidate)
        );
        policy.approve_mock(MockRole::Owner, req, 1).unwrap();
        assert_eq!(
            policy.authorize_mock(MockRole::Lead, Mode::Operational, req, 100),
            Err(Denial::Expired)
        );
    }

    #[test]
    fn owner_discard_and_newer_request_invalidate_pending_approval() {
        let (mut policy, lease) = fixture();
        let req = request(lease, 1, MockOperation::Install);
        policy.approve_mock(MockRole::Owner, req, 1).unwrap();
        assert_eq!(
            policy.discard_approval(MockRole::Worker),
            Err(Denial::WrongRole)
        );
        policy.discard_approval(MockRole::Owner).unwrap();
        assert_eq!(admit(&mut policy, req), Err(Denial::MissingExactApproval));
        policy.approve_mock(MockRole::Owner, req, 1).unwrap();
        assert_eq!(
            policy.approve_mock(MockRole::Owner, req, 1),
            Err(Denial::ApprovalPending)
        );
        admit(&mut policy, request(lease, 2, MockOperation::Inspect)).unwrap();
        assert_eq!(admit(&mut policy, req), Err(Denial::Replay));
        assert_eq!(
            policy.approve_mock(
                MockRole::Owner,
                request(lease, 3, MockOperation::Install),
                1
            ),
            Ok(())
        );
    }

    #[test]
    fn generation_never_wraps() {
        let mut policy = MockPolicy {
            generation: u64::MAX,
            ..MockPolicy::default()
        };
        assert_eq!(
            policy.activate(MockRole::Owner, 1),
            Err(Denial::GenerationExhausted)
        );
        assert!(policy.active.is_none());
    }
}
