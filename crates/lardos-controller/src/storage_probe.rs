//! Read-only Linux evidence for an operator-selected storage directory.
use lardos_core::platform::STORAGE_RESERVE_BYTES;
use nix::sys::statvfs::{fstatvfs, FsFlags};
use std::{
    fs::File,
    io::{self, Read},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::Path,
};

const FDINFO_LIMIT: usize = 4 * 1024;
const MOUNTINFO_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum StorageError {
    AbsolutePathRequired,
    RootUnavailable(io::ErrorKind),
    MountEvidenceUnavailable(io::ErrorKind),
    InvalidMountEvidence,
    UnsupportedFilesystem,
    ReadOnlyMount,
    RootChanged,
    CapacityUnavailable(io::ErrorKind),
    InvalidCapacity,
    CapacityOverflow,
    InsufficientCapacity,
}

#[derive(Debug, PartialEq, Eq)]
struct RootIdentity {
    device: u64,
    inode: u64,
    mount: u64,
}

#[derive(Debug)]
pub struct VerifiedStorageRoot {
    directory: File,
    identity: RootIdentity,
    path: std::path::PathBuf,
}

impl VerifiedStorageRoot {
    /// Point-in-time capacity evidence from the exact pinned directory.
    /// This is not a reservation, write-access test or confinement proof.
    pub fn observe_capacity(&self) -> Result<StorageCapacity, StorageError> {
        self.revalidate()?;
        let capacity = read_capacity(&self.directory)?;
        self.revalidate()?;
        Ok(capacity)
    }

    /// Recheck the originally selected path and the live mount state.
    pub fn revalidate(&self) -> Result<(), StorageError> {
        if identity_of(&self.directory)? != self.identity {
            return Err(StorageError::RootChanged);
        }
        let mounts = read_proc("/proc/self/mountinfo", MOUNTINFO_LIMIT)?;
        require_writable_ext4(&mounts, self.identity.mount)?;
        require_same_root(&self.path, &self.identity)
    }

    pub(crate) fn duplicate_directory(&self) -> io::Result<File> {
        self.directory.try_clone()
    }
}

/// Observed bytes available to unprivileged callers on the selected mount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageCapacity {
    pub available_bytes: u64,
}

impl StorageCapacity {
    /// Check the required reserve plus a nonzero requested workload headroom.
    /// Passing this check does not reserve space or grant admission.
    pub fn require_headroom(self, headroom_bytes: u64) -> Result<(), StorageError> {
        if headroom_bytes == 0 {
            return Err(StorageError::InvalidCapacity);
        }
        let required = STORAGE_RESERVE_BYTES
            .checked_add(headroom_bytes)
            .ok_or(StorageError::CapacityOverflow)?;
        if self.available_bytes < required {
            return Err(StorageError::InsufficientCapacity);
        }
        Ok(())
    }
}

pub(crate) fn read_capacity(directory: &File) -> Result<StorageCapacity, StorageError> {
    let stats = fstatvfs(directory).map_err(|error| {
        StorageError::CapacityUnavailable(io::Error::from_raw_os_error(error as i32).kind())
    })?;
    if stats.flags().contains(FsFlags::ST_RDONLY) {
        return Err(StorageError::ReadOnlyMount);
    }
    let available = stats.blocks_available();
    if available > stats.blocks() {
        return Err(StorageError::InvalidCapacity);
    }
    let available_bytes = capacity_bytes(available.into(), stats.fragment_size().into())?;
    Ok(StorageCapacity { available_bytes })
}

fn capacity_bytes(available_blocks: u128, fragment_bytes: u128) -> Result<u64, StorageError> {
    if fragment_bytes == 0 {
        return Err(StorageError::InvalidCapacity);
    }
    let bytes = available_blocks
        .checked_mul(fragment_bytes)
        .ok_or(StorageError::CapacityOverflow)?;
    u64::try_from(bytes).map_err(|_| StorageError::CapacityOverflow)
}

pub fn check(root: &Path) -> Result<(), StorageError> {
    open_verified(root).map(drop)
}

/// Verify the selected writable ext4 mount and retain its exact directory
/// handle. Later store operations can remain relative to this pinned handle
/// even if the original path is replaced.
pub fn open_verified(root: &Path) -> Result<VerifiedStorageRoot, StorageError> {
    let directory = open_directory(root)?;
    let identity = identity_of(&directory)?;
    let mounts = read_proc("/proc/self/mountinfo", MOUNTINFO_LIMIT)?;
    require_writable_ext4(&mounts, identity.mount)?;
    require_same_root(root, &identity)?;
    Ok(VerifiedStorageRoot {
        directory,
        identity,
        path: root.to_path_buf(),
    })
}

fn open_directory(root: &Path) -> Result<File, StorageError> {
    if !root.is_absolute() {
        return Err(StorageError::AbsolutePathRequired);
    }
    // A final "/." forces Linux to resolve a directory before opening it.
    File::open(root.join(".")).map_err(|error| StorageError::RootUnavailable(error.kind()))
}

