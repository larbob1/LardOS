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

fn same_mount(root: &File, child: &File) -> io::Result<bool> {
    crate::storage_probe::same_mount(root, child).map_err(|_| denied())
}

// Conservative fixture-only name filter. Not a secret scanner: arbitrary
// source files may still contain credentials and must remain local.
fn protected_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(lower.as_str(), "credentials" | "credentials.json" | "secrets" |
        "secrets.json" | "id_rsa" | "id_ed25519" | "id_ecdsa" | "id_dsa" |
        "private.key" | "service-account.json")
        || [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore"]
            .iter().any(|suffix| lower.ends_with(*suffix))
}

fn denied() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "Repository file unavailable")
}

/// Read one UTF-8 file under a directory selected by the controller.
/// The caller must separately authorize the project and control the lifetime
/// of the root handle. The path is data and does not grant authority.
pub fn read_file(root: &File, path: &str) -> io::Result<String> {
    read_file_checked(root, path, MAX_FILE_BYTES, &|| Ok(()))
}

fn read_file_checked(root: &File, path: &str, max_bytes: u64, check: &impl Fn() -> io::Result<()>) -> io::Result<String> {
    let max_bytes = max_bytes.min(MAX_FILE_BYTES);
    check()?;
    if path.is_empty() || path.len() > MAX_PATH_BYTES || path.split('/').any(|part| {
        part.is_empty() || part.starts_with('.') || protected_name(part) || !part.bytes()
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
        check()?;
        let is_dir = index + 1 < parts.len();
        let mut flags = OFlag::O_RDONLY | OFlag::O_NONBLOCK | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
        if is_dir {
            flags |= OFlag::O_DIRECTORY;
        }
        let child = File::from(openat(&current, *name, flags, Mode::empty()).map_err(|_| denied())?);
        let metadata = child.metadata()?;
        if metadata.uid() != root_info.uid()
            || metadata.dev() != root_info.dev()
            || !same_mount(root, &child)?
            || if is_dir { !metadata.is_dir() } else {
                !metadata.is_file() || metadata.nlink() != 1 || metadata.len() > max_bytes
            }
        {
            return Err(denied());
        }
        current = child;
    }
    let before = current.metadata()?;
    if before.nlink() != 1 || !same_mount(root, &current)? { return Err(denied()); }
    let mut data = Vec::new();
    let mut reader = (&current).take(max_bytes + 1);
    let mut buffer = [0u8; 4096];
    loop {
        check()?;
        let count = reader.read(&mut buffer)?;
        if count == 0 { break; }
        data.extend_from_slice(&buffer[..count]);
    }
    check()?;
    let after = current.metadata()?;
    if after.nlink() != 1 || before.len() != after.len()
        || before.mtime() != after.mtime() || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime() || before.ctime_nsec() != after.ctime_nsec()
        || !same_mount(root, &current)? { return Err(denied()); }
    if data.len() as u64 > max_bytes {
        return Err(denied());
    }
    String::from_utf8(data).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Repository file is not UTF-8"))
}

/// List one directory below the controller-selected handle without following links.
pub fn list_files(root: &File, path: &str) -> io::Result<String> {
    list_files_checked(root, path, 16 * 1024, 256, &|| Ok(()))
}

fn list_files_checked(root: &File, path: &str, max_bytes: usize, max_entries: usize, check: &impl Fn() -> io::Result<()>) -> io::Result<String> {
    check()?;
    let root_info = root.metadata()?;
    if !root_info.is_dir() || root_info.uid() != geteuid().as_raw() {
        return Err(denied());
    }
    let mut current = root.try_clone()?;
    if path != "." {
        if path.is_empty() || path.len() > MAX_PATH_BYTES || path.split('/').any(|part| {
            part.is_empty() || part.starts_with('.') || protected_name(part) || !part.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        }) {
            return Err(denied());
        }
        for part in path.split('/') {
            check()?;
            let child = File::from(openat(
                &current, part,
                OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty(),
            ).map_err(|_| denied())?);
            let info = child.metadata()?;
            if !info.is_dir() || info.uid() != root_info.uid() || info.dev() != root_info.dev()
                || !same_mount(root, &child)? {
                return Err(denied());
            }
            current = child;
        }
    }
    let mut entries = Vec::new();
    let mut output_bytes = 0usize;
    let mut scanned = 0usize;
    let directory = format!("/proc/self/fd/{}", current.as_raw_fd());
    for entry in std::fs::read_dir(directory)? {
        check()?;
        scanned += 1;
        if scanned > 512 {
            return Err(denied());
        }
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if name.is_empty() || name.len() > MAX_PATH_BYTES || name.starts_with('.') || protected_name(&name)
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) {
            continue;
        }
        // Inspect the entry through the selected directory, not its pathname.
        // O_PATH avoids opening devices or FIFOs for I/O during enumeration.
        let child = match openat(&current, name.as_str(),
            OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(_) => continue,
        };
        let info = child.metadata()?;
        if info.uid() != root_info.uid() || info.dev() != root_info.dev()
            || !same_mount(root, &child)? {
            continue;
        }
        let kind = info.file_type();
        if kind.is_file() && info.nlink() != 1 { continue; }
        if kind.is_file() || kind.is_dir() {
            if entries.len() >= max_entries.min(256) {
                return Err(denied());
            }
            let size = name.len() + usize::from(kind.is_dir()) + usize::from(!entries.is_empty());
            output_bytes = output_bytes.checked_add(size).ok_or_else(denied)?;
            if output_bytes > max_bytes.min(16 * 1024) { return Err(denied()); }
            entries.push(if kind.is_dir() { format!("{name}/") } else { name });
        }
    }
    entries.sort();
    let result = entries.join("\n");
    if result.len() > max_bytes.min(16 * 1024) {
        return Err(denied());
    }
    check()?;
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

/// Cooperative cancellation at traversal and bounded I/O boundaries.
/// Does not interrupt a kernel call already blocked in the filesystem.
pub(crate) fn read_structured_checked(
    root: &File, proposal: &ToolProposal, check: &impl Fn() -> io::Result<()>,
) -> io::Result<String> {
    read_structured_limited(root, proposal, MAX_FILE_BYTES, 256, check)
}

pub(crate) fn read_structured_limited(
    root: &File, proposal: &ToolProposal, bytes: u64, entries: u64,
    check: &impl Fn() -> io::Result<()>,
) -> io::Result<String> {
    check()?;
    match proposal {
        ToolProposal::ReadFile { path } if entries > 0 => read_file_checked(root, path, bytes, check),
        ToolProposal::ListFiles { path } => list_files_checked(root, path, bytes.min(16384) as usize, entries.min(256) as usize, check),
        _ => Err(denied()),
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
        fs::write(dir.join("private.PEM"), "synthetic placeholder").unwrap();
        assert!(protected_name("private.PEM"));
        symlink("/etc/passwd", dir.join("link")).unwrap();
        symlink("/etc", dir.join("outside")).unwrap();
        let root = File::open(&dir).unwrap();
        assert!(read_file(&root, "private.PEM").is_err());
        assert!(!list_files(&root, ".").unwrap().lines().any(|name| name == "private.PEM"));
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
        assert!(!list_files(&root, ".").unwrap().lines().any(|name| name == "hardlink"));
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
        let limited = ToolProposal::ReadFile { path: "src/main.rs".into() };
        assert!(read_structured_limited(&root, &limited, 3, 1, &|| Ok(())).is_err());
        assert!(read_structured_limited(&root, &limited, 64, 0, &|| Ok(())).is_err());
        let listing = ToolProposal::ListFiles { path: "src".into() };
        assert!(read_structured_limited(&root, &listing, 3, 1, &|| Ok(())).is_err());
        assert!(read_structured_limited(&root, &listing, 64, 0, &|| Ok(())).is_err());
        // Reject a result if cancellation arrives during bounded reading.
        let checks = std::cell::Cell::new(0);
        let proposal = ToolProposal::ReadFile { path: "src/main.rs".into() };
        let result = read_structured_checked(&root, &proposal, &|| {
            checks.set(checks.get() + 1);
            if checks.get() >= 5 { Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled")) }
            else { Ok(()) }
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        fs::remove_dir_all(dir).unwrap();
    }
}
