//! Private Linux fixture only. Never mount a checkout or give the test binary
//! the compiler's filesystem. The only transfer between namespaces is a bounded
//! controller-owned pipe. Missing controls are errors, never fallback paths.
use super::repository;
use crate::cgroup_probe::{self, CgroupLimits, LimitBlocker, ResourceBudget};
use nix::{
    fcntl::{fcntl, FcntlArg, OFlag},
    sys::stat::makedev,
    unistd::{getegid, geteuid, getgid, getuid},
};
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::AsFd,
        unix::fs::{FileTypeExt, MetadataExt},
    },
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

type Check<T = ()> = Result<T, &'static str>;
const STOPPED: &str = "Stopped before isolated tests completed";
const TIMEOUT: &str = "Isolated build and tests exceeded 20 seconds";
const IO_ERROR: &str = "Isolated worker pipe or exit status unavailable";
const BUDGET: ResourceBudget = ResourceBudget {
    cpu_millicores: 2000,
    memory_bytes: 2 * 1024 * 1024 * 1024,
    tasks: 32,
};
const MAX_BINARY: usize = 16 * 1024 * 1024;

// Process-local fixture ownership only; not persistent recovery evidence.
// A poisoned lock or retained child prevents subsequent fixture launches.
pub(super) const CLEANUP_UNCONFIRMED: &str = "Isolated launcher cleanup unconfirmed; ownership retained";

/// Only query after the worker has returned; contention/poison fails closed.
pub(super) fn cleanup_unconfirmed() -> bool {
    OWNED_LAUNCHER.try_lock().map_or(true, |slot| slot.is_some())
}

static OWNED_LAUNCHER: std::sync::Mutex<Option<Child>> = std::sync::Mutex::new(None);

fn cancel_launcher(child: &mut Child, deadline: Instant) -> Check {
    if child.try_wait().map_err(|_| IO_ERROR)?.is_some() { return Ok(()); }
    if child.kill().is_err() && child.try_wait().map_err(|_| IO_ERROR)?.is_none() {
        return Err("Cannot request isolated launcher shutdown");
    }
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => {},
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {},
            Err(_) => return Err("Cannot confirm isolated launcher shutdown"),
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(CLEANUP_UNCONFIRMED);
        }
        thread::sleep(remaining.min(Duration::from_millis(10)));
    }
}


fn check_limits(limits: CgroupLimits) -> Check {
    limits.check_budget(BUDGET).map_err(|e| match e {
        LimitBlocker::Cpu => "Requires a cgroup v2 CPU quota of at most two cores",
        LimitBlocker::Memory => "Requires a cgroup v2 memory ceiling of at most 2 GiB",
        LimitBlocker::Tasks => "Requires a cgroup v2 ceiling of at most 32 tasks",
        LimitBlocker::InvalidBudget => "Invalid isolated worker limits",
    })
}

// Check controller ceilings and the launcher's actual membership before
// releasing input, and periodically thereafter. Sampling is not proof of
// exclusive ownership or continuous confinement of arbitrary descendants.
fn check_group() -> Check {
    let group = cgroup_probe::observe_self()
        .map_err(|_| "Cannot verify cgroup v2 membership and limits")?;
    check_limits(group.limits)
}

fn check_launcher(child: &Child) -> Check {
    const ERROR: &str = "Worker cgroup membership unavailable or changed";
    let group = fs::read("/proc/self/cgroup").map_err(|_| ERROR)?;
    check_group()?;
    if fs::read(format!("/proc/{}/cgroup", child.id())).map_err(|_| ERROR)? != group
        || fs::read("/proc/self/cgroup").map_err(|_| ERROR)? != group
    {
        return Err(ERROR);
    }
    Ok(())
}

// Refuse inheritable descriptors even before bwrap's own descriptor cleanup.
// A closed or unreadable entry during enumeration fails the launch safely.
fn private_fds() -> Check {
    const ERROR: &str = "Cannot guarantee private worker descriptors";
    for entry in fs::read_dir("/proc/self/fd").map_err(|_| ERROR)? {
        let fd = entry
            .map_err(|_| ERROR)?
            .file_name()
            .to_str()
            .ok_or(ERROR)?
            .parse::<u32>()
            .map_err(|_| ERROR)?;
        if fd > 2 {
            let mut info = String::new();
            fs::File::open(format!("/proc/self/fdinfo/{fd}"))
                .map_err(|_| ERROR)?
                .take(1024)
                .read_to_string(&mut info)
                .map_err(|_| ERROR)?;
            let flags = info
                .lines()
                .find_map(|line| line.strip_prefix("flags:"))
                .and_then(|value| i32::from_str_radix(value.trim(), 8).ok())
                .ok_or(ERROR)?;
            if flags & OFlag::O_CLOEXEC.bits() == 0 {
                return Err(ERROR);
            }
        }
    }
    Ok(())
}

