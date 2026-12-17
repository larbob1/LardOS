//! Candidate synchronization contracts. Values are not authorization.
//! No network, filesystem, process or database effects are implemented here.

pub const VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    InvalidIdentity,
    InvalidRevision,
    InvalidBranch,
    UnsupportedVersion,
    Expired,
    StaleScope,
    Unauthorized,
    LiveDisabled,
    DirtyWorktree,
    Diverged,
    Cancelled,
    Timeout,
    ResourceLimit,
    ReconciliationRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revision {
    Sha1([u8; 20]),
    Sha256([u8; 32]),
}

impl Revision {
    /// Canonical full object ID for registration and index adapters.
    /// Syntax conversion only, not proof of object existence.
    pub fn to_hex(&self) -> Result<String, SyncError> {
        if !valid_revision(self) { return Err(SyncError::InvalidRevision); }
        let bytes: &[u8] = match self {
            Self::Sha1(bytes) => bytes,
            Self::Sha256(bytes) => bytes,
        };
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(bytes.len() * 2);
        for &byte in bytes {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 15) as usize] as char);
        }
        Ok(out)
    }

    pub fn parse(hex: &str) -> Result<Self, SyncError> {
        fn decode<const N: usize>(hex: &str) -> Result<[u8; N], SyncError> {
            let mut bytes = [0; N];
            for (i, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
                let digit = |b| match b {
                    b'0'..=b'9' => Ok(b - b'0'),
                    b'a'..=b'f' => Ok(b - b'a' + 10),
                    b'A'..=b'F' => Ok(b - b'A' + 10),
                    _ => Err(SyncError::InvalidRevision),
                };
                bytes[i] = digit(pair[0])? * 16 + digit(pair[1])?;
            }
            if bytes.iter().all(|b| *b == 0) {
                return Err(SyncError::InvalidRevision);
            }
            Ok(bytes)
        }
        match hex.len() {
            40 => Ok(Self::Sha1(decode(hex)?)),
            64 => Ok(Self::Sha256(decode(hex)?)),
            _ => Err(SyncError::InvalidRevision),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch(String);

impl Branch {
    /// Conservative branch subset, not an arbitrary Git refspec.
    pub fn parse(name: &str) -> Result<Self, SyncError> {
        if name.is_empty() || name.len() > 200 || name == "HEAD"
            || name.contains("..") || name.ends_with('.')
            || name.split('/').any(|p| p.is_empty() || p.starts_with('.')
                || p.starts_with('-') || p.ends_with(".lock"))
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
        {
            return Err(SyncError::InvalidBranch);
        }
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub project: u64,
    pub repository: u64,
    pub lease_generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Fetch { remote_id: u64 },
    UpdateLocal { branch: Branch, expected: Revision, target: Revision },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub version: u16,
    pub id: u64,
    pub scope: Scope,
    pub expires_at: u64,
    pub operation: Operation,
}

impl Request {
    /// Structural and scope checks only. Never grants execution authority.
    pub fn validate(&self, active: Scope, now: u64) -> Result<(), SyncError> {
        if self.version != VERSION { return Err(SyncError::UnsupportedVersion); }
        if [self.id, self.scope.project, self.scope.repository, self.scope.lease_generation]
            .contains(&0) { return Err(SyncError::InvalidIdentity); }
        if self.scope != active { return Err(SyncError::StaleScope); }
        if now >= self.expires_at { return Err(SyncError::Expired); }
        match &self.operation {
            Operation::Fetch { remote_id: 0 } => Err(SyncError::InvalidIdentity),
            Operation::UpdateLocal { expected, target, .. }
                if std::mem::discriminant(expected) != std::mem::discriminant(target)
                    || !valid_revision(expected) || !valid_revision(target) =>
                Err(SyncError::InvalidRevision),
            _ => Ok(()),
        }
    }
}

fn valid_revision(revision: &Revision) -> bool {
    match revision {
        Revision::Sha1(bytes) => bytes.iter().any(|b| *b != 0),
        Revision::Sha256(bytes) => bytes.iter().any(|b| *b != 0),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effects { Absent, Known, Uncertain }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    AwaitingAuthorization,
    Running,
    Completed,
    Failed(SyncError),
    Cancelled,
    NeedsReconciliation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub request_id: u64,
    pub scope: Scope,
    pub status: Status,
    pub effects: Effects,
}

/// Current candidate cannot execute any live operation.
pub fn reject_live(request: &Request, active: Scope, now: u64) -> Report {
    let error = request.validate(active, now).err().unwrap_or(SyncError::LiveDisabled);
    Report {
        request_id: request.id,
        scope: request.scope,
        status: Status::Failed(error),
        effects: Effects::Absent,
    }
}


/// Bounded synthetic remote snapshot. No Git subprocess or network access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureRef {
    pub branch: Branch,
    pub revision: Revision,
}

pub const MAX_FIXTURE_REFS: usize = 128;


 /// Pollable synthetic metadata; never a durable index publication token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeState {
    pub scope: Scope,
    pub generation: u64,
    pub local: Option<FixtureRef>,
    pub usable: bool,
    pub remote_fetched: bool,
}

impl KnowledgeState {
    /// A consumer must match scope, generation and exact immutable revision.
    pub fn matches(&self, scope: Scope, generation: u64, revision: Revision) -> bool {
        self.usable && self.scope == scope && self.generation == generation
            && self.local.as_ref().is_some_and(|r| r.revision == revision)
    }
}

/// Inert recovery payload for the shared application store. Never an approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryRecord {
    request: Request,
}

impl RecoveryRecord {
    pub fn from_interrupted(request: &Request) -> Result<Self, SyncError> {
        request.validate(request.scope, 0)?;
        match &request.operation {
            Operation::UpdateLocal { branch, expected, target }
                if branch.as_str().starts_with("feature/") && expected != target =>
                Ok(Self { request: request.clone() }),
            _ => Err(SyncError::Unauthorized),
        }
    }

    pub fn request(&self) -> &Request { &self.request }

    /// Classifies synthetic evidence only. Does not clear a durable incident.
    pub fn classify(&self, observed: &FixtureRef, dirty: bool) -> Result<Status, SyncError> {
        if dirty { return Err(SyncError::DirtyWorktree); }
        match &self.request.operation {
            Operation::UpdateLocal { branch, expected, target } if branch == &observed.branch => {
                if observed.revision == *expected { Ok(Status::Cancelled) }
                else if observed.revision == *target { Ok(Status::Completed) }
                else { Err(SyncError::ReconciliationRequired) }
            }
            _ => Err(SyncError::ReconciliationRequired),
        }
    }
}

pub(crate) struct FixtureFetch {
    scope: Scope,
    remote_id: u64,
    remote: Vec<FixtureRef>,
    fetched: Vec<FixtureRef>,
    last_id: u64,
    local: Option<FixtureRef>,
    dirty: bool,
    fast_forward: Option<(Revision, Revision)>,
    approval: Option<Request>,
    uncertain: Option<Request>,
    has_fetch: bool,
    knowledge_generation: u64,
}

impl FixtureFetch {
    pub(crate) fn new(scope: Scope, remote_id: u64, remote: Vec<FixtureRef>)
        -> Result<Self, SyncError>
    {
        if remote_id == 0 || scope.repository == 0 || scope.lease_generation == 0
            || scope.project_id().is_err() {
            return Err(SyncError::InvalidIdentity);
        }
        if remote.len() > MAX_FIXTURE_REFS {
            return Err(SyncError::ResourceLimit);
        }
        for (i, entry) in remote.iter().enumerate() {
            if !valid_revision(&entry.revision)
                || remote[..i].iter().any(|other| other.branch == entry.branch)
                || remote.first().is_some_and(|first|
                    std::mem::discriminant(&first.revision) != std::mem::discriminant(&entry.revision))
            {
                return Err(SyncError::InvalidRevision);
            }
        }
        Ok(Self { scope, remote_id, remote, fetched: Vec::new(), last_id: 0, local: None, dirty: true, fast_forward: None, approval: None, uncertain: None, has_fetch: false, knowledge_generation: 0 })
    }

    fn bump_knowledge(&mut self) -> Result<(), SyncError> {
        self.knowledge_generation = self.knowledge_generation.checked_add(1)
            .ok_or(SyncError::ResourceLimit)?;
        Ok(())
    }

    pub(crate) fn knowledge_state(&self) -> KnowledgeState {
        KnowledgeState {
            scope: self.scope,
            generation: self.knowledge_generation,
            local: if self.uncertain.is_none() && !self.dirty { self.local.clone() } else { None },
            usable: self.local.is_some() && !self.dirty && self.uncertain.is_none(),
            remote_fetched: self.has_fetch && self.uncertain.is_none(),
        }
    }

    pub(crate) fn scope(&self) -> Scope { self.scope }

    pub(crate) fn fetch(&mut self, request: &Request, now: u64) -> Report {
        let result = request.validate(self.scope, now).and_then(|()| {
            if self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
            if request.id <= self.last_id {
                return Err(SyncError::InvalidIdentity);
            }
            match &request.operation {
                Operation::Fetch { remote_id } if *remote_id == self.remote_id => Ok(()),
                _ => Err(SyncError::Unauthorized),
            }
        });
        let (status, effects) = match result {
            Ok(()) => {
                self.last_id = request.id;
                self.approval = None;
                self.fetched = self.remote.clone();
                self.has_fetch = true;
                (Status::Completed, Effects::Known)
            }
            Err(error) => (Status::Failed(error), Effects::Absent),
        };
        Report { request_id: request.id, scope: request.scope, status, effects }
    }


    /// Synthetic owner evidence only; never accepted as real Git ancestry.
    pub(crate) fn seed_local(&mut self, local: FixtureRef, dirty: bool,
        fast_forward: Option<(Revision, Revision)>) -> Result<(), SyncError> {
        if self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
        if !valid_revision(&local.revision) || self.remote.first().is_some_and(|r|
            std::mem::discriminant(&r.revision) != std::mem::discriminant(&local.revision)) {
            return Err(SyncError::InvalidRevision);
        }
        if let Some((from, to)) = fast_forward {
            if from != local.revision || !valid_revision(&to)
                || std::mem::discriminant(&from) != std::mem::discriminant(&to)
                || from == to {
                return Err(SyncError::InvalidRevision);
            }
        }
        self.bump_knowledge()?;
        self.local = Some(local);
        self.dirty = dirty;
        self.fast_forward = fast_forward;
        self.approval = None;
        Ok(())
    }

    fn check_update(&self, request: &Request, now: u64) -> Result<(), SyncError> {
        request.validate(self.scope, now)?;
        if self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
        if request.id <= self.last_id || !self.has_fetch {
            return Err(SyncError::InvalidIdentity);
        }
        let Operation::UpdateLocal { branch, expected, target } = &request.operation else {
            return Err(SyncError::Unauthorized);
        };
        // Explicit synthetic allowlist; actual protected refs need controller policy.
        if !branch.as_str().starts_with("feature/") {
            return Err(SyncError::Unauthorized);
        }
        if self.dirty { return Err(SyncError::DirtyWorktree); }
        let local = self.local.as_ref().ok_or(SyncError::ReconciliationRequired)?;
        if &local.branch != branch || local.revision != *expected {
            return Err(SyncError::ReconciliationRequired);
        }
        if !self.fetched.iter().any(|r| &r.branch == branch && r.revision == *target) {
            return Err(SyncError::ReconciliationRequired);
        }
        if self.fast_forward != Some((*expected, *target)) {
            return Err(SyncError::ReconciliationRequired);
        }
        Ok(())
    }

    pub(crate) fn approve_update(&mut self, request: &Request, now: u64) -> Result<(), SyncError> {
        self.check_update(request, now)?;
        self.approval = Some(request.clone());
        Ok(())
    }

    /// Validate an exact approval without consuming it or changing fixture state.
    /// The controller can persist intent before invoking the synthetic update.
    pub(crate) fn prepare_recovery(&self, request: &Request, now: u64)
        -> Result<RecoveryRecord, SyncError>
    {
        self.check_update(request, now)?;
        if self.approval.as_ref() != Some(request) {
            return Err(SyncError::Unauthorized);
        }
        RecoveryRecord::from_interrupted(request)
    }

    pub(crate) fn update(&mut self, request: &Request, now: u64) -> Report {
        let result = self.check_update(request, now).and_then(|()| {
            if self.approval.as_ref() != Some(request) { return Err(SyncError::Unauthorized); }
            let Operation::UpdateLocal { target, .. } = &request.operation else {
                return Err(SyncError::Unauthorized);
            };
            self.bump_knowledge()?;
            let local = self.local.as_mut().ok_or(SyncError::ReconciliationRequired)?;
            local.revision = *target;
            self.last_id = request.id;
            self.approval = None;
            self.fast_forward = None;
            Ok(())
        });
        let (status, effects) = match result {
            Ok(()) => (Status::Completed, Effects::Known),
            Err(error) => (Status::Failed(error), Effects::Absent),
        };
        Report { request_id: request.id, scope: request.scope, status, effects }
    }


    /// Simulate interruption after admission but before a known outcome.
    pub(crate) fn interrupt_update(&mut self, request: &Request, now: u64)
        -> Result<Report, SyncError>
    {
        self.check_update(request, now)?;
        if self.approval.as_ref() != Some(request) {
            return Err(SyncError::Unauthorized);
        }
        self.bump_knowledge()?;
        self.last_id = request.id;
        self.approval = None;
        self.fast_forward = None;
        self.uncertain = Some(request.clone());
        Ok(Report { request_id: request.id, scope: request.scope,
            status: Status::NeedsReconciliation, effects: Effects::Uncertain })
    }

    pub(crate) fn needs_reconciliation(&self) -> bool { self.uncertain.is_some() }

    pub(crate) fn recovery_record(&self) -> Result<Option<RecoveryRecord>, SyncError> {
        self.uncertain.as_ref().map(RecoveryRecord::from_interrupted).transpose()
    }

    /// Owner supplies a synthetic observation; only exact old/new clean states
    /// resolve the interruption. Never retries or writes a real repository.
    pub(crate) fn reconcile(&mut self, observed: FixtureRef, dirty: bool)
        -> Result<Report, SyncError>
    {
        let request = self.uncertain.as_ref().ok_or(SyncError::Unauthorized)?;
        let Operation::UpdateLocal { branch, expected, target } = &request.operation else {
            return Err(SyncError::ReconciliationRequired);
        };
        if dirty { return Err(SyncError::DirtyWorktree); }
        if &observed.branch != branch || (observed.revision != *expected && observed.revision != *target) {
            return Err(SyncError::ReconciliationRequired);
        }
        let completed = observed.revision == *target;
        let report = Report { request_id: request.id, scope: request.scope,
            status: if completed { Status::Completed } else { Status::Cancelled },
            effects: if completed { Effects::Known } else { Effects::Absent } };
        self.bump_knowledge()?;
        self.local = Some(observed);
        self.dirty = false;
        self.uncertain = None;
        self.fetched.clear();
        self.fast_forward = None;
        // A new successful fetch is required; preserve replay watermark.
        self.has_fetch = false;
        Ok(report)
    }

    pub(crate) fn local(&self) -> Result<Option<&FixtureRef>, SyncError> {
        if self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
        Ok(self.local.as_ref())
    }

    pub(crate) fn fetched(&self) -> Result<&[FixtureRef], SyncError> {
        if !self.has_fetch || self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
        Ok(&self.fetched)
    }

    pub(crate) fn compare(&self, local: &[FixtureRef]) -> Result<Vec<BranchComparison>, SyncError> {
        if !self.has_fetch || self.uncertain.is_some() { return Err(SyncError::ReconciliationRequired); }
        compare_fixture_refs(local, &self.fetched)
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchRelation {
    Unchanged,
    RemoteOnly,
    LocalOnly,
    ChangedUnknownAncestry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchComparison {
    pub branch: Branch,
    pub local: Option<Revision>,
    pub remote: Option<Revision>,
    pub relation: BranchRelation,
}

/// Compare complete synthetic snapshots, never infer ancestry from unequal IDs.
pub fn compare_fixture_refs(local: &[FixtureRef], remote: &[FixtureRef])
    -> Result<Vec<BranchComparison>, SyncError>
{
    let mut format = None;
    for refs in [local, remote] {
        if refs.len() > MAX_FIXTURE_REFS {
            return Err(SyncError::ResourceLimit);
        }
        for (i, entry) in refs.iter().enumerate() {
            let kind = std::mem::discriminant(&entry.revision);
            if !valid_revision(&entry.revision)
                || format.is_some_and(|previous| previous != kind)
                || refs[..i].iter().any(|other| other.branch == entry.branch)
            {
                return Err(SyncError::InvalidRevision);
            }
            format = Some(kind);
        }
    }
    let mut result = Vec::with_capacity(local.len() + remote.len());
    for entry in local {
        let other = remote.iter().find(|r| r.branch == entry.branch).map(|r| r.revision);
        let relation = match other {
            None => BranchRelation::LocalOnly,
            Some(revision) if revision == entry.revision => BranchRelation::Unchanged,
            Some(_) => BranchRelation::ChangedUnknownAncestry,
        };
        result.push(BranchComparison {
            branch: entry.branch.clone(), local: Some(entry.revision), remote: other, relation,
        });
    }
    for entry in remote {
        if !local.iter().any(|r| r.branch == entry.branch) {
            result.push(BranchComparison {
                branch: entry.branch.clone(), local: None, remote: Some(entry.revision),
                relation: BranchRelation::RemoteOnly,
            });
        }
    }
    result.sort_by(|a, b| a.branch.as_str().cmp(b.branch.as_str()));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revision_formats_and_branch_subset() {
        assert!(matches!(Revision::parse(&"a".repeat(40)), Ok(Revision::Sha1(_))));
        assert!(matches!(Revision::parse(&"b".repeat(64)), Ok(Revision::Sha256(_))));
        assert!(Revision::parse(&"0".repeat(40)).is_err());
        assert!(Revision::parse(&"z".repeat(64)).is_err());
        for name in ["HEAD", "-bad", "a/../b", "a.lock", "a//b", "a:b", "a*"] {
            assert!(Branch::parse(name).is_err());
        }
        assert!(Branch::parse("feature/repo-sync").is_ok());
    }

    #[test]
    fn live_denial_and_stale_scope() {
        let scope = Scope { project: 1, repository: 2, lease_generation: 3 };
        let request = Request { version: VERSION, id: 1, scope, expires_at: 10,
            operation: Operation::Fetch { remote_id: 1 } };
        assert_eq!(reject_live(&request, scope, 9).status, Status::Failed(SyncError::LiveDisabled));
        assert_eq!(reject_live(&request, scope, 10).status, Status::Failed(SyncError::Expired));
        let stale = Scope { lease_generation: 4, ..scope };
        assert_eq!(reject_live(&request, stale, 9).status, Status::Failed(SyncError::StaleScope));
        assert_eq!(reject_live(&request, scope, 9).effects, Effects::Absent);
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    fn setup() -> (FixtureFetch, Request, Request, FixtureRef, FixtureRef) {
        let scope = Scope { project: 1, repository: 2, lease_generation: 3 };
        let branch = Branch::parse("feature/example").unwrap();
        let old = FixtureRef { branch: branch.clone(), revision: Revision::Sha1([1; 20]) };
        let new = FixtureRef { branch: branch.clone(), revision: Revision::Sha1([2; 20]) };
        let mut fixture = FixtureFetch::new(scope, 1, vec![new.clone()]).unwrap();
        let fetch = Request { version: VERSION, id: 1, scope, expires_at: 100,
            operation: Operation::Fetch { remote_id: 1 } };
        let update = Request { id: 2, operation: Operation::UpdateLocal {
            branch, expected: old.revision, target: new.revision }, ..fetch.clone() };
        fixture.seed_local(old.clone(), false, Some((old.revision, new.revision))).unwrap();
        (fixture, fetch, update, old, new)
    }

    #[test]
    fn update_requires_exact_approval_and_invalidates_knowledge() {
        let (mut f, fetch, update, old, new) = setup();
        assert!(f.fetched().is_err());
        assert_eq!(f.fetch(&fetch, 1).status, Status::Completed);
        let state = f.knowledge_state();
        assert_eq!(f.update(&update, 2).status, Status::Failed(SyncError::Unauthorized));
        f.approve_update(&update, 2).unwrap();
        let changed = Request { expires_at: 99, ..update.clone() };
        assert!(f.prepare_recovery(&changed, 2).is_err());
        assert_eq!(f.prepare_recovery(&update, 2).unwrap().request(), &update);
        assert_eq!(f.update(&changed, 2).status, Status::Failed(SyncError::Unauthorized));
        assert_eq!(f.update(&update, 2).status, Status::Completed);
        assert_eq!(f.local().unwrap(), Some(&new));
        assert!(!f.knowledge_state().matches(state.scope, state.generation, old.revision));
        assert_ne!(f.update(&update, 3).status, Status::Completed);
    }

    #[test]
    fn interruption_blocks_reads_and_requires_fresh_fetch() {
        let (mut f, fetch, update, old, new) = setup();
        f.fetch(&fetch, 1);
        f.approve_update(&update, 2).unwrap();
        assert_eq!(f.interrupt_update(&update, 2).unwrap().effects, Effects::Uncertain);
        let record = f.recovery_record().unwrap().unwrap();
        assert_eq!(record.classify(&old, false), Ok(Status::Cancelled));
        assert_eq!(record.classify(&new, false), Ok(Status::Completed));
        assert_eq!(record.classify(&new, true), Err(SyncError::DirtyWorktree));
        assert!(f.local().is_err());
        assert!(f.fetched().is_err());
        assert!(!f.knowledge_state().usable);
        assert!(f.knowledge_state().local.is_none());
        assert!(f.reconcile(new.clone(), true).is_err());
        assert!(f.seed_local(old.clone(), false, None).is_err());
        assert_eq!(f.reconcile(old, false).unwrap().status, Status::Cancelled);
        assert!(f.fetched().is_err());
        assert_ne!(f.fetch(&fetch, 3).status, Status::Completed);
        let fresh = Request { id: 3, ..fetch };
        assert_eq!(f.fetch(&fresh, 3).status, Status::Completed);
    }

    #[test]
    fn dirty_state_and_unknown_ancestry_are_denied() {
        let (mut f, fetch, update, old, _) = setup();
        f.fetch(&fetch, 1);
        f.seed_local(old.clone(), true, None).unwrap();
        assert_eq!(f.approve_update(&update, 2), Err(SyncError::DirtyWorktree));
        f.seed_local(old, false, None).unwrap();
        assert_eq!(f.approve_update(&update, 2), Err(SyncError::ReconciliationRequired));
    }
}

impl Scope {
    /// Convert the fixture project identifier to the shared SQLite ID domain.
    pub fn project_id(&self) -> Result<i64, SyncError> {
        if self.project == 0 { return Err(SyncError::InvalidIdentity); }
        i64::try_from(self.project).map_err(|_| SyncError::InvalidIdentity)
    }
}

#[cfg(test)]
mod adapter_tests {
    use super::*;
    #[test]
    fn canonical_revision_roundtrip() {
        for input in ["ab".repeat(20), "cd".repeat(32)] {
            assert_eq!(Revision::parse(&input).unwrap().to_hex().unwrap(), input);
        }
        assert!(Revision::Sha1([0; 20]).to_hex().is_err());
        assert_eq!(Revision::parse(&"AB".repeat(20)).unwrap().to_hex().unwrap(), "ab".repeat(20));
    }
    #[test]
    fn project_id_conversion_rejects_invalid_range() {
        let scope = Scope { project: 1, repository: 2, lease_generation: 3 };
        assert_eq!(scope.project_id(), Ok(1));
        assert!((Scope { project: 0, ..scope }).project_id().is_err());
        assert!((Scope { project: u64::MAX, ..scope }).project_id().is_err());
    }
}
