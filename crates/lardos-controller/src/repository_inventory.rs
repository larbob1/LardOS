//! Private fixture inventory. No production database or authorization.
use rusqlite::{params, Connection, Result};
use crate::repository_knowledge::{Snapshot, SourceRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind { Regular, Executable }
impl FileKind {
    fn as_str(self) -> &'static str {
        match self { Self::Regular => "regular", Self::Executable => "executable" }
    }
}

pub(crate) struct Inventory<'a> { db: &'a mut Connection }
impl<'a> Inventory<'a> {
    pub(crate) fn fixture(db: &'a mut Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS repo_index_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            path TEXT NOT NULL, blob TEXT NOT NULL, size INTEGER NOT NULL CHECK(size >= 0),
            kind TEXT NOT NULL CHECK(kind IN ('regular','executable')),
            PRIMARY KEY(project, repository, revision, path)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS repo_index_retired (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            PRIMARY KEY(project, repository, revision)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS repo_index_ready (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            PRIMARY KEY(project, repository, revision)
        ) STRICT;")?;
        // Reject incompatible older fixture schemas rather than silently losing data.
        db.prepare("SELECT project,repository,revision,path,blob,size,kind FROM repo_index_fixture LIMIT 0")?;
        Ok(Self { db })
    }
    /// Begin a fixture-only replacement. Dropping the session rolls back.
    pub(crate) fn stage(&mut self, snapshot: &Snapshot) -> Result<Staging<'_>> {
        let tx = self.db.transaction()?;
        let retired: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_retired WHERE project=?1 AND repository=?2 AND revision=?3)",
            params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str()], |r| r.get(0))?;
        if retired { return Err(rusqlite::Error::InvalidQuery); }
        tx.execute("DELETE FROM repo_index_fixture WHERE project=?1 AND repository=?2 AND revision=?3",
            params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str()])?;
        // Bound aggregate fixture inventory, including retired snapshots.
        let existing:i64=tx.query_row("SELECT count(*) FROM repo_index_fixture",[],|r|r.get(0))?;
        let remaining=200_000i64.saturating_sub(existing).max(0) as usize;
        Ok(Staging { tx, snapshot: snapshot.clone(), count: 0, capacity: remaining.min(100_000), failed: false })
    }
    pub(crate) fn publish(&mut self, snapshot: &Snapshot, files: &[(SourceRef,i64,FileKind)]) -> Result<()> {
        let mut stage = self.stage(snapshot)?;
        for chunk in files.chunks(100) { stage.append(chunk)?; }
        stage.finish()
    }
    pub(crate) fn page(&self, snapshot: &Snapshot, after: &str, limit: usize) -> Result<Vec<(String,String,i64,String)>> {
        if !(1..=100).contains(&limit) || after.len()>240 { return Err(rusqlite::Error::InvalidQuery); }
        let mut stmt = self.db.prepare("SELECT f.path,f.blob,f.size,f.kind FROM repo_index_fixture f
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE f.project=?1 AND f.repository=?2 AND f.revision=?3 AND f.path>?4
            ORDER BY f.path LIMIT ?5")?;
        let rows = stmt.query_map(params![snapshot.project(),snapshot.repository(),snapshot.revision().as_str(),after,limit as i64],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        rows.collect()
    }
}

pub(crate) struct Staging<'a> {
    tx: rusqlite::Transaction<'a>,
    snapshot: Snapshot,
    count: usize,
    capacity: usize,
    failed: bool,
}
impl Staging<'_> {
    pub(crate) fn append(&mut self, files: &[(SourceRef,i64,FileKind)]) -> Result<()> {
        if self.failed || files.len()>100 || self.count.saturating_add(files.len())>self.capacity ||
            files.iter().any(|(s,n,_)| s.snapshot()!=&self.snapshot || *n<0) {
            self.failed=true;
            return Err(rusqlite::Error::InvalidQuery);
        }
        for (source,size,kind) in files {
            if let Err(e)=self.tx.execute("INSERT INTO repo_index_fixture VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![self.snapshot.project(),self.snapshot.repository(),self.snapshot.revision().as_str(),source.path(),source.blob().as_str(),size,kind.as_str()]) {
                self.failed=true;
                return Err(e);
            }
        }
        self.count+=files.len();
        Ok(())
    }
    pub(crate) fn finish(self) -> Result<()> {
        if self.failed { return Err(rusqlite::Error::InvalidQuery); }
        let ready_count:i64=self.tx.query_row("SELECT count(*) FROM repo_index_ready WHERE NOT (project=?1 AND repository=?2 AND revision=?3)",
            params![self.snapshot.project(),self.snapshot.repository(),self.snapshot.revision().as_str()],|r|r.get(0))?;
        if ready_count>=2048 { return Err(rusqlite::Error::InvalidQuery); }
        self.tx.execute("INSERT OR IGNORE INTO repo_index_ready VALUES (?1,?2,?3)",
            params![self.snapshot.project(),self.snapshot.repository(),self.snapshot.revision().as_str()])?;
        self.tx.commit()
    }
}