fn check_host() -> Check {
    if !cfg!(target_arch = "x86_64")
        || getuid().is_root()
        || getuid() != geteuid()
        || getgid() != getegid()
    {
        return Err("Requires a non-privileged Linux x86-64 session");
    }
    const DEVICE: &str = "Cannot verify compiler null device";
    let null = fs::symlink_metadata("/dev/null").map_err(|_| DEVICE)?;
    if !null.file_type().is_char_device() || null.rdev() != makedev(1, 3) {
        return Err(DEVICE);
    }
    const TOOL: &str = "Rootless sandbox or fixed compiler tool unavailable";
    for &path in ["/usr/bin/bwrap"].iter().chain(RUNTIME).chain(COMPILER) {
        let real = fs::canonicalize(path).map_err(|_| TOOL)?;
        let executable = path.starts_with("/usr/bin/");
        let file = fs::metadata(&real).map_err(|_| TOOL)?;
        if (executable && (real != std::path::Path::new(path) || file.mode() & 0o111 == 0))
            || (!executable && !real.starts_with("/usr/lib"))
            || (!file.is_file() && !(path == RUST_LIB && file.is_dir()))
            || file.uid() != 0
            || file.mode() & 0o6022 != 0
        {
            return Err(
                "Sandbox or toolchain dependency ownership, location or mode is unverified",
            );
        }
    }
    private_fds()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Compile,
    Test,
}

// Narrow, deliberately platform-specific read-only toolchain profile. A
// missing library, incompatible version or changed layout fails preflight.
const RUNTIME: &[&str] = &[
    "/usr/bin/prlimit",
    "/usr/lib/libsmartcols.so.1",
    "/usr/lib/ld-linux-x86-64.so.2",
    "/usr/lib/libc.so.6",
    "/usr/lib/libgcc_s.so.1",
    "/usr/lib/libm.so.6",
];
const RUST_LIB: &str = "/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib";
const COMPILER: &[&str] = &[
    "/usr/bin/rustc",
    "/usr/bin/gcc",
    "/usr/bin/ld.bfd",
    RUST_LIB,
    "/usr/lib/libLLVM.so.23.1",
    "/usr/lib/libstdc++.so.6",
    "/usr/lib/libffi.so.8",
    "/usr/lib/libedit.so.0",
    "/usr/lib/libz.so.1",
    "/usr/lib/libzstd.so.1",
    "/usr/lib/libxml2.so.16",
    "/usr/lib/libncursesw.so.6",
    "/usr/lib/libicuuc.so.78",
    "/usr/lib/libicudata.so.78",
    "/usr/lib/libbfd-2.47.so",
    "/usr/lib/libctf.so.0",
    "/usr/lib/libjansson.so.4",
    "/usr/lib/libsframe.so.3",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/collect2",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/liblto_plugin.so",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/libgcc.a",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/libgcc_s.so",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/crtbeginS.o",
    "/usr/lib/gcc/x86_64-pc-linux-gnu/16/crtendS.o",
    "/usr/lib/Scrt1.o",
    "/usr/lib/crti.o",
    "/usr/lib/crtn.o",
    "/usr/lib/libutil.a",
    "/usr/lib/libpthread.a",
    "/usr/lib/librt.a",
    "/usr/lib/libdl.a",
    "/usr/lib/libc.so",
    "/usr/lib/libc_nonshared.a",
    "/usr/lib/libm.so",
    "/usr/lib/libmvec.so.1",
];

