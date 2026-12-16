use super::*;
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::Write,
    os::unix::fs::symlink,
    os::unix::fs::DirBuilderExt,
    process::Command,
    sync::atomic::AtomicU64,
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("supervised-{}-{id}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        Self(root)
    }
    fn open(&self) -> Engine {
        Engine::open_in(&self.0).unwrap()
    }
    fn log(&self) -> PathBuf {
        self.0.join(".lardos-supervised/fixture-v1.log")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ready(s: &Engine, mode: Mode) -> u64 {
    s.select().unwrap();
    let id = s.snapshot().id;
    s.approve(id, mode).unwrap();
    id
}

#[test]
fn exact_candidate_survives_reopen_and_owner_decision_is_final() {
    let root = Temp::new();
    let s = root.open();
    assert!(Engine::open_in(&root.0).is_err());
    assert!(s.start(0).is_err());
    let id = ready(&s, Mode::Imported(format!("\n{} ", state::SAMPLE)));
    assert!(s.start(id + 1).is_err());
    assert!(s.select().is_err());
    assert!(s.decide(id, "", true).is_err());
    s.start(id).unwrap();
    let snapshot = s.snapshot();
    assert_eq!(snapshot.stage, Stage::Review);
    assert!(snapshot.detail.contains("5/5"));
    assert!(snapshot.detail.contains("diff --git"));
    assert!(snapshot.detail.contains("No model or compiler"));
    assert_eq!(snapshot.revision.len(), 64);
    assert!(s.start(id).is_err());
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().detail, snapshot.detail);
    assert!(s.decide(id, &"0".repeat(64), true).is_err());
    s.decide(id, &snapshot.revision, true).unwrap();
    assert!(s.decide(id, &snapshot.revision, false).is_err());
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().stage, Stage::Accepted);
    let next = ready(&s, Mode::Rehearsal);
    s.start(next).unwrap();
    assert_eq!(s.snapshot().revision, snapshot.revision);
    assert!(s.decide(id, &snapshot.revision, true).is_err());
    s.decide(next, &snapshot.revision, false).unwrap();
    drop(s);
    assert_eq!(root.open().snapshot().stage, Stage::Rejected);
}

#[test]
fn deny_preapproval_replays_expiry_and_untrusted_instructions() {
    let root = Temp::new();
    let s = root.open();
    s.select().unwrap();
    let id = s.snapshot().id;
    for raw in [
        state::SAMPLE.replace("src/lib.rs", "../other"),
        state::SAMPLE.replace("left + right", "synthetic-private-marker"),
        state::SAMPLE.replace('}', ",\"approve\":true}"),
        "x".repeat(1025),
    ] {
        assert!(s.approve(id, Mode::Imported(raw)).is_err());
    }
    assert!(!String::from_utf8_lossy(&fs::read(root.log()).unwrap())
        .contains("synthetic-private-marker"));
    assert!(s
        .approve(
            id,
            Mode::Local(LocalModel {
                name: "a:cloud".into(),
                digest: "b".repeat(64)
            })
        )
        .is_err());
    s.decide(id, "", false).unwrap();
    assert!(s.approve(id, Mode::Rehearsal).is_err());
    let id = ready(&s, Mode::Rehearsal);
    s.controller().state.since -= state::APPROVAL_SECONDS;
    assert!(s.start(id).is_err());
    assert_eq!(s.snapshot().stage, Stage::Blocked);
    let next = ready(&s, Mode::Rehearsal);
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().stage, Stage::Blocked);
    assert!(s.start(next).is_err());
}

#[test]
fn wrong_answer_is_blocked_and_never_reviewable() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Imported(state::SAMPLE.replace('+', "*")));
    assert!(s.start(id).is_err());
    let snap = s.snapshot();
    assert_eq!(snap.stage, Stage::Blocked);
    assert!(snap.detail.contains("failed arithmetic"));
    assert!(snap.revision.is_empty());
    assert!(s.decide(id, "", true).is_err());
}

