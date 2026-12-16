//! One generated Git history. No user repo, model-supplied path, command,
//! Git argument, diff text, or program ever enters the write/execute path.
use crate::tool_proposal::{self, ToolProposal};
use nix::{
    fcntl::{openat, OFlag},
    sys::stat::Mode,
    unistd::geteuid,
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::{fs::MetadataExt, io::AsRawFd},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;
pub(super) const UNSAFE: &str = "Fixture directory unavailable or changed";
const GIT_ERROR: &str = "Generated Git fixture failed (requires SHA-256 Git at /usr/bin/git)";
pub(super) const STALE: &str = "Generated repository or evidence changed";
const CANCELLED: &str = "Fixture stopped";
const MAX_BYTES: usize = 4096;
const CHECKS: &str = "5/5 arithmetic cases passed (in-process)";

// Independent known answers for the two commit-tree calls below. An update to
// the task, fixture, or test corpus must deliberately re-pin the history.
pub(super) const BASE: &str = "8a5fe299855937d5a17863d80150aa1cf6ef544b3e18051ddbc7f80473dc1a95";
const REVISION: &str = "e7039cd1204f5be8923a8d3cf75edc8872eb5cee045c189b206218e7079d776c";
const DIFF: &str = "diff --git a/src/lib.rs b/src/lib.rs
index 2daa2d932a2c..ca577cf9721b 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1 +1 @@
-pub fn add(left: i32, right: i32) -> i32 { left - right }
+pub fn add(left: i32, right: i32) -> i32 { left + right }
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Evidence {
    pub(super) base: String,
    pub(super) revision: String,
    pub(super) diff: String,
    pub(super) source: String,
    pub(super) checks: String,
    pub(super) seal: String,
}

impl Evidence {
    pub(super) fn valid(&self) -> bool {
        self.base == BASE
            && self.revision == REVISION
            && self.diff == DIFF
            && self.checks == CHECKS
            && approved_source(&self.source)
            && self.seal.len() == 40
            && self.seal.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Add,
    Subtract,
    Multiply,
}

impl Operation {
    fn expression(self) -> &'static str {
        match self {
            Self::Add => "left + right",
            Self::Subtract => "left - right",
            Self::Multiply => "left * right",
        }
    }

    fn source(self) -> String {
        let expression = self.expression();
        format!(
            "pub fn add(left: i32, right: i32) -> i32 {{ {expression} }}\n\
             #[cfg(test)] mod tests {{\n\
             #[test] fn adds_positive() {{ assert_eq!(super::add(2, 3), 5); }}\n\
             #[test] fn adds_negative() {{ assert_eq!(super::add(-4, 2), -2); }}\n}}\n"
        )
    }

    fn parse(raw: &str) -> Result<Self> {
        const INVALID: &str = "Proposal outside the approved one-expression fixture";
        if raw.len() > 1024 {
            return Err(INVALID);
        }
        let ToolProposal::ProposePatch { path, patch } =
            tool_proposal::parse(raw).map_err(|_| INVALID)?
        else {
            return Err(INVALID);
        };
        match (path.as_str(), patch.as_str()) {
            ("src/lib.rs", "left + right") => Ok(Self::Add),
            ("src/lib.rs", "left * right") => Ok(Self::Multiply),
            ("src/lib.rs", "left - right") => Err("Proposal would leave the fixture unchanged"),
            _ => Err(INVALID),
        }
    }
}

/// The editor reads the pinned base template, never a caller-supplied path.
pub fn fixture_source() -> String {
    Operation::Subtract.source()
}

/// Reduce a full editor buffer to a fixed proposal. The service independently
/// validates the resulting JSON and reconstructs the file from its own template.
pub fn source_proposal(source: &str) -> Result<String> {
    if source == fixture_source() {
        return Err("No changes. Replace the subtraction in add.");
    }
    let op = [Operation::Add, Operation::Multiply]
        .into_iter()
        .find(|op| op.source() == source)
        .ok_or("Only change the minus sign to + or *. Keep the tests and formatting intact.")?;
    Ok(proposal(op))
}

fn proposal(operation: Operation) -> String {
    let expression = operation.expression();
    format!(r#"{{"tool":"propose_patch","path":"src/lib.rs","patch":"{expression}"}}"#)
}

/// Convert an imported response to one of the fixed proposal records. No
/// model-provided string is passed through to persistent state.
pub(super) fn normalize(raw: &str) -> Result<String> {
    Ok(proposal(Operation::parse(raw)?))
}

/// Reduce an already parsed model proposal to the same fixed fixture grammar.
/// The caller must still revalidate at the write boundary.
pub(super) fn normalize_structured(value: ToolProposal) -> Result<String> {
    let ToolProposal::ProposePatch { path, patch } = value else {
        return Err("Proposal outside the approved one-expression fixture");
    };
    let operation = match (path.as_str(), patch.as_str()) {
        ("src/lib.rs", "left + right") => Operation::Add,
        ("src/lib.rs", "left * right") => Operation::Multiply,
        ("src/lib.rs", "left - right") => return Err("Proposal would leave the fixture unchanged"),
        _ => return Err("Proposal outside the approved one-expression fixture"),
    };
    Ok(proposal(operation))
}

pub(super) fn prompt() -> String {
    format!(
        "Return only a JSON object in this exact format: \
         {{\"tool\":\"propose_patch\",\"path\":\"src/lib.rs\",\"patch\":\"EXPRESSION\"}}. \
         Replace EXPRESSION with the expression that makes add return the sum. \
         Choose exactly one of: left + right, left - right, left * right. \
         No Markdown or additional fields. Source:\n{}",
        Operation::Subtract.source()
    )
}

pub(super) fn passing_source() -> String {
    Operation::Add.source()
}

pub(super) fn approved_source(source: &str) -> bool {
    source == passing_source()
}

// Evaluate only the closed grammar, using bytes read from the candidate
// commit. These are arithmetic checks, never evidence of compilation.
fn check_cases(source: &str) -> Result<()> {
    let operation = [Operation::Add, Operation::Subtract, Operation::Multiply]
        .into_iter()
        .find(|op| op.source() == source)
        .ok_or(STALE)?;
    for (left, right, sum) in [(2, 3, 5), (-4, 2, -2), (0, 0, 0), (-3, -1, -4), (8, 0, 8)] {
        let actual = match operation {
            Operation::Add => left + right,
            Operation::Subtract => left - right,
            Operation::Multiply => left * right,
        };
        if actual != sum {
            return Err("Candidate failed arithmetic checks");
        }
    }
    Ok(())
}

fn active(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Acquire) {
        Err(CANCELLED)
    } else {
        Ok(())
    }
}

fn fd_path(directory: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

fn private_root(path: &Path) -> Result<File> {
    if !path.is_absolute() || path.canonicalize().map_err(|_| UNSAFE)? != path {
        return Err(UNSAFE);
    }
    let dir = File::from(
        nix::fcntl::open(
            path,
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| UNSAFE)?,
    );
    let metadata = dir.metadata().map_err(|_| UNSAFE)?;
    if metadata.uid() != geteuid().as_raw() || metadata.mode() & 0o777 != 0o700 {
        return Err(UNSAFE);
    }
    Ok(dir)
}

fn same_root(path: &Path, pinned: &File) -> Result<()> {
    let visible = private_root(path)?.metadata().map_err(|_| UNSAFE)?;
    let expected = pinned.metadata().map_err(|_| UNSAFE)?;
    if visible.dev() != expected.dev() || visible.ino() != expected.ino() {
        return Err(UNSAFE);
    }
    Ok(())
}

// Only the fixed Git built-ins below run, with no inherited configuration,
// credentials, filters, hooks, templates, pager, transport or maintenance.
// Input fits in one Linux PIPE_BUF, output is tiny and capped. Timeout and
// cancellation reap the direct child. This is not a general process sandbox.
fn git(root: Option<&File>, args: &[&str], input: &[u8], cancel: &AtomicBool) -> Result<String> {
    active(cancel)?;
    if input.len() > MAX_BYTES {
        return Err(GIT_ERROR);
    }
    let mut command = Command::new("/usr/bin/git");
    command
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EXEC_PATH", "/dev/null")
        .env("PATH", "/dev/null")
        .env("TMPDIR", ".")
        .args([
            "--no-pager",
            "--no-replace-objects",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.logAllRefUpdates=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "gc.auto=0",
        ]);
    if let Some(directory) = root {
        command
            .current_dir(fd_path(directory))
            .env("GIT_DIR", ".git")
            .env("GIT_WORK_TREE", ".");
        for role in ["AUTHOR", "COMMITTER"] {
            command
                .env(format!("GIT_{role}_NAME"), "Fixture")
                .env(format!("GIT_{role}_EMAIL"), "fixture@example.invalid")
                .env(format!("GIT_{role}_DATE"), "2000-01-01T00:00:00Z");
        }
    } else {
        // No repository discovery or access to persisted Git configuration.
        command.current_dir("/").env("GIT_DIR", "/dev/null");
    }
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| GIT_ERROR)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut run = || -> Result<String> {
        child
            .stdin
            .take()
            .ok_or(GIT_ERROR)?
            .write_all(input)
            .map_err(|_| GIT_ERROR)?;
        loop {
            active(cancel)?;
            if let Some(status) = child.try_wait().map_err(|_| GIT_ERROR)? {
                if !status.success() {
                    return Err(GIT_ERROR);
                }
                let mut output = String::new();
                child
                    .stdout
                    .take()
                    .ok_or(GIT_ERROR)?
                    .take(MAX_BYTES as u64 + 1)
                    .read_to_string(&mut output)
                    .map_err(|_| GIT_ERROR)?;
                if output.len() > MAX_BYTES {
                    return Err(GIT_ERROR);
                }
                return Ok(output);
            }
            if Instant::now() >= deadline {
                return Err("Generated Git fixture timed out");
            }
            thread::sleep(Duration::from_millis(5));
        }
    };
    let result = run();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn oid(output: &str) -> Result<&str> {
    let id = output.strip_suffix('\n').ok_or(GIT_ERROR)?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(GIT_ERROR);
    }
    Ok(id)
}

fn commit(dir: &File, op: Operation, candidate: bool, cancel: &AtomicBool) -> Result<String> {
    let run = |args: &[&str]| git(Some(dir), args, &[], cancel);
    let blob = git(
        Some(dir),
        &["hash-object", "-w", "--no-filters", "--stdin"],
        op.source().as_bytes(),
        cancel,
    )?;
    run(&[
        "update-index",
        "--add",
        "--cacheinfo",
        "100644",
        oid(&blob)?,
        "src/lib.rs",
    ])?;
    let tree = run(&["write-tree"])?;
    let tree = oid(&tree)?;
    let commit = if candidate {
        run(&["commit-tree", tree, "-p", BASE, "-m", "Proposed fix"])?
    } else {
        run(&["commit-tree", tree, "-m", "Generated fixture"])?
    };
    let id = oid(&commit)?;
    if candidate {
        // Keep the fixture branch untouched. HEAD alone points at the proposal.
        run(&["update-ref", "--no-deref", "HEAD", id, BASE])?;
    } else {
        if id != BASE {
            return Err(STALE);
        }
        run(&["update-ref", "HEAD", BASE, ""])?;
    }
    Ok(id.to_owned())
}

// Only during construction, before handing off the repository. Never invoke
// Git in an existing project or after reopening a persisted fixture.
fn check_history(dir: &File, cancel: &AtomicBool) -> Result<()> {
    let run = |args: &[&str], input: &[u8]| git(Some(dir), args, input, cancel).map_err(|_| STALE);
    // The manifest pins both refs directly and excludes pack indexes and
    // commit graphs. Check loose objects without launching Git helper programs.
    if run(&["cat-file", "blob", &format!("{BASE}:src/lib.rs")], &[])? != fixture_source()
        || !run(
            &[
                "-c",
                "core.multiPackIndex=false",
                "-c",
                "core.commitGraph=false",
                "fsck",
                "--no-references",
                "--strict",
                "--no-reflogs",
                "--no-progress",
            ],
            &[],
        )?
        .is_empty()
    {
        return Err(STALE);
    }
    // Compare the entire proposed index with the pinned candidate and
    // check that the exact displayed zero-context diff can undo the edit.
    run(&["diff-index", "--cached", "--quiet", REVISION, "--"], &[])?;
    run(
        &[
            "apply",
            "--cached",
            "--reverse",
            "--check",
            "--unidiff-zero",
            "-",
        ],
        DIFF.as_bytes(),
    )?;
    Ok(())
}

pub(super) fn propose(root: &Path, dir: &File, raw: &str, cancel: &AtomicBool) -> Result<Evidence> {
    active(cancel)?;
    let op = Operation::parse(raw)?;
    same_root(root, dir)?;
    let path = fd_path(dir);
    if fs::read_dir(&path).map_err(|_| UNSAFE)?.next().is_some() {
        return Err(UNSAFE);
    }
    let run = |args: &[&str]| git(Some(dir), args, &[], cancel);
    run(&[
        "init",
        "-q",
        "--template=",
        "--initial-branch=fixture",
        "--object-format=sha256",
        "--ref-format=files",
    ])?;
    let base = commit(dir, Operation::Subtract, false, cancel)?;
    let revision = commit(dir, op, true, cancel)?;
    let source = run(&["cat-file", "blob", &format!("{revision}:src/lib.rs")])?;
    check_cases(&source)?;
    let diff = run(&[
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-renames",
        "--abbrev=12",
        "--unified=0",
        BASE,
        &revision,
        "--",
        "src/lib.rs",
    ])?;
    if revision != REVISION || diff != DIFF || !approved_source(&source) {
        return Err(STALE);
    }
    active(cancel)?;
    same_root(root, dir)?;
    fs::create_dir(path.join("src")).map_err(|_| UNSAFE)?;
    let src = child_entry(dir, "src", true)?;
    let mut file = File::from(
        openat(
            &src,
            "lib.rs",
            OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_WRONLY | OFlag::O_CLOEXEC,
            Mode::from_bits_truncate(0o600),
        )
        .map_err(|_| UNSAFE)?,
    );
    active(cancel)?;
    file.write_all(source.as_bytes()).map_err(|_| UNSAFE)?;
    let seal = seal(dir, cancel, true)?;
    check_history(dir, cancel)?;
    same_root(root, dir)?;
    active(cancel)?;
    Ok(Evidence {
        base,
        revision,
        diff,
        source,
        checks: CHECKS.to_owned(),
        seal,
    })
}

fn child_entry(dir: &File, name: &str, directory: bool) -> Result<File> {
    let mut flags = OFlag::O_RDONLY | OFlag::O_NONBLOCK | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    if directory {
        flags |= OFlag::O_DIRECTORY;
    }
    let child = File::from(openat(dir, name, flags, Mode::empty()).map_err(|_| UNSAFE)?);
    let info = child.metadata().map_err(|_| UNSAFE)?;
    if info.uid() != geteuid().as_raw()
        || info.dev() != dir.metadata().map_err(|_| UNSAFE)?.dev()
        || !(directory && info.is_dir() || !directory && info.is_file() && info.nlink() == 1)
    {
        return Err(UNSAFE);
    }
    Ok(child)
}

// No traversal of an arbitrary tree on reopen. The only variable paths are
// Git's two-character fan-out directories and SHA-256 loose object names.
fn allowed(parent: &str, name: &str, is_dir: bool) -> bool {
    let hex = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    match (parent, name, is_dir) {
        ("", ".git" | "src", true)
        | ("src", "lib.rs", false)
        | (".git", "config" | "HEAD" | "index", false)
        | (".git", "objects" | "refs", true)
        | (".git/refs", "heads" | "tags", true)
        | (".git/refs/heads", "fixture", false) => true,
        (".git/objects", _, true) => matches!(name, "info" | "pack") || hex(name, 2),
        (_, _, false) => {
            parent
                .strip_prefix(".git/objects/")
                .is_some_and(|p| hex(p, 2))
                && hex(name, 62)
        }
        _ => false,
    }
}

// Bind the tiny worktree, refs, index, object database and config. Never run
// Git in a repo reopened from disk. Reject unknown files before opening.
fn manifest(
    dir: &File,
    parent: &str,
    out: &mut Vec<u8>,
    cancel: &AtomicBool,
    sync: bool,
) -> Result<()> {
    active(cancel)?;
    let mut entries = fs::read_dir(fd_path(dir))
        .map_err(|_| UNSAFE)?
        .take(33)
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|_| UNSAFE)?;
    if entries.len() > 32 {
        return Err(UNSAFE);
    }
    let required: &[&str] = match parent {
        "" => &[".git", "src"],
        "src" => &["lib.rs"],
        ".git" => &["HEAD", "config", "index", "objects", "refs"],
        ".git/refs" => &["heads"],
        ".git/refs/heads" => &["fixture"],
        _ => &[],
    };
    if required
        .iter()
        .any(|name| !entries.iter().any(|entry| entry.file_name() == *name))
    {
        return Err(STALE);
    }
    if parent == ".git/objects" {
        for commit in [BASE, REVISION] {
            let object_dir = child_entry(dir, &commit[..2], true)?;
            child_entry(&object_dir, &commit[2..], false)?;
        }
    }
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        active(cancel)?;
        let name = entry.file_name();
        let name = name.to_str().ok_or(UNSAFE)?;
        let kind = entry.file_type().map_err(|_| UNSAFE)?;
        if (!kind.is_file() && !kind.is_dir()) || !allowed(parent, name, kind.is_dir()) {
            return Err(UNSAFE);
        }
        let child = child_entry(dir, name, kind.is_dir())?;
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        out.extend_from_slice(&child.metadata().map_err(|_| UNSAFE)?.mode().to_be_bytes());
        if kind.is_dir() {
            let path = if parent.is_empty() {
                name.to_owned()
            } else {
                format!("{parent}/{name}")
            };
            manifest(&child, &path, out, cancel, sync)?;
        } else {
            let mut data = Vec::new();
            (&child)
                .take(1025)
                .read_to_end(&mut data)
                .map_err(|_| UNSAFE)?;
            if data.len() > 1024 {
                return Err(UNSAFE);
            }
            match (parent, name) {
                ("src", "lib.rs") if data != passing_source().as_bytes() => return Err(STALE),
                (".git", "HEAD") if data != format!("{REVISION}\n").as_bytes() => {
                    return Err(STALE)
                }
                (".git/refs/heads", "fixture") if data != format!("{BASE}\n").as_bytes() => {
                    return Err(STALE)
                }
                _ => {}
            }
            out.extend_from_slice(&(data.len() as u16).to_be_bytes());
            out.extend_from_slice(&data);
            if sync {
                active(cancel)?;
                child.sync_all().map_err(|_| UNSAFE)?;
            }
        }
        if out.len() >= MAX_BYTES {
            return Err(UNSAFE);
        }
    }
    out.push(0);
    if sync {
        active(cancel)?;
        dir.sync_all().map_err(|_| UNSAFE)?;
    }
    Ok(())
}