impl Stage {
    fn failure(self) -> &'static str {
        match self {
            Self::Compile => "Isolation or compilation failed. Check rootless namespaces, resource limits and the fixed toolchain",
            Self::Test => "Isolated test launch or fixture tests failed",
        }
    }

    fn command(self) -> Command {
        let mut cmd = Command::new("/usr/bin/bwrap");
        cmd.current_dir("/")
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        cmd.args([
            "--unshare-user",
            "--unshare-pid",
            "--unshare-net",
            "--unshare-ipc",
            "--unshare-uts",
            "--unshare-cgroup",
            "--disable-userns",
            "--assert-userns-disabled",
            "--new-session",
            "--die-with-parent",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--symlink",
            "usr/lib",
            "/lib64",
            "--symlink",
            "usr/lib",
            "/lib",
            "--size",
            "67108864",
            "--tmpfs",
            "/work",
            "--chdir",
            "/work",
            "--setenv",
            "TMPDIR",
            "/work",
            "--setenv",
            "LC_ALL",
            "C",
        ]);
        for path in RUNTIME
            .iter()
            .chain(if self == Self::Compile { COMPILER } else { &[] })
        {
            cmd.args(["--ro-bind", path, path]);
        }
        match self {
            Self::Compile => {
                // The linker's null device is the sole host device permitted.
                cmd.args([
                    "--dev-bind",
                    "/dev/null",
                    "/dev/null",
                    "--setenv",
                    "PATH",
                    "/usr/bin",
                    "--setenv",
                    "LD_LIBRARY_PATH",
                    RUST_LIB,
                    "--symlink",
                    "ld.bfd",
                    "/usr/bin/ld",
                    "--perms",
                    "0400",
                    "--file",
                    "0",
                    "/fixture.rs",
                ]);
            }
            Self::Test => {
                cmd.args(["--perms", "0500", "--file", "0", "/fixture-test"]);
            }
        }
        // No writable root, home, procfs, host IPC, device tree, or repository.
        // bwrap closes unrelated inherited FDs and owns the PID namespace reaper.
        cmd.args([
            "--remount-ro",
            "/",
            "--",
            "/usr/bin/prlimit",
            "--as=2147483648",
            "--cpu=10",
            "--nproc=32",
            "--fsize=16777216",
            "--nofile=128",
            "--core=0",
            "--memlock=0",
            "--",
        ]);
        match self {
            Self::Compile => cmd.args([
                "/usr/bin/rustc",
                "--edition=2021",
                "--test",
                "--sysroot=/usr",
                "--crate-name=fixture",
                "-Clinker=/usr/bin/gcc",
                "-Clinker-features=-lld",
                "-Clink-arg=-fuse-ld=bfd",
                "-Ccodegen-units=1",
                "--emit=link=-",
                "/fixture.rs",
            ]),
            Self::Test => cmd.args(["/fixture-test", "--test-threads=1", "--color=never"]),
        };
        cmd
    }

    fn run(self, input: &[u8], cancel: &AtomicBool, end: Instant) -> Check<Vec<u8>> {
        active(cancel, end)?;
        capability_check()?;
        active(cancel, end)?;
        // Retain the actual owned handle across cleanup timeouts. Serialize
        // fixture launches and refuse new work while cleanup is unresolved.
        let mut slot = OWNED_LAUNCHER.try_lock()
            .map_err(|_| "Isolated launcher ownership unavailable")?;
        if slot.is_some() {
            return Err("Prior isolated launcher cleanup requires reconciliation");
        }
        active(cancel, end)?;
        *slot = Some(self.command().spawn()
            .map_err(|_| "Could not start rootless isolation")?);
        let child = slot.as_mut().ok_or(IO_ERROR)?;
        let result = self.exchange(child, input, cancel, end);
        if result.is_err() {
            let cleanup_end = Instant::now() + Duration::from_secs(2);
            cancel_launcher(child, cleanup_end)?;
        }
        // exchange success or explicit cleanup confirms direct child exit.
        *slot = None;
        result
    }

    fn exchange(
        self,
        child: &mut Child,
        mut input: &[u8],
        cancel: &AtomicBool,
        end: Instant,
    ) -> Check<Vec<u8>> {
        check_launcher(child)?;
        let mut writer = child.stdin.take();
        let mut reader = child.stdout.take().ok_or(IO_ERROR)?;
        nonblocking(writer.as_ref().ok_or(IO_ERROR)?)?;
        nonblocking(&reader)?;
        let mut output = Vec::new();
        let limit = if self == Self::Compile {
            MAX_BINARY
        } else {
            4096
        };
        let mut last_check = Instant::now();
        let mut buf = [0; 32 * 1024];
        loop {
            active(cancel, end)?;
            if last_check.elapsed() >= Duration::from_millis(100) {
                check_launcher(child)?;
                last_check = Instant::now();
            }
            let mut progress = false;
            if let Some(pipe) = &mut writer {
                match pipe.write(input) {
                    Ok(0) => return Err(IO_ERROR),
                    Ok(n) => {
                        input = &input[n..];
                        if input.is_empty() {
                            writer = None;
                        }
                        progress = true;
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(_) => return Err(self.failure()),
                }
            }
            match reader.read(&mut buf) {
                Ok(0) => {
                    if let Some(status) = child.try_wait().map_err(|_| IO_ERROR)? {
                        if !status.success() || !input.is_empty() {
                            return Err(self.failure());
                        }
                        check_group()?;
                        active(cancel, end)?;
                        return Ok(output);
                    }
                }
                Ok(n) if n <= limit - output.len() => {
                    output.extend_from_slice(&buf[..n]);
                    progress = true;
                }
                Ok(_) => return Err("Isolated worker exceeded the output limit"),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(IO_ERROR),
            }
            if !progress {
                thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

fn nonblocking(fd: &impl AsFd) -> Check {
    fcntl(fd, FcntlArg::F_SETFL(OFlag::O_NONBLOCK))
        .map(|_| ())
        .map_err(|_| IO_ERROR)
}

fn active(cancel: &AtomicBool, end: Instant) -> Check {
    if cancel.load(Ordering::Acquire) {
        return Err(STOPPED);
    }
    if Instant::now() >= end {
        return Err(TIMEOUT);
    }
    Ok(())
}

fn verify_report(output: &[u8]) -> Check {
    let report = std::str::from_utf8(output).map_err(|_| IO_ERROR)?;
    // The fixed harness runs serially. Reject extra or contradictory
    // results even when both expected success lines are also present.
    let mut lines = report.lines().filter(|line| !line.is_empty());
    for expected in [
        "running 2 tests",
        "test tests::adds_negative ... ok",
        "test tests::adds_positive ... ok",
    ] {
        if lines.next() != Some(expected) {
            return Err("Unexpected isolated test output");
        }
    }
    let duration = lines.next()
        .and_then(|line| line.strip_prefix("test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in "))
        .and_then(|time| time.strip_suffix('s'))
        .and_then(|time| time.split_once('.'));
    if lines.next().is_some()
        || !duration.is_some_and(|(seconds, fraction)| {
            !seconds.is_empty()
                && fraction.len() == 2
                && seconds
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|b| b.is_ascii_digit())
        })
    {
        return Err("Invalid isolated test summary");
    }
    Ok(())
}

/// Observations only. Even two passing checks cannot authorize a launch.
/// Persist only stable codes, never host paths or raw operating system errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Readiness {
    Neither,
    GroupOnly,
    HostOnly,
    Both,
}

impl Readiness {
    pub(super) fn observe() -> Self {
        match (check_group().is_ok(), check_host().is_ok()) {
            (false, false) => Self::Neither,
            (true, false) => Self::GroupOnly,
            (false, true) => Self::HostOnly,
            (true, true) => Self::Both,
        }
    }

    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Neither => "00",
            Self::GroupOnly => "10",
            Self::HostOnly => "01",
            Self::Both => "11",
        }
    }

    pub(super) fn decode(code: &str) -> Option<Self> {
        [Self::Neither, Self::GroupOnly, Self::HostOnly, Self::Both]
            .into_iter()
            .find(|value| value.code() == code)
    }

    pub(super) fn report(self) -> String {
        let status = |ok| if ok { "observed" } else { "unverified" };
        let group = status(matches!(self, Self::GroupOnly | Self::Both));
        let host = status(matches!(self, Self::HostOnly | Self::Both));
        format!("Build blocked. No compiler or test executable launched.\nCgroup v2 membership and resource ceilings {group}.\nToolchain paths, ownership and private descriptors {host}.\nNamespace containment, toolchain provenance and descendant cleanup still require independent validation.")
    }
}