#[test]
fn unverified_local_backend_cannot_submit_or_fall_back() {
    let root = Temp::new();
    let s = root.open();
    let model = LocalModel {
        name: "synthetic:fixture".into(),
        digest: "a".repeat(64),
    };
    assert!(require_isolated_inference(&model).is_err());
    let id = ready(&s, Mode::Local(model));
    let reason = s.start(id).unwrap_err();
    println!("local job denied before inference: {reason}");
    let snap = s.snapshot();
    assert_eq!(snap.stage, Stage::Blocked);
    assert!(snap.detail.contains(&reason));
    assert!(!s.controller().journal.job(id).exists());
}

#[test]
fn stop_quarantines_a_finished_worker_and_invalidates_its_ticket() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    let job = s.begin(id).unwrap();
    let result = job.run(&s).unwrap();
    s.stop().unwrap();
    assert!(job.cancel.load(Ordering::Acquire));
    assert!(s.reset(id).is_err());
    assert!(s.finish(&job, Ok(result.clone())).is_err());
    assert_eq!(s.snapshot().stage, Stage::Stopped);
    assert!(s.snapshot().revision.is_empty());
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().stage, Stage::Stopped);
    assert!(s.start(id).is_err());
    assert!(s.select().is_err());
    s.reset(id).unwrap();
    let next = ready(&s, Mode::Rehearsal);
    assert!(s.finish(&job, Ok(result)).is_err());
    assert_eq!(s.snapshot().stage, Stage::Approved);
    s.decide(next, "", false).unwrap();
}

#[test]
fn unclean_exit_parks_durable_intent_without_replay() {
    const KEY: &str = "LARDOS_SYNTHETIC_CRASH_PARENT";
    if let Some(parent) = std::env::var_os(KEY) {
        let s = Engine::open_in(Path::new(&parent)).unwrap();
        let id = ready(&s, Mode::Rehearsal);
        let _inflight = s.begin(id).unwrap();
        std::process::exit(73);
    }
    let root = Temp::new();
    let exit = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .env(KEY, &root.0)
        .args([
            "--exact",
            "supervised::tests::unclean_exit_parks_durable_intent_without_replay",
        ])
        .status()
        .unwrap();
    assert_eq!(exit.code(), Some(73));
    let s = root.open();
    let snap = s.snapshot();
    assert_eq!(snap.stage, Stage::Incident);
    assert!(snap.detail.contains("No replay"));
    assert!(s.start(snap.id).is_err());
    assert!(s.reset(snap.id).is_err());
    assert!(s.stop().is_err());
    assert!(!s.controller().journal.job(snap.id).exists());
    drop(s);
    assert_eq!(root.open().snapshot().stage, Stage::Incident);
}

#[test]
fn altered_checkout_invalidates_a_durable_review() {
    for reopen in [false, true] {
        let root = Temp::new();
        let s = root.open();
        let id = ready(&s, Mode::Rehearsal);
        s.start(id).unwrap();
        let revision = s.snapshot().revision;
        fs::write(s.controller().journal.job(id).join("src/lib.rs"), "changed").unwrap();
        let s = if reopen {
            drop(s);
            root.open()
        } else {
            s
        };
        assert!(s.decide(id, &revision, true).is_err());
        assert_eq!(s.snapshot().stage, Stage::Incident);
    }
}

#[test]
fn interrupted_corrupt_missing_or_redirected_storage_locks_admission() {
    for case in 0..5 {
        let root = Temp::new();
        let s = root.open();
        let id = ready(&s, Mode::Rehearsal);
        let journal = root.log();
        let witness = root.0.join("witness");
        fs::write(&witness, b"unchanged").unwrap();
        match case {
            0 => OpenOptions::new()
                .append(true)
                .open(&journal)
                .unwrap()
                .write_all(b"torn")
                .unwrap(),
            1 => {
                let mut data = fs::read(&journal).unwrap();
                *data.last_mut().unwrap() ^= 1;
                fs::write(&journal, data).unwrap();
            }
            2 => fs::remove_file(&journal).unwrap(),
            3 => {
                fs::remove_file(&journal).unwrap();
                symlink(&witness, &journal).unwrap();
            }
            _ => fs::hard_link(&journal, root.0.join("alias")).unwrap(),
        }
        assert!(s.start(id).is_err());
        assert_eq!(s.snapshot().stage, Stage::Incident);
        drop(s);
        assert!(Engine::open_in(&root.0).is_err());
        assert_eq!(fs::read(witness).unwrap(), b"unchanged");
    }
}

