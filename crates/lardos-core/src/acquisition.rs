//! Pure validation of untrusted acquisition proposals. No authorization or I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcquisitionError {
    InvalidUrl,
    InvalidBranch,
    InvalidRevision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryIdentity {
    owner: String,
    repository: String,
}

impl RepositoryIdentity {
    pub fn parse(url: &str) -> Result<Self, AcquisitionError> {
        let path = url.strip_prefix("https://github.com/")
            .ok_or(AcquisitionError::InvalidUrl)?;
        let (owner, repository) = path.split_once('/')
            .ok_or(AcquisitionError::InvalidUrl)?;
        let repository = repository.strip_suffix(".git").unwrap_or(repository);
        let valid_owner = !owner.is_empty() && owner.len() <= 39
            && owner.as_bytes()[0].is_ascii_alphanumeric()
            && owner.as_bytes()[owner.len()-1].is_ascii_alphanumeric()
            && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !owner.contains("--") && !windows_reserved(owner);
        let valid_repo = !repository.is_empty() && repository.len() <= 100
            && repository != "." && repository != ".."
            && !repository.starts_with('-')
            && !repository.ends_with('.')
            && !windows_reserved(repository)
            && repository.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        if !valid_owner || !valid_repo {
            return Err(AcquisitionError::InvalidUrl);
        }
        Ok(Self { owner: owner.to_ascii_lowercase(), repository: repository.to_ascii_lowercase() })
    }

    pub fn owner(&self) -> &str { &self.owner }
    pub fn repository(&self) -> &str { &self.repository }
    pub fn canonical_url(&self) -> String {
        format!("https://github.com/{}/{}.git", self.owner, self.repository)
    }
}

// Conservative portable path component policy.
fn windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

/// A validated proposal, never an execution permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRequest {
    identity: RepositoryIdentity,
    branch: Option<String>,
}

impl DownloadRequest {
    pub fn new(url: &str, branch: Option<&str>) -> Result<Self, AcquisitionError> {
        let identity = RepositoryIdentity::parse(url)?;
        if let Some(b) = branch {
            if b.is_empty() || b.len() > 255 || b == "HEAD" || b.starts_with('-')
                || b.contains("..") || b.ends_with('.')
                || !b.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'/'))
                || b.split('/').any(|p| p.is_empty() || p.starts_with('.') || p.ends_with(".lock"))
            {
                return Err(AcquisitionError::InvalidBranch);
            }
        }
        Ok(Self { identity, branch: branch.map(str::to_owned) })
    }

    pub fn identity(&self) -> &RepositoryIdentity { &self.identity }
    pub fn branch(&self) -> Option<&str> { self.branch.as_deref() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_identity() {
        let a = RepositoryIdentity::parse("https://github.com/LarBob1/LardOS.git").unwrap();
        let b = RepositoryIdentity::parse("https://github.com/larbob1/lardos").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.canonical_url(), "https://github.com/larbob1/lardos.git");
    }

    #[test]
    fn rejects_untrusted_url_shapes() {
        for url in ["http://github.com/a/b", "https://github.com.evil/a/b",
            "https://github.com/a/b/c", "https://github.com/a/..",
            "https://github.com/a/b?x", "https://github.com/a/b#x",
            "https://github.com/a/%2e", "https://github.com/a/-x",
            "https://github.com@evil/a/b", "https://github.com/a/b\n",
            "file:///tmp/repo", "https://github.com/a/", "https://github.com/a/CON.txt", "https://github.com/NUL/b", "https://github.com/a/b."] {
            assert_eq!(RepositoryIdentity::parse(url), Err(AcquisitionError::InvalidUrl), "{url}");
        }
    }

    #[test]
    fn validates_optional_branch() {
        let url = "https://github.com/a/b";
        assert_eq!(DownloadRequest::new(url, None).unwrap().branch(), None);
        assert_eq!(DownloadRequest::new(url, Some("feature/test")).unwrap().branch(), Some("feature/test"));
        for branch in ["", "HEAD", "-x", "a..b", "a//b", ".hidden", "a.lock",
            "a/b.lock", "a/", "a b", "a@{b", "a~1", "a.", "/a"] {
            assert_eq!(DownloadRequest::new(url, Some(branch)), Err(AcquisitionError::InvalidBranch), "{branch}");
        }
    }
}

