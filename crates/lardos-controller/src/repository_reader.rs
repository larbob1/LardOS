//! Bounded reads relative to a controller-supplied directory handle.
//! This module does not select repositories or authorize model requests.
pub use crate::tool_proposal::ToolProposal;
use nix::{
    fcntl::{openat, OFlag},
    sys::stat::Mode,
    unistd::geteuid,
};
use std::{
    fs::File,
    io::{self, Read},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
};

const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_PATH_BYTES: usize = 240;

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "Repository file unavailable")
}

/// Read one UTF-8 file under a directory selected by the controller.
/// The caller must separately authorize the project and control the lifetime
/// of the root handle. The path is data and does not grant authority.
pub fn read_file(root: &File, path: &str) -> io::Result<String> {
    if path.is_empty() || path.len() > MAX_PATH_BYTES || path.split('/').any(|part| {
        part.is_empty() || part.starts_with('.') || !part.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-. ".contains(&b))
    }) {
        return Err(denied());
    }
    let root_info = root.metadata()?;
    if !root_info.is_dir() || root_info.uid() != geteuid().as_raw() {
        return Err(denied());
    }
    let mut current = root.try_clone()?;
    let parts: Vec<_> = path.split('/').collect();
    for (index, name) in parts.iter().enumerate() {
        let is_dir = index + 1 < parts.len();
        let mut flags = OFlag::O_RDONLY | OFlag::O_NONBLOCK | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
        if is_dir {
            flags |= OFlag::O_DIRECTORY;
        }
        let child = File::from(openat(&current, *name, flags, Mode::empty()).map_err(|_| denied())?);
        let metadata = child.metadata()?;
        if metadata.uid() != root_info.uid()
            || metadata.dev() != root_info.dev()
            || if is_dir { !metadata.is_dir() } else {
                !metadata.is_file() || metadata.nlink() != 1 || metadata.len() > MAX_FILE_BYTES
            }
        {
            return Err(denied());
        }
        current = child;
    }
    let mut data = Vec::new();
    current.take(MAX_FILE_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_FILE_BYTES {
        return Err(denied());
    }
    String::from_utf8(data).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Repository file is not UTF-8"))
}

/// List one directory below the controller-selected handle without following links.
pub fn list_files(root: &File, path: &str) -> io::Result<String> {
    let root_info = root.metadata()?;
    if !root_info.is_dir() || root_info.uid() != geteuid().as_raw() {
        return Err(denied());
    }
    let mut current = root.try_clone()?;
    if path != "." {
        if path.is_empty() || path.len() > MAX_PATH_BYTES || path.split('/').any(|part| {
            part.is_empty() || part.starts_with('.') || !part.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        }) {
            return Err(denied());
        }
        for part in path.split('/') {
            let child = File::from(openat(
                &current, part,
                OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty(),
            ).map_err(|_| denied())?);
            let info = child.metadata()?;
            if !info.is_dir() || info.uid() != root_info.uid() || info.dev() != root_info.dev() {
                return Err(denied());
            }
            current = child;
        }
    }
    let mut entries = Vec::new();
    let mut scanned = 0usize;
    let directory = format!("/proc/self/fd/{}", current.as_raw_fd());
    for entry in std::fs::read_dir(directory)? {
        scanned += 1;
        if scanned > 512 {
            return Err(denied());
        }
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if name.is_empty() || name.len() > MAX_PATH_BYTES || name.starts_with('.')
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_file() || kind.is_dir() {
            if entries.len() >= 256 {
                return Err(denied());
            }
            entries.push(if kind.is_dir() { format!("{name}/") } else { name });
        }
    }
    entries.sort();
    let result = entries.join("\n");
    if result.len() > 16 * 1024 {
        return Err(denied());
    }
    Ok(result)
}

/// Resolve one structured read or listing request against the selected root.
/// The caller must validate the active project and authorization before calling.
/// All other proposal kinds remain inert.
pub fn read_proposal(root: &File, response: &str) -> io::Result<String> {
    let proposal = crate::tool_proposal::parse(response).map_err(|_| denied())?;
    read_structured(root, &proposal)
}

/// Accept a parsed model proposal. The caller must still check project authority.
pub fn read_structured(root: &File, proposal: &crate::tool_proposal::ToolProposal) -> io::Result<String> {
    match proposal {
        crate::tool_proposal::ToolProposal::ReadFile { path } => read_file(root, path),
        crate::tool_proposal::ToolProposal::ListFiles { path } => list_files(root, path),
        _ => Err(denied()),
    }
}


/// Candidate traversal over an independently authorized listing callback.
/// No filesystem handle, model-selected root or new authorization is accepted here.
/// An incomplete traversal returns an error, never a complete inventory.
#[allow(dead_code)]
pub(crate) fn bounded_inventory(
    cancel: &std::sync::atomic::AtomicBool,
    mut list: impl FnMut(&str) -> io::Result<String>,
) -> io::Result<Vec<String>> {
    use std::sync::atomic::Ordering;
    let mut pending = vec![(".".to_owned(), 0usize)];
    let mut files = Vec::new();
    let mut directories = 0usize;
    let mut bytes = 0usize;
    while let Some((directory, depth)) = pending.pop() {
        if cancel.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Inventory stopped"));
        }
        directories += 1;
        if directories > 256 || depth > 16 {
            return Err(denied());
        }
        let listing = list(&directory)?;
        if listing.len() > 16 * 1024 || cancel.load(Ordering::Acquire) {
            return Err(denied());
        }
        let mut names = std::collections::HashSet::new();
        for entry in listing.lines() {
            let is_dir = entry.ends_with('/');
            let name = entry.strip_suffix('/').unwrap_or(entry);
            if name.is_empty() || name.starts_with('.') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
                || !names.insert(name) || names.len() > 256 {
                return Err(denied());
            }
            let path = if directory == "." { name.to_owned() } else { format!("{directory}/{name}") };
            if path.len() > MAX_PATH_BYTES {
                return Err(denied());
            }
            bytes += path.len();
            if bytes > 1024 * 1024 || files.len() + pending.len() >= 4096 {
                return Err(denied());
            }
            if is_dir {
                pending.push((path, depth + 1));
            } else {
                files.push(path);
            }
        }
    }
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Inventory stopped"));
    }
    files.sort();
    Ok(files)
}