fn identity_of(directory: &File) -> Result<RootIdentity, StorageError> {
    let metadata = directory
        .metadata()
        .map_err(|error| StorageError::RootUnavailable(error.kind()))?;
    let fdinfo = read_proc(
        &format!("/proc/self/fdinfo/{}", directory.as_raw_fd()),
        FDINFO_LIMIT,
    )?;
    Ok(RootIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
        mount: parse_mount_id(&fdinfo)?,
    })
}

/// Compare Linux mount identities, not merely device numbers. Bind mounts
/// can share a device with their source and must not cross this boundary.
pub(crate) fn same_mount(root: &File, child: &File) -> Result<bool, StorageError> {
    Ok(identity_of(root)?.mount == identity_of(child)?.mount)
}

/// Open a repository only beneath the fixed managed project namespace.
/// This is a candidate storage primitive, not authorization or a sandbox.
/// The controller must supply the registered project ID, never model input.
impl VerifiedStorageRoot {
    pub(crate) fn open_project_repository(&self, project: u64) -> Result<File, StorageError> {
        use nix::{fcntl::{openat, OFlag}, sys::stat::Mode, unistd::geteuid};
        if project == 0 {
            return Err(StorageError::RootChanged);
        }
        self.revalidate()?;
        let root = self.directory.metadata()
            .map_err(|e| StorageError::RootUnavailable(e.kind()))?;
        let uid = geteuid().as_raw();
        if root.uid() != uid || root.mode() & 0o077 != 0 {
            return Err(StorageError::RootChanged);
        }
        let id = project.to_string();
        let mut current = self.duplicate_directory()
            .map_err(|e| StorageError::RootUnavailable(e.kind()))?;
        for name in ["projects", id.as_str(), "repository"] {
            let next = File::from(openat(&current, name,
                OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty()).map_err(|e| StorageError::RootUnavailable(
                    io::Error::from_raw_os_error(e as i32).kind()))?);
            let info = next.metadata().map_err(|e| StorageError::RootUnavailable(e.kind()))?;
            if !info.is_dir() || info.uid() != uid || info.dev() != root.dev()
                || info.mode() & 0o022 != 0 || !same_mount(&self.directory, &next)? {
                return Err(StorageError::RootChanged);
            }
            current = next;
        }
        self.revalidate()?;
        Ok(current)
    }
}

fn require_same_root(root: &Path, expected: &RootIdentity) -> Result<(), StorageError> {
    if identity_of(&open_directory(root)?)? != *expected {
        return Err(StorageError::RootChanged);
    }
    Ok(())
}

fn read_proc(path: &str, limit: usize) -> Result<Vec<u8>, StorageError> {
    let read_error = |error: io::Error| StorageError::MountEvidenceUnavailable(error.kind());
    let mut data = Vec::new();
    File::open(path)
        .map_err(read_error)?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .map_err(read_error)?;
    if data.len() > limit || !data.ends_with(b"\n") {
        return Err(StorageError::InvalidMountEvidence);
    }
    Ok(data)
}

fn parse_mount_id(fdinfo: &[u8]) -> Result<u64, StorageError> {
    let mut fields = fdinfo
        .split(|byte| *byte == b'\n')
        .filter_map(|line| line.strip_prefix(b"mnt_id:"));
    let id = fields
        .next()
        .and_then(|field| std::str::from_utf8(field).ok())
        .and_then(|field| field.trim().parse().ok())
        .filter(|id| *id != 0)
        .ok_or(StorageError::InvalidMountEvidence)?;
    if fields.next().is_some() {
        return Err(StorageError::InvalidMountEvidence);
    }
    Ok(id)
}