/// Inert clone specification. Arguments are data, not permission to spawn Git.
/// Destination is fixed relative to a future controller-owned staging directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClonePlan {
    args: Vec<String>,
}

impl ClonePlan {
    pub(crate) fn from_request(request: &DownloadRequest) -> Self {
        let mut args = ["-c", "protocol.allow=never", "-c", "protocol.https.allow=always",
            "-c", "http.followRedirects=false", "-c", "credential.helper=",
            "clone", "--no-checkout", "--no-recurse-submodules", "--no-local",
            "--template="].iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        if let Some(branch) = request.branch() {
            args.push("--branch".to_owned());
            args.push(branch.to_owned());
        }
        args.extend(["--".to_owned(), request.identity().canonical_url(), "repository".to_owned()]);
        Self { args }
    }

    pub fn arguments(&self) -> &[String] { &self.args }

    /// Live execution remains disabled until the independent security gate exists.
    pub const fn execution_enabled(&self) -> bool { false }
}

#[cfg(test)]
mod clone_plan_tests {
    use super::*;

    #[test]
    fn clone_plan_preserves_full_history_and_defers_checkout() {
        let request = DownloadRequest::new("https://github.com/a/b", Some("feature/test")).unwrap();
        let plan = ClonePlan::from_request(&request);
        let args = plan.arguments();
        assert!(args.iter().any(|a| a == "--no-checkout"));
        assert!(args.iter().any(|a| a == "--no-recurse-submodules"));
        assert!(!args.iter().any(|a| a == "--depth" || a == "--single-branch"));
        assert_eq!(&args[args.len()-3..], &["--", "https://github.com/a/b.git", "repository"]);
        assert!(!plan.execution_enabled());
    }

    #[test]
    fn default_branch_is_not_overridden() {
        let request = DownloadRequest::new("https://github.com/a/b", None).unwrap();
        assert!(!ClonePlan::from_request(&request).arguments().iter().any(|a| a == "--branch"));
    }
}

/// Synthetic reservation only. Paths are relative to a verified portable root.
/// No filesystem observations or persistence are implied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageReservation {
    identity: RepositoryIdentity,
    id: u64,
    session: u64,
    branch: Option<String>,
}