pub(super) fn capability_check() -> Check {
    check_group()?;
    check_host()
}

pub(super) fn preflight(cancel: &AtomicBool) -> Check {
    compile_and_test(&repository::passing_source(), cancel)
}

/// Compile and execute one owner-approved, stand-alone Rust candidate in
/// the existing rootless, networkless, resource-limited sandbox. This does
/// not build a Cargo project, access the actual repository or run dependencies.
/// Fail closed if its exact toolchain/namespace preflight is unavailable.
pub(super) fn check_candidate_rust(source: &str, cancel: &AtomicBool) -> Check<String> {
    if source.is_empty() || source.len() > 4096 || source.contains('\0') {
        return Err("Candidate source exceeds the isolated single-file Rust limit");
    }
    let end = Instant::now() + Duration::from_secs(20);
    let binary = Stage::Compile.run(source.as_bytes(), cancel, end)?;
    if !binary.starts_with(b"\x7fELF\x02\x01") {
        return Err("Invalid isolated compiler output");
    }
    let output = Stage::Test.run(&binary, cancel, end)?;
    let report = std::str::from_utf8(&output).map_err(|_| IO_ERROR)?;
    let rows: Vec<_> = report.lines()
        .filter(|line| !line.trim().is_empty()).collect();
    let count = rows.first()
        .and_then(|line| line.strip_prefix("running "))
        .and_then(|line| line.strip_suffix(" tests"))
        .and_then(|line| line.parse::<usize>().ok())
        .filter(|count| (1..=256).contains(count))
        .ok_or("Isolated Rust test harness was missing or empty")?;
    if rows.len() != count + 2
        || !rows[1..=count].iter().all(|line|
            line.starts_with("test ") && line.ends_with(" ... ok")) {
        return Err("Isolated Rust test results were incomplete");
    }
    let summary = rows[count + 1];
    let expected_prefix = format!("test result: ok. {count} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in ");
    if !summary.starts_with(&expected_prefix)
        || !summary.strip_prefix(&expected_prefix)
            .is_some_and(|duration| duration.ends_with('s')
                && duration[..duration.len().saturating_sub(1)]
                    .bytes().all(|b| b.is_ascii_digit() || b == b'.')) {
        return Err("Isolated Rust test summary was not trustworthy");
    }
    active(cancel, end)?;
    Ok(format!("Isolated single-file Rust checks passed: {summary}"))
}