fn require_writable_ext4(mounts: &[u8], mount_id: u64) -> Result<(), StorageError> {
    let prefix = format!("{mount_id} ");
    let mut matching = mounts
        .split(|byte| *byte == b'\n')
        .filter_map(|line| line.strip_prefix(prefix.as_bytes()));
    let row = matching.next().ok_or(StorageError::InvalidMountEvidence)?;
    if matching.next().is_some() {
        return Err(StorageError::InvalidMountEvidence);
    }

    let mut fields = row.split(|byte| *byte == b' ');
    // The mount ID was stripped above. Four fields precede the mount options.
    let mount_options = fields.nth(4).ok_or(StorageError::InvalidMountEvidence)?;
    let mut filesystem = fields.skip_while(|field| *field != b"-").skip(1);
    let (Some(kind), Some(_source), Some(super_options), None) = (
        filesystem.next(),
        filesystem.next(),
        filesystem.next(),
        filesystem.next(),
    ) else {
        return Err(StorageError::InvalidMountEvidence);
    };
    if kind != b"ext4" {
        return Err(StorageError::UnsupportedFilesystem);
    }
    for options in [mount_options, super_options] {
        // Linux emits the read/write state first for both option lists.
        match options.split(|byte| *byte == b',').next() {
            Some(b"rw") => {}
            Some(b"ro") => return Err(StorageError::ReadOnlyMount),
            _ => return Err(StorageError::InvalidMountEvidence),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, path::PathBuf, process};

    #[test]
    fn capacity_uses_available_blocks_and_fragment_size() {
        assert_eq!(capacity_bytes(3, 4096), Ok(12288));
        assert_eq!(capacity_bytes(0, 4096), Ok(0));
        assert_eq!(capacity_bytes(1, 0), Err(StorageError::InvalidCapacity));
        assert_eq!(
            capacity_bytes(u128::from(u64::MAX), 2),
            Err(StorageError::CapacityOverflow)
        );
        assert_eq!(
            capacity_bytes(u128::MAX, 2),
            Err(StorageError::CapacityOverflow)
        );
    }

    #[test]
    fn reads_capacity_from_a_real_directory_descriptor() {
        // This exercises the syscall on the existing test output filesystem.
        // It does not claim native ext4 acceptance or write to that directory.
        let binary = env::current_exe().unwrap();
        let directory = File::open(binary.parent().unwrap()).unwrap();
        let capacity = read_capacity(&directory).unwrap();
        let stats = fstatvfs(&directory).unwrap();
        let total = capacity_bytes(stats.blocks().into(), stats.fragment_size().into()).unwrap();
        assert!(capacity.available_bytes <= total);
    }

    #[test]
    fn capacity_checks_reserve_and_nonzero_headroom() {
        let capacity = StorageCapacity {
            available_bytes: STORAGE_RESERVE_BYTES + 1024,
        };
        assert_eq!(capacity.require_headroom(1024), Ok(()));
        assert_eq!(
            capacity.require_headroom(1025),
            Err(StorageError::InsufficientCapacity)
        );
        assert_eq!(
            capacity.require_headroom(0),
            Err(StorageError::InvalidCapacity)
        );
        assert_eq!(
            capacity.require_headroom(u64::MAX),
            Err(StorageError::CapacityOverflow)
        );
    }

    #[test]
    fn requires_one_positive_mount_id() {
        assert_eq!(parse_mount_id(b"pos:\t0\nmnt_id:\t42\nino:\t1\n"), Ok(42));
        for invalid in [
            b"ino:\t1\n".as_slice(),
            b"mnt_id:\t0\n",
            b"mnt_id:\tx\n",
            b"mnt_id:\t42\nmnt_id:\t42\n",
        ] {
            assert_eq!(
                parse_mount_id(invalid),
                Err(StorageError::InvalidMountEvidence)
            );
        }
    }

    #[test]
    fn checks_the_match_for_the_open_directory_mount_only() {
        let table = b"4 1 0:0 / /scratch rw - btrfs none rw\n42 4 8:0 / /scratch/\xff rw,nosuid shared:1 - ext4 none rw,discard\n";
        assert_eq!(require_writable_ext4(table, 42), Ok(()));
        assert_eq!(
            require_writable_ext4(table, 4),
            Err(StorageError::UnsupportedFilesystem)
        );
        assert_eq!(
            require_writable_ext4(table, 2),
            Err(StorageError::InvalidMountEvidence)
        );
    }

    #[test]
    fn blocks_read_only_partial_and_ambiguous_mount_evidence() {
        for table in [
            b"42 4 8:0 / /scratch ro - ext4 none rw\n".as_slice(),
            b"42 4 8:0 / /scratch rw - ext4 none ro\n",
        ] {
            assert_eq!(
                require_writable_ext4(table, 42),
                Err(StorageError::ReadOnlyMount)
            );
        }
        for table in [
            b"42 4 8:0 / /scratch rw - ext4 none\n".as_slice(),
            b"42 4 8:0 / /scratch rw - ext4 none rw\n42 4 8:0 / /scratch ro - ext4 none rw\n",
        ] {
            assert_eq!(
                require_writable_ext4(table, 42),
                Err(StorageError::InvalidMountEvidence)
            );
        }
    }

    struct RootFixture(PathBuf);

    impl Drop for RootFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir(self.0.join("root"));
            let _ = fs::remove_dir(self.0.join("old"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn rejects_replaced_root_while_original_descriptor_is_alive() {
        let scratch = env::temp_dir().join(format!("lardos-root-test-{}", process::id()));
        fs::create_dir(&scratch).unwrap();
        let fixture = RootFixture(scratch);
        let root = fixture.0.join("root");
        fs::create_dir(&root).unwrap();
        let selected = open_directory(&root).unwrap();
        let identity = identity_of(&selected).unwrap();
        assert_eq!(require_same_root(&root, &identity), Ok(()));

        fs::rename(&root, fixture.0.join("old")).unwrap();
        fs::create_dir(&root).unwrap();
        assert_eq!(
            require_same_root(&root, &identity),
            Err(StorageError::RootChanged)
        );
    }
}