impl StorageReservation {
    pub fn identity(&self) -> &RepositoryIdentity { &self.identity }
    pub fn staging_directory(&self) -> String {
        format!("repositories/staging/{}/{}", self.session, self.id)
    }
    pub fn destination(&self) -> String {
        format!("repositories/local/{}/{}", self.identity.owner(), self.identity.repository())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationError { Duplicate, Busy, Exhausted, Stale, InvalidOutcome }

#[derive(Debug, Default)]
pub(crate) struct ReservationBook {
    next: u64,
    session: u64,
    active: Option<StorageReservation>,
    status: Option<AcquisitionStatus>,
}

impl ReservationBook {
    pub(crate) fn bind_session(&mut self, session: u64) {
        if self.session != session {
            self.invalidate();
            self.session = session;
            self.next = 0;
        }
    }

    pub(crate) fn reserve(&mut self, request: &DownloadRequest,
        existing: &[RepositoryIdentity]) -> Result<StorageReservation, ReservationError> {
        if existing.contains(request.identity()) ||
            self.active.as_ref().is_some_and(|a| a.identity() == request.identity()) {
            return Err(ReservationError::Duplicate);
        }
        if self.active.is_some() { return Err(ReservationError::Busy); }
        self.next = self.next.checked_add(1).ok_or(ReservationError::Exhausted)?;
        let reservation = StorageReservation { identity: request.identity().clone(), id: self.next, session: self.session, branch: request.branch().map(str::to_owned) };
        self.active = Some(reservation.clone());
        self.status = Some(AcquisitionStatus::Reserved);
        Ok(reservation)
    }

    pub(crate) fn invalidate(&mut self) {
        if self.active.take().is_some() {
            self.status = Some(AcquisitionStatus::Interrupted);
        }
    }

    pub(crate) fn status(&self) -> Option<AcquisitionStatus> { self.status }

    pub(crate) fn review_registration(
        &self, reservation: &StorageReservation, observation: AcquisitionObservation,
        location: ProjectStorageLocation,
    ) -> Result<RegistrationCandidate, ReservationError> {
        if self.active.as_ref() != Some(reservation)
            || self.status != Some(AcquisitionStatus::Reserved) {
            return Err(ReservationError::Stale);
        }
        if reservation.identity() != observation.identity()
            || (reservation.branch.is_some() && reservation.branch.as_deref() != observation.branch()) {
            return Err(ReservationError::InvalidOutcome);
        }
        Ok(RegistrationCandidate::new(observation, location))
    }

    pub(crate) fn finish(&mut self, reservation: &StorageReservation,
        outcome: AcquisitionStatus) -> Result<(), ReservationError> {
        if self.active.as_ref() != Some(reservation) {
            return Err(ReservationError::Stale);
        }
        if !matches!(outcome, AcquisitionStatus::Cancelled | AcquisitionStatus::TimedOut | AcquisitionStatus::Failed) {
            return Err(ReservationError::InvalidOutcome);
        }
        self.active = None;
        self.status = Some(outcome);
        Ok(())
    }
}

#[cfg(test)]
mod reservation_tests {
    use super::*;

    #[test]
    fn duplicate_and_concurrent_requests_are_rejected() {
        let a = DownloadRequest::new("https://github.com/A/B.git", None).unwrap();
        let b = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let c = DownloadRequest::new("https://github.com/a/c", None).unwrap();
        let mut book = ReservationBook::default();
        assert_eq!(book.reserve(&a, &[b.identity().clone()]), Err(ReservationError::Duplicate));
        let first = book.reserve(&a, &[]).unwrap();
        assert_eq!(first.destination(), "repositories/local/a/b");
        assert_eq!(book.reserve(&b, &[]), Err(ReservationError::Duplicate));
        assert_eq!(book.reserve(&c, &[]), Err(ReservationError::Busy));
        book.invalidate();
        let second = book.reserve(&c, &[]).unwrap();
        assert_ne!(first.staging_directory(), second.staging_directory());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquisitionDenial { WrongRole, Expired, Pending, Mismatch }

/// Exact, one-use synthetic approval. Not authenticated production authority.
#[derive(Debug, Default)]
pub(crate) struct AcquisitionApproval {
    pending: Option<(DownloadRequest, u64)>,
}

impl AcquisitionApproval {
    pub(crate) fn approve(&mut self, actor: crate::authorization::MockRole,
        request: &DownloadRequest, now: u64, expires: u64) -> Result<(), AcquisitionDenial> {
        if actor != crate::authorization::MockRole::Owner { return Err(AcquisitionDenial::WrongRole); }
        if now >= expires { return Err(AcquisitionDenial::Expired); }
        if self.pending.as_ref().is_some_and(|(_, end)| now < *end) {
            return Err(AcquisitionDenial::Pending);
        }
        self.pending = Some((request.clone(), expires));
        Ok(())
    }

    pub(crate) fn consume(&mut self, actor: crate::authorization::MockRole,
        request: &DownloadRequest, now: u64) -> Result<(), AcquisitionDenial> {
        if actor != crate::authorization::MockRole::Lead { return Err(AcquisitionDenial::WrongRole); }
        match self.pending.as_ref() {
            Some((_, end)) if now >= *end => {
                self.pending = None;
                Err(AcquisitionDenial::Expired)
            }
            Some((approved, _)) if approved == request => {
                self.pending = None;
                Ok(())
            }
            _ => Err(AcquisitionDenial::Mismatch),
        }
    }

    pub(crate) fn invalidate(&mut self) { self.pending = None; }
}

#[cfg(test)]
mod approval_tests {
    use super::*;
    use crate::authorization::MockRole;
    #[test]
    fn approval_is_exact_and_one_use() {
        let a = DownloadRequest::new("https://github.com/a/b", None).unwrap();
        let b = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let mut gate = AcquisitionApproval::default();
        assert_eq!(gate.approve(MockRole::Lead, &a, 1, 5), Err(AcquisitionDenial::WrongRole));
        gate.approve(MockRole::Owner, &a, 1, 5).unwrap();
        assert_eq!(gate.consume(MockRole::Lead, &b, 2), Err(AcquisitionDenial::Mismatch));
        assert_eq!(gate.consume(MockRole::Worker, &a, 2), Err(AcquisitionDenial::WrongRole));
        gate.consume(MockRole::Lead, &a, 2).unwrap();
        assert_eq!(gate.consume(MockRole::Lead, &a, 2), Err(AcquisitionDenial::Mismatch));
        gate.approve(MockRole::Owner, &a, 2, 5).unwrap();
        assert_eq!(gate.consume(MockRole::Lead, &a, 5), Err(AcquisitionDenial::Expired));
    }
}

/// Synthetic lifecycle status; never claims a download actually occurred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquisitionStatus { Reserved, Cancelled, TimedOut, Failed, Interrupted }

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn stale_events_cannot_finish_new_reservation() {
        let request = DownloadRequest::new("https://github.com/a/b", None).unwrap();
        let mut book = ReservationBook::default();
        let first = book.reserve(&request, &[]).unwrap();
        assert_eq!(book.status(), Some(AcquisitionStatus::Reserved));
        book.finish(&first, AcquisitionStatus::TimedOut).unwrap();
        assert_eq!(book.status(), Some(AcquisitionStatus::TimedOut));
        let second = book.reserve(&request, &[]).unwrap();
        assert_eq!(book.finish(&first, AcquisitionStatus::Failed), Err(ReservationError::Stale));
        assert_eq!(book.finish(&second, AcquisitionStatus::Reserved), Err(ReservationError::InvalidOutcome));
        book.invalidate();
        assert_eq!(book.status(), Some(AcquisitionStatus::Interrupted));
        assert_eq!(book.finish(&second, AcquisitionStatus::Cancelled), Err(ReservationError::Stale));
    }
}

/// Inert model proposal, with no authority-bearing fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquisitionProposal {
    request: DownloadRequest,
}

impl AcquisitionProposal {
    pub fn parse(url: &str, branch: Option<&str>) -> Result<Self, AcquisitionError> {
        Ok(Self { request: DownloadRequest::new(url, branch)? })
    }
    pub fn request(&self) -> &DownloadRequest { &self.request }
}

#[cfg(test)]
mod proposal_tests {
    use super::*;
    #[test]
    fn model_proposal_validates_input() {
        assert!(AcquisitionProposal::parse("file:///tmp/repo", None).is_err());
        let p = AcquisitionProposal::parse("https://github.com/a/b", Some("dev")).unwrap();
        assert_eq!(p.request().branch(), Some("dev"));
    }
}

/// Descriptive acquisition observation for registration review.
/// Construction validates syntax only, never completion, provenance or authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquisitionObservation {
    identity: RepositoryIdentity,
    branch: Option<String>,
    revision: String,
}

impl AcquisitionObservation {
    pub fn new(request: &DownloadRequest, resolved_branch: Option<&str>,
        revision: &str) -> Result<Self, AcquisitionError> {
        let resolved = DownloadRequest::new(&request.identity().canonical_url(), resolved_branch)?;
        if request.branch().is_some() && request.branch() != resolved.branch() {
            return Err(AcquisitionError::InvalidBranch);
        }
        if !matches!(revision.len(), 40 | 64)
            || !revision.bytes().all(|b| b.is_ascii_hexdigit())
            || revision.bytes().all(|b| b == b'0') {
            return Err(AcquisitionError::InvalidRevision);
        }
        Ok(Self { identity: request.identity().clone(),
            branch: resolved.branch, revision: revision.to_ascii_lowercase() })
    }

