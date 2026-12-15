//! Read-only Linux evidence for an operator-selected storage directory.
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
}

#[derive(Debug, PartialEq, Eq)]
struct RootIdentity {
    device: u64,
    inode: u64,
    mount: u64,
}

pub struct VerifiedStorageRoot {
    directory: File,
}

impl VerifiedStorageRoot {
    pub(crate) fn into_directory(self) -> File {
        self.directory
    }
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
    Ok(VerifiedStorageRoot { directory })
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