// Only this module can construct a compiled result. It is never decoded
// from a GUI message or the unauthenticated fixture journal.
#[derive(Debug)]
pub(super) struct Compiled<'a> {
    job: u64,
    evidence: &'a repository::Evidence,
}

impl Compiled<'_> {
    pub(super) fn matches(&self, job: u64, evidence: &repository::Evidence) -> bool {
        self.job == job && self.evidence == evidence
    }
}

pub(super) fn compile_revision<'a>(
    job: u64,
    root: &std::path::Path,
    evidence: &'a repository::Evidence,
    cancel: &AtomicBool,
) -> Check<Compiled<'a>> {
    repository::verify(root, evidence, cancel)?;
    compile_and_test(&evidence.source, cancel)?;
    repository::verify(root, evidence, cancel)?;
    Ok(Compiled { job, evidence })
}

fn compile_and_test(source: &str, cancel: &AtomicBool) -> Check {
    if source.len() > 4096 || !repository::approved_source(source) {
        return Err("Source differs from the authorized arithmetic fixture");
    }
    let end = Instant::now() + Duration::from_secs(20);
    let binary = Stage::Compile.run(source.as_bytes(), cancel, end)?;
    if !binary.starts_with(b"\x7fELF\x02\x01") {
        return Err("Invalid isolated compiler output");
    }
    let output = Stage::Test.run(&binary, cancel, end)?;
    verify_report(&output)?;
    active(cancel, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cgroup_probe::Ceiling::{Finite, Unlimited};

    #[test]
    fn inheritable_descriptor_blocks_bootstrap() {
        // Isolate the descriptor change from other parallel tests.
        const CHILD: &str = "LARDOS_FD_PROBE";
        if std::env::var_os(CHILD).is_some() {
            use nix::fcntl::FdFlag;
            let file = fs::File::open("/dev/null").unwrap();
            if let Err(error) = private_fds() {
                // Diagnostics only: do not relax the production descriptor guard.
                for entry in fs::read_dir("/proc/self/fd").unwrap().flatten() {
                    let name = entry.file_name();
                    if let Ok(info) = fs::read_to_string(
                        format!("/proc/self/fdinfo/{}", name.to_string_lossy()),
                    ) {
                        eprintln!("descriptor {}: {:?}", name.to_string_lossy(),
                            info.lines().find(|line| line.starts_with("flags:")));
                    }
                }
                panic!("initial descriptor check failed: {error}");
            }
            fcntl(&file, FcntlArg::F_SETFD(FdFlag::empty())).unwrap();
            assert!(private_fds().is_err());
            return;
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .env_clear()
            .env(CHILD, "1")
            .args([
                "--exact",
                "supervised::isolation::tests::inheritable_descriptor_blocks_bootstrap",
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn rejects_weak_or_unknown_aggregate_controls() {
        let mut limits = CgroupLimits {
            cpu_quota_us: Finite(200000),
            cpu_period_us: 100000,
            memory_bytes: Finite(2147483648),
            tasks: Finite(32),
            populated: true,
        };
        assert_eq!(check_limits(limits), Ok(()));
        limits.tasks = Finite(33);
        assert!(check_limits(limits).is_err());
        limits.tasks = Finite(32);
        limits.memory_bytes = Unlimited;
        assert!(check_limits(limits).is_err());
        limits.memory_bytes = Finite(2147483648);
        limits.cpu_quota_us = Unlimited;
        assert!(check_limits(limits).is_err());
    }

    #[test]
    fn no_generic_source_or_cancelled_launch() {
        let stop = AtomicBool::new(true);
        assert_eq!(preflight(&stop), Err(STOPPED));
        assert_eq!(
            active(&AtomicBool::new(false), Instant::now()),
            Err(TIMEOUT)
        );
        for source in [
            "fn main() {}",
            "include!(\"not-a-fixture\");",
            &"x".repeat(4097),
        ] {
            assert!(compile_and_test(source, &AtomicBool::new(false))
                .is_err_and(|e| e.contains("Source differs")));
        }
    }

    #[test]
    fn both_stages_have_strict_namespace_mount_and_limit_arguments() {
        for stage in [Stage::Compile, Stage::Test] {
            let command = stage.command();
            assert_eq!(command.get_program(), "/usr/bin/bwrap");
            let args: Vec<_> = command.get_args().map(|s| s.to_str().unwrap()).collect();
            for flag in [
                "--unshare-user",
                "--unshare-net",
                "--unshare-pid",
                "--unshare-ipc",
                "--unshare-uts",
                "--unshare-cgroup",
                "--die-with-parent",
                "--new-session",
                "--clearenv",
                "--disable-userns",
                "--assert-userns-disabled",
                "--as=2147483648",
                "--cpu=10",
                "--nproc=32",
                "--nofile=128",
                "--core=0",
                "--memlock=0",
                "--fsize=16777216",
            ] {
                assert!(args.contains(&flag), "{flag}");
            }
            assert!(args
                .windows(4)
                .any(|a| a == ["--size", "67108864", "--tmpfs", "/work"]));
            assert!(args.windows(2).any(|a| a == ["--remount-ro", "/"]));
            for flag in [
                "--bind",
                "--bind-try",
                "--share-net",
                "--proc",
                "--dev",
                "--not-a-security-boundary",
                "/usr",
                "/home",
                "/bin/sh",
            ] {
                assert!(!args.contains(&flag));
            }
            for binding in args.windows(3).filter(|a| a[0] == "--ro-bind") {
                assert_eq!(binding[1], binding[2]);
                assert!(
                    RUNTIME.contains(&binding[1])
                        || (stage == Stage::Compile && COMPILER.contains(&binding[1]))
                );
            }
            assert_eq!(args.contains(&"/usr/bin/rustc"), stage == Stage::Compile);
            assert_eq!(args.contains(&"/fixture-test"), stage == Stage::Test);
            assert_eq!(args.contains(&"--dev-bind"), stage == Stage::Compile);
        }
    }

    #[test]
    fn success_requires_both_named_tests_and_exact_counts() {
        let output = "running 2 tests\ntest tests::adds_negative ... ok\ntest tests::adds_positive ... ok\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";
        assert!(verify_report(output.as_bytes()).is_ok());
        for invalid in [
            format!("{output}test unexpected ... FAILED\n"),
            format!("{output}{output}"),
            output.replace("running 2", "running 3"),
            output.replace("0.00s", "0.00s FAILED"),
            output.replace("negative", "positive"),
            output.replace("2 passed", "0 passed"),
            output.replace("0 filtered", "1 filtered"),
            output.replace(" ... ok", " ... ignored"),
        ] {
            assert!(verify_report(invalid.as_bytes()).is_err());
        }
    }

    #[test]
    #[ignore = "requires existing validated Linux fixture controls"]
    fn actual_isolated_toolchain_preflight() {
        super::super::tests::probe_generated_revision();
    }
}
