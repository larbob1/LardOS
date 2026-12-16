# DEV-06/07/08 — Native Rust SQLite storage candidate

Historical candidate record. The later [supervised fixture](supervised-fixture.md)
records current compilation, private disk-fixture and model-test results.

Parallel synthetic application development; no production storage, provider, execution, or security acceptance.

The candidate module at `crates/lardos-controller/src/application_store.rs` implements project creation/listing, project-scoped tasks and dependency insertion, informational memory and literal FTS5 search, priority/dependency scheduling, one selected project and one running assignment, fixed synthetic worker IDs, three-attempt limit, correlated results, retained attempt history, and synthetic stop/recovery transitions. It uses the existing version 1 and 2 migrations, prepared statements, exclusive mutable access for writes and immediate transactions for compound scheduler operations. A fresh in-memory connection is the only storage mode; no arbitrary disk path is accepted. No runtime authority is granted by any database record.

A separate candidate manifest at `crates/lardos-controller/sqlite-candidate/Cargo.toml` references the native module and supplies a manually invoked Rust demonstration of the project/task/memory/assignment workflow. This is deliberately outside the existing locked workspace: the proposed Rusqlite 0.44.0 requires Rust 1.89, while the workspace currently declares 1.85. The candidate dependency graph has not been resolved, verified, acquired, or compiled; see [dependency policy](dependency-policy.md). Do not build or activate before the review and toolchain decision. The source is not yet wired into the existing controller's live status service.

The existing Python/SQLite previews and SQL migrations are unchanged; their prior recorded results remain scoped to those files. The new Rust code and demonstration are uncompiled and untested. No new runtime success is claimed. Before integration: validate the candidate with an approved generated lockfile, verify FTS5 and migration behavior, exercise failure and transaction rollback, connect scheduler admission and stop to independent controller authority, add authorized file-backed storage and reopening/recovery, and verify bounded storage and queries. The in-memory recovery transition does not demonstrate durable crash recovery. The native demonstration uses only synthetic records and no real effects.

No promotion to tested, UI changes, dependency installation, or spending.
