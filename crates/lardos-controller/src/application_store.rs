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
const SCHEMA_8: &str = include_str!("../migrations/0008_supervised_candidate_drafts.sql");
const SCHEMA_9: &str = include_str!("../migrations/0009_registry_revision.sql");
const SCHEMA_10: &str = include_str!("../migrations/0010_sync_recovery.sql");
const SCHEMA_6: &str = include_str!("../migrations/0006_fixture_proposals.sql");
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

    /// Portable, controller-owned registry under the journal's exclusive
    /// private directory. No database path is accepted from a model or IPC.
    pub(crate) fn open_supervised(parent: &std::path::Path) -> Result<Self> {
        use std::fs::{self, OpenOptions};
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        use rusqlite::OpenFlags;
        let directory = parent.join(".lardos-supervised");
        let root = fs::symlink_metadata(&directory)?;
        if !root.is_dir() || root.uid() != nix::unistd::geteuid().as_raw()
            || root.mode() & 0o077 != 0 {
            return Err(StoreError::NotAvailable);
        }
        let path = directory.join("registry-v1.sqlite3");
        let fresh = match OpenOptions::new().write(true).create_new(true)
            .mode(0o600).open(&path) {
            Ok(file) => { file.sync_all()?; true },
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(error) => return Err(error.into()),
        };
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_file() || metadata.nlink() != 1
            || metadata.uid() != nix::unistd::geteuid().as_raw()
            || metadata.mode() & 0o077 != 0 {
            return Err(StoreError::NotAvailable);
        }
        let db = Connection::open_with_flags(
            &path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")?;
        let store = Self::initialize(db, fresh)?;
        if fresh { fs::File::open(&directory)?.sync_all()?; }
        Ok(store)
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
                (9, SCHEMA_10),
            ] {
                let actual: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
                if actual != version {
                    return Err(StoreError::InvalidSchema);
                }
                db.execute_batch(migration)?;
            }
        } else {
            // Existing portable revision-7 registries migrate transactionally.
            // Never use a fresh schema or silently reset saved repositories.
            let existing: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if existing == 7 {
                db.execute_batch(SCHEMA_8)?;
                db.execute_batch(SCHEMA_9)?;
            } else if existing == 8 {
                db.execute_batch(SCHEMA_9)?;
            }
            let current: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if current == 9 {
                db.execute_batch(SCHEMA_10)?;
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
        if version != 10 || foreign_keys != 1 {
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
        tx.commit()?;
        Ok(id)
    }

    /// Bounded metadata snapshot; never grants filesystem authority.
    /// An atomic registry mutation advances this durable revision through a
    /// SQLite trigger. The caller must still revalidate authorization and HEAD.
    pub(crate) fn registered_revision(&self) -> Result<u64> {
        let version: i64 = self.db.query_row(
            "SELECT revision FROM local_registry_revision WHERE singleton=1",
            [], |row| row.get(0),
        )?;
        u64::try_from(version).ok().filter(|version| *version > 0)
            .ok_or(StoreError::InvalidSchema)
    }

    pub(crate) fn registered_projects_after(&self, after: i64) -> Result<Vec<crate::local_projects::LocalProject>> {
        use crate::local_projects::{LocalProject, RepositoryMetadata, RepositorySyncStatus};
        if after < 0 { return Err(StoreError::InvalidInput); }
        let mut stmt = self.db.prepare(
            "SELECT p.id,p.name,l.remote_url,l.relative_path,l.branch,l.revision,l.sync_status,l.created_at,l.updated_at FROM local_projects l JOIN projects p ON p.id=l.project_id WHERE p.id>? AND p.archived=0 ORDER BY p.id LIMIT ?"
        )?;
        let rows = stmt.query_map(params![after, MAX_ROWS], |r| {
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
                repository: RepositoryMetadata { name: r.get(1)?, remote_url: r.get(2)?, relative_path: r.get(3)?, branch: r.get(4)?, revision: r.get(5)? },
                sync_status, created_at: r.get(7)?, updated_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Persist an inert UTF-8 proposal. No model content in this table is
    /// executable authority and no approval or sandbox result survives restart.
    pub(crate) fn save_supervised_draft(
        &mut self, project: i64, path: &str, revision: &str,
        original: &str, proposed: &str, created_at: i64,
    ) -> Result<()> {
        validate_id(project)?;
        if path.is_empty() || path.len() > 240
            || !path.ends_with(".rs") || path.contains('\0')
            || !(revision.len() == 40 || revision.len() == 64)
            || !revision.bytes().all(|b| b.is_ascii_hexdigit())
            || original.len() > 65536 || proposed.is_empty()
            || proposed.len() > 4096 || proposed.contains('\0') || created_at < 0 {
            return Err(StoreError::InvalidInput);
        }
        // Intentional non-overwrite: a previous draft must first be reviewed
        // or explicitly discarded, including after an interrupted session.
        self.db.execute(
            "INSERT INTO supervised_candidate_drafts
             (project_id,relative_path,expected_revision,original_source,proposed_source,created_at)
             VALUES (?,?,?,?,?,?)",
            params![project, path, revision, original, proposed, created_at],
        )?;
        Ok(())
    }

    pub(crate) fn supervised_draft(
        &self, project: i64,
    ) -> Result<Option<(String, String, String, String)>> {
        validate_id(project)?;
        let draft = self.db.query_row(
            "SELECT relative_path,expected_revision,original_source,proposed_source
             FROM supervised_candidate_drafts WHERE project_id=?",
            [project], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)),
        ).optional()?;
        Ok(draft)
    }

    pub(crate) fn delete_supervised_draft(&mut self, project: i64) -> Result<bool> {
        validate_id(project)?;
        Ok(self.db.execute(
            "DELETE FROM supervised_candidate_drafts WHERE project_id=?",
            [project],
        )? == 1)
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
