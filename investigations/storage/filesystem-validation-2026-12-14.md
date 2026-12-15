# FS-01–FS-03 — Filesystem and persistent SQLite validation

Date: 2026-12-14. Phase 0 only. Owner-supplied normal-terminal output on the reference CachyOS host; not independently reproduced by the cloud lead. Supplements [Phase 0 audit](../../audits/phase-0-audit-2026-12-14.md), [Codex local validation](../../validation/local-tests/local-validation-2026-12-14.md) and [decision log](../../planning/decision-log.md). Private mount paths and test-directory identifiers omitted.

## Approved support direction (D49)

Native ext4 is the primary Linux filesystem target. Direct exFAT is not supported for primary LardOS storage; FUSE-backed ext4 is experimental only. Defer Btrfs and revisit NTFS during Windows research. No mandatory formatting, repartitioning, privilege elevation, package installation or host configuration change. Require an existing authorized compatible storage target and block affected functionality if unavailable. The existing exFAT drive is unchanged in filesystem format. No final native ext4 acceptance is claimed: the successful ext4 observations below came from a FUSE-backed disposable ext4 image, not a native ext4 mount.

## FS-01 — filesystem semantics

Tests ran from the existing authorized LardOS-Test root and its already-mounted FUSE ext4 test image. Only newly created disposable fixtures were used. Direct exFAT mount reported rw,relatime; FUSE mount reported fuse.ext4,rw,nosuid,nodev,relatime (identity options redacted).

| Capability | Direct exFAT | FUSE ext4 |
| --- | --- | --- |
| File creation/read-write | PASS | PASS |
| chmod 0600 | FAIL, remained 0755 | PASS, 0600 |
| chmod 0700 | FAIL, remained 0755 | PASS, 0700 |
| Direct synthetic script execution | PASS, exit 0 | PASS, exit 0 |
| Symlink | FAIL, EPERM | PASS |
| Hard link | FAIL, EPERM | PASS |
| Case distinction | FAIL | PASS |
| Replacement using os.replace | PASS, new content verified | PASS, new content verified |
| File fsync | PASS, call returned successfully | PASS, call returned successfully |
| Cleanup | PASS | PASS |

Replacement content and successful fsync calls alone do not prove atomic visibility, directory synchronization or power-loss durability. Filesystem permissions are not by themselves an isolation boundary for processes running as the same user.

## FS-02 — persistent SQLite

Both targets successfully entered WAL mode, used synchronous=FULL, committed 100 single-row transactions, rolled back a further insert, backed up with SQLite backup API and reopened the original database. Both original and backup integrity checks returned ok; 100 rows were retained after rollback and reopening.

| Measurement | exFAT | FUSE ext4 |
| --- | --- | --- |
| 100 commits | 0.1341 s | 0.4404 s |
| Mean observed commit-loop time | 1.341 ms | 4.404 ms |
| Rows retained | 100 | 100 |
| Original/backup integrity | ok / ok | ok / ok |
| Cleanup | PASS | Initial ENOTEMPTY; later empty directory confirmed and removed with rmdir |

The FUSE commit loop took about 3.28 times as long in this single comparison. The original script did not explicitly close its backup connection; Python's sqlite3 connection context manager does not close the connection. Delayed cleanup of that connection is a plausible explanation for the transient directory-removal error, not proven. No observed database corruption. Subsequent tests explicitly closed all connections and cleanup passed. No power-loss result.

## FS-03 — concurrency and interrupted transaction

Each target tested both DELETE rollback-journal and WAL modes, with synchronous=FULL and one owned synthetic writer process. A committed marker existed before the writer began an immediate transaction and inserted an uncommitted marker. Parent opened a separate reader and competing writer, then killed and reaped only the synthetic worker. Reopened database checked data and integrity.

| Check | exFAT DELETE | exFAT WAL | FUSE DELETE | FUSE WAL |
| --- | --- | --- | --- | --- |
| Reader saw one committed row | PASS | PASS | PASS | PASS |
| Competing writer denied, database is locked | PASS | PASS | PASS | PASS |
| Synthetic worker exit -9 | PASS | PASS | PASS | PASS |
| Only committed row recovered | PASS | PASS | PASS | PASS |
| integrity_check = ok | PASS | PASS | PASS | PASS |
| Fixture cleanup | PASS | PASS | PASS | PASS |

24/24 recorded checks passed. This establishes process-interruption recovery for the tested scenarios only, not loss of power, device failure or arbitrary crash timing.

## Performance and recommendation

Earlier single 64 MiB sequential fsync write reported 66.4 MB/s direct exFAT and 13.0 MB/s FUSE ext4 (approximately 80.4% lower). Prior fuse2fs reported unsupported journal; do not rely on it for production durability. Codex cached-read figures are not physical storage throughput. Direct exFAT's passing SQLite results do not repair its missing Unix file semantics. Native ext4 is chosen for Linux support direction, pending direct tests, not because it was benchmarked against these mounts.

## Remaining storage acceptance

- Obtain an existing explicitly authorized writable native ext4 target; do not format or modify the current device or host to create one.
- Verify native permissions, executable modes, links, case distinction, Git checkout semantics, relocatable pinned dependencies, SQLite WAL/DELETE cross-process locking and process-crash recovery, directory fsync/atomic update activation, capacity/headroom and safe rollback using synthetic fixtures.
- Establish a repeatable bounded performance baseline and document power-loss limitations; do not physically disconnect or damage a drive for testing.
- Validate actual managed-write confinement and removal with combined sandbox/supervision. Keep all application-managed files within the selected portable root.
- No further broad comparisons of deferred filesystems needed unless new evidence or Windows planning changes the requirements.

No product implementation, UI change, format operation or unattended execution is authorized by this report.
