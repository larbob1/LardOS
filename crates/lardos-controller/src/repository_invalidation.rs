//! Candidate-only invalidation; caller must hold controller authorization.
use rusqlite::{Connection,params,Result};
use crate::repository_knowledge::Snapshot;

/// Hide a retired snapshot immediately, before reclaiming its records.
pub(crate) fn retire(db:&mut Connection,s:&Snapshot)->Result<()> {
    let tx=db.transaction()?;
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
    tx.execute("DELETE FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3",
        params![old.project(),old.repository(),old.revision().as_str()])?;
    tx.commit()
}
