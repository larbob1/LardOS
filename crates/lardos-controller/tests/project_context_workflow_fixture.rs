//! Reference contract tests, not production UI/controller integration.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Context {
    id: u64,
    revision: u64,
    generation: u64,
}

trait Workflow {
    fn open(&mut self, id: u64, snapshot: u64, owner: bool) -> Option<Context>;
    fn deliver(&self, issued: Context) -> bool;
    fn stop(&mut self);
    fn active(&self) -> Option<Context>;
}

#[derive(Default)]
struct Reference {
    generation: u64,
    active: Option<Context>,
    stopped: bool,
}

impl Workflow for Reference {
    fn open(&mut self, id: u64, snapshot: u64, owner: bool) -> Option<Context> {
        if self.stopped || !owner || snapshot != 7 || !matches!(id, 1 | 2) {
            return None;
        }
        self.generation = self.generation.checked_add(1)?;
        let context = Context {
            id,
            revision: 7,
            generation: self.generation,
        };
        self.active = Some(context);
        Some(context)
    }

    fn deliver(&self, issued: Context) -> bool {
        !self.stopped && self.active == Some(issued)
    }

    fn stop(&mut self) {
        self.stopped = true;
        self.active = None;
    }

    fn active(&self) -> Option<Context> {
        self.active
    }
}

fn selection_contract(workflow: &mut impl Workflow) {
    assert_eq!(workflow.open(1, 6, true), None);
    assert_eq!(workflow.open(1, 7, false), None);
    assert_eq!(workflow.open(99, 7, true), None);
    assert_eq!(workflow.active(), None);

    let a = workflow.open(1, 7, true).expect("confirmed A");
    assert_eq!(workflow.active(), Some(a));
    assert!(workflow.deliver(a));
    assert_eq!(workflow.open(2, 6, true), None);
    assert_eq!(workflow.active(), Some(a));

    let b = workflow.open(2, 7, true).expect("confirmed B");
    assert!(!workflow.deliver(a));
    assert!(workflow.deliver(b));

    let b_again = workflow.open(2, 7, true).expect("reactivated B");
    assert_ne!(b, b_again);
    assert!(!workflow.deliver(b));
    assert!(workflow.deliver(b_again));

    workflow.stop();
    assert_eq!(workflow.active(), None);
    assert!(!workflow.deliver(b_again));
    assert_eq!(workflow.open(1, 7, true), None);
}

#[test]
fn reference_selection_switch_and_stop_contract() {
    selection_contract(&mut Reference::default());
}
