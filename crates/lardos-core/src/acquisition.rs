//! Pure validation of untrusted acquisition proposals. No authorization or I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcquisitionError {
    InvalidUrl,
    InvalidBranch,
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
}

impl StorageReservation {
    pub fn identity(&self) -> &RepositoryIdentity { &self.identity }
    pub fn staging_directory(&self) -> String {
        format!("repositories/staging/{}", self.id)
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
    active: Option<StorageReservation>,
    status: Option<AcquisitionStatus>,
}

impl ReservationBook {
    pub(crate) fn reserve(&mut self, request: &DownloadRequest,
        existing: &[RepositoryIdentity]) -> Result<StorageReservation, ReservationError> {
        if existing.contains(request.identity()) ||
            self.active.as_ref().is_some_and(|a| a.identity() == request.identity()) {
            return Err(ReservationError::Duplicate);
        }
        if self.active.is_some() { return Err(ReservationError::Busy); }
        self.next = self.next.checked_add(1).ok_or(ReservationError::Exhausted)?;
        let reservation = StorageReservation { identity: request.identity().clone(), id: self.next };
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