#[test]
fn directory_substitution_between_approval_and_effect_stops_creation() {
    let root = Temp::new();
    let witness = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    let job = s.begin(id).unwrap();
    let store_path = root.log().parent().unwrap().to_owned();
    fs::rename(&store_path, root.0.join("disconnected")).unwrap();
    symlink(&witness.0, &store_path).unwrap();
    assert!(job.run(&s).is_err());
    assert_eq!(s.snapshot().stage, Stage::Incident);
    assert_eq!(fs::read_dir(&witness.0).unwrap().count(), 0);
}

#[test]
fn old_acknowledgment_cannot_reset_a_later_stop() {
    let root = Temp::new();
    let s = root.open();
    s.stop().unwrap();
    let id = s.snapshot().id;
    s.reset(id).unwrap();
    s.stop().unwrap();
    assert!(s.reset(id).is_err());
    assert_eq!(s.snapshot().stage, Stage::Stopped);
}

#[test]
fn interrupted_stop_before_worker_exit_is_not_a_clean_stop() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    let _job = s.begin(id).unwrap();
    s.stop().unwrap();
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().stage, Stage::Incident);
    assert!(s.reset(id).is_err());
}

#[test]
fn stop_interrupts_inflight_verification_before_a_decision() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    s.start(id).unwrap();
    let check = s.begin_accept(id, &s.snapshot().revision).unwrap();
    assert_eq!(s.snapshot().stage, Stage::Verifying);
    s.stop().unwrap();
    assert!(check.cancel.load(Ordering::Acquire));
    assert!(s.verify_accept(&check).is_err());
    drop(s);
    let s = root.open();
    assert_eq!(s.snapshot().stage, Stage::Stopped);
    assert!(!s.snapshot().detail.contains("Accepted @"));
    s.reset(id).unwrap();
}

#[test]
fn worker_creation_failure_consumes_approval_without_arming_a_retry() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    let _job = s.begin(id).unwrap();
    s.no_worker();
    assert_eq!(s.snapshot().stage, Stage::Blocked);
    assert!(s.start(id).is_err());
    s.stop().unwrap();
    s.reset(id).unwrap();
}

#[test]
fn arithmetic_evidence_cannot_be_attributed_to_a_local_model() {
    let root = Temp::new();
    let s = root.open();
    let id = ready(&s, Mode::Rehearsal);
    let job = s.begin(id).unwrap();
    let evidence = job.run(&s).unwrap();
    let mut forged = s.controller().state.clone();
    forged.mode = Some(Mode::Local(LocalModel {
        name: "fixture".into(),
        digest: "a".repeat(64),
    }));
    assert!(forged
        .apply(Event {
            id,
            at: now().unwrap(),
            action: Action::Tested(evidence)
        })
        .is_err());
    assert_eq!(forged.stage, Stage::Running);
}

#[test]
fn source_editor_cannot_change_tests_or_supply_arbitrary_code() {
    let base = fixture_source();
    let good = base.replacen("left -", "left +", 1);
    assert_eq!(source_proposal(&good).unwrap(), state::SAMPLE);
    for invalid in [
        base,
        good.replace("5);", "6);"),
        format!("{good}fn extra() {{}}"),
        good.replace("left + right", "unreachable!()"),
        good.replace('+', "＋"),
    ] {
        assert!(source_proposal(&invalid).is_err());
    }
}
