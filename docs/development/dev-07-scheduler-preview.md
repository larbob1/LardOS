# DEV-07/08 — Disposable durable scheduler preview

Authorized synthetic application infrastructure; no real worker, provider, task execution, production database, or security acceptance.

## Implemented

- Version 2 migration, preserving the original version 1 schema. A single selected project, stopped/ready admission state, session generation, durable assignment identifiers and retained attempt results.
- Transactional selection and assignment of ready tasks by priority and stable task ID. Dependency ordering comes from the version 1 ready-task view. The database additionally prevents concurrent running attempts.
- Two fixed simulated worker identities, exact assignment matching, rejection of late or mismatched results, and a maximum of three attempts per task. Success completes the task in the same transaction; terminal failures park it rather than retry indefinitely.
- Explicit stop cancels running metadata and revokes the generation. Reopening the database stops admission and parks interrupted work; no automatic replay or execution.
- Run from the repository root: `python tools/scheduler_preview.py`. The harness creates a fresh temporary database and applies both migrations; Python remains a disposable development harness, not the planned Rust runtime.

## Actual validation

Python 3.13.5 / SQLite 3.46.1. Both the original application preview and the scheduler preview exited successfully. The four local file hashes matched Git blobs fetched at commit 02f3d4f67954dda55724bb05a68896b0ebc14db1:

- 0001_application.sql: 57aabb9cae23ededdf53f698e2488d83bfea1072
- 0002_scheduler.sql: 48c88e4b09c7c27f0c923fd8b85755e565d1df81
- application_preview.py: 12f2fe13251641a8d40131239b597f49ae90d016
- scheduler_preview.py: 714655845ce70ce8a0d591fe6dae23e682dd4108

Observed scheduler output:

```
Priority, dependency, bounded concurrency and stale-result checks passed
Three-attempt limit enforced; second project assignment persisted
Reopen parked interrupted work, rejected late result, preserved history
Synthetic scheduler preview passed; execution=disabled; live_providers=disabled
```

The preview also checked database integrity and foreign keys. No actual process crash or external side effect was simulated beyond closing and reopening with running assignment metadata. The fixture assumes a trusted single writer; its worker names are not authenticated identities. Direct database access is not a security boundary. Stop metadata is not connected to the independent Rust emergency stop and does not terminate processes. Retry delay, timeouts, fairness/aging, conflict keys, adaptive concurrency, explicit reconciliation of parked tasks, migration of existing databases, Rust integration and mandatory acceptance remain open. No Rust toolchain available; no Rust tests run. No promotion to tested.
