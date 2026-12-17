//! Candidate repository registration contract. Metadata is not authorization.
pub type ProjectId = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositorySyncStatus {
    Unknown,
    Registered,
    UpToDate,
    Behind,
    Diverged,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryMetadata {
    pub name: String,
    pub remote_url: String,
    pub relative_path: String,
    pub branch: Option<String>,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalProject {
    pub id: ProjectId,
    pub repository: RepositoryMetadata,
    pub sync_status: RepositorySyncStatus,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationError {
    Unauthorized,
    ControllerStopped,
    InvalidMetadata,
    InvalidStorageLocation,
    DuplicateRepository,
    DuplicateLocation,
    StorageFailure,
}

/// Canonical HTTPS GitHub identity; no network or filesystem access.
pub fn canonical_remote(url: &str) -> Result<String, RegistrationError> {
    let invalid = RegistrationError::InvalidMetadata;
    let path = url.strip_prefix("https://github.com/").ok_or(invalid)?;
    let (owner, repo) = path.split_once('/').ok_or(invalid)?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let valid = |s: &str| !s.is_empty() && s != "." && s != ".."
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if !valid(owner) || !valid(repo) || url.len() > 2048 {
        return Err(invalid);
    }
    Ok(format!("https://github.com/{}/{}", owner.to_ascii_lowercase(), repo.to_ascii_lowercase()))
}

impl RepositoryMetadata {
    /// Syntax checks only; controller must independently verify repository,
    /// remote identity, revision, authorization and storage containment.
    pub fn validate_syntax(&self) -> Result<(), RegistrationError> {
        let valid_text = |s: &str, max: usize| {
            !s.is_empty() && s.len() <= max && s.trim() == s
                && !s.chars().any(char::is_control)
        };
        if !valid_text(&self.name, 120)
            || !valid_text(&self.remote_url, 2048)
            || canonical_remote(&self.remote_url).is_err()
            || !matches!(self.revision.len(), 40 | 64)
            || !self.revision.bytes().all(|b| b.is_ascii_hexdigit())
            || self.branch.as_ref().is_some_and(|b| !valid_text(b, 1024))
        {
            return Err(RegistrationError::InvalidMetadata);
        }
        if !valid_text(&self.relative_path, 4096)
            || self.relative_path.contains(['\\', ':'])
            || self.relative_path.split('/').any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err(RegistrationError::InvalidStorageLocation);
        }
        Ok(())
    }
}
