# Unified native synthetic application controller

DEV-03/05/06/07/08 candidate. The isolated SQLite candidate now exposes ApplicationController rather than ApplicationStore. The controller owns the existing lardos-core MockController, a private in-memory SQLite connection, the acknowledged fixture stop record, one active project lease and one pending assignment/request. No real platform, worker, provider, filesystem or external operation is authorized.

## Implemented composition

- Startup is stopped. Only the synthetic owner can restart, select projects or mutate project/task/memory metadata. The synthetic lead can read the selected project's records and request one Draft assignment; worker identities cannot directly invoke controller work. Roles are trusted fixture arguments, not authenticated callers.
- Project switching requires no outstanding assignment. Revoke the previous core lease before activating the new one and projecting selection into SQLite. A partial transition locks the instance.
- The controller checks core readiness, active lease and database eligibility, generates its own monotonic request ID and a 60-second synthetic expiry, then admits the request through the existing core before claiming the task. The exact assignment and request remain controller-owned. Result admission checks role, project, assignment, expiry and core readiness before the SQLite transaction. No task is executed by this path; success is fixture data, not independent review or test evidence.
- Stop invalidates authority first, clears active/pending state, and records the next latch, cancels or parks running assignments, clears the selected project and rotates the scheduler generation/session in one SQLite transaction. Only then is the core write acknowledged. Recovery is modeled as an incident requiring explicit synthetic owner review. A failure across the core/database boundary locks the instance; database cleanup is best effort, never permission to resume.
- Migration 4 creates a stopped fixture latch and parks any existing running metadata. The existing migrations 1–3 and Python previews are unchanged. The native demo uses the facade only.

## Validation performed remotely

Python 3.13.5, SQLite 3.46.1. The four migration blobs at native candidate 8a92952d1ff4cdde480c2ecf4d35f3983feb58c7 matched local copies: 57aabb9cae23ededdf53f698e2488d83bfea1072, 48c88e4b09c7c27f0c923fd8b85755e565d1df81, d3589a59050ee8e5a734e5fd199dc16c610be8cc, cb5713bc831194b97ac42a6ef83f1b55ca8d1591.

Executed the migration chain against disposable SQLite data and exercised equivalent SQL statements from commit_fixture_latch in an explicit transaction:

1. Version-3 running assignment parks on migration; initial latch decodes to stopped generation 1; scheduler stopped.
2. Injected failure before transaction commit rolls back the latch, assignment and scheduler state together.
3. Stale expected latch matches no row and leaves scheduler unchanged.
4. Successful stop commits latch, cancellation, cleared selection and session rotation together; readiness empty, integrity and foreign-key checks pass.

All three previous SQL/Python preview and regression scripts also exited successfully, with their local Git blobs matching the candidate. These checks validate SQL behavior only, not the native Rust method or role/lease/expiry enforcement.

## Remaining limitations

Rust/Cargo unavailable in this execution environment. The isolated candidate depends on the existing local core plus the previously proposed Rusqlite dependency; the main workspace manifest and lockfile remain unchanged. No new external dependency resolution or compilation. The native demo and new facade are uncompiled. This is an in-memory fixture latch, not durable disk persistence or the production stop store. On a database fault the core locks in memory even if cleanup fails; no restart of this failed instance is authorized. Production integration must retain the independent durable stop store, real authenticated caller identity, verified storage, OS supervision and external-effect reconciliation; never treat fixture flags as evidence. No GUI changes, live providers, unattended execution, host changes, spending or promotion to tested.
