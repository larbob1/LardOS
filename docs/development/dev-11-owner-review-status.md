# DEV-11 — Owner review snapshots and read-only status

The isolated synthetic controller exposes an owner-only read-only status snapshot: core mode, selected project, pending assignment ID, draft/review/owner/expired stage, pending proposal ID and expiry flag. Real execution and live providers are always reported disabled. Expiry reporting does not mutate state or imply a background timer.

The prior synthetic approval API accepted an assignment reference without exposing its reviewed text. The replacement requires an exact DraftReview snapshot: assignment, frozen acceptance criteria, draft, reviewer label and review note. Only the synthetic owner may retrieve this snapshot or approve it. Approval rechecks readiness, expiry and the exact current snapshot. Altered snapshots are rejected; stop and project/assignment invalidation remain authoritative. These are presentation and fixture checks, not authenticated identity or proof a human read the text. No changes to the frozen HTML or active IPC service.

## Executed validation

At source candidate 16ef0b3c60d735495ddade6c3ce8196a28f3ea16, local hashes for all six migrations and the three existing Python preview/regression scripts match the Git blobs. Python 3.13.5 / SQLite 3.46.1. All three scripts exited zero. A disposable in-memory exercise applied migrations 1–6 and executed the new acceptance lookup SQL: matching running assignment returned its criteria, a different project and an interrupted assignment returned no row, and integrity/foreign-key checks passed. No new schema was needed.

The updated native demonstration includes status stages, owner-only inspection, rejection of altered snapshots, replay rejection and stop invalidation. These Rust scenarios were authored but not executed. Cargo, rustc and rustfmt were not found in the current environment. Native dependency resolution and compilation, production authentication, persistent storage and integration remain pending. No live provider, background work, UI change, spending or promotion to tested.
