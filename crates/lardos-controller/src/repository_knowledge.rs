//! Candidate data contracts only. No storage, execution or authorization.
//! The controller must independently validate identity, lease and source evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnowledgeError { InvalidIdentity, InvalidRevision, InvalidPath, InvalidLimit, Stale, Cancelled, Unavailable }

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Revision(String);
impl Revision {
    pub fn parse(value: &str) -> Result<Self, KnowledgeError> {
        if !matches!(value.len(), 40 | 64) || !value.bytes().all(|b| b.is_ascii_hexdigit()) || value.bytes().all(|b| b == b'0') {
            return Err(KnowledgeError::InvalidRevision);
        }
        Ok(Self(value.to_ascii_lowercase()))
    }
    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Snapshot {
    project: i64,
    repository: String,
    revision: Revision,
}
impl Snapshot {
    pub fn new(project: i64, repository: &str, revision: Revision) -> Result<Self, KnowledgeError> {
        if project <= 0 || repository.is_empty() || repository.len() > 128 ||
            !repository.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
            return Err(KnowledgeError::InvalidIdentity);
        }
        Ok(Self { project, repository: repository.into(), revision })
    }
    pub fn project(&self) -> i64 { self.project }
    pub fn repository(&self) -> &str { &self.repository }
    pub fn revision(&self) -> &Revision { &self.revision }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceRef {
    snapshot: Snapshot,
    path: String,
    blob: Revision,
}
impl SourceRef {
    pub fn new(snapshot: Snapshot, path: &str, blob: Revision) -> Result<Self, KnowledgeError> {
        if path.is_empty() || path.len() > 240 || path.split('/').any(|p| p.is_empty() || p.starts_with('.') || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))) {
            return Err(KnowledgeError::InvalidPath);
        }
        if snapshot.revision.as_str().len() != blob.as_str().len() {
            return Err(KnowledgeError::InvalidRevision);
        }
        Ok(Self { snapshot, path: path.into(), blob })
    }
    pub fn snapshot(&self) -> &Snapshot { &self.snapshot }
    pub fn path(&self) -> &str { &self.path }
    pub fn blob(&self) -> &Revision { &self.blob }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits { rows: usize, bytes: usize }
impl Limits {
    pub fn new(rows: usize, bytes: usize) -> Result<Self, KnowledgeError> {
        if !(1..=100).contains(&rows) || !(1..=65536).contains(&bytes) {
            return Err(KnowledgeError::InvalidLimit);
        }
        Ok(Self { rows, bytes })
    }
    pub fn rows(self) -> usize { self.rows }
    pub fn bytes(self) -> usize { self.bytes }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnowledgeRecord {
    SourceFact { source: SourceRef, text: String },
    GeneratedSummary { snapshot: Snapshot, sources: Vec<SourceRef>, text: String },
}
impl KnowledgeRecord {
    pub fn validate(&self, active: &Snapshot, limits: Limits) -> Result<(), KnowledgeError> {
        let text = match self {
            Self::SourceFact { source, text } => {
                if source.snapshot() != active { return Err(KnowledgeError::Stale); }
                text
            }
            Self::GeneratedSummary { snapshot, sources, text } => {
                if snapshot != active || sources.iter().any(|s| s.snapshot() != active) {
                    return Err(KnowledgeError::Stale);
                }
                if sources.is_empty() || sources.len() > limits.rows() {
                    return Err(KnowledgeError::InvalidLimit);
                }
                text
            }
        };
        if text.is_empty() || text.len() > limits.bytes() { return Err(KnowledgeError::InvalidLimit); }
        Ok(())
    }
}

/// Implementations must verify immutable content, enforce aggregate budgets,
/// cancellation and active lease independently. These types grant no authority.
pub trait RevisionSource {
    fn read_verified(&self, source: &SourceRef, limits: Limits) -> Result<String, KnowledgeError>;
}
pub trait KnowledgeReader {
    fn search(&self, snapshot: &Snapshot, literal: &str, limits: Limits) -> Result<Vec<KnowledgeRecord>, KnowledgeError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(project: i64, digit: &str) -> Snapshot {
        Snapshot::new(project, "repo_1", Revision::parse(&digit.repeat(40)).unwrap()).unwrap()
    }
    #[test]
    fn rejects_invalid_identity_revision_path_and_limits() {
        assert!(Revision::parse("HEAD").is_err());
        assert!(Revision::parse(&"0".repeat(40)).is_err());
        assert!(Snapshot::new(0, "repo", Revision::parse(&"a".repeat(40)).unwrap()).is_err());
        let s = snapshot(1, "a");
        for path in ["../secret", "/root", ".git/config", "a//b"] {
            assert!(SourceRef::new(s.clone(), path, Revision::parse(&"b".repeat(40)).unwrap()).is_err());
        }
        assert!(Limits::new(101, 1).is_err());
        assert!(Limits::new(1, 65537).is_err());
    }
    #[test]
    fn rejects_cross_project_and_stale_summary_sources() {
        let active = snapshot(1, "a");
        let limits = Limits::new(2, 100).unwrap();
        for other in [snapshot(2, "a"), snapshot(1, "c")] {
            let source = SourceRef::new(other, "src/lib.rs", Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
            let record = KnowledgeRecord::GeneratedSummary { snapshot: active.clone(), sources: vec![source], text: "summary".into() };
            assert_eq!(record.validate(&active, limits), Err(KnowledgeError::Stale));
        }
        let source = SourceRef::new(active.clone(), "src/lib.rs", Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
        let record = KnowledgeRecord::SourceFact { source, text: "fact".into() };
        assert_eq!(record.validate(&active, limits), Ok(()));
    }
}
