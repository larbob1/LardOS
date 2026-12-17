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
            || !self.remote_url.starts_with("https://github.com/")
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