// A local change detector, not an authenticated signature or rollback proof.
fn seal(dir: &File, cancel: &AtomicBool, sync: bool) -> Result<String> {
    let mut bytes = Vec::new();
    manifest(dir, "", &mut bytes, cancel, sync)?;
    let hash = git(
        None,
        &["hash-object", "--no-filters", "--stdin"],
        &bytes,
        cancel,
    )?;
    let hash = hash.trim_end();
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(GIT_ERROR);
    }
    Ok(hash.to_owned())
}

pub(super) fn verify(root: &Path, evidence: &Evidence, cancel: &AtomicBool) -> Result<()> {
    active(cancel)?;
    let dir = private_root(root)?;
    if !evidence.valid() || seal(&dir, cancel, false)? != evidence.seal {
        return Err(STALE);
    }
    same_root(root, &dir)?;
    active(cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, DirBuilderExt};
    use std::sync::atomic::AtomicU64;

    const GOOD: &str = r#"{"tool":"propose_patch","path":"src/lib.rs","patch":"left + right"}"#;
    static RUN: AtomicBool = AtomicBool::new(false);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "supervised-git-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn propose(root: &Path, raw: &str, cancel: &AtomicBool) -> Result<Evidence> {
        super::propose(root, &private_root(root)?, raw, cancel)
    }

    #[test]
    fn history_check_rejects_a_different_index_or_missing_base_object() {
        let fixture = Fixture::new();
        let dir = private_root(&fixture.0).unwrap();
        propose(&fixture.0, GOOD, &RUN).unwrap();
        git(Some(&dir), &["read-tree", BASE], &[], &RUN).unwrap();
        assert_eq!(check_history(&dir, &RUN), Err(STALE));
        git(Some(&dir), &["read-tree", REVISION], &[], &RUN).unwrap();
        check_history(&dir, &RUN).unwrap();
        fs::remove_file(
            fixture
                .0
                .join(".git/objects")
                .join(&BASE[..2])
                .join(&BASE[2..]),
        )
        .unwrap();
        assert_eq!(check_history(&dir, &RUN), Err(STALE));
    }

    #[test]
    fn a_partial_tree_cannot_obtain_its_first_seal() {
        let fixture = Fixture::new();
        let directory = private_root(&fixture.0).unwrap();
        assert!(seal(&directory, &RUN, true).is_err());
        propose(&fixture.0, GOOD, &RUN).unwrap();
        fs::remove_file(fixture.0.join(".git/index")).unwrap();
        assert!(seal(&directory, &RUN, true).is_err());
    }

    #[test]
    fn substituted_job_root_never_receives_git_writes() {
        let first = Fixture::new();
        let second = Fixture::new();
        let pinned = private_root(&first.0).unwrap();
        assert_eq!(super::propose(&second.0, &pinned, GOOD, &RUN), Err(UNSAFE));
        assert_eq!(fs::read_dir(&first.0).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&second.0).unwrap().count(), 0);
    }

    #[test]
    fn checks_exact_git_candidate_and_keeps_the_base_ref() {
        let fixture = Fixture::new();
        let root = &fixture.0;
        let evidence = propose(root, GOOD, &RUN).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(".git/HEAD")).unwrap(),
            format!("{REVISION}\n")
        );
        assert_eq!(
            fs::read_to_string(root.join(".git/refs/heads/fixture")).unwrap(),
            format!("{BASE}\n")
        );
        assert_eq!(
            fs::read_to_string(root.join("src/lib.rs")).unwrap(),
            evidence.source
        );
        verify(root, &evidence, &RUN).unwrap();
        assert!(verify(root, &evidence, &AtomicBool::new(true)).is_err());
        let mut forged = evidence.clone();
        forged.revision = BASE.into();
        assert!(verify(root, &forged, &RUN).is_err());
        forged = evidence.clone();
        forged.diff.push_str("extra");
        assert!(verify(root, &forged, &RUN).is_err());
        fs::write(root.join("src/lib.rs"), "dirty").unwrap();
        assert!(verify(root, &evidence, &RUN).is_err());
        assert!(propose(root, GOOD, &RUN).is_err());
    }

    #[test]
    fn changed_config_extra_files_and_link_substitution_deny_decisions() {
        let fixture = Fixture::new();
        let root = &fixture.0;
        let evidence = propose(root, GOOD, &RUN).unwrap();
        fs::write(root.join("untracked"), b"synthetic").unwrap();
        assert!(verify(root, &evidence, &RUN).is_err());
        fs::remove_file(root.join("untracked")).unwrap();
        let config = root.join(".git/config");
        fs::write(&config, b"[core]\n\tbare = true\n").unwrap();
        assert!(verify(root, &evidence, &RUN).is_err());
        fs::remove_file(&config).unwrap();
        let other = Fixture::new();
        let witness = other.0.join("witness");
        fs::write(&witness, "private").unwrap();
        symlink(&witness, &config).unwrap();
        assert_eq!(verify(root, &evidence, &RUN), Err(UNSAFE));
        fs::remove_file(&config).unwrap();
        fs::hard_link(&witness, config).unwrap();
        assert_eq!(verify(root, &evidence, &RUN), Err(UNSAFE));
        assert_eq!(fs::read_to_string(witness).unwrap(), "private");
    }

    #[test]
    fn invalid_or_cancelled_requests_do_not_initialize_git() {
        let fixture = Fixture::new();
        assert_eq!(
            normalize_structured(tool_proposal::parse(GOOD).unwrap()).unwrap(),
            GOOD
        );
        assert!(normalize_structured(ToolProposal::ReadFile {
            path: "src/lib.rs".into()
        }).is_err());
        assert_eq!(normalize(&format!(" \n{GOOD}\t ")).unwrap(), GOOD);
        assert_eq!(normalize(&GOOD.replace('+', r"\u002B")).unwrap(), GOOD);
        assert!(propose(&fixture.0, GOOD, &AtomicBool::new(true)).is_err());
        for bad in [
            GOOD.replace("src/lib.rs", "README.md"),
            GOOD.replace("src/lib.rs", "../src/lib.rs"),
            GOOD.replace("left + right", "left - right"),
            GOOD.replace("left + right", "left + right; panic!()"),
            GOOD.replace('}', ",\"owner\":true}"),
            format!("{GOOD}{GOOD}"),
            " ".repeat(2048) + GOOD,
            r#"{"tool":"run_checks","suite":"tests"}"#.into(),
        ] {
            assert!(normalize(&bad).is_err());
            assert!(propose(&fixture.0, &bad, &RUN).is_err());
        }
        assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 0);
    }

    #[test]
    fn permitted_but_incorrect_template_fails_the_cases() {
        let fixture = Fixture::new();
        let wrong = GOOD.replace("left + right", "left * right");
        assert_eq!(
            propose(&fixture.0, &wrong, &RUN),
            Err("Candidate failed arithmetic checks")
        );
        assert!(!approved_source(&Operation::Multiply.source()));
        assert!(!approved_source(&(passing_source() + "\n")));
        assert!(prompt().contains("src/lib.rs"));
    }
}
