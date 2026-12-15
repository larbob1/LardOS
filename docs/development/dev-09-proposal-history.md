# DEV-09 — Synthetic proposal decision history

Migration 6 adds SQLite-backed synthetic proposal snapshots and terminal decisions (approved, rejected, expired, invalidated). Only one pending proposal is permitted. Its project, generation, session correlation value, title, acceptance criteria, priority and expiry cannot be changed. Terminal history is immutable and cannot be deleted through normal table operations. Scheduler selection, generation, mode or session changes invalidate pending rows in the same database transaction. These constraints supplement, not replace, the controller's role, snapshot and scope checks.

The native controller stores proposals before exposing them, expires them when proposal APIs are called, and records an approved proposal with its new task in one transaction. Rejection records a terminal decision. The owner can read bounded project-scoped history using an ID cursor; the demonstration includes approval, rejection, switching and history checks. The store is still in-memory; history survives controller operations within a fixture, not process termination. Expiry is observed on calls, not via a background timer. If storage fails, the core locks down; history cleanup is best effort. No production identity, authority, model, live provider or external effect is established.

## Executed validation

Candidate 2389469debfeed6141810901f8bdba7cc6fc1619. Python 3.13.5 / SQLite 3.46.1. Local Git blob hashes for migrations 1–6 and the three existing Python scripts match the corresponding files fetched at this revision. Migration 6 blob: 75c8c27872f86f29c71855296ec6b53e1e51987d.

The application preview, scheduler preview and scheduler regression scripts exited successfully. A separate disposable in-memory migration-chain exercise passed: schema version 6, single pending proposal, forbidden snapshot edits, no task before approval, transaction rollback, approved task linkage, terminal immutability/deletion rejection, rejection, expiry, project-switch and stop invalidation, integrity and foreign-key checks. The exercise tested SQL operations only, not the Rust methods or role checks.

Rust/Cargo/rustfmt are unavailable in the current environment. Native controller changes and the demonstration are uncompiled. Dependency review, integration into the active workspace and production persistence remain pending. No promotion to tested, UI change or spending.
