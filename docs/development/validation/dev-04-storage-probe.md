# DEV-04 storage-root probe validation — 2026-12-15

Baseline `4434fff9f0cbdca2535c840d9ae015d55e88e72d`. Validation used the installed Linux Rust and Cargo 1.100.1 toolchain. Cargo ran offline with build output, home and test scratch space in the disposable workspace.

- All 89 Linux tests passed. The new tests cover mount-ID matching, synthetic read/write ext4, read-only and invalid mount evidence, replacement of a real disposable directory while its descriptor is held, and CLI rejection of invalid arguments, procfs and a regular file.
- Formatting, locked all-target checks, locked debug and release builds, strict Clippy, and both private-status probes passed.
- The debug and release storage diagnostics each exited 1 with `UnsupportedFilesystem` for the workspace. An independent `findmnt` check reported Btrfs. The positive ext4 decision was tested with synthetic evidence. Live positive acceptance awaits an authorized native ext4 target.
- The lockfile and frozen UI blob matched the baseline. There were no new dependencies.