    pub fn identity(&self) -> &RepositoryIdentity { &self.identity }
    pub fn branch(&self) -> Option<&str> { self.branch.as_deref() }
    pub fn revision(&self) -> &str { &self.revision }
}

#[cfg(test)]
mod observation_tests {
    use super::*;
    #[test]
    fn observation_requires_full_revision_and_matching_requested_branch() {
        let request = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let revision = "A".repeat(40);
        let result = AcquisitionObservation::new(&request, Some("dev"), &revision).unwrap();
        assert_eq!(result.revision(), "a".repeat(40));
        assert!(AcquisitionObservation::new(&request, Some("main"), &revision).is_err());
        assert!(AcquisitionObservation::new(&request, None, &revision).is_err());
        assert!(AcquisitionObservation::new(&request, Some("dev"), "abc").is_err());
        assert!(AcquisitionObservation::new(&request, Some("dev"), &"0".repeat(40)).is_err());
        assert!(AcquisitionObservation::new(&request, Some("dev"), &"b".repeat(64)).is_ok());
    }
}

/// Proposed shared numeric project layout. Descriptive only; the controller
/// must allocate the ID and resolve the directory beneath a verified root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectStorageLocation {
    project_id: i64,
}

impl ProjectStorageLocation {
    pub fn new(project_id: i64) -> Option<Self> {
        if project_id <= 0 { return None; }
        Some(Self { project_id })
    }

