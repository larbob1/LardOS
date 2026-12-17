//! Inert remote Git intent validation. No network, credentials or process execution.
use crate::{authorization::ProjectLease, lifecycle::Mode, repository_permissions::Evidence};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteOperation { Acquire, Fetch, PushCandidate }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteIntent {
    pub request_id: u64,
    pub lease: ProjectLease,
    pub stop_generation: u64,
    pub operation: RemoteOperation,
    pub owner: String,
    pub repository: String,
    pub revision: Option<String>,
    pub candidate_branch: Option<String>,
    pub expires_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteDenial {
    Inactive, Stale, InvalidTarget, InvalidRevision, InvalidBranch,
    MissingEvidence, MissingExactApproval, LiveDisabled,
}

fn component(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s != "." && s != ".."
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

impl RemoteIntent {
    /// Fixed HTTPS origin; no arbitrary URL, userinfo, port or protocol.
    pub fn canonical_target(&self) -> Result<String, RemoteDenial> {
        if !component(&self.owner) || !component(&self.repository)
            || self.repository.to_ascii_lowercase().ends_with(".git") {
            return Err(RemoteDenial::InvalidTarget);
        }
        Ok(format!("https://github.com/{}/{}.git", self.owner, self.repository))
    }

    pub fn validate(&self) -> Result<(), RemoteDenial> {
        self.canonical_target()?;
        if let Some(revision) = &self.revision {
            if !matches!(revision.len(), 40 | 64) || !revision.bytes().all(|b| b.is_ascii_hexdigit())
                || revision.bytes().all(|b| b == b'0') {
                return Err(RemoteDenial::InvalidRevision);
            }
        }
        match self.operation {
            RemoteOperation::Acquire | RemoteOperation::Fetch => {
                if self.candidate_branch.is_some() { return Err(RemoteDenial::InvalidBranch); }
            }
            RemoteOperation::PushCandidate => {
                if self.revision.is_none() { return Err(RemoteDenial::InvalidRevision); }
                let suffix = self.candidate_branch.as_deref()
                    .and_then(|b| b.strip_prefix("lardos/candidate/"))
                    .ok_or(RemoteDenial::InvalidBranch)?;
                if !component(suffix) || suffix.contains("..") || suffix.ends_with('.')
                    || suffix.to_ascii_lowercase().ends_with(".lock") {
                    return Err(RemoteDenial::InvalidBranch);
                }
            }
        }
        Ok(())
    }
}

/// Controller-owned observations, never accepted from model output.
pub struct RemoteContext<'a> {
    pub mode: Mode,
    pub active_lease: ProjectLease,
    pub stop_generation: u64,
    pub now: u64,
    pub last_request_id: u64,
    pub storage: Evidence,
    pub isolation: Evidence,
    pub adapter: Evidence,
    pub no_additional_cost: Evidence,
    pub exact_owner_approval: Option<&'a RemoteIntent>,
}

/// Diagnostic candidate policy only. Even fully matching requests cannot
/// enable live execution. Future dispatch must consume durable approval and
/// independently verify remote identity, effects, transport and credentials.
pub fn check_remote_intent(intent: &RemoteIntent, ctx: &RemoteContext<'_>) -> Result<(), RemoteDenial> {
    if ctx.mode != Mode::Operational { return Err(RemoteDenial::Inactive); }
    if intent.lease != ctx.active_lease || intent.stop_generation != ctx.stop_generation
        || intent.request_id == 0 || intent.request_id <= ctx.last_request_id
        || ctx.now >= intent.expires_at {
        return Err(RemoteDenial::Stale);
    }
    intent.validate()?;
    if [ctx.storage, ctx.isolation, ctx.adapter, ctx.no_additional_cost]
        .iter().any(|e| *e != Evidence::Verified) {
        return Err(RemoteDenial::MissingEvidence);
    }
    if ctx.exact_owner_approval != Some(intent) { return Err(RemoteDenial::MissingExactApproval); }
    Err(RemoteDenial::LiveDisabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authorization::{MockPolicy, MockRole};
    #[test]
    fn full_revision_formats_are_validated_without_enabling_dispatch() {
        let lease = MockPolicy::default().activate(MockRole::Owner, 1).unwrap();
        let mut intent = RemoteIntent {
            request_id: 1, lease, stop_generation: 1,
            operation: RemoteOperation::Fetch, owner: "example".into(),
            repository: "fixture".into(), revision: None,
            candidate_branch: None, expires_at: 10,
        };
        for len in [40, 64] {
            intent.revision = Some("a".repeat(len));
            assert_eq!(intent.validate(), Ok(()));
            intent.revision = Some("0".repeat(len));
            assert_eq!(intent.validate(), Err(RemoteDenial::InvalidRevision));
        }
        for len in [0, 39, 41, 63, 65] {
            intent.revision = Some("a".repeat(len));
            assert_eq!(intent.validate(), Err(RemoteDenial::InvalidRevision));
        }
        intent.revision = Some("g".repeat(64));
        assert_eq!(intent.validate(), Err(RemoteDenial::InvalidRevision));
    }

    #[test]
    fn exact_approval_never_enables_live_network() {
        let lease = MockPolicy::default().activate(MockRole::Owner, 1).unwrap();
        let intent = RemoteIntent { request_id: 1, lease, stop_generation: 1,
            operation: RemoteOperation::Acquire, owner: "example".into(),
            repository: "fixture".into(), revision: None, candidate_branch: None, expires_at: 10 };
        let mut ctx = RemoteContext { mode: Mode::Operational, active_lease: lease,
            stop_generation: 1, now: 1, last_request_id: 0, storage: Evidence::Verified,
            isolation: Evidence::Verified, adapter: Evidence::Verified,
            no_additional_cost: Evidence::Verified, exact_owner_approval: Some(&intent) };
        assert_eq!(check_remote_intent(&intent, &ctx), Err(RemoteDenial::LiveDisabled));
        let mut changed = intent.clone();
        changed.repository = "other".into();
        assert_eq!(check_remote_intent(&changed, &ctx), Err(RemoteDenial::MissingExactApproval));
        changed.owner = "example@other".into();
        assert_eq!(changed.validate(), Err(RemoteDenial::InvalidTarget));
        // An exact approval cannot be reused after the request watermark advances.
        ctx.last_request_id = intent.request_id;
        assert_eq!(check_remote_intent(&intent, &ctx), Err(RemoteDenial::Stale));
        ctx.last_request_id = 0;
        ctx.stop_generation += 1;
        assert_eq!(check_remote_intent(&intent, &ctx), Err(RemoteDenial::Stale));
        ctx.stop_generation = intent.stop_generation;
        for target in ["../fixture", "fixture.git", "fixture?x", "fixture#x", "fixture\\other"] {
            let mut invalid = intent.clone();
            invalid.repository = target.into();
            assert_eq!(invalid.validate(), Err(RemoteDenial::InvalidTarget));
        }
        ctx.no_additional_cost = Evidence::Unknown;
        assert_eq!(check_remote_intent(&intent, &ctx), Err(RemoteDenial::MissingEvidence));
        ctx.now = 10;
        assert_eq!(check_remote_intent(&intent, &ctx), Err(RemoteDenial::Stale));
    }
}
