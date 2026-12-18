//! Verify the selected portable Git checkout using owned, no-follow file
//! descriptors. Never execute Git, consult user configuration or run hooks.
//! This verifies HEAD identity, not repository object integrity or signing.
use crate::local_projects::RepositoryMetadata;
use nix::{fcntl::{openat, OFlag}, sys::stat::Mode};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
};
const BAD: &str = "Registered Git checkout identity unavailable or changed";

fn checked_open(base: &File, path: &str, limit: u64) -> Result<String, String> {
    let owner = base.metadata().map_err(|_| BAD)?.uid();
    let mut current = base.try_clone().map_err(|_| BAD)?;
    let parts: Vec<_> = path.split('/').collect();
    if parts.is_empty() || parts.len() > 20 || path.len() > 512 {
        return Err(BAD.into());
    }
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() || *part == "." || *part == ".." || part.starts_with('.')
            || !part.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err(BAD.into());
        }
        let directory = index + 1 < parts.len();
        let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC
            | if directory { OFlag::O_DIRECTORY } else { OFlag::empty() };
        current = File::from(openat(&current, *part, flags, Mode::empty())
            .map_err(|_| BAD)?);
        let m = current.metadata().map_err(|_| BAD)?;
        if m.uid() != owner || (directory && !m.is_dir())
            || (!directory && (!m.is_file() || m.nlink() != 1 || m.len() > limit)) {
            return Err(BAD.into());
        }
    }
    let before = current.metadata().map_err(|_| BAD)?;
    let mut data = Vec::new();
    (&current).take(limit + 1).read_to_end(&mut data).map_err(|_| BAD)?;
    let after = current.metadata().map_err(|_| BAD)?;
    if data.len() as u64 > limit || before.dev() != after.dev()
        || before.ino() != after.ino() || before.len() != after.len()
        || before.mtime() != after.mtime() || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime() || before.ctime_nsec() != after.ctime_nsec()
    {
        return Err(BAD.into());
    }
    String::from_utf8(data).map_err(|_| BAD.into())
}

fn valid_revision(value: &str) -> bool {
    (value.len() == 40 || value.len() == 64)
        && value.bytes().all(|b| b.is_ascii_hexdigit())
        && !value.bytes().all(|b| b == b'0')
}

/// Discover the actual checked-out branch and commit through pinned,
/// no-follow descriptors. This does not consult Git config or execute Git.
pub(super) fn describe(root: &File) -> Result<(Option<String>, String), String> {
    let git = File::from(openat(
        root, ".git",
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    ).map_err(|_| BAD.to_owned())?);
    let root_metadata = root.metadata().map_err(|_| BAD)?;
    let git_metadata = git.metadata().map_err(|_| BAD)?;
    if !root_metadata.is_dir() || !git_metadata.is_dir()
        || root_metadata.uid() != git_metadata.uid()
        || root_metadata.dev() != git_metadata.dev() {
        return Err(BAD.into());
    }
    let head = checked_open(&git, "HEAD", 256)?;
    let head = head.trim_end_matches('\n');
    let (branch, revision) = if let Some(reference) = head.strip_prefix("ref: ") {
        let name = reference.strip_prefix("refs/heads/").ok_or(BAD)?;
        if name.is_empty() || name.len() > 255
            || name.split('/').any(|part| part.is_empty() || part.starts_with('.')
                || part == ".." || !part.bytes().all(|b|
                    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))) {
            return Err(BAD.into());
        }
        let path = format!("refs/heads/{name}");
        let revision = match checked_open(&git, &path, 256) {
            Ok(value) => value.trim_end_matches('\n').to_owned(),
            Err(_) => {
                let packed = checked_open(&git, "packed-refs", 4 * 1024 * 1024)?;
                let mut values = packed.lines().filter_map(|line|
                    line.split_once(' ').filter(|(_, target)| *target == path.as_str())
                        .map(|(oid, _)| oid));
                let result = values.next().ok_or(BAD)?.to_owned();
                if values.next().is_some() { return Err(BAD.into()); }
                result
            }
        };
        (Some(name.to_owned()), revision)
    } else {
        (None, head.to_owned())
    };
    if !valid_revision(&revision) { return Err(BAD.into()); }
    Ok((branch, revision.to_ascii_lowercase()))
}

pub(super) fn verify(root: &File, expected: &RepositoryMetadata) -> Result<(), String> {
    expected.validate_syntax().map_err(|_| BAD.to_owned())?;
    let (branch, revision) = describe(root)?;
    if expected.branch.as_ref().is_some_and(|given| branch.as_ref() != Some(given)) {
        return Err("Saved Git branch does not match checkout HEAD".into());
    }
    if !revision.eq_ignore_ascii_case(&expected.revision) {
        return Err("Saved Git revision does not match checkout HEAD".into());
    }
    Ok(())
}
