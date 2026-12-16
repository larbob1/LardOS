//! The harness tests the actual process entry point in a generated portable
//! directory. No desktop, provider, installed model, user project or network.
#![forbid(unsafe_code)]
#[cfg(target_os = "linux")]
fn main() {
    use lardos_controller::supervised::{handle_service_request, Mode, Stage, Supervisor};
    use std::{
        env, fs,
        os::unix::fs::DirBuilderExt,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    handle_service_request();
    if env::args().nth(1).as_deref() == Some("--disposable-parent") {
        let app = Supervisor::open().expect("private controller handshake");
        app.select().unwrap();
        let id = app.snapshot().id;
        app.approve(id, Mode::Rehearsal).unwrap();
        app.start(id).unwrap();
        let evidence = app.snapshot();
        assert_eq!(evidence.stage, Stage::Review);
        assert!(evidence.detail.contains("5/5"));
        assert!(app.decide(id, &"0".repeat(64), true).is_err());
        app.decide(id, &evidence.revision, true).unwrap();
        drop(app);
        let app = Supervisor::open().unwrap();
        assert_eq!(app.snapshot().stage, Stage::Accepted);
        app.select().unwrap();
        let check = app.snapshot().id;
        app.approve(
            check,
            Mode::BuildCheck(
                r#"{"tool":"propose_patch","path":"src/lib.rs","patch":"left + right"}"#.into(),
            ),
        )
        .unwrap();
        assert!(app.start(check).is_err());
        let blocked = app.snapshot();
        assert_eq!(blocked.stage, Stage::Blocked);
        assert_eq!(blocked.revision, evidence.revision);
        assert!(blocked.detail.contains("No compiled evidence"));
        assert!(app.decide(check, &blocked.revision, true).is_err());
        drop(app);
        let app = Supervisor::open().unwrap();
        assert_eq!(app.snapshot().detail, blocked.detail);
        app.select().unwrap();
        app.approve(app.snapshot().id, Mode::Rehearsal).unwrap();
        // An approved job must lose authority when the GUI channel closes.
        drop(app);
        let app = Supervisor::open().unwrap();
        assert_eq!(app.snapshot().stage, Stage::Stopped);
        assert!(app.select().is_err());
        app.reset(app.snapshot().id).unwrap();
        assert_eq!(app.snapshot().stage, Stage::Idle);
        return;
    }
    let exe = env::current_exe().unwrap();
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = exe.parent().unwrap().join(format!("ipc-fixture-{tick}"));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let child = root.join("fixture-process");
    fs::copy(exe, &child).unwrap();
    let status = Command::new(&child)
        .env_clear()
        .arg("--disposable-parent")
        .status()
        .unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(status.success());
    println!("fixture_process=passed child handshake, Git job, stale denial, decision, blocked build, reopen, GUI loss and stop");
}

#[cfg(not(target_os = "linux"))]
fn main() {}
