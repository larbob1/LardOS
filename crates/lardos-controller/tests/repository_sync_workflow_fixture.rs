//! Reference oracle only; no Git, network, real authorization or durable effects.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Update {
    request: u64,
    from: u64,
    to: u64,
    generation: u64,
    expires: u64,
}

#[derive(Default)]
struct Reference {
    head: u64,
    fetched: Option<u64>,
    approval: Option<Update>,
    generation: u64,
    consumed: u64,
    stopped: bool,
    dirty: bool,
}

impl Reference {
    fn fetch(&mut self, revision: u64) -> bool {
        if self.stopped {
            return false;
        }
        self.fetched = Some(revision);
        self.approval = None;
        true
    }

    fn approve(&mut self, update: Update, owner: bool, now: u64) -> bool {
        if !owner || !self.valid(update, now) {
            return false;
        }
        self.approval = Some(update);
        true
    }

    fn valid(&self, update: Update, now: u64) -> bool {
        !self.stopped
            && !self.dirty
            && update.request > self.consumed
            && update.generation == self.generation
            && update.from == self.head
            && Some(update.to) == self.fetched
            && now < update.expires
    }

    fn execute(&mut self, update: Update, now: u64) -> bool {
        if self.approval != Some(update) || !self.valid(update, now) {
            return false;
        }
        self.approval = None;
        self.consumed = update.request;
        self.head = update.to;
        true
    }

    fn stop(&mut self) {
        self.stopped = true;
        self.approval = None;
        self.fetched = None;
    }

    fn publish(&self, generation: u64, revision: u64) -> bool {
        !self.stopped && self.generation == generation && self.head == revision
    }
}

#[test]
fn reference_fetch_update_approval_and_stop() {
    let mut state = Reference { head: 1, generation: 7, ..Reference::default() };
    let update = Update { request: 1, from: 1, to: 2, generation: 7, expires: 10 };
    assert!(state.fetch(2));
    assert_eq!(state.head, 1);
    assert!(!state.execute(update, 1));
    assert!(!state.approve(update, false, 1));
    assert!(state.approve(update, true, 1));
    assert!(!state.execute(Update { to: 3, ..update }, 1));
    assert!(!state.execute(update, 10));
    state.dirty = true;
    assert!(!state.execute(update, 2));
    state.dirty = false;
    assert!(state.fetch(2));
    assert!(!state.execute(update, 2));
    assert!(state.approve(update, true, 2));
    assert!(state.execute(update, 2));
    assert_eq!(state.head, 2);
    assert!(!state.execute(update, 2));
    assert!(!state.publish(7, 1));
    assert!(state.publish(7, 2));
    state.stop();
    assert!(!state.publish(7, 2));
    assert!(!state.fetch(3));
    assert_eq!(state.head, 2);
}
