//! Private, bounded fixture journal. The active workspace has no approved
//! SQLite dependency. Never import this format into a production store.
use super::{Event, State};
use crate::storage_probe;
use nix::{
    fcntl::{openat, Flock, FlockArg, OFlag},
    sys::stat::Mode,
    unistd::geteuid,
};
use std::{
    fs::{self, DirBuilder, File},
    io::{Read, Seek, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const DIR: &str = ".lardos-supervised";
const RECORD: &str = "fixture-v1.log";
const MAGIC: &[u8] = b"LardOS supervised addition v1\n";
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FRAME: usize = 16 * 1024;
const IO: &str =
    "Fixture journal unavailable. Check the private folder, permissions and writer lock.";
const CORRUPT: &str = "Invalid or interrupted fixture journal. Work is locked for recovery review.";

pub(super) struct Journal {
    root: Flock<File>,
    file: File,
    path: PathBuf,
    bytes: u64,
    stamp: (i64, i64),
}

fn private(m: &fs::Metadata) -> bool {
    m.uid() == geteuid().as_raw() && m.mode() & 0o077 == 0
}

fn timestamp(m: &fs::Metadata) -> (i64, i64) {
    (m.ctime(), m.ctime_nsec())
}

fn same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.ino() == b.ino() && a.dev() == b.dev()
}

// Detect corruption and torn writes. This does not authenticate the journal
// against an attacker with controller privileges or prevent image rollback.
fn checksum(bytes: &[u8]) -> u32 {
    let mut acc = !0_u32;
    for &byte in bytes {
        acc ^= u32::from(byte);
        for _ in 0..8 {
            acc = (acc >> 1) ^ (0xedb88320 & 0_u32.wrapping_sub(acc & 1));
        }
    }
    !acc
}

impl Journal {
    pub(super) fn open(parent: &Path) -> Result<(Self, State), &'static str> {
        if !parent.is_absolute() || parent.canonicalize().map_err(|_| IO)? != parent {
            return Err(IO);
        }
        let path = parent.join(DIR);
        let new = match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(_) => return Err(IO),
        };
        let dir = File::options()
            .read(true)
            .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY).bits())
            .open(&path)
            .map_err(|_| IO)?;
        let root = Flock::lock(dir, FlockArg::LockExclusiveNonblock).map_err(|_| IO)?;
        if !private(&root.metadata().map_err(|_| IO)?) {
            return Err(IO);
        }
        let mut flags = OFlag::O_RDWR
            | OFlag::O_APPEND
            | OFlag::O_NOFOLLOW
            | OFlag::O_NONBLOCK
            | OFlag::O_CLOEXEC;
        if new {
            flags |= OFlag::O_CREAT | OFlag::O_EXCL;
        }
        let mut file = File::from(
            openat(&*root, RECORD, flags, Mode::from_bits_truncate(0o600)).map_err(|_| IO)?,
        );
        if new {
            file.write_all(MAGIC).map_err(|_| IO)?;
            file.sync_all().map_err(|_| IO)?;
            root.sync_all().map_err(|_| IO)?;
            File::open(parent)
                .and_then(|p| p.sync_all())
                .map_err(|_| IO)?;
        }
        let meta = file.metadata().map_err(|_| IO)?;
        let mut store = Self {
            root,
            path,
            file,
            bytes: meta.len(),
            stamp: timestamp(&meta),
        };
        store.check()?;
        let mut data = Vec::new();
        store.file.rewind().map_err(|_| IO)?;
        (&mut store.file)
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data)
            .map_err(|_| IO)?;
        if data.len() as u64 != store.bytes {
            return Err(CORRUPT);
        }
        let mut rest = data.strip_prefix(MAGIC).ok_or(CORRUPT)?;
        let mut state = State::default();
        while !rest.is_empty() {
            let len = take_u32(&mut rest)? as usize;
            let crc = take_u32(&mut rest)?;
            if len > MAX_FRAME || len > rest.len() {
                return Err(CORRUPT);
            }
            let (body, tail) = rest.split_at(len);
            if checksum(body) != crc {
                return Err(CORRUPT);
            }
            let event = Event::decode(body).ok_or(CORRUPT)?;
            state.apply(event).map_err(|_| CORRUPT)?;
            rest = tail;
        }
        store.check()?;
        Ok((store, state))
    }

    pub(super) fn check(&self) -> Result<(), &'static str> {
        let dir = self.root.metadata().map_err(|_| IO)?;
        let entry = fs::symlink_metadata(&self.path).map_err(|_| IO)?;
        let meta = self.file.metadata().map_err(|_| IO)?;
        let file = fs::symlink_metadata(self.path.join(RECORD)).map_err(|_| IO)?;
        if !same(&dir, &entry)
            || !private(&dir)
            || !same(&meta, &file)
            || !meta.is_file()
            || !private(&meta)
            || meta.nlink() != 1
            || meta.len() != self.bytes
            || self.bytes > MAX_BYTES
            || timestamp(&meta) != self.stamp
        {
            return Err(CORRUPT);
        }
        Ok(())
    }

    pub(super) fn headroom(&self) -> Result<(), &'static str> {
        self.check()?;
        if self.bytes > MAX_BYTES - 8 * MAX_FRAME as u64 {
            return Err("Fixture history full. Archive under owner supervision before continuing.");
        }
        storage_probe::read_capacity(&self.root)
            .and_then(|c| c.require_headroom(128 * 1024 * 1024))
            .map_err(|_| "Storage unavailable or below 2 GiB reserve plus 128 MiB job headroom.")
    }

    pub(super) fn job(&self, id: u64) -> PathBuf {
        self.path.join(format!("addition-{id}"))
    }

    pub(super) fn append(&mut self, event: &Event) -> Result<(), &'static str> {
        self.check()?;
        let body = event.encode();
        if body.len() > MAX_FRAME || self.bytes + 8 + body.len() as u64 > MAX_BYTES {
            return Err("Fixture journal capacity reached. Locked for review.");
        }
        let mut frame = (body.len() as u32).to_le_bytes().to_vec();
        frame.extend_from_slice(&checksum(&body).to_le_bytes());
        frame.extend_from_slice(&body);
        self.file.write_all(&frame).map_err(|_| IO)?;
        self.file.sync_all().map_err(|_| IO)?;
        self.bytes += frame.len() as u64;
        self.stamp = timestamp(&self.file.metadata().map_err(|_| IO)?);
        self.check()
    }

    pub(super) fn create_job(&self, id: u64) -> Result<File, &'static str> {
        self.headroom()?;
        let name = format!("addition-{id}");
        nix::sys::stat::mkdirat(&*self.root, name.as_str(), Mode::from_bits_truncate(0o700))
            .map_err(|_| super::repository::UNSAFE)?;
        let dir = File::from(
            openat(
                &*self.root,
                name.as_str(),
                OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| IO)?,
        );
        self.root.sync_all().map_err(|_| IO)?;
        self.check()?;
        Ok(dir)
    }
}

fn take_u32(data: &mut &[u8]) -> Result<u32, &'static str> {
    let (bytes, rest) = data.split_at_checked(4).ok_or(CORRUPT)?;
    *data = rest;
    Ok(u32::from_le_bytes(bytes.try_into().map_err(|_| CORRUPT)?))
}
