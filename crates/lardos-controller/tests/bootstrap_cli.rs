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

#[cfg(target_os = "linux")]
#[test]
fn storage_probe_requires_a_single_absolute_directory() {
    for args in [
        &["--probe-storage-root"][..],
        &["--probe-storage-root", "/proc/self", "extra"][..],
    ] {
        assert_eq!(run(args).status.code(), Some(2));
    }

    let relative = run(&["--probe-storage-root", "."]);
    assert_eq!(relative.status.code(), Some(1));
    assert!(relative.stdout.is_empty());
    assert!(String::from_utf8_lossy(&relative.stderr).contains("AbsolutePathRequired"));

    let proc = run(&["--probe-storage-root", "/proc/self"]);
    assert_eq!(proc.status.code(), Some(1));
    assert!(proc.stdout.is_empty());
    assert!(String::from_utf8_lossy(&proc.stderr).contains("UnsupportedFilesystem"));

    let file = run(&["--probe-storage-root", "/proc/self/mountinfo"]);
    assert_eq!(file.status.code(), Some(1));
    assert!(file.stdout.is_empty());
    assert!(String::from_utf8_lossy(&file.stderr).contains("NotADirectory"));
}

#[cfg(target_os = "linux")]
#[test]
fn resource_probe_reports_observation_not_enforcement() {
    let result = run(&["--probe-process-resources"]);
    assert!(result.status.success());
    let report = String::from_utf8(result.stdout).unwrap();
    for field in [
        "user_cpu_ticks=",
        "system_cpu_ticks=",
        "resident_bytes=",
        "threads=",
        "enforcement=unverified",
        "execution=disabled",
    ] {
        assert!(report.contains(field));
    }
    assert_eq!(
        run(&["--probe-process-resources", "extra"]).status.code(),
        Some(2)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn persisted_status_requires_authenticated_socket_session() {
    let result = run(&["--serve-private-status-root", "/proc/self"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&result.stderr).contains("StorageUnavailable"));
    assert_eq!(run(&["--serve-private-status-root"]).status.code(), Some(2));
}

#[cfg(target_os = "linux")]
#[test]
fn cgroup_probe_is_read_only_and_never_claims_enforcement() {
    let result = run(&["--probe-cgroup-limits"]);
    if result.status.success() {
        let report = String::from_utf8(result.stdout).unwrap();
        for field in [
            "cpu_quota_us=",
            "memory_max_bytes=",
            "tasks_max=",
            "cpu_usage_us=",
            "memory_current_bytes=",
            "tasks_current=",
            "ownership=unverified",
            "enforcement=unverified",
            "execution=disabled",
        ] {
            assert!(report.contains(field));
        }
    } else {
        // Restricted or unsupported hierarchies must fail closed, not claim
        // a successful capability observation.
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Cgroup limit probe blocked"));
    }
    assert_eq!(
        run(&["--probe-cgroup-limits", "extra"]).status.code(),
        Some(2)
    );
}
