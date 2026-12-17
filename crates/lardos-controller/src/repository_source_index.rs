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
        ) STRICT;
        CREATE TABLE IF NOT EXISTS repo_symbol_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            path TEXT NOT NULL, blob TEXT NOT NULL, line INTEGER NOT NULL,
            kind TEXT NOT NULL, name TEXT NOT NULL,
            PRIMARY KEY(project,repository,revision,path,line,kind,name)
        ) STRICT;
        CREATE INDEX IF NOT EXISTS repo_symbol_name_fixture ON repo_symbol_fixture(project,repository,revision,name,path,line);")?;
        Ok(Self { db })
    }
    pub(crate) fn ingest(&mut self, source: &SourceRef, body: &str) -> Result<()> {
        self.ingest_scoped(source.snapshot(), source, body, || true)
    }
    /// Fixture candidate; caller verifies bytes and serializes lease retirement.
    pub(crate) fn ingest_scoped(&mut self, active: &Snapshot, source: &SourceRef,
        body: &str, lease_current: impl Fn() -> bool) -> Result<()> {
        if source.snapshot() != active || !lease_current() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if body.len()>65536 || body.contains('\0') { return Err(rusqlite::Error::InvalidQuery); }
        let s=source.snapshot();
        let tx=self.db.transaction()?;
        let exists: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_fixture f
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE f.project=?1 AND f.repository=?2 AND f.revision=?3 AND f.path=?4 AND f.blob=?5 AND f.size=?6)",
            params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str(),body.len() as i64], |r|r.get(0))?;
        if !exists { return Err(rusqlite::Error::InvalidQuery); }
        // Fixture-wide ceilings include historical revisions and all projects.
        // Exclude the replaced row so re-ingestion does not double count.
        let (count, bytes):(i64,i64)=tx.query_row(
            "SELECT count(*),coalesce(sum(length(CAST(body AS BLOB))),0)
             FROM repo_source_fixture WHERE NOT (project=?1 AND repository=?2 AND revision=?3 AND path=?4)",
            params![s.project(),s.repository(),s.revision().as_str(),source.path()],
            |r|Ok((r.get(0)?,r.get(1)?)))?;
        if count>=4096 || bytes.saturating_add(body.len() as i64)>64*1024*1024 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let symbols:i64=tx.query_row(
            "SELECT count(*) FROM repo_symbol_fixture WHERE NOT (project=?1 AND repository=?2 AND revision=?3 AND path=?4)",
            params![s.project(),s.repository(),s.revision().as_str(),source.path()], |r|r.get(0))?;
        let incoming=if source.path().ends_with(".rs") { rust_candidates(body).count() as i64 } else { 0 };
        if symbols.saturating_add(incoming)>100_000 { return Err(rusqlite::Error::InvalidQuery); }
        tx.execute("INSERT INTO repo_source_fixture VALUES (?1,?2,?3,?4,?5,?6)
            ON CONFLICT(project,repository,revision,path) DO UPDATE SET blob=excluded.blob,body=excluded.body",
            params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str(),body])?;
        tx.execute("DELETE FROM repo_symbol_fixture WHERE project=?1 AND repository=?2 AND revision=?3 AND path=?4",
            params![s.project(),s.repository(),s.revision().as_str(),source.path()])?;
        if source.path().ends_with(".rs") {
            for (line,kind,name) in rust_candidates(body) {
                tx.execute("INSERT INTO repo_symbol_fixture VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str(),line,kind,name])?;
            }
        }
        if !lease_current() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        tx.commit()
    }
    /// Reuse cached bytes for one unchanged file from a published prior revision.
    /// Caller must establish verified inventories and exclusive controller ownership.
    pub(crate) fn reuse_unchanged(&mut self,old:&Snapshot,target:&SourceRef)->Result<bool> {
        let new=target.snapshot();
        if old.project()!=new.project() || old.repository()!=new.repository() || old==new {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut stmt=self.db.prepare("SELECT x.body FROM repo_source_fixture x
            JOIN repo_index_fixture f USING(project,repository,revision,path,blob)
            JOIN repo_index_ready r USING(project,repository,revision)
            JOIN repo_index_fixture n ON n.project=x.project AND n.repository=x.repository
                AND n.path=x.path AND n.blob=x.blob AND n.size=f.size
            JOIN repo_index_ready nr ON nr.project=n.project AND nr.repository=n.repository AND nr.revision=n.revision
            WHERE x.project=?1 AND x.repository=?2 AND x.revision=?3 AND x.path=?4 AND x.blob=?5
                AND n.revision=?6 AND length(CAST(x.body AS BLOB))=f.size")?;
        let mut rows=stmt.query(params![old.project(),old.repository(),old.revision().as_str(),target.path(),target.blob().as_str(),new.revision().as_str()])?;
        let body:Option<String>=match rows.next()? { Some(row)=>Some(row.get(0)?),None=>None };
        drop(rows);
        drop(stmt);
        match body { Some(body)=>{self.ingest(target,&body)?;Ok(true)},None=>Ok(false) }
    }
    /// Exact-name candidate lookup; never represents compiler resolution.
    pub(crate) fn symbols(&self,s:&Snapshot,name:&str,limits:Limits)->Result<Vec<(String,String,i64,String)>> {
        if name.is_empty() || name.len()>128 { return Err(rusqlite::Error::InvalidQuery); }
        let mut stmt=self.db.prepare("SELECT x.path,x.blob,x.line,x.kind FROM repo_symbol_fixture x
            JOIN repo_index_fixture f USING(project,repository,revision,path,blob)
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE x.project=?1 AND x.repository=?2 AND x.revision=?3 AND x.name=?4
            ORDER BY x.path,x.line,x.kind LIMIT ?5")?;
        let mut rows=stmt.query(params![s.project(),s.repository(),s.revision().as_str(),name,limits.rows() as i64])?;
        let mut out=Vec::new();
        let mut used=0;
        while let Some(row)=rows.next()? {
            let item:(String,String,i64,String)=(row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?);
            used+=item.0.len()+item.1.len()+item.3.len()+8;
            if used>limits.bytes() { break; }
            out.push(item);
        }
        Ok(out)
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

// Deliberately conservative line heuristic; comments, strings, macros and
// multiline declarations are not fully parsed. Results are candidates only.
fn rust_candidates(body:&str)->impl Iterator<Item=(i64,&str,&str)> {
    body.lines().enumerate().filter_map(|(i,line)| {
        let mut rest=line.trim_start();
        if let Some(r)=rest.strip_prefix("pub ") { rest=r.trim_start(); }
        if let Some(r)=rest.strip_prefix("pub(crate) ") { rest=r.trim_start(); }
        for prefix in ["async ","unsafe "] {
            if let Some(r)=rest.strip_prefix(prefix) { rest=r.trim_start(); }
        }
        let (kind,tail)=rest.split_once(char::is_whitespace)?;
        if !matches!(kind,"fn"|"struct"|"enum"|"trait"|"type"|"mod"|"const"|"static") { return None; }
        let tail=tail.trim_start();
        let n=tail.bytes().take_while(|b|b.is_ascii_alphanumeric()||*b==b'_').count();
        if n==0 || n>128 || tail.as_bytes()[0].is_ascii_digit() { return None; }
        Some(((i+1) as i64,kind,&tail[..n]))
    }).take(2048)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_inventory::{Inventory,FileKind};
    use crate::repository_knowledge::Revision;
    #[test]
    fn source_and_symbol_search_is_revision_scoped() {
        let mut db=Connection::open_in_memory().unwrap();
        let s=Snapshot::new(1,"repo",Revision::parse(&"a".repeat(40)).unwrap()).unwrap();
        let other=Snapshot::new(1,"repo",Revision::parse(&"c".repeat(40)).unwrap()).unwrap();
        let source=SourceRef::new(s.clone(),"lib.rs",Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
        let body="pub fn hello() {}\nstruct Example;\n";
        {
            let mut inv=Inventory::fixture(&mut db).unwrap();
            inv.publish(&s,&[(source.clone(),body.len() as i64,FileKind::Regular)]).unwrap();
        }
        let mut index=SourceIndex::fixture(&mut db).unwrap();
        assert!(index.ingest(&source,"wrong length").is_err());
        index.ingest(&source,body).unwrap();
        let limits=Limits::new(10,4096).unwrap();
        assert_eq!(index.search(&s,"fn hello","",limits).unwrap().len(),1);
        assert!(index.search(&s,"FN HELLO","",limits).unwrap().is_empty());
        assert!(index.search(&other,"hello","",limits).unwrap().is_empty());
        assert_eq!(index.symbols(&s,"hello",limits).unwrap()[0].2,1);
        assert_eq!(index.symbols(&s,"Example",limits).unwrap()[0].3,"struct");
        assert!(index.symbols(&other,"hello",limits).unwrap().is_empty());
        assert!(index.search(&s,"hello","",Limits::new(1,1).unwrap()).unwrap().is_empty());
        let missing=SourceRef::new(s.clone(),"missing.rs",source.blob().clone()).unwrap();
        assert!(index.ingest(&missing,body).is_err());
    }
}