#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SearchHit {
    pub path: String,
    pub line: usize,
}

/// Candidate literal search. Every listing and read must be independently
/// authorized by the caller; results contain locations, not source excerpts.
#[allow(dead_code)]
pub(crate) fn bounded_search(
    query: &str,
    cancel: &std::sync::atomic::AtomicBool,
    list: impl FnMut(&str) -> io::Result<String>,
    mut read: impl FnMut(&str) -> io::Result<String>,
) -> io::Result<Vec<SearchHit>> {
    use std::sync::atomic::Ordering;
    if query.is_empty() || query.len() > 256 || query.chars().any(char::is_control) {
        return Err(denied());
    }
    let paths = bounded_inventory(cancel, list)?;
    let mut hits = Vec::new();
    let mut bytes = 0usize;
    for path in paths {
        if cancel.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Search stopped"));
        }
        let source = read(&path)?;
        bytes = bytes.checked_add(source.len()).ok_or_else(denied)?;
        if source.len() as u64 > MAX_FILE_BYTES || bytes > 8 * 1024 * 1024 {
            return Err(denied());
        }
        for (index, line) in source.lines().enumerate() {
            if cancel.load(Ordering::Acquire) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Search stopped"));
            }
            if line.contains(query) {
                if hits.len() >= 128 {
                    return Err(denied());
                }
                hits.push(SearchHit { path: path.clone(), line: index + 1 });
            }
        }
    }
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Search stopped"));
    }
    Ok(hits)
}

