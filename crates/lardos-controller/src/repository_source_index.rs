//! Fixture-only derived source index. Caller must verify immutable source bytes
//! and enforce controller authorization before ingestion or retrieval.
use rusqlite::{params, Connection, Result};
use crate::repository_knowledge::{Snapshot, SourceRef, Limits};

pub(crate) struct SourceIndex<'a> { db: &'a mut Connection }
impl<'a> SourceIndex<'a> {
    pub(crate) fn fixture(db: &'a mut Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS repo_source_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            path TEXT NOT NULL, blob TEXT NOT NULL, body TEXT NOT NULL,
            PRIMARY KEY(project,repository,revision,path)
        ) STRICT;")?;
        Ok(Self { db })
    }
    pub(crate) fn ingest(&mut self, source: &SourceRef, body: &str) -> Result<()> {
        if body.len()>65536 || body.contains('\0') { return Err(rusqlite::Error::InvalidQuery); }
        let s=source.snapshot();
        let tx=self.db.transaction()?;
        let exists: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_fixture f
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE f.project=?1 AND f.repository=?2 AND f.revision=?3 AND f.path=?4 AND f.blob=?5 AND f.size=?6)",
            params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str(),body.len() as i64], |r|r.get(0))?;
        if !exists { return Err(rusqlite::Error::InvalidQuery); }
        tx.execute("INSERT INTO repo_source_fixture VALUES (?1,?2,?3,?4,?5,?6)
            ON CONFLICT(project,repository,revision,path) DO UPDATE SET blob=excluded.blob,body=excluded.body",
            params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str(),body])?;
        tx.commit()
    }
    /// Literal case-sensitive search. Returns matching file identities, not full bodies.
    pub(crate) fn search(&self,s:&Snapshot,needle:&str,after:&str,limits:Limits)->Result<Vec<(String,String)>> {
        if needle.is_empty() || needle.len()>256 || needle.contains('\0') || after.len()>240 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut stmt=self.db.prepare("SELECT x.path,x.blob FROM repo_source_fixture x
            JOIN repo_index_fixture f USING(project,repository,revision,path,blob)
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE x.project=?1 AND x.repository=?2 AND x.revision=?3 AND x.path>?4
            AND instr(x.body,?5)>0 ORDER BY x.path LIMIT ?6")?;
        let mut rows=stmt.query(params![s.project(),s.repository(),s.revision().as_str(),after,needle,limits.rows() as i64])?;
        let mut out=Vec::new();
        let mut used=0usize;
        while let Some(row)=rows.next()? {
            let path:String=row.get(0)?;
            let blob:String=row.get(1)?;
            let cost=path.len()+blob.len();
            if used+cost>limits.bytes() { break; }
            used+=cost;
            out.push((path,blob));
        }
        Ok(out)
    }
}