    pub fn project_id(&self) -> i64 { self.project_id }

    pub fn relative_repository_path(&self) -> String {
        format!("projects/{}/repository", self.project_id)
    }
}

#[cfg(test)]
mod project_storage_tests {
    use super::*;

    #[test]
    fn numeric_layout_rejects_nonpositive_ids() {
        assert_eq!(ProjectStorageLocation::new(0), None);
        assert_eq!(ProjectStorageLocation::new(-1), None);
        let location = ProjectStorageLocation::new(42).unwrap();
        assert_eq!(location.project_id(), 42);
        assert_eq!(location.relative_repository_path(), "projects/42/repository");
    }
}

/// Candidate metadata for registry review, not a completion receipt.
/// The controller must independently verify every field and authorize publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationCandidate {
    observation: AcquisitionObservation,
    location: ProjectStorageLocation,
}

impl RegistrationCandidate {
    pub fn new(observation: AcquisitionObservation, location: ProjectStorageLocation) -> Self {
        Self { observation, location }
    }

    pub fn project_id(&self) -> i64 { self.location.project_id() }
    pub fn name(&self) -> &str { self.observation.identity().repository() }
    pub fn remote_url(&self) -> String { self.observation.identity().canonical_url() }
    pub fn relative_path(&self) -> String { self.location.relative_repository_path() }
    pub fn branch(&self) -> Option<&str> { self.observation.branch() }
    pub fn revision(&self) -> &str { self.observation.revision() }
}

#[cfg(test)]
mod registration_candidate_tests {
    use super::*;

