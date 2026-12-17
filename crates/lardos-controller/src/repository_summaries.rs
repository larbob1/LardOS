//! Isolated fixture storage for generated interpretations, not verified facts.
use rusqlite::{params, Connection, Result};
use crate::repository_knowledge::{Snapshot, SourceRef, Revision, Limits, KnowledgeRecord};

pub(crate) struct Summaries<'a> { db: &'a mut Connection }
impl<'a> Summaries<'a> {
    pub(crate) fn fixture(db: &'a mut Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS repo_summary_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            topic TEXT NOT NULL, body TEXT NOT NULL,
            PRIMARY KEY(project,repository,revision,topic)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS repo_summary_refs_fixture (
            project INTEGER NOT NULL, repository TEXT NOT NULL, revision TEXT NOT NULL,
            topic TEXT NOT NULL, path TEXT NOT NULL, blob TEXT NOT NULL,
            PRIMARY KEY(project,repository,revision,topic,path)
        ) STRICT;")?;
        Ok(Self { db })
    }
    pub(crate) fn put(&mut self,s:&Snapshot,topic:&str,body:&str,sources:&[SourceRef])->Result<()> {
        if topic.is_empty() || topic.len()>128 || topic.contains('\0') || body.contains('\0') || body.is_empty() || body.len()>16384 ||
            sources.is_empty() || sources.len()>32 || sources.iter().any(|r|r.snapshot()!=s) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let tx=self.db.transaction()?;
        let count:i64=tx.query_row("SELECT count(*) FROM repo_summary_fixture WHERE NOT
            (project=?1 AND repository=?2 AND revision=?3 AND topic=?4)",
            params![s.project(),s.repository(),s.revision().as_str(),topic],|r|r.get(0))?;
        if count>=1024 { return Err(rusqlite::Error::InvalidQuery); }
        tx.execute("DELETE FROM repo_summary_refs_fixture WHERE project=?1 AND repository=?2 AND revision=?3 AND topic=?4",
            params![s.project(),s.repository(),s.revision().as_str(),topic])?;
        for source in sources {
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_fixture f
                JOIN repo_index_ready r USING(project,repository,revision)
                WHERE f.project=?1 AND f.repository=?2 AND f.revision=?3 AND f.path=?4 AND f.blob=?5)",
                params![s.project(),s.repository(),s.revision().as_str(),source.path(),source.blob().as_str()],|r|r.get(0))?;
            if !exists { return Err(rusqlite::Error::InvalidQuery); }
            tx.execute("INSERT INTO repo_summary_refs_fixture VALUES (?1,?2,?3,?4,?5,?6)",
                params![s.project(),s.repository(),s.revision().as_str(),topic,source.path(),source.blob().as_str()])?;
        }
        tx.execute("INSERT INTO repo_summary_fixture VALUES (?1,?2,?3,?4,?5)
            ON CONFLICT(project,repository,revision,topic) DO UPDATE SET body=excluded.body",
            params![s.project(),s.repository(),s.revision().as_str(),topic,body])?;
        tx.commit()
    }
    pub(crate) fn get(&self,s:&Snapshot,topic:&str,limits:Limits)->Result<KnowledgeRecord> {
        if topic.is_empty() || topic.len()>128 || topic.contains('\0') { return Err(rusqlite::Error::InvalidQuery); }
        let body:String=self.db.query_row("SELECT body FROM repo_summary_fixture
            WHERE project=?1 AND repository=?2 AND revision=?3 AND topic=?4",
            params![s.project(),s.repository(),s.revision().as_str(),topic],|r|r.get(0))?;
        let mut stmt=self.db.prepare("SELECT x.path,x.blob, EXISTS(SELECT 1 FROM repo_index_fixture f
            JOIN repo_index_ready r USING(project,repository,revision)
            WHERE f.project=x.project AND f.repository=x.repository AND f.revision=x.revision AND f.path=x.path AND f.blob=x.blob)
            FROM repo_summary_refs_fixture x WHERE x.project=?1 AND x.repository=?2 AND x.revision=?3 AND x.topic=?4 ORDER BY x.path LIMIT 33")?;
        let mut rows=stmt.query(params![s.project(),s.repository(),s.revision().as_str(),topic])?;
        let mut sources=Vec::new();
        let mut bytes=body.len();
        while let Some(row)=rows.next()? {
            let path:String=row.get(0)?;
            let blob:String=row.get(1)?;
            if !row.get::<_,bool>(2)? { return Err(rusqlite::Error::InvalidQuery); }
            bytes=bytes.saturating_add(path.len()+blob.len());
            if bytes>limits.bytes() || sources.len()>=limits.rows() || sources.len()>=32 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let revision=Revision::parse(&blob).map_err(|_|rusqlite::Error::InvalidQuery)?;
            sources.push(SourceRef::new(s.clone(),&path,revision).map_err(|_|rusqlite::Error::InvalidQuery)?);
        }
        let record=KnowledgeRecord::GeneratedSummary { snapshot:s.clone(),sources,text:body };
        record.validate(s,limits).map_err(|_|rusqlite::Error::InvalidQuery)?;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_inventory::{Inventory,FileKind};
    #[test]
    fn summary_provenance_and_rollback() {
        let mut db=Connection::open_in_memory().unwrap();
        let s=Snapshot::new(1,"repo",Revision::parse(&"a".repeat(40)).unwrap()).unwrap();
        let other=Snapshot::new(2,"repo",s.revision().clone()).unwrap();
        let source=SourceRef::new(s.clone(),"lib.rs",Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
        {
            let mut inv=Inventory::fixture(&mut db).unwrap();
            inv.publish(&s,&[(source.clone(),42,FileKind::Regular)]).unwrap();
        }
        let mut store=Summaries::fixture(&mut db).unwrap();
        store.put(&s,"architecture","generated description",&[source.clone()]).unwrap();
        assert!(store.put(&s,"bad\0topic","description",&[source.clone()]).is_err());
        assert!(store.put(&s,"architecture","bad\0body",&[source.clone()]).is_err());
        assert!(store.put(&s,"architecture","replacement",&[source.clone(),source.clone()]).is_err());
        let limits=Limits::new(32,4096).unwrap();
        assert_eq!(store.get(&s,"architecture",limits).unwrap(),KnowledgeRecord::GeneratedSummary {
            snapshot:s.clone(),sources:vec![source],text:"generated description".into()
        });
        assert!(store.get(&other,"architecture",limits).is_err());
        assert!(store.get(&s,"architecture",Limits::new(1,1).unwrap()).is_err());
        drop(store);
        Inventory::fixture(&mut db).unwrap().publish(&s,&[]).unwrap();
        assert!(Summaries::fixture(&mut db).unwrap().get(&s,"architecture",limits).is_err());
    }
}
