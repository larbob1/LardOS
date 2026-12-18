//! Candidate-only invalidation; caller must hold controller authorization.
use rusqlite::{Connection,params,Result};
use crate::repository_knowledge::Snapshot;

/// Hide a retired snapshot immediately, before reclaiming its records.
pub(crate) fn retire(db:&mut Connection,s:&Snapshot)->Result<()> {
    let tx=db.transaction()?;
    tx.execute("INSERT OR IGNORE INTO repo_index_retired VALUES (?1,?2,?3)",
        params![s.project(),s.repository(),s.revision().as_str()])?;
    tx.execute("DELETE FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3",
        params![s.project(),s.repository(),s.revision().as_str()])?;
    tx.commit()
}

/// Reclaim at most budget records per transaction. Retry after interruption.
/// Never remove a published snapshot.
pub(crate) fn reclaim(db:&mut Connection,s:&Snapshot,budget:usize)->Result<usize> {
    if budget==0 || budget>1000 { return Err(rusqlite::Error::InvalidQuery); }
    let tx=db.transaction()?;
    let ready:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3)",
        params![s.project(),s.repository(),s.revision().as_str()],|r|r.get(0))?;
    if ready { return Err(rusqlite::Error::InvalidQuery); }
    let mut removed=0;
    for table in ["repo_summary_refs_fixture","repo_summary_fixture","repo_symbol_fixture","repo_source_fixture","repo_index_fixture"] {
        if removed==budget { break; }
        // Table names are fixed internal constants, never repository input.
        let sql=format!("DELETE FROM {table} WHERE rowid IN (SELECT rowid FROM {table} WHERE project=?1 AND repository=?2 AND revision=?3 LIMIT ?4)");
        removed+=tx.execute(&sql,params![s.project(),s.repository(),s.revision().as_str(),(budget-removed) as i64])?;
    }
    tx.commit()?;
    Ok(removed)
}

/// Retire the prior revision only after the replacement inventory is published.
/// This does not establish completeness of derived source or summary records.
pub(crate) fn transition(db:&mut Connection,old:&Snapshot,new:&Snapshot)->Result<()> {
    if old.project()!=new.project() || old.repository()!=new.repository() || old==new {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let tx=db.transaction()?;
    let ready:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3)",
        params![new.project(),new.repository(),new.revision().as_str()],|r|r.get(0))?;
    if !ready { return Err(rusqlite::Error::InvalidQuery); }
    tx.execute("INSERT OR IGNORE INTO repo_index_retired VALUES (?1,?2,?3)",
        params![old.project(),old.repository(),old.revision().as_str()])?;
    tx.execute("DELETE FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3",
        params![old.project(),old.repository(),old.revision().as_str()])?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_inventory::{Inventory,FileKind};
    use crate::repository_knowledge::{Revision,SourceRef};
    use crate::repository_source_index::SourceIndex;
    use crate::repository_summaries::Summaries;
    #[test]
    fn transition_and_resumable_cleanup() {
        let mut db=Connection::open_in_memory().unwrap();
        let old=Snapshot::new(1,"repo",Revision::parse(&"a".repeat(40)).unwrap()).unwrap();
        let new=Snapshot::new(1,"repo",Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
        let blob=Revision::parse(&"c".repeat(40)).unwrap();
        let a=SourceRef::new(old.clone(),"lib.rs",blob.clone()).unwrap();
        let b=SourceRef::new(new.clone(),"lib.rs",blob).unwrap();
        let body="fn example() {}";
        Inventory::fixture(&mut db).unwrap().publish(&old,&[(a.clone(),body.len() as i64,FileKind::Regular)]).unwrap();
        assert!(transition(&mut db,&old,&new).is_err());
        assert!(reclaim(&mut db,&old,1).is_err());
        Inventory::fixture(&mut db).unwrap().publish(&new,&[(b.clone(),body.len() as i64,FileKind::Regular)]).unwrap();
        {
            let mut index=SourceIndex::fixture(&mut db).unwrap();
            index.ingest(&a,body).unwrap();
            assert!(index.reuse_unchanged(&old,&b).unwrap());
        }
        Summaries::fixture(&mut db).unwrap().put(&old,"architecture","generated",&[a]).unwrap();
        transition(&mut db,&old,&new).unwrap();
        assert!(Inventory::fixture(&mut db).unwrap().page(&old,"",10).unwrap().is_empty());
        assert_eq!(reclaim(&mut db,&old,1).unwrap(),1);
        let mut total=1;
        for _ in 0..10 {
            let n=reclaim(&mut db,&old,1).unwrap();
            total+=n;
            if n==0 { break; }
        }
        assert_eq!(total,5);
        assert_eq!(reclaim(&mut db,&old,1).unwrap(),0);
        assert!(reclaim(&mut db,&new,1).is_err());
        assert!(Inventory::fixture(&mut db).unwrap().publish(&old,&[]).is_err());
        assert_eq!(Inventory::fixture(&mut db).unwrap().page(&new,"",10).unwrap().len(),1);
    }
}