    #[test]
    fn candidate_exposes_normalized_registry_metadata() {
        let request = DownloadRequest::new("https://github.com/A/B.git", None).unwrap();
        let revision = "a".repeat(40);
        let observation = AcquisitionObservation::new(&request, Some("dev"), &revision).unwrap();
        let candidate = RegistrationCandidate::new(observation, ProjectStorageLocation::new(42).unwrap());
        assert_eq!(candidate.project_id(), 42);
        assert_eq!(candidate.name(), "b");
        assert_eq!(candidate.remote_url(), "https://github.com/a/b.git");
        assert_eq!(candidate.relative_path(), "projects/42/repository");
        assert_eq!(candidate.branch(), Some("dev"));
        assert_eq!(candidate.revision(), revision.as_str());
    }
}

#[cfg(test)]
mod registration_review_tests {
    use super::*;
    #[test]
    fn review_rejects_mismatch_and_cancelled_reservation() {
        let a = DownloadRequest::new("https://github.com/a/b", None).unwrap();
        let b = DownloadRequest::new("https://github.com/a/c", None).unwrap();
        let revision = "a".repeat(40);
        let observation = AcquisitionObservation::new(&a, None, &revision).unwrap();
        let other = AcquisitionObservation::new(&b, None, &revision).unwrap();
        let location = ProjectStorageLocation::new(42).unwrap();
        let mut book = ReservationBook::default();
        let reservation = book.reserve(&a, &[]).unwrap();
        assert_eq!(book.review_registration(&reservation, other, location),
            Err(ReservationError::InvalidOutcome));
        assert!(book.review_registration(&reservation, observation.clone(), location).is_ok());
        book.finish(&reservation, AcquisitionStatus::Cancelled).unwrap();
        assert_eq!(book.review_registration(&reservation, observation, location),
            Err(ReservationError::Stale));
    }
}

#[cfg(test)]
mod session_reservation_tests {
    use super::*;
    #[test]
    fn session_and_branch_are_bound_to_reservation() {
        let request = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let mut book = ReservationBook::default();
        book.bind_session(2);
        let old = book.reserve(&request, &[]).unwrap();
        book.bind_session(4);
        let current = book.reserve(&request, &[]).unwrap();
        assert_ne!(old, current);
        assert_ne!(old.staging_directory(), current.staging_directory());
        let other = DownloadRequest::new("https://github.com/a/b", Some("main")).unwrap();
        let observation = AcquisitionObservation::new(&other, Some("main"), &"a".repeat(40)).unwrap();
        let location = ProjectStorageLocation::new(42).unwrap();
        assert_eq!(book.review_registration(&old, observation.clone(), location), Err(ReservationError::Stale));
        assert_eq!(book.review_registration(&current, observation, location), Err(ReservationError::InvalidOutcome));
    }
}


/// Checks consistency of controller-collected Git observations. This does not
/// authenticate the collector, establish provenance, or authorize registration.
pub fn check_branch_observation(
    request: &DownloadRequest,
    symbolic_head: &str,
    head_revision: &str,
    remote_tracking_revision: &str,
) -> Result<AcquisitionObservation, AcquisitionError> {
    let branch = symbolic_head
        .strip_prefix("refs/heads/")
        .ok_or(AcquisitionError::InvalidBranch)?;
    let head = AcquisitionObservation::new(request, Some(branch), head_revision)?;
    let remote = AcquisitionObservation::new(request, Some(branch), remote_tracking_revision)?;
    if head.revision() != remote.revision() {
        return Err(AcquisitionError::InvalidRevision);
    }
    Ok(head)
}

#[cfg(test)]
mod branch_observation_tests {
    use super::*;

    #[test]
    fn requires_symbolic_branch_and_matching_tracking_revision() {
        let request = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let revision = "a".repeat(40);
        assert!(check_branch_observation(&request, "refs/heads/dev", &revision, &revision).is_ok());
        for invalid in ["HEAD", "refs/tags/dev", "refs/heads/main", "refs/heads/"] {
            assert_eq!(
                check_branch_observation(&request, invalid, &revision, &revision),
                Err(AcquisitionError::InvalidBranch)
            );
        }
        assert_eq!(
            check_branch_observation(&request, "refs/heads/dev", &revision, &"b".repeat(40)),
            Err(AcquisitionError::InvalidRevision)
        );
    }

