//! Private fixture inventory. No production database or authorization.
use rusqlite::{params, Connection, Result};
use crate::repository_knowledge::{Snapshot, SourceRef};

pub(crate) struct Inventory<'a> { db: &'a mut Connection }
impl<'a> Inventory<'a> {
    pub(crate) fn fixture(db: &'a mut Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS repo_index_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            path TEXT NOT NULL, blob TEXT NOT NULL, size INTEGER NOT NULL CHECK(size >= 0),
            PRIMARY KEY(project, repository, revision, path)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS repo_index_ready (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            PRIMARY KEY(project, repository, revision)
        ) STRICT;")?;
        Ok(Self { db })
    }
    /// Atomically replace a bounded fixture snapshot. Errors roll back all rows.
    pub(crate) fn publish(&mut self, snapshot: &Snapshot, files: &[(SourceRef, i64)]) -> Result<()> {
        if files.len() > 10000 || files.iter().any(|(s,n)| s.snapshot() != snapshot || *n < 0) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let key = params![snapshot.project(), snapshot.repository(), snapshot.revision().as_str()];
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM repo_index_fixture WHERE project=?1 AND repository=?2 AND revision=?3", key)?;
        for (source,size) in files {
            tx.execute("INSERT INTO repo_index_fixture VALUES (?1,?2,?3,?4,?5,?6)",
                params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str(),source.path(),source.blob().as_str(),size])?;
        }
        tx.execute("INSERT OR IGNORE INTO repo_index_ready VALUES (?1,?2,?3)",
            params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str()])?;
        tx.commit()
    }
    pub(crate) fn page(&self, snapshot: &Snapshot, after: &str, limit: usize) -> Result<Vec<(String,String,i64)>> {
        if !(1..=100).contains(&limit) || after.len()>240 { return Err(rusqlite::Error::InvalidQuery); }
        let mut stmt = self.db.prepare("SELECT f.path,f.blob,f.size FROM repo_index_fixture f
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE f.project=?1 AND f.repository=?2 AND f.revision=?3 AND f.path>?4
            ORDER BY f.path LIMIT ?5")?;
        let rows = stmt.query_map(params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str(),after,limit as i64],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        rows.collect()
    }
}
