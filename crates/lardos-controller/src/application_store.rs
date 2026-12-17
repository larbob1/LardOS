//! Native SQLite application storage candidate for disposable synthetic data.
//! No arbitrary database path, provider access, process launch or authorization.
#![forbid(unsafe_code)]

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use crate::task_proposal::{PendingProposal, ProposalHistoryEntry, TaskProposal};

const SCHEMA_1: &str = include_str!("../migrations/0001_application.sql");
const SCHEMA_2: &str = include_str!("../migrations/0002_scheduler.sql");
const SCHEMA_3: &str = include_str!("../migrations/0003_scheduler_integrity.sql");
const SCHEMA_4: &str = include_str!("../migrations/0004_fixture_controller.sql");
const SCHEMA_5: &str = include_str!("../migrations/0005_fixture_review.sql");
const SCHEMA_7: &str = include_str!("../migrations/0007_local_projects.sql");
const SCHEMA_6: &str = include_str!("../migrations/0006_fixture_proposals.sql");
const SCHEMA_9: &str = include_str!("../migrations/0009_registry_revision.sql");
const SCHEMA_8: &str = include_str!("../migrations/0008_sync_recovery.sql");
const MAX_ROWS: i64 = 100;

#[derive(Debug)]
pub enum StoreError {
    Database(rusqlite::Error),
    Io(std::io::Error),
    InvalidInput,
    InvalidSchema,
    NotAvailable,
    StaleAssignment,
    DuplicateRepository,
    DuplicateLocation,
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub priority: i64,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRecord {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKind {
    Note,
    Lesson,
    Summary,
}

impl MemoryKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Lesson => "lesson",
            Self::Summary => "summary",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worker {
    FixtureA,
    FixtureB,
}

impl Worker {
    fn as_str(self) -> &'static str {
        match self {
            Self::FixtureA => "fixture-worker-a",
            Self::FixtureB => "fixture-worker-b",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub id: i64,
    pub project: i64,
    pub task: i64,
    pub generation: i64,
    pub attempt: i64,
    pub worker: Worker,
    pub title: String,
    // Correlation only; not an authenticated identity or authorization token.
    session_id: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Success,
    Retryable,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptState {
    Succeeded,
    Retryable,
    Failed,
}

impl AttemptState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Retryable => "retryable",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub task: i64,
    pub attempt: i64,
    pub worker: String,
    pub state: String,
    pub result: Option<String>,
}

/// Owns the only connection. All mutation requires exclusive Rust access.
/// Storage is limited to in-memory or private disposable fixtures.
pub(crate) struct ApplicationStore {
    db: Connection,
}

pub(crate) fn valid_text(value: &str, maximum: usize) -> bool {
    !value.trim().is_empty() && value.len() <= maximum && !value.contains('\0')
}

fn validate_id(id: i64) -> Result<()> {
    if id <= 0 {
        return Err(StoreError::InvalidInput);
    }
    Ok(())
}

impl ApplicationStore {
    pub fn new_fixture() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        Self::initialize(db, true)
    }

    /// Opens only a controller-created disposable fixture path.
    pub(crate) fn open_disposable(path: &std::path::Path, fresh: bool) -> Result<Self> {
        use rusqlite::OpenFlags;
        // Never create on a reopen. The fixture holds the original descriptor.
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")?;
        Self::initialize(db, fresh)
    }

    fn initialize(db: Connection, fresh: bool) -> Result<Self> {
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA max_page_count=4096;",
        )?;
        if fresh {
            for (version, migration) in [
                (0_i64, SCHEMA_1),
                (1, SCHEMA_2),
                (2, SCHEMA_3),
                (3, SCHEMA_4),
                (4, SCHEMA_5),
                (5, SCHEMA_6),
                (6, SCHEMA_7),
                (7, SCHEMA_8),
                (8, SCHEMA_9),
            ] {
                let actual: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
                if actual != version {
                    return Err(StoreError::InvalidSchema);
                }
                db.execute_batch(migration)?;
            }
        }
        let integrity: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        let orphan: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)", [], |r| r.get(0),
        )?;
        if integrity != "ok" || orphan {
            return Err(StoreError::InvalidSchema);
        }
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let foreign_keys: i64 = db.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if version != 9 || foreign_keys != 1 {
            return Err(StoreError::InvalidSchema);
        }
        let store = Self { db };
        if !fresh && store.schema()? != Self::new_fixture()?.schema()? {
            return Err(StoreError::InvalidSchema);
        }
        Ok(store)
    }

    fn schema(&self) -> Result<Vec<(String, String, String)>> {
        let mut statement = self.db.prepare(
            "SELECT type,name,coalesce(sql,'') FROM sqlite_schema ORDER BY type,name",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// The destination is a fresh, private, fixed-name file held by FixtureLease.
    #[cfg(unix)]
    pub(crate) fn copy_checkpoint(&self, destination: &std::path::Path) -> Result<()> {
        use rusqlite::OpenFlags;
        if !self.db.is_autocommit() {
            return Err(StoreError::NotAvailable);
        }
        let path = destination.to_str().ok_or(StoreError::InvalidInput)?;
        self.db.execute("VACUUM INTO ?1", [path])?;
        let snapshot = Self::initialize(Connection::open_with_flags(
            destination, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?, false)?;
        if snapshot.fixture_latch()? != self.fixture_latch()?
            || snapshot.fixture_session_id()? != self.fixture_session_id()?
        {
            return Err(StoreError::InvalidSchema);
        }
        Ok(())
    }

    /// Candidate storage interface; requires integrated migrations 0007 and 0008.
    /// The controller must independently authorize the operation before calling.
    pub(crate) fn begin_sync_recovery(
        &mut self, record: &crate::repository_sync::RecoveryRecord,
    ) -> Result<()> {
        use crate::repository_sync::Operation;
        let request = record.request();
        let project = i64::try_from(request.scope.project).map_err(|_| StoreError::InvalidInput)?;
        let Operation::UpdateLocal { branch, expected, target } = &request.operation else {
            return Err(StoreError::InvalidInput);
        };
        let expected = expected.to_hex().map_err(|_| StoreError::InvalidInput)?;
        let target = target.to_hex().map_err(|_| StoreError::InvalidInput)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count = tx.execute(
            "INSERT INTO sync_recovery(singleton,project_id,remote_url,repository_id,expires_at,request_id,lease_generation,branch,expected_revision,target_revision)
             SELECT 1,project_id,remote_url,?,?,?,?,?,?,? FROM local_projects
             WHERE project_id=? AND branch=? AND lower(revision)=?",
            params![request.scope.repository.to_string(), request.expires_at.to_string(),
                request.id.to_string(), request.scope.lease_generation.to_string(),
                branch.as_str(), expected, target, project, branch.as_str(), expected],
        )?;
        if count != 1 { return Err(StoreError::NotAvailable); }
        if tx.execute("UPDATE registry_revision SET revision=revision+1 WHERE singleton=1 AND revision<9223372036854775807", [])? != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(())
    }

    /// Restore correlation data only; expired requests remain non-authoritative.
    pub(crate) fn load_sync_recovery(&self)
        -> Result<Option<(String, crate::repository_sync::RecoveryRecord)>>
    {
        use crate::repository_sync::{Branch, Operation, RecoveryRecord, Request, Revision, Scope, VERSION};
        let row = self.db.query_row(
            "SELECT project_id,remote_url,repository_id,expires_at,request_id,lease_generation,branch,expected_revision,target_revision FROM sync_recovery WHERE singleton=1",
            [], |r| Ok((r.get::<_,i64>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?,
                r.get::<_,String>(3)?, r.get::<_,String>(4)?, r.get::<_,String>(5)?,
                r.get::<_,String>(6)?, r.get::<_,String>(7)?, r.get::<_,String>(8)?)),
        ).optional()?;
        let Some((project, remote, repository, expiry, id, generation, branch, expected, target)) = row else {
            return Ok(None);
        };
        let number = |s: &str| -> Result<u64> {
            let n = s.parse::<u64>().map_err(|_| StoreError::InvalidSchema)?;
            if n == 0 || n.to_string() != s { return Err(StoreError::InvalidSchema); }
            Ok(n)
        };
        let request = Request {
            version: VERSION, id: number(&id)?, expires_at: number(&expiry)?,
            scope: Scope { project: u64::try_from(project).map_err(|_| StoreError::InvalidSchema)?,
                repository: number(&repository)?, lease_generation: number(&generation)? },
            operation: Operation::UpdateLocal {
                branch: Branch::parse(&branch).map_err(|_| StoreError::InvalidSchema)?,
                expected: Revision::parse(&expected).map_err(|_| StoreError::InvalidSchema)?,
                target: Revision::parse(&target).map_err(|_| StoreError::InvalidSchema)?,
            },
        };
        let record = RecoveryRecord::from_interrupted(&request).map_err(|_| StoreError::InvalidSchema)?;
        Ok(Some((remote, record)))
    }

    /// Caller must independently verify the observation and authorize reconciliation.
    /// No restart or execution permission is granted by this transaction.
    pub(crate) fn resolve_sync_recovery(
        &mut self, remote: &str, record: &crate::repository_sync::RecoveryRecord,
        observed: &crate::repository_sync::FixtureRef, dirty: bool,
    ) -> Result<crate::repository_sync::Status> {
        let status = record.classify(observed, dirty).map_err(|_| StoreError::InvalidInput)?;
        if self.load_sync_recovery()?.as_ref() != Some(&(remote.to_owned(), record.clone())) {
            return Err(StoreError::NotAvailable);
        }
        let project = i64::try_from(record.request().scope.project).map_err(|_| StoreError::InvalidInput)?;
        let revision = observed.revision.to_hex().map_err(|_| StoreError::InvalidInput)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count = tx.execute(
            "UPDATE local_projects SET revision=?, sync_status='unknown'
             WHERE project_id=? AND remote_url=? AND branch=? AND lower(revision) IN
             (SELECT expected_revision FROM sync_recovery UNION SELECT target_revision FROM sync_recovery)",
            params![revision, project, remote, observed.branch.as_str()],
        )?;
        if count != 1 { return Err(StoreError::NotAvailable); }
        if tx.execute("DELETE FROM sync_recovery WHERE singleton=1 AND project_id=? AND remote_url=?",
            params![project, remote])? != 1 { return Err(StoreError::NotAvailable); }
        if tx.execute("UPDATE registry_revision SET revision=revision+1 WHERE singleton=1 AND revision<9223372036854775807", [])? != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(status)
    }

    pub(crate) fn has_unresolved_sync(&self) -> Result<bool> {
        let version: i64 = self.db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            // Existing disposable fixtures cannot perform durable synchronization.
            6 => Ok(false),
            9 => Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM sync_recovery)", [], |r| r.get(0))?),
            _ => Err(StoreError::InvalidSchema),
        }
    }

    /// Synthetic metadata registration only; caller owns authorization.
    pub(crate) fn register_fixture_repository(
        &mut self, metadata: &crate::local_projects::RepositoryMetadata, now: i64,
    ) -> Result<i64> {
        metadata.validate_syntax().map_err(|_| StoreError::InvalidInput)?;
        if now < 0 { return Err(StoreError::InvalidInput); }
        let remote = crate::local_projects::canonical_remote(&metadata.remote_url)
            .map_err(|_| StoreError::InvalidInput)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let duplicate_remote: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM local_projects WHERE remote_url=?)",
            params![remote], |r| r.get(0),
        )?;
        if duplicate_remote { return Err(StoreError::DuplicateRepository); }
        let duplicate_path: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM local_projects WHERE relative_path=?)",
            params![metadata.relative_path], |r| r.get(0),
        )?;
        if duplicate_path { return Err(StoreError::DuplicateLocation); }
        tx.execute("INSERT INTO projects(name) VALUES (?)", params![metadata.name])?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO local_projects(project_id,remote_url,relative_path,branch,revision,created_at,updated_at) VALUES (?,?,?,?,?,?,?)",
            params![id, remote, metadata.relative_path, metadata.branch, metadata.revision.to_ascii_lowercase(), now, now],
        )?;
        if tx.execute("UPDATE registry_revision SET revision=revision+1 WHERE singleton=1 AND revision<9223372036854775807", [])? != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn create_project(&mut self, name: &str, description: &str) -> Result<i64> {
        if !valid_text(name, 120) || description.len() > 4000 || description.contains('\0') {
            return Err(StoreError::InvalidInput);
        }
        self.db.execute(
            "INSERT INTO projects(name,description) VALUES (?,?)",
            params![name, description],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn projects(&self) -> Result<Vec<Project>> {
        self.projects_after(0)
    }

    /// Bounded metadata listing; records confer no filesystem authority.
    pub(crate) fn local_projects_after(&self, after: i64) -> Result<Vec<crate::local_projects::LocalProject>> {
        self.query_local_projects(after, None)
    }

    pub(crate) fn local_project(&self, id: i64) -> Result<Option<crate::local_projects::LocalProject>> {
        if id <= 0 { return Err(StoreError::InvalidInput); }
        Ok(self.query_local_projects(id - 1, Some(id))?.into_iter().next())
    }

    /// Internal fixture snapshot; not a wire DTO or a grant of authority.
    pub(crate) fn registry_snapshot(&self) -> Result<(u64, Vec<crate::local_projects::LocalProject>)> {
        let tx = self.db.unchecked_transaction()?;
        let revision: i64 = tx.query_row("SELECT revision FROM registry_revision WHERE singleton=1", [], |r| r.get(0))?;
        let count: i64 = tx.query_row("SELECT count(*) FROM local_projects l JOIN projects p ON p.id=l.project_id WHERE p.archived=0", [], |r| r.get(0))?;
        if !(0..=256).contains(&count) { return Err(StoreError::NotAvailable); }
        let mut records = Vec::new();
        let mut cursor = 0;
        while records.len() < count as usize {
            let page = self.query_local_projects(cursor, None)?;
            cursor = page.last().ok_or(StoreError::InvalidSchema)?.id;
            records.extend(page);
            if records.len() > count as usize { return Err(StoreError::InvalidSchema); }
        }
        let revision = u64::try_from(revision).map_err(|_| StoreError::InvalidSchema)?;
        tx.commit()?;
        Ok((revision, records))
    }

    fn query_local_projects(&self, after: i64, exact: Option<i64>) -> Result<Vec<crate::local_projects::LocalProject>> {
        use crate::local_projects::{LocalProject, RepositoryMetadata, RepositorySyncStatus};
        if after < 0 { return Err(StoreError::InvalidInput); }
        let mut statement = self.db.prepare(
            "SELECT p.id,p.name,l.remote_url,l.relative_path,l.branch,l.revision,l.sync_status,l.created_at,l.updated_at FROM local_projects l JOIN projects p ON p.id=l.project_id WHERE p.archived=0 AND p.id>? AND (?2 IS NULL OR p.id=?2) ORDER BY p.id LIMIT ?3"
        )?;
        let rows = statement.query_map(params![after, exact, MAX_ROWS], |r| {
            let status: String = r.get(6)?;
            let sync_status = match status.as_str() {
                "unknown" => RepositorySyncStatus::Unknown,
                "registered" => RepositorySyncStatus::Registered,
                "up_to_date" => RepositorySyncStatus::UpToDate,
                "behind" => RepositorySyncStatus::Behind,
                "diverged" => RepositorySyncStatus::Diverged,
                "unavailable" => RepositorySyncStatus::Unavailable,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(LocalProject {
                id: r.get(0)?,
                repository: RepositoryMetadata {
                    name: r.get(1)?, remote_url: r.get(2)?, relative_path: r.get(3)?,
                    branch: r.get(4)?, revision: r.get(5)?,
                },
                sync_status, created_at: r.get(7)?, updated_at: r.get(8)?,
            })
        })?;
        let records = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for record in &records {
            record.repository.validate_syntax().map_err(|_| StoreError::InvalidSchema)?;
            if record.id <= 0 || record.created_at < 0 || record.updated_at < record.created_at
                || record.repository.revision != record.repository.revision.to_ascii_lowercase() {
                return Err(StoreError::InvalidSchema);
            }
            if crate::local_projects::canonical_remote(&record.repository.remote_url)
                .map_err(|_| StoreError::InvalidSchema)? != record.repository.remote_url {
                return Err(StoreError::InvalidSchema);
            }
        }
        Ok(records)
    }

    pub fn projects_after(&self, after: i64) -> Result<Vec<Project>> {
        if after < 0 { return Err(StoreError::InvalidInput); }
        let mut statement = self.db.prepare(
            "SELECT id,name,description FROM projects WHERE archived=0 AND id>? ORDER BY id LIMIT ?",
        )?;
        let rows = statement.query_map(params![after, MAX_ROWS], |r| {
            Ok(Project { id: r.get(0)?, name: r.get(1)?, description: r.get(2)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn create_task(
        &mut self,
        project: i64,
        title: &str,
        acceptance: &str,
        priority: i64,
    ) -> Result<i64> {
        validate_id(project)?;
        if !valid_text(title, 200) || !valid_text(acceptance, 4000) || !(0..=100).contains(&priority) {
            return Err(StoreError::InvalidInput);
        }
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let next: i64 = tx.query_row(
            "SELECT coalesce(max(id),0)+1 FROM tasks WHERE project_id=?",
            [project], |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO tasks(project_id,id,title,acceptance,priority) VALUES (?,?,?,?,?)",
            params![project, next, title, acceptance, priority],
        )?;
        tx.commit()?;
        Ok(next)
    }

    pub fn add_dependency(&mut self, project: i64, task: i64, prerequisite: i64) -> Result<()> {
        validate_id(project)?;
        validate_id(task)?;
        validate_id(prerequisite)?;
        self.db.execute(
            "INSERT INTO task_dependencies(project_id,task_id,prerequisite_id) VALUES (?,?,?)",
            params![project, task, prerequisite],
        )?;
        Ok(())
    }

    pub fn tasks(&self, project: i64) -> Result<Vec<Task>> {
        self.tasks_after(project, 0)
    }

    pub fn tasks_after(&self, project: i64, after: i64) -> Result<Vec<Task>> {
        validate_id(project)?;
        if after < 0 { return Err(StoreError::InvalidInput); }
        let mut statement = self.db.prepare(
            "SELECT id,title,priority,state FROM task_status WHERE project_id=? AND id>? ORDER BY id LIMIT ?",
        )?;
        let rows = statement.query_map(params![project, after, MAX_ROWS], |r| {
            Ok(Task { id: r.get(0)?, title: r.get(1)?, priority: r.get(2)?, state: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn remember(
        &mut self,
        project: i64,
        title: &str,
        body: &str,
        kind: MemoryKind,
    ) -> Result<i64> {
        validate_id(project)?;
        if !valid_text(title, 200) || !valid_text(body, 16000) {
            return Err(StoreError::InvalidInput);
        }
        self.db.execute(
            "INSERT INTO memory_records(project_id,title,body,kind) VALUES (?,?,?,?)",
            params![project, title, body, kind.as_str()],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn search_memory(&self, project: i64, term: &str) -> Result<Vec<MemoryRecord>> {
        validate_id(project)?;
        if !valid_text(term, 200) {
            return Err(StoreError::InvalidInput);
        }
        // Literal phrase rather than arbitrary FTS query syntax.
        let phrase = format!("\"{}\"", term.replace('"', "\"\""));
        let mut statement = self.db.prepare(
            "SELECT m.id,m.title,m.body,m.kind FROM memory_search
             JOIN memory_records m ON m.id=memory_search.rowid
             WHERE m.project_id=? AND memory_search MATCH ? ORDER BY m.id LIMIT 20",
        )?;
        let rows = statement.query_map(params![project, phrase], |r| {
            Ok(MemoryRecord { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, kind: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub(crate) fn save_proposal(&mut self, p: &PendingProposal) -> Result<()> {
        let id = i64::try_from(p.id).map_err(|_| StoreError::InvalidInput)?;
        let expiry = i64::try_from(p.expires_at).map_err(|_| StoreError::InvalidInput)?;
        let changed = self.db.execute(
            "INSERT INTO fixture_proposals(id,project_id,session_id,generation,title,acceptance,priority,expires_at)
             SELECT ?,?,?,generation,?,?,?,? FROM scheduler_control WHERE singleton=1",
            params![id, p.project, p.session_id, p.proposal.title, p.proposal.acceptance,
                p.proposal.priority, expiry],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        Ok(())
    }

    pub(crate) fn expire_proposals(&mut self, now: u64) -> Result<()> {
        let now = i64::try_from(now).map_err(|_| StoreError::InvalidInput)?;
        self.db.execute(
            "UPDATE fixture_proposals SET state='expired' WHERE state='pending' AND expires_at<=?",
            [now],
        )?;
        Ok(())
    }

    pub(crate) fn reject_proposal(&mut self, p: &PendingProposal) -> Result<()> {
        let id = i64::try_from(p.id).map_err(|_| StoreError::InvalidInput)?;
        let changed = self.db.execute(
            "UPDATE fixture_proposals SET state='rejected' WHERE id=? AND project_id=?
             AND session_id=? AND state='pending'",
            params![id, p.project, p.session_id],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        Ok(())
    }

    /// The exact proposal and newly inserted task are committed together.
    pub(crate) fn approve_proposal(&mut self, p: &PendingProposal, now: u64) -> Result<i64> {
        let id = i64::try_from(p.id).map_err(|_| StoreError::InvalidInput)?;
        let now = i64::try_from(now).map_err(|_| StoreError::InvalidInput)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let task: i64 = tx.query_row(
            "SELECT coalesce(max(id),0)+1 FROM tasks WHERE project_id=?",
            [p.project], |row| row.get(0),
        )?;
        let inserted = tx.execute(
            "INSERT INTO tasks(project_id,id,title,acceptance,priority)
             SELECT project_id,?,title,acceptance,priority FROM fixture_proposals
             WHERE id=? AND project_id=? AND session_id=? AND state='pending'
             AND expires_at>? AND title=? AND acceptance=? AND priority=?",
            params![task, id, p.project, p.session_id, now, p.proposal.title,
                p.proposal.acceptance, p.proposal.priority],
        )?;
        if inserted != 1 {
            return Err(StoreError::InvalidSchema);
        }
        let changed = tx.execute(
            "UPDATE fixture_proposals SET state='approved',task_id=? WHERE id=? AND state='pending'",
            params![task, id],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(task)
    }

    pub(crate) fn proposal_history(&self, project: i64, after: i64) -> Result<Vec<ProposalHistoryEntry>> {
        validate_id(project)?;
        if after < 0 {
            return Err(StoreError::InvalidInput);
        }
        let mut statement = self.db.prepare(
            "SELECT id,project_id,title,acceptance,priority,state,task_id
             FROM fixture_proposals WHERE project_id=? AND id>? ORDER BY id LIMIT ?",
        )?;
        let rows = statement.query_map(params![project, after, MAX_ROWS], |r| {
            Ok(ProposalHistoryEntry {
                id: r.get(0)?, project: r.get(1)?,
                proposal: TaskProposal { title: r.get(2)?, acceptance: r.get(3)?, priority: r.get(4)? },
                state: r.get(5)?, task_id: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Correlation value for inert proposal snapshots, not authentication.
    pub(crate) fn fixture_session_id(&self) -> Result<Vec<u8>> {
        let value: Vec<u8> = self.db.query_row(
            "SELECT session_id FROM scheduler_control WHERE singleton=1",
            [],
            |row| row.get(0),
        )?;
        if value.len() != 16 {
            return Err(StoreError::InvalidSchema);
        }
        Ok(value)
    }

    pub(crate) fn fixture_latch(&self) -> Result<lardos_core::stop_gate::StopRecord> {
        let bytes: Vec<u8> = self.db.query_row(
            "SELECT record FROM fixture_controller_latch WHERE singleton=1",
            [],
            |row| row.get(0),
        )?;
        lardos_core::stop_gate::StopRecord::decode(&bytes).map_err(|_| StoreError::InvalidSchema)
    }

    /// Acknowledge the controller's exact next record and clear scheduler
    /// admission in the same fixture transaction.
    pub(crate) fn commit_fixture_latch(
        &mut self,
        expected: lardos_core::stop_gate::StopRecord,
        next: lardos_core::stop_gate::StopRecord,
    ) -> Result<()> {
        use lardos_core::stop_gate::Latch;
        if expected.generation.checked_add(1) != Some(next.generation) {
            return Err(StoreError::InvalidSchema);
        }
        let (state, reason) = match next.latch {
            Latch::Stopped => ("cancelled", "Owner stopped synthetic work"),
            Latch::Incident => ("interrupted", "Incident requires reconciliation"),
            Latch::Armed => ("interrupted", "Restart requires fresh assignment"),
        };
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE fixture_controller_latch SET record=? WHERE singleton=1 AND record=?",
            params![next.encode().as_slice(), expected.encode().as_slice()],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.execute(
            "UPDATE task_attempts SET state=?,result=? WHERE state='running'",
            params![state, reason],
        )?;
        let changed = tx.execute(
            "UPDATE scheduler_control SET project_id=NULL,mode='stopped',
             generation=generation+1,session_id=randomblob(16) WHERE singleton=1",
            [],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn project_available(&self, project: i64) -> Result<bool> {
        validate_id(project)?;
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=? AND archived=0)",
            [project],
            |row| row.get(0),
        )?)
    }

    /// Read the frozen acceptance criteria for owner inspection.
    pub(crate) fn assignment_acceptance(&self, assignment: &Assignment) -> Result<String> {
        Ok(self.db.query_row(
            "SELECT t.acceptance FROM tasks t JOIN task_attempts a
             ON a.project_id=t.project_id AND a.task_id=t.id
             WHERE a.id=? AND a.project_id=? AND a.task_id=? AND a.state='running'",
            params![assignment.id, assignment.project, assignment.task],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn task_acceptance(&self, project: i64, task: i64) -> Result<String> {
        validate_id(project)?;
        validate_id(task)?;
        Ok(self.db.query_row(
            "SELECT acceptance FROM tasks WHERE project_id=? AND id=?",
            params![project, task], |row| row.get(0),
        )?)
    }

    pub(crate) fn next_ready_task(&self) -> Result<Option<(i64, i64)>> {
        Ok(self.db.query_row(
            "SELECT project_id,id FROM scheduler_ready ORDER BY priority DESC,id LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?)
    }

    pub fn select_project(&mut self, project: i64) -> Result<()> {
        validate_id(project)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let running: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_attempts WHERE state='running')", [], |r| r.get(0),
        )?;
        let available: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=? AND archived=0)", [project], |r| r.get(0),
        )?;
        if running || !available {
            return Err(StoreError::NotAvailable);
        }
        tx.execute(
            "UPDATE scheduler_control SET project_id=?,mode='ready',generation=generation+1",
            [project],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn claim(&mut self, worker: Worker) -> Result<Option<Assignment>> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, i64, String)> = tx.query_row(
            "SELECT project_id,id,title FROM scheduler_ready ORDER BY priority DESC,id LIMIT 1",
            [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ).optional()?;
        let Some((project, task, title)) = row else {
            return Ok(None);
        };
        let (generation, session_id): (i64, Vec<u8>) = tx.query_row(
            "SELECT generation,session_id FROM scheduler_control", [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if session_id.len() != 16 {
            return Err(StoreError::InvalidSchema);
        }
        let attempt: i64 = tx.query_row(
            "SELECT count(*)+1 FROM task_attempts WHERE project_id=? AND task_id=?",
            params![project, task], |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO task_attempts(project_id,task_id,generation,attempt_no,worker,state)
             VALUES (?,?,?,?,?,'running')",
            params![project, task, generation, attempt, worker.as_str()],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(Some(Assignment { id, project, task, generation, attempt, worker, title, session_id }))
    }

    /// Park only the exact running attempt. Expiry never retries or completes it.
    pub(crate) fn expire_assignment(&mut self, assignment: &Assignment) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE task_attempts SET state='interrupted',result='Assignment expired'
             WHERE id=? AND project_id=? AND task_id=? AND generation=?
             AND attempt_no=? AND worker=? AND state='running'
             AND EXISTS (SELECT 1 FROM scheduler_control c
                 WHERE c.project_id=task_attempts.project_id AND c.mode='ready'
                 AND c.generation=task_attempts.generation AND c.session_id=?)",
            params![assignment.id, assignment.project, assignment.task, assignment.generation,
                assignment.attempt, assignment.worker.as_str(), assignment.session_id],
        )?;
        if changed != 1 {
            return Err(StoreError::StaleAssignment);
        }
        Ok(())
    }

    pub fn record_result(
        &mut self,
        assignment: &Assignment,
        outcome: Outcome,
        note: &str,
        review: Option<(Worker, &str)>,
    ) -> Result<AttemptState> {
        if !valid_text(note, 4000) {
            return Err(StoreError::InvalidInput);
        }
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_attempts a
             JOIN scheduler_control c ON c.project_id=a.project_id
             JOIN tasks t ON t.project_id=a.project_id AND t.id=a.task_id
             JOIN projects p ON p.id=a.project_id
             WHERE a.id=? AND a.project_id=? AND a.task_id=? AND a.generation=?
             AND a.attempt_no=? AND a.worker=? AND t.title=? AND c.session_id=?
             AND a.state='running' AND c.mode='ready' AND c.generation=a.generation
             AND t.state='queued' AND p.archived=0)",
            params![assignment.id, assignment.project, assignment.task, assignment.generation,
                assignment.attempt, assignment.worker.as_str(), assignment.title, assignment.session_id],
            |r| r.get(0),
        )?;
        if !valid {
            return Err(StoreError::StaleAssignment);
        }
        if outcome == Outcome::Success {
            let (reviewer, review_note) = review.ok_or(StoreError::InvalidInput)?;
            if reviewer == assignment.worker || !valid_text(review_note, 4000) {
                return Err(StoreError::InvalidInput);
            }
            tx.execute(
                "INSERT INTO fixture_reviews(attempt_id,reviewer,review_note,owner_approved)
                 VALUES (?,?,?,1)",
                params![assignment.id, reviewer.as_str(), review_note],
            )?;
        } else if review.is_some() {
            return Err(StoreError::InvalidInput);
        }
        let state = match outcome {
            Outcome::Success => AttemptState::Succeeded,
            Outcome::Retryable if assignment.attempt < 3 => AttemptState::Retryable,
            Outcome::Retryable | Outcome::Failed => AttemptState::Failed,
        };
        tx.execute(
            "UPDATE task_attempts SET state=?,result=? WHERE id=?",
            params![state.as_str(), note, assignment.id],
        )?;
        if state == AttemptState::Succeeded {
            let changed = tx.execute(
                "UPDATE tasks SET state='completed' WHERE project_id=? AND id=? AND state='queued'",
                params![assignment.project, assignment.task],
            )?;
            if changed != 1 {
                return Err(StoreError::StaleAssignment);
            }
        }
        tx.commit()?;
        Ok(state)
    }

    #[cfg(test)]
    pub(crate) fn fail_recovery_for_test(&mut self) {
        self.db.execute_batch(
            "CREATE TRIGGER fixture_recovery_failure BEFORE UPDATE ON scheduler_control
             BEGIN SELECT RAISE(ABORT, 'synthetic recovery failure'); END;"
        ).unwrap();
    }

    /// Synthetic recovery transition only; there is no disk reopening here.
    pub fn recover_session(&mut self) -> Result<()> {
        self.halt("interrupted", "Reconciliation required")
    }

    fn halt(&mut self, state: &str, note: &str) -> Result<()> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE task_attempts SET state=?,result=? WHERE state='running'",
            params![state, note],
        )?;
        let changed = tx.execute(
            "UPDATE scheduler_control SET project_id=NULL,mode='stopped',
             generation=generation+1,session_id=randomblob(16) WHERE singleton=1",
            [],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidSchema);
        }
        tx.commit()?;
        Ok(())
    }

    pub fn history(&self, project: i64) -> Result<Vec<HistoryEntry>> {
        validate_id(project)?;
        let mut statement = self.db.prepare(
            "SELECT task_id,attempt_no,worker,state,result FROM task_attempts
             WHERE project_id=? ORDER BY id LIMIT ?",
        )?;
        let rows = statement.query_map(params![project, MAX_ROWS], |r| {
            Ok(HistoryEntry { task: r.get(0)?, attempt: r.get(1)?, worker: r.get(2)?,
                state: r.get(3)?, result: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

#[cfg(test)]
mod pagination_tests {
    use super::*;
    #[test]
    fn bounded_pages_reach_entire_fixture_backlog() {
        let mut store = ApplicationStore::new_fixture().unwrap();
        let project = store.create_project("fixture", "").unwrap();
        for _ in 0..105 {
            store.create_task(project, "task", "acceptance", 50).unwrap();
        }
        let first = store.tasks(project).unwrap();
        assert_eq!(first.len(), 100);
        let second = store.tasks_after(project, first.last().unwrap().id).unwrap();
        assert_eq!(second.len(), 5);
        assert_eq!(second[0].id, 101);
        assert!(store.tasks_after(project, 105).unwrap().is_empty());
        assert!(store.tasks_after(project, -1).is_err());
    }
}

#[cfg(test)]
mod local_project_registration_tests {
    use super::*;
    use crate::local_projects::RepositoryMetadata;

    fn metadata() -> RepositoryMetadata {
        RepositoryMetadata {
            name: "Fixture".into(),
            remote_url: "https://github.com/Owner/Repo.git".into(),
            relative_path: "repositories/fixture".into(),
            branch: Some("dev".into()),
            revision: "a".repeat(40),
        }
    }

    #[test]
    fn registration_round_trip_and_duplicate_rollback() {
        let mut store = ApplicationStore::new_fixture().unwrap();
        let mut m = metadata();
        let id = store.register_fixture_repository(&m, 1).unwrap();
        let records = store.local_projects_after(0).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, id);
        assert_eq!(records[0].repository.remote_url, "https://github.com/owner/repo");
        m.remote_url = "https://github.com/owner/repo".into();
        assert!(matches!(store.register_fixture_repository(&m, 2), Err(StoreError::DuplicateRepository)));
        m.remote_url = "https://github.com/owner/other".into();
        assert!(matches!(store.register_fixture_repository(&m, 2), Err(StoreError::DuplicateLocation)));
        assert_eq!(store.projects_after(0).unwrap().len(), 1);
        assert_eq!(store.local_projects_after(id).unwrap().len(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn registration_survives_disposable_reopen() {
        let fixture = crate::fixture_disk::DisposableFixture::new().unwrap();
        let lease = fixture.acquire().unwrap();
        let (path, fresh) = lease.prepare_database().unwrap();
        assert!(fresh);
        let mut store = ApplicationStore::open_disposable(&path, fresh).unwrap();
        let id = store.register_fixture_repository(&metadata(), 1).unwrap();
        let before = store.local_projects_after(0).unwrap();
        drop(store);
        lease.verify_database().unwrap();
        let reopened = ApplicationStore::open_disposable(&path, false).unwrap();
        assert_eq!(reopened.local_projects_after(0).unwrap(), before);
        assert_eq!(before[0].id, id);
    }

    #[test]
    fn exact_local_project_lookup_does_not_return_neighbor() {
        let mut store = ApplicationStore::new_fixture().unwrap();
        let ordinary = store.create_project("Ordinary", "").unwrap();
        let id = store.register_fixture_repository(&metadata(), 1).unwrap();
        assert!(store.local_project(ordinary).unwrap().is_none());
        assert_eq!(store.local_project(id).unwrap().unwrap().id, id);
        assert!(store.local_project(id + 1).unwrap().is_none());
        assert!(store.local_project(0).is_err());
        assert_eq!(store.local_projects_after(0).unwrap().len(), 1);
    }

    #[test]
    fn durable_sync_rejects_dirty_observation_and_resolves_exact_target() {
        use crate::repository_sync::{Branch, FixtureRef, Operation, RecoveryRecord, Request, Revision, Scope, Status, VERSION};
        let mut store = ApplicationStore::new_fixture().unwrap();
        let mut m = metadata();
        m.branch = Some("feature/fixture".into());
        let id = store.register_fixture_repository(&m, 1).unwrap();
        let branch = Branch::parse("feature/fixture").unwrap();
        let expected = Revision::parse(&"a".repeat(40)).unwrap();
        let target = Revision::parse(&"b".repeat(40)).unwrap();
        let request = Request {
            version: VERSION, id: 1, expires_at: 100,
            scope: Scope { project: id as u64, repository: 1, lease_generation: 1 },
            operation: Operation::UpdateLocal { branch: branch.clone(), expected, target },
        };
        let record = RecoveryRecord::from_interrupted(&request).unwrap();
        store.begin_sync_recovery(&record).unwrap();
        assert!(store.has_unresolved_sync().unwrap());
        let (remote, loaded) = store.load_sync_recovery().unwrap().unwrap();
        assert_eq!(loaded.request(), &request);
        let observed = FixtureRef { branch, revision: target };
        assert!(store.resolve_sync_recovery(&remote, &loaded, &observed, true).is_err());
        assert!(store.has_unresolved_sync().unwrap());
        assert_eq!(store.resolve_sync_recovery(&remote, &loaded, &observed, false).unwrap(), Status::Completed);
        assert!(!store.has_unresolved_sync().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn durable_sync_survives_disposable_reopen() {
        use crate::repository_sync::{Branch, FixtureRef, Operation, RecoveryRecord, Request, Revision, Scope, Status, VERSION};
        let fixture = crate::fixture_disk::DisposableFixture::new().unwrap();
        let lease = fixture.acquire().unwrap();
        let (path, fresh) = lease.prepare_database().unwrap();
        let mut store = ApplicationStore::open_disposable(&path, fresh).unwrap();
        let mut m = metadata();
        m.branch = Some("feature/fixture".into());
        let id = store.register_fixture_repository(&m, 1).unwrap();
        let branch = Branch::parse("feature/fixture").unwrap();
        let expected = Revision::parse(&"a".repeat(40)).unwrap();
        let target = Revision::parse(&"b".repeat(40)).unwrap();
        let request = Request {
            version: VERSION, id: 1, expires_at: 100,
            scope: Scope { project: id as u64, repository: 1, lease_generation: 1 },
            operation: Operation::UpdateLocal { branch: branch.clone(), expected, target },
        };
        let record = RecoveryRecord::from_interrupted(&request).unwrap();
        store.begin_sync_recovery(&record).unwrap();
        assert!(store.has_unresolved_sync().unwrap());
        drop(store);
        lease.verify_database().unwrap();
        let mut store = ApplicationStore::open_disposable(&path, false).unwrap();
        assert!(store.has_unresolved_sync().unwrap());
        let (remote, loaded) = store.load_sync_recovery().unwrap().unwrap();
        assert_eq!(loaded.request(), &request);
        let observed = FixtureRef { branch, revision: target };
        assert!(store.resolve_sync_recovery(&remote, &loaded, &observed, true).is_err());
        assert!(store.has_unresolved_sync().unwrap());
        assert_eq!(store.resolve_sync_recovery(&remote, &loaded, &observed, false).unwrap(), Status::Completed);
        assert!(!store.has_unresolved_sync().unwrap());
    }

    #[test]
    fn invalid_metadata_leaves_no_project() {
        let mut store = ApplicationStore::new_fixture().unwrap();
        let mut m = metadata();
        m.relative_path = "../outside".into();
        assert!(store.register_fixture_repository(&m, 1).is_err());
        assert!(store.projects_after(0).unwrap().is_empty());
    }
}