    #[test]
    fn default_branch_still_requires_symbolic_head() {
        let request = DownloadRequest::new("https://github.com/a/b", None).unwrap();
        let revision = "a".repeat(40);
        assert!(check_branch_observation(&request, "refs/heads/main", &revision, &revision).is_ok());
        assert!(check_branch_observation(&request, "HEAD", &revision, &revision).is_err());
    }
}


/// Synthetic executor output. Never a receipt for real Git execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixtureCloneOutcome {
    Observed {
        remote_url: String,
        symbolic_head: String,
        head_revision: String,
        tracking_revision: String,
    },
    Cancelled,
    TimedOut,
    Failed,
}

/// Exercise the acquisition lifecycle without spawning processes or accessing
/// storage. The controller must supply its own current reservation.
impl ReservationBook {
    pub(crate) fn apply_fixture_clone(
        &mut self,
        reservation: &StorageReservation,
        outcome: FixtureCloneOutcome,
        location: ProjectStorageLocation,
    ) -> Result<Option<RegistrationCandidate>, ReservationError> {
        if self.active.as_ref() != Some(reservation)
            || self.status != Some(AcquisitionStatus::Reserved)
        {
            return Err(ReservationError::Stale);
        }
        match outcome {
            FixtureCloneOutcome::Observed {
                remote_url, symbolic_head, head_revision, tracking_revision,
            } => {
                let request = DownloadRequest::new(
                    &remote_url, reservation.branch.as_deref(),
                ).map_err(|_| ReservationError::InvalidOutcome)?;
                if request.identity() != reservation.identity() {
                    return Err(ReservationError::InvalidOutcome);
                }
                let observation = check_branch_observation(
                    &request, &symbolic_head, &head_revision, &tracking_revision,
                ).map_err(|_| ReservationError::InvalidOutcome)?;
                self.review_registration(reservation, observation, location).map(Some)
            }
            other => {
                let status = match other {
                    FixtureCloneOutcome::Cancelled => AcquisitionStatus::Cancelled,
                    FixtureCloneOutcome::TimedOut => AcquisitionStatus::TimedOut,
                    FixtureCloneOutcome::Failed => AcquisitionStatus::Failed,
                    FixtureCloneOutcome::Observed { .. } => return Err(ReservationError::InvalidOutcome),
                };
                self.finish(reservation, status)?;
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod fixture_clone_tests {
    use super::*;

    fn observed(url: &str) -> FixtureCloneOutcome {
        FixtureCloneOutcome::Observed {
            remote_url: url.to_owned(),
            symbolic_head: "refs/heads/dev".to_owned(),
            head_revision: "a".repeat(40),
            tracking_revision: "a".repeat(40),
        }
    }

    #[test]
    fn fixture_result_is_bound_to_current_reservation() {
        let request = DownloadRequest::new("https://github.com/a/b", Some("dev")).unwrap();
        let mut book = ReservationBook::default();
        let reservation = book.reserve(&request, &[]).unwrap();
        let location = ProjectStorageLocation::new(42).unwrap();
        assert_eq!(
            book.apply_fixture_clone(&reservation, observed("https://github.com/a/c"), location),
            Err(ReservationError::InvalidOutcome)
        );
        let candidate = book.apply_fixture_clone(
            &reservation, observed("https://github.com/a/b"), location,
        ).unwrap().unwrap();
        assert_eq!(candidate.relative_path(), "projects/42/repository");
        assert_eq!(book.apply_fixture_clone(
            &reservation, FixtureCloneOutcome::Cancelled, location,
        ), Ok(None));
        assert_eq!(
            book.apply_fixture_clone(&reservation, observed("https://github.com/a/b"), location),
            Err(ReservationError::Stale)
        );
    }
}