/// Stage a complete controller-verified inventory. The callback must validate
/// the active lease and immutable revision; this adapter grants no authority.
#[allow(dead_code)]
pub(crate) fn publish_scoped(
    db: &mut Connection,
    issued: &Snapshot,
    active: &Snapshot,
    files: &[(SourceRef, i64, FileKind)],
    lease_current: impl Fn() -> bool,
) -> Result<()> {
    if issued != active || !lease_current() || files.len() > 4096 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut inventory = Inventory::fixture(db)?;
    let mut stage = inventory.stage(active)?;
    for chunk in files.chunks(100) {
        if !lease_current() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        stage.append(chunk)?;
    }
    if !lease_current() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    // Caller must serialize publication against lease retirement.
    stage.finish()
}

/// Candidate publication boundary. Traversal paths and source identities must
/// originate from the same independently verified immutable revision.
#[allow(dead_code)]
pub(crate) fn publish_complete_scoped(
    db: &mut Connection,
    issued: &Snapshot,
    active: &Snapshot,
    paths: &[String],
    files: &[(SourceRef, i64, FileKind)],
    lease_current: impl Fn() -> bool,
) -> Result<()> {
    if issued != active || paths.len() != files.len() || paths.len() > 4096
        || !lease_current()
        || files.iter().any(|(source, size, _)| source.snapshot() != active || *size < 0)
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let expected: std::collections::BTreeSet<&str> =
        paths.iter().map(String::as_str).collect();
    let actual: std::collections::BTreeSet<&str> =
        files.iter().map(|(source, _, _)| source.path()).collect();
    if expected.len() != paths.len() || actual.len() != files.len() || expected != actual {
        return Err(rusqlite::Error::InvalidQuery);
    }
    publish_scoped(db, issued, active, files, lease_current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_knowledge::Revision;
    fn snap(project: i64, digit: &str) -> Snapshot {
        Snapshot::new(project, "repo", Revision::parse(&digit.repeat(40)).unwrap()).unwrap()
    }
    fn file(s: &Snapshot, path: &str) -> (SourceRef, i64, FileKind) {
        (SourceRef::new(s.clone(), path, Revision::parse(&"b".repeat(40)).unwrap()).unwrap(), 42, FileKind::Regular)
    }
    #[test]
    fn complete_publication_rejects_missing_and_duplicate_paths() {
        let mut db = Connection::open_in_memory().unwrap();
        let s = snap(1, "a");
        let files = [file(&s, "a.rs"), file(&s, "b.rs")];
        assert!(publish_complete_scoped(&mut db, &s, &s, &["a.rs".into()], &files, || true).is_err());
        assert!(publish_complete_scoped(&mut db, &s, &s, &["a.rs".into(), "a.rs".into()], &files, || true).is_err());
        assert!(publish_complete_scoped(&mut db, &s, &s, &["a.rs".into(), "b.rs".into()], &files, || false).is_err());
        let other = snap(2, "a");
        let newer = snap(1, "c");
        for foreign in [&other, &newer] {
            let mixed = [file(&s, "a.rs"), file(foreign, "b.rs")];
            assert!(publish_complete_scoped(&mut db, &s, &s, &["a.rs".into(), "b.rs".into()], &mixed, || true).is_err());
        }
        assert!(publish_complete_scoped(&mut db, &s, &newer, &["a.rs".into(), "b.rs".into()], &files, || true).is_err());
        publish_complete_scoped(&mut db, &s, &s, &["b.rs".into(), "a.rs".into()], &files, || true).unwrap();
        assert_eq!(Inventory::fixture(&mut db).unwrap().page(&s, "", 100).unwrap().len(), 2);
    }
    #[test]
    fn publication_rollback_and_pagination() {
        let mut db = Connection::open_in_memory().unwrap();
        let s = snap(1, "a");
        let mut inv = Inventory::fixture(&mut db).unwrap();
        inv.publish(&s, &[file(&s,"b.rs"),file(&s,"a.rs")]).unwrap();
        assert_eq!(inv.page(&s,"",1).unwrap()[0].0,"a.rs");
        assert_eq!(inv.page(&s,"",1).unwrap()[0].3,"regular");
        assert_eq!(inv.page(&s,"a.rs",1).unwrap()[0].0,"b.rs");
        assert!(inv.page(&s,"b.rs",1).unwrap().is_empty());
        assert!(inv.publish(&s,&[file(&s,"c.rs"),file(&s,"c.rs")]).is_err());
        assert_eq!(inv.page(&s,"",100).unwrap().len(),2);
        assert!(inv.page(&s,"",0).is_err());
    }
    #[test]
    fn dropped_stage_preserves_previous_inventory() {
        let mut db=Connection::open_in_memory().unwrap();
        let s=snap(1,"a");
        let mut inv=Inventory::fixture(&mut db).unwrap();
        inv.publish(&s,&[file(&s,"old.rs")]).unwrap();
        {
            let mut stage=inv.stage(&s).unwrap();
            stage.append(&[file(&s,"new.rs")]).unwrap();
        }
        assert_eq!(inv.page(&s,"",100).unwrap()[0].0,"old.rs");
        let mut stage=inv.stage(&s).unwrap();
        stage.append(&[file(&s,"a.rs")]).unwrap();
        stage.append(&[file(&s,"b.rs")]).unwrap();
        stage.finish().unwrap();
        assert_eq!(inv.page(&s,"",100).unwrap().len(),2);
    }
    #[test]
    fn disk_reopen_preserves_committed_inventory() {
        let dir = std::env::temp_dir().join(format!("lardos-inventory-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
        }
        let cleanup = Cleanup(dir);
        let path = cleanup.0.join("fixture.sqlite");
        let s = snap(1,"a");
        {
            let mut db = Connection::open(&path).unwrap();
            let mut inv = Inventory::fixture(&mut db).unwrap();
            inv.publish(&s,&[file(&s,"committed.rs")]).unwrap();
            let mut stage = inv.stage(&s).unwrap();
            stage.append(&[file(&s,"unfinished.rs")]).unwrap();
        }
        {
            let mut db = Connection::open(&path).unwrap();
            let inv = Inventory::fixture(&mut db).unwrap();
            let rows = inv.page(&s,"",100).unwrap();
            assert_eq!(rows.len(),1);
            assert_eq!(rows[0].0,"committed.rs");
        }
    }
    #[test]
    fn rejects_old_fixture_without_kind() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE repo_index_fixture(project INTEGER, repository TEXT, revision TEXT, path TEXT, blob TEXT, size INTEGER)").unwrap();
        assert!(Inventory::fixture(&mut db).is_err());
    }
    #[test]
    fn isolation_and_reopen() {
        let mut db = Connection::open_in_memory().unwrap();
        let s = snap(1,"a");
        let other = snap(2,"a");
        let newer = snap(1,"c");
        {
            let mut inv = Inventory::fixture(&mut db).unwrap();
            inv.publish(&s,&[file(&s,"a.rs")]).unwrap();
            assert!(inv.publish(&s,&[file(&other,"b.rs")]).is_err());
            inv.publish(&newer,&[file(&newer,"c.rs")]).unwrap();
        }
        let inv = Inventory::fixture(&mut db).unwrap();
        assert!(inv.page(&other,"",100).unwrap().is_empty());
        assert_eq!(inv.page(&s,"",100).unwrap()[0].0,"a.rs");
        assert_eq!(inv.page(&newer,"",100).unwrap()[0].0,"c.rs");
    }
}
