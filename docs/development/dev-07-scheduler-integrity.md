# DEV-07/08 — Scheduler integrity corrections

Audit follow-up for candidate 0178618. The original migrations remain unchanged. Version 3 introduces dependency/scope immutability after the first assignment, prevents archiving or directly changing the state of running work, separates dependency eligibility from public readiness, and derives reporting state from task/attempt records. The scheduler remains single-writer synthetic infrastructure.

A fresh 16-byte SQLite-generated session identifier is included in assignment correlation and rotated on stop/recovery. This addresses accidental identity collisions between independent fixtures; it is not authentication or proof of authorization. The migration parks existing running assignments, preserves their history, stops admission and advances the generation. Parked tasks require explicit reconciliation, which is not implemented.

Native Rust ApplicationStore now loads migration 3, correlates results with the session identifier, and reads effective task state. The native candidate remains outside the active workspace and uncompiled. No live effects or real storage were enabled.

## Executed validation

Python 3.13.5, SQLite 3.46.1. All three commands exited successfully in the disposable validation environment:

- `python tools/application_preview.py`
- `python tools/scheduler_preview.py`
- `python tools/scheduler_regression.py`

The regression checks recreate the former cross-fixture identity collision, reject dependency edits and scope changes after assignment, ensure completion and subsequent task admission work, and verify failed/cancelled/interrupted status and readiness. An existing version-2 fixture with a modified running task upgrades without replay and retains attempt history. Integrity and foreign-key checks pass.

The tested local SQL/Python source blobs match candidate 65873820d03aa859037970f2f6759e8ab98baf63:

- 0001_application.sql: 57aabb9cae23ededdf53f698e2488d83bfea1072
- 0002_scheduler.sql: 48c88e4b09c7c27f0c923fd8b85755e565d1df81
- 0003_scheduler_integrity.sql: d3589a59050ee8e5a734e5fd199dc16c610be8cc
- application_preview.py: 12f2fe13251641a8d40131239b597f49ae90d016
- scheduler_preview.py: f211ef18efc6a731ef2ea70077b71e58fa479cb0
- scheduler_regression.py: 03502225f529d9500f2488e598646d8091523806

Remaining: compile and exercise native equivalents with a reviewed dependency graph, unify controller admission/stop and storage state, add bounded query/pagination and explicit parked-task reconciliation, and validate production persistence and security separately. No Rust test pass or branch promotion claimed. No new dependencies, spending, host changes or UI changes.
