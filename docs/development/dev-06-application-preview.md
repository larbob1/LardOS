# DEV-06/07 — Disposable SQLite application preview

Owner-authorized parallel synthetic infrastructure development. This is not production storage, execution authority, a security acceptance result, or a replacement for the Rust architecture.

## Implemented

- Version 1 SQLite schema with project records, project-scoped tasks, dependencies, priorities, informational memory, and FTS5.
- Foreign keys and cycle rejection; queued/completed/cancelled task states; ready-task view excludes archived projects and incomplete dependencies.
- Disposable developer preview using Python's existing standard-library SQLite binding. It creates two fixed synthetic projects, queues dependent tasks, completes a prerequisite, searches project-filtered memory and reopens the database. No real project data, provider, execution, or permanent database is used.
- Run from the repository root with an existing Python/SQLite installation that supports STRICT tables and FTS5: `python tools/application_preview.py`. The preview creates and removes a fresh temporary directory. Python is not an application runtime dependency.

## Actual validation

Exact candidate db1e349342d9f209270ef9dcc4a25cf0dd46743e; migration Git blob 57aabb9cae23ededdf53f698e2488d83bfea1072 and preview Git blob 12f2fe13251641a8d40131239b597f49ae90d016 independently matched local copies via git hash-object. Python 3.13.5, SQLite 3.46.1. The migration loaded, schema user_version was 1, and the preview completed successfully with exit code 0.

Observed output:

```
Ready before completion: [(1, 'Plan interface')]
Ready after completion: [(2, 'Review plan')]
Cycle, cross-project dependency and premature completion rejected
Reopened project memory: [('Project lesson', 'Use a bounded interface')]
Persistence and database integrity: ok
Synthetic preview finished; execution=disabled; live_providers=disabled
```

Only the SQL and Python preview paths above were executed, not the Rust workspace. No Rust toolchain available in the chat environment. DEV-06/07 acceptance remains open: Rust SQLite dependency provenance/license review, single-writer controller integration, bounded queries and database size, production schema migrations and backup/restore, protected authoritative records, robust crash/recovery behavior, authenticated project scoping, task attempts and scheduler gates, storage acceptance, and independent validation. The FTS filter is a query contract, not a database access-control boundary. The current schema is an initial subset of the approved architecture; readiness is informational and cannot authorize work. No promotion to tested.
