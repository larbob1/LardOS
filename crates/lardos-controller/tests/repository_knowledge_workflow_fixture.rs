//! Reference contract only; does not exercise Git, SQLite or production authority.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Snapshot {
    project: u64,
    revision: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Fact {
    snapshot: Snapshot,
    path: &'static str,
    text: &'static str,
}

trait Knowledge {
    fn select(&mut self, snapshot: Snapshot);
    fn publish(&mut self, snapshot: Snapshot, facts: Vec<Fact>, interrupted: bool) -> bool;
    fn search(&self, snapshot: Snapshot, query: &str, rows: usize, bytes: usize) -> Vec<Fact>;
}

#[derive(Default)]
struct Reference {
    active: Option<Snapshot>,
    facts: Vec<Fact>,
}

impl Knowledge for Reference {
    fn select(&mut self, snapshot: Snapshot) {
        self.active = Some(snapshot);
    }

    fn publish(&mut self, snapshot: Snapshot, facts: Vec<Fact>, interrupted: bool) -> bool {
        if interrupted || self.active != Some(snapshot)
            || facts.iter().any(|fact| fact.snapshot != snapshot)
        {
            return false;
        }
        self.facts.retain(|fact| fact.snapshot != snapshot);
        self.facts.extend(facts);
        true
    }

    fn search(&self, snapshot: Snapshot, query: &str, rows: usize, bytes: usize) -> Vec<Fact> {
        if self.active != Some(snapshot) || rows == 0 || bytes == 0 {
            return Vec::new();
        }
        let mut remaining = bytes;
        let mut result = Vec::new();
        for fact in &self.facts {
            if fact.snapshot != snapshot || !fact.text.contains(query) {
                continue;
            }
            let size = fact.path.len() + fact.text.len();
            if result.len() == rows || size > remaining {
                break;
            }
            remaining -= size;
            result.push(fact.clone());
        }
        result
    }
}

fn revision_contract(index: &mut impl Knowledge) {
    let a1 = Snapshot { project: 1, revision: "a1" };
    let a2 = Snapshot { project: 1, revision: "a2" };
    let b1 = Snapshot { project: 2, revision: "a1" };
    let old = Fact { snapshot: a1, path: "src/lib.rs", text: "old symbol" };
    let new = Fact { snapshot: a2, path: "src/lib.rs", text: "new symbol" };
    let other = Fact { snapshot: b1, path: "src/lib.rs", text: "other symbol" };

    index.select(a1);
    assert!(index.publish(a1, vec![old.clone()], false));
    assert_eq!(index.search(a1, "symbol", 1, 100), vec![old.clone()]);
    assert!(index.search(a1, "symbol", 1, 1).is_empty());
    assert!(index.search(a1, "symbol", 0, 100).is_empty());
    assert!(!index.publish(a1, vec![other], false));
    assert_eq!(index.search(a1, "symbol", 1, 100), vec![old.clone()]);
    assert!(index.search(b1, "symbol", 1, 100).is_empty());

    index.select(a2);
    assert!(index.search(a1, "symbol", 1, 100).is_empty());
    assert!(!index.publish(a1, vec![old], false));
    assert!(!index.publish(a2, vec![new.clone()], true));
    assert!(index.search(a2, "symbol", 1, 100).is_empty());
    assert!(index.publish(a2, vec![new.clone()], false));
    assert_eq!(index.search(a2, "symbol", 1, 100), vec![new]);
    assert!(index.search(a2, "old", 1, 100).is_empty());
}

#[test]
fn reference_revision_publication_and_retrieval() {
    revision_contract(&mut Reference::default());
}
