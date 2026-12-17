//! Fixture-only retrieval. Not an authorization boundary.
use rusqlite::{Connection, Result, params};
use crate::repository_knowledge::{Snapshot, Limits, KnowledgeRecord};
use crate::repository_inventory::Inventory;
use crate::repository_source_index::SourceIndex;
use crate::repository_summaries::Summaries;

pub(crate) enum Query<'a> {
    Inventory { after: &'a str },
    Literal { needle: &'a str, after: &'a str },
    Symbol { name: &'a str },
    Summary { topic: &'a str },
}
pub(crate) enum Hit {
    File { path: String, blob: String, size: i64, kind: String },
    Source { path: String, blob: String },
    Symbol { path: String, blob: String, line: i64, kind: String },
    Summary(KnowledgeRecord),
}
pub(crate) struct Response {
    pub snapshot: Snapshot,
    pub hits: Vec<Hit>,
    pub possibly_truncated: bool,
}
pub(crate) fn retrieve(db:&mut Connection,s:&Snapshot,q:Query<'_>,limits:Limits,
    cancelled:impl Fn()->bool)->Result<Response> {
    if cancelled() { return Err(rusqlite::Error::InvalidQuery); }
    Inventory::fixture(db)?;
    let ready:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM repo_index_ready WHERE project=?1 AND repository=?2 AND revision=?3)",
        params![s.project(),s.repository(),s.revision().as_str()],|r|r.get(0))?;
    if !ready { return Err(rusqlite::Error::InvalidQuery); }
    let mut inventory_more=None;
    let candidates:Vec<Hit>=match q {
        Query::Inventory{after}=>{
            let inv=Inventory::fixture(db)?;
            let page=inv.page(s,after,limits.rows())?;
            let more=if page.len()==limits.rows() {
                !inv.page(s,&page.last().unwrap().0,1)?.is_empty()
            } else { false };
            inventory_more=Some(more);
            page.into_iter().map(|(path,blob,size,kind)|Hit::File{path,blob,size,kind}).collect()
        },
        Query::Literal{needle,after}=>SourceIndex::fixture(db)?.search(s,needle,after,limits)?
            .into_iter().map(|(path,blob)|Hit::Source{path,blob}).collect(),
        Query::Symbol{name}=>SourceIndex::fixture(db)?.symbols(s,name,limits)?
            .into_iter().map(|(path,blob,line,kind)|Hit::Symbol{path,blob,line,kind}).collect(),
        Query::Summary{topic}=>vec![Hit::Summary(Summaries::fixture(db)?.get(s,topic,limits)?)],
    };
    let mut used=0usize;
    let mut hits=Vec::new();
    // Conservative flag: underlying queries can truncate on their own budgets.
    let mut possibly_truncated=inventory_more.unwrap_or(true);
    for hit in candidates {
        if cancelled() { return Err(rusqlite::Error::InvalidQuery); }
        let cost=match &hit {
            Hit::File{path,blob,kind,..}|Hit::Symbol{path,blob,kind,..}=>path.len()+blob.len()+kind.len()+8,
            Hit::Source{path,blob}=>path.len()+blob.len(),
            Hit::Summary(KnowledgeRecord::GeneratedSummary{sources,text,..})=>
                text.len()+sources.iter().map(|r|r.path().len()+r.blob().as_str().len()).sum::<usize>(),
            Hit::Summary(_)=>return Err(rusqlite::Error::InvalidQuery),
        };
        if hits.len()>=limits.rows() || used.saturating_add(cost)>limits.bytes() { possibly_truncated=true; break; }
        used+=cost;
        if matches!(&hit,Hit::Summary(_)) { possibly_truncated=false; }
        hits.push(hit);
    }
    if cancelled() { return Err(rusqlite::Error::InvalidQuery); }
    Ok(Response{snapshot:s.clone(),hits,possibly_truncated})
}


/// Candidate controller adapter: bind every retrieval to the issued snapshot
/// and recheck the caller's lease predicate before returning any data.
/// The predicate must be supplied by the controller, not by model input.
#[allow(dead_code)]
pub(crate) fn retrieve_scoped(
    db: &mut Connection,
    issued: &Snapshot,
    active: &Snapshot,
    query: Query<'_>,
    limits: Limits,
    lease_current: impl Fn() -> bool,
) -> Result<Response> {
    if issued != active || !lease_current() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let response = retrieve(db, active, query, limits, || !lease_current())?;
    if &response.snapshot != issued || !lease_current() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_knowledge::{Revision,SourceRef};
    use crate::repository_inventory::FileKind;
    #[test]
    fn retrieval_budget_and_cancellation() {
        let mut db=Connection::open_in_memory().unwrap();
        let s=Snapshot::new(1,"repo",Revision::parse(&"a".repeat(40)).unwrap()).unwrap();
        let source=SourceRef::new(s.clone(),"lib.rs",Revision::parse(&"b".repeat(40)).unwrap()).unwrap();
        Inventory::fixture(&mut db).unwrap().publish(&s,&[(source,42,FileKind::Regular)]).unwrap();
        let result=retrieve(&mut db,&s,Query::Inventory{after:""},Limits::new(1,4096).unwrap(),||false).unwrap();
        assert_eq!(result.snapshot,s);
        assert_eq!(result.hits.len(),1);
        assert!(!result.possibly_truncated);
        assert!(matches!(&result.hits[0],Hit::File{path,..} if path=="lib.rs"));
        let result=retrieve(&mut db,&s,Query::Inventory{after:""},Limits::new(1,1).unwrap(),||false).unwrap();
        assert!(result.hits.is_empty());
        assert!(result.possibly_truncated);
        assert!(retrieve(&mut db,&s,Query::Inventory{after:""},Limits::new(1,4096).unwrap(),||true).is_err());
        crate::repository_invalidation::retire(&mut db,&s).unwrap();
        assert!(retrieve(&mut db,&s,Query::Inventory{after:""},Limits::new(1,4096).unwrap(),||false).is_err());
    }
}
