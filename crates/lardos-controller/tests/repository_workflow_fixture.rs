//! Synthetic contract oracle only. No production adapter, network, Git or database.
//! Replace the reference adapter with controller-backed fixture adapter during integration.
#![forbid(unsafe_code)]

use std::{collections::BTreeMap, fs, io, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        let parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        if !parent.is_absolute() || !parent.is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let root = parent.join(format!("repo-contract-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&root)?;
        Ok(Self(root))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        for name in ["staged", "published", "registry", "registry.next"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault { None, Denied, Interrupted, InvalidRevision, NoSpace, Registration }
#[derive(Debug, PartialEq, Eq)]
enum Outcome { Registered(u64), Existing(u64), Rejected }
trait Adapter {
    fn acquire(&mut self, identity: &str, fault: Fault) -> Outcome;
    fn snapshot(&self) -> Vec<(String, u64)>;
    fn restart(&mut self);
    fn staged(&self) -> bool;
    fn published(&self) -> bool;
}

// Reference oracle exercises fixture assertions, not LardOS implementation.
// Identity inputs below are already validated synthetic canonical identities.
struct Oracle {
    scratch: Scratch,
    records: BTreeMap<String, u64>,
}
impl Oracle {
    fn new() -> Self {
        Self { scratch: Scratch::new().unwrap(), records: BTreeMap::new() }
    }
}
impl Adapter for Oracle {
    fn acquire(&mut self, identity: &str, fault: Fault) -> Outcome {
        if matches!(fault, Fault::Denied | Fault::NoSpace) {
            return Outcome::Rejected;
        }
        if let Some(id) = self.records.get(identity) {
            return Outcome::Existing(*id);
        }
        fs::write(self.scratch.0.join("staged"), b"synthetic repository").unwrap();
        if fault != Fault::None {
            fs::remove_file(self.scratch.0.join("staged")).unwrap();
            return Outcome::Rejected;
        }
        let id = self.records.len() as u64 + 1;
        let mut next = self.records.clone();
        next.insert(identity.to_owned(), id);
        let data = next.iter().map(|(key, id)| format!("{key} {id}\n")).collect::<String>();
        fs::write(self.scratch.0.join("registry.next"), data).unwrap();
        fs::rename(self.scratch.0.join("staged"), self.scratch.0.join("published")).unwrap();
        fs::rename(self.scratch.0.join("registry.next"), self.scratch.0.join("registry")).unwrap();
        self.records = next;
        Outcome::Registered(id)
    }
    fn snapshot(&self) -> Vec<(String, u64)> {
        self.records.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }
    fn restart(&mut self) {
        self.records.clear();
        if let Ok(data) = fs::read_to_string(self.scratch.0.join("registry")) {
            for line in data.lines() {
                let (key, id) = line.split_once(' ').unwrap();
                self.records.insert(key.to_owned(), id.parse().unwrap());
            }
        }
    }
    fn staged(&self) -> bool { self.scratch.0.join("staged").exists() }
    fn published(&self) -> bool { self.scratch.0.join("published").is_file() }
}

fn registration_contract(adapter: &mut impl Adapter) {
    assert!(adapter.snapshot().is_empty());
    let identity = "fixture/repository";
    let Outcome::Registered(id) = adapter.acquire(identity, Fault::None) else {
        panic!("successful acquisition must register");
    };
    assert_eq!(adapter.snapshot(), vec![(identity.to_owned(), id)]);
    assert!(!adapter.staged());
    assert!(adapter.published());
    adapter.restart();
    assert_eq!(adapter.snapshot(), vec![(identity.to_owned(), id)]);
    assert_eq!(adapter.acquire(identity, Fault::None), Outcome::Existing(id));
    assert_eq!(adapter.snapshot().len(), 1);
}

fn failure_contract(adapter: &mut impl Adapter) {
    for fault in [Fault::Denied, Fault::Interrupted, Fault::InvalidRevision, Fault::NoSpace, Fault::Registration] {
        let before = adapter.snapshot();
        let published_before = adapter.published();
        assert_eq!(adapter.acquire("fixture/other", fault), Outcome::Rejected, "{fault:?}");
        assert_eq!(adapter.snapshot(), before, "{fault:?}");
        assert!(!adapter.staged(), "{fault:?}");
        assert_eq!(adapter.published(), published_before, "{fault:?}");
        adapter.restart();
        assert_eq!(adapter.snapshot(), before, "{fault:?}");
    }
}

#[test]
fn reference_registration_contract() {
    registration_contract(&mut Oracle::new());
}
#[test]
fn reference_failure_contract() {
    let mut oracle = Oracle::new();
    registration_contract(&mut oracle);
    failure_contract(&mut oracle);
}

#[test]
fn reference_failures_do_not_publish_empty_registry() {
    let mut oracle = Oracle::new();
    failure_contract(&mut oracle);
    assert!(!oracle.published());
    assert!(oracle.snapshot().is_empty());
}