#[cfg(test)]
mod exploration_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn search_returns_sorted_locations() {
        let hits = bounded_search("needle", &AtomicBool::new(false),
            |_| Ok("z.rs\na.rs".into()),
            |path| Ok(if path == "a.rs" { "other\nneedle" } else { "needle" }.into())
        ).unwrap();
        assert_eq!(hits, vec![
            SearchHit { path: "a.rs".into(), line: 2 },
            SearchHit { path: "z.rs".into(), line: 1 },
        ]);
    }

    #[test]
    fn search_rejects_incomplete_and_cancelled_reads() {
        let cancel = AtomicBool::new(false);
        assert!(bounded_search("x", &cancel, |_| Ok("a".into()), |_| Err(denied())).is_err());
        assert!(bounded_search("x", &cancel, |_| Ok("a".into()), |_| {
            cancel.store(true, Ordering::Release);
            Ok("x".into())
        }).is_err());
    }

    #[test]
    fn inventory_rejects_duplicate_and_invalid_entries() {
        for listing in ["a\na/", "../", "a/b"] {
            assert!(bounded_inventory(&AtomicBool::new(false), |_| Ok(listing.into())).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink, time::{SystemTime, UNIX_EPOCH}};

    #[test]
    fn bounded_reads_reject_traversal_symlinks_and_oversized_files() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("lardos-reader-{}-{unique}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("src")).unwrap();
        fs::write(dir.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(dir.join("large"), vec![b'x'; MAX_FILE_BYTES as usize + 1]).unwrap();
        fs::hard_link(dir.join("src/main.rs"), dir.join("hardlink")).unwrap();
        fs::write(dir.join("binary"), [0xff, 0xfe]).unwrap();
        symlink("/etc/passwd", dir.join("link")).unwrap();
        symlink("/etc", dir.join("outside")).unwrap();
        let root = File::open(&dir).unwrap();
        assert!(list_files(&root, ".").unwrap().lines().any(|name| name == "src/"));
        assert!(!list_files(&root, ".").unwrap().lines().any(|name| name == "link"));
        assert!(list_files(&root, "outside").is_err());
        assert!(list_files(&root, "../").is_err());
        assert_eq!(list_files(&root, "src").unwrap(), "main.rs");
        assert_eq!(
            read_proposal(&root, r#"{"tool":"list_files","path":"src"}"#).unwrap(),
            "main.rs"
        );
        // A hard-linked file is rejected until the extra link is removed.
        assert!(read_file(&root, "src/main.rs").is_err());
        assert!(read_file(&root, "hardlink").is_err());
        fs::remove_file(dir.join("hardlink")).unwrap();
        assert_eq!(read_file(&root, "src/main.rs").unwrap(), "fn main() {}");
        assert_eq!(
            read_proposal(&root, r#"{"tool":"read_file","path":"src/main.rs"}"#).unwrap(),
            "fn main() {}"
        );
        for response in [
            r#"{"tool":"read_file","path":"../etc/passwd"}"#,
            r#"{"tool":"propose_patch","path":"src/main.rs","patch":"x"}"#,
            r#"{"tool":"run_checks","suite":"tests"}"#,
        ] {
            assert!(read_proposal(&root, response).is_err());
        }
        for path in ["../etc/passwd", ".git/config", "link", "outside/passwd", "large", "binary"] {
            assert!(read_file(&root, path).is_err(), "{path}");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}


/// Candidate search scoped to a controller-owned lease predicate.
/// Each callback must still independently authorize and account for its read.
#[allow(dead_code)]
pub(crate) fn scoped_search(
    query: &str,
    cancel: &std::sync::atomic::AtomicBool,
    lease_current: impl Fn() -> bool,
    mut list: impl FnMut(&str) -> io::Result<String>,
    mut read: impl FnMut(&str) -> io::Result<String>,
) -> io::Result<Vec<SearchHit>> {
    let check = || {
        if cancel.load(std::sync::atomic::Ordering::Acquire) || !lease_current() {
            Err(denied())
        } else { Ok(()) }
    };
    check()?;
    let hits = bounded_search(query, cancel, |path| {
        check()?;
        let result = list(path)?;
        check()?;
        Ok(result)
    }, |path| {
        check()?;
        let result = read(path)?;
        check()?;
        Ok(result)
    })?;
    check()?;
    Ok(hits)
}

#[cfg(test)]
mod scoped_search_tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn revoked_lease_discards_results_and_prevents_further_reads() {
        let current = Cell::new(true);
        let reads = Cell::new(0);
        let result = scoped_search("needle", &AtomicBool::new(false), || current.get(),
            |_| Ok("a.rs\\nb.rs".replace("\\n", "\n")),
            |_| {
                reads.set(reads.get() + 1);
                current.set(false);
                Ok("needle".into())
            });
        assert!(result.is_err());
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn invalid_lease_never_invokes_callbacks() {
        assert!(scoped_search("needle", &AtomicBool::new(false), || false,
            |_| panic!("listing not authorized"), |_| panic!("read not authorized")).is_err());
    }
}
