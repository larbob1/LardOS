use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lardos-controller"))
        .args(args)
        .output()
        .expect("launch bootstrap executable")
}

#[test]
fn default_and_explicit_status_are_inert() {
    let default = run(&[]);
    let explicit = run(&["--status"]);
    assert!(default.status.success());
    assert!(explicit.status.success());
    assert_eq!(default.stdout, explicit.stdout);
    let report = String::from_utf8(default.stdout).expect("UTF-8 status");
    assert!(report.contains("execution=disabled"));
    assert!(report.contains("live_providers=disabled"));
    assert!(report.contains("security_acceptance=not_tested"));
}

#[test]
fn version_and_help_are_read_only() {
    let version = run(&["--version"]);
    let help = run(&["--help"]);
    assert!(version.status.success());
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains(env!("CARGO_PKG_VERSION")));
    assert!(String::from_utf8_lossy(&help.stdout).contains("not implemented"));
}

#[test]
fn unknown_or_extra_arguments_are_rejected() {
    for args in [&["run"][..], &["--status", "run"][..], &["--unknown"][..]] {
        let result = run(args);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("No operation performed"));
    }
}
