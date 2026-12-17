//! Repository permission vocabulary and pure candidate policy.
//! Not authentication, a dispatch permit, or production security acceptance.
use crate::lifecycle::Mode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryOperation {
    Acquire,
    Register,
    List,
    Read,
    Search,
    History,
    Index,
    RetrieveIndex,
    WriteCandidate,
    Fetch,
    PushCandidate,
    MergeMain,
    Release,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    PortableStorage,
    RepositoryRead,
    IndexRead,
    IndexWrite,
    CandidateWrite,
    ControlledNetwork,
    ProtectedAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Unknown,
    Unavailable,
    Verified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    CandidateOnly,
    RequiresExactApproval,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirements {
    pub capabilities: &'static [Capability],
    pub disposition: Disposition,
}

impl RepositoryOperation {
    pub const fn requirements(self) -> Requirements {
        use Capability::*;
        use Disposition::*;
        use RepositoryOperation::*;
        let (capabilities, disposition): (&'static [Capability], Disposition) = match self {
            Acquire => (&[PortableStorage, ControlledNetwork], Disabled),
            Register => (&[PortableStorage], RequiresExactApproval),
            List | Read | Search | History => (&[PortableStorage, RepositoryRead], CandidateOnly),
            Index => (&[PortableStorage, RepositoryRead, IndexWrite], CandidateOnly),
            RetrieveIndex => (&[PortableStorage, IndexRead], CandidateOnly),
            WriteCandidate => (&[PortableStorage, CandidateWrite], RequiresExactApproval),
            Fetch | PushCandidate => (&[PortableStorage, ControlledNetwork], Disabled),
            MergeMain | Release => (&[ProtectedAction, ControlledNetwork], Disabled),
            Unknown => (&[], Disabled),
        };
        Requirements { capabilities, disposition }
    }
}

/// Trusted controller observations only. Never deserialize from model output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityEvidence {
    pub portable_storage: Evidence,
    pub repository_read: Evidence,
    pub index_read: Evidence,
    pub index_write: Evidence,
    pub candidate_write: Evidence,
    pub controlled_network: Evidence,
    pub protected_action: Evidence,
}

impl Default for CapabilityEvidence {
    fn default() -> Self {
        Self {
            portable_storage: Evidence::Unknown,
            repository_read: Evidence::Unknown,
            index_read: Evidence::Unknown,
            index_write: Evidence::Unknown,
            candidate_write: Evidence::Unknown,
            controlled_network: Evidence::Unknown,
            protected_action: Evidence::Unknown,
        }
    }
}

impl CapabilityEvidence {
    pub const fn get(&self, capability: Capability) -> Evidence {
        match capability {
            Capability::PortableStorage => self.portable_storage,
            Capability::RepositoryRead => self.repository_read,
            Capability::IndexRead => self.index_read,
            Capability::IndexWrite => self.index_write,
            Capability::CandidateWrite => self.candidate_write,
            Capability::ControlledNetwork => self.controlled_network,
            Capability::ProtectedAction => self.protected_action,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreflightDenial {
    InactiveMode,
    DisabledOperation,
    MissingCapability(Capability),
    ExactApprovalRequired,
}

/// A successful check only means capability preflight passed.
/// Caller must independently enforce identity, lease, request validation,
/// replay prevention, approval consumption and effect-boundary revalidation.
/// Approval-required operations remain denied until controller integration.
pub fn candidate_preflight(
    mode: Mode,
    operation: RepositoryOperation,
    evidence: &CapabilityEvidence,
) -> Result<(), PreflightDenial> {
    if mode != Mode::Operational {
        return Err(PreflightDenial::InactiveMode);
    }
    let requirements = operation.requirements();
    if requirements.disposition == Disposition::Disabled {
        return Err(PreflightDenial::DisabledOperation);
    }
    for &capability in requirements.capabilities {
        if evidence.get(capability) != Evidence::Verified {
            return Err(PreflightDenial::MissingCapability(capability));
        }
    }
    if requirements.disposition == Disposition::RequiresExactApproval {
        return Err(PreflightDenial::ExactApprovalRequired);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verified() -> CapabilityEvidence {
        CapabilityEvidence {
            portable_storage: Evidence::Verified,
            repository_read: Evidence::Verified,
            index_read: Evidence::Verified,
            index_write: Evidence::Verified,
            candidate_write: Evidence::Verified,
            controlled_network: Evidence::Verified,
            protected_action: Evidence::Verified,
        }
    }

    #[test]
    fn defaults_deny_and_verified_read_passes_preflight_only() {
        assert_eq!(candidate_preflight(Mode::Operational, RepositoryOperation::Read,
            &CapabilityEvidence::default()),
            Err(PreflightDenial::MissingCapability(Capability::PortableStorage)));
        assert_eq!(candidate_preflight(Mode::Operational, RepositoryOperation::Read,
            &verified()), Ok(()));
    }

    #[test]
    fn network_and_unknown_stay_disabled_even_with_verified_evidence() {
        for operation in [RepositoryOperation::Acquire, RepositoryOperation::Fetch,
            RepositoryOperation::PushCandidate, RepositoryOperation::MergeMain,
            RepositoryOperation::Release, RepositoryOperation::Unknown] {
            assert_eq!(candidate_preflight(Mode::Operational, operation, &verified()),
                Err(PreflightDenial::DisabledOperation));
        }
    }

    #[test]
    fn approval_required_and_stopped_operations_deny() {
        for operation in [RepositoryOperation::Register, RepositoryOperation::WriteCandidate] {
            assert_eq!(candidate_preflight(Mode::Operational, operation, &verified()),
                Err(PreflightDenial::ExactApprovalRequired));
        }
        assert_eq!(candidate_preflight(Mode::EmergencyStopped, RepositoryOperation::Read,
            &verified()), Err(PreflightDenial::InactiveMode));
    }

    #[test]
    fn index_write_and_read_are_distinct() {
        let evidence = CapabilityEvidence { index_write: Evidence::Unavailable, ..verified() };
        assert_eq!(candidate_preflight(Mode::Operational, RepositoryOperation::Index, &evidence),
            Err(PreflightDenial::MissingCapability(Capability::IndexWrite)));
        assert_eq!(candidate_preflight(Mode::Operational, RepositoryOperation::RetrieveIndex,
            &evidence), Ok(()));
    }
}
