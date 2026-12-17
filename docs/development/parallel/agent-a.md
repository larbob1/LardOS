# Agent A: Repository lifecycle — final handoff

## Checkpoints and disposition

- Working branch: integration/repository-lifecycle.
- Pinned development baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788.
- Synchronization source checkpoint: 5ceaf974a1a1fb8f03bbbd93be5fb8cfcd29833c.
- Last verified source head before this documentation-only handoff: f4124146491ec3e61cd660d8b18dea30ce19dad3 (17 commits ahead of pinned baseline).
- Scope frozen by owner. Development stopped at handoff; NOT integration-ready. No merge, release, live operation or production storage authorization.

## Implemented, not validated

Agents 1, 2 and 7 source changes consolidated. Migrations 0007 local project metadata, 0008 synchronization recovery and 0009 persistent registry revision exist. Normal and interrupted synthetic updates journal exact approved intent before mutation. Stopped reconciliation matches durable identity and clears journal; unresolved journal blocks readiness. Rejected preflight returns failure without effects. Store tests cover dirty observations and disposable reopen; controller interruption test uses registered metadata. No Rust compilation or tests executed by replacement Agent A; historical dev evidence does not validate this branch.

## Essential unfinished work / blockers

1. Persistent reservation implementation authorized but not written. Proposed migration 0010 requires coordination with B/C; preserve 0009. Shared positive signed-i64 high-water allocator for ordinary projects and acquisition reservations; never recycle IDs after failure or cancellation. Existing create_project and register_fixture_repository use implicit SQLite IDs.
2. Durable reservation states and duplicate canonical remote/location prevention across pending reservations and registered repositories; controller-owned confined storage allocation, trusted receipt verification, atomic reserved-ID registration and registry revision update. Failure/cancellation/abandonment/restart must retain identity and reconcile uncertain effects; no automatic adoption or unsafe cleanup.
3. Update schema initialization, reopen/schema integrity and synchronization version checks together. Review ordinary-project fixture callers, ready-state reconciliation semantics, failure ordering, and compatibility with existing disposable fixtures. Do not claim database atomicity covers filesystem effects.
4. Integrate controller dispatch and publication authorization for reservations; preserve independent approval, exact lease binding, Stop and storage confinement. No live acquisition or synchronization activation.
5. Compile and run all validation below; independent Agent C security review and Agent B integration review required.

## Cross-agent contracts (agreed direction, not completed implementation)

- A owns persistent registry revision (0009) and controller-allocated positive project IDs. Reservation is neither registration nor authority. Registry revision increments once per committed visible registry change; rollback/no-op unchanged; overflow fails closed. Checked signed SQLite i64 to unsigned desktop conversion.
- B consumes consistent bounded snapshots, ascending ID, maximum 256 records, names <=120 UTF-8 bytes, known status, no control characters. Overflow/unavailable must not appear as truncated Ready or authoritative empty. No absolute storage paths or credentials. B's candidate chunk envelope: connection epoch, nonzero request sequence, revision, offset, <=64 records, final flag; <=256 records and 40 KiB decoded aggregate, separate encoded bound. Producer compatibility pending; no partial tile publication.
- Connection epoch independent of durable registry revision; reconnect resets assembly and rejects late responses. Selection binds ID and observed revision; controller rechecks owner authority, storage, lease and Stop. Stale selection requires refresh, not automatic retry. Sync revokes stale context/index before new publication.
- C independently reviews exact authorization, lease, trusted storage identity, dispatch/publication and Stop; unresolved sync blocks readiness. No path-derived IDs, unverified adoption or competing migration ownership. Recovery of uncertain filesystem effects requires trusted identity or explicit recovery.
- Existing registered metadata is not evidence acquisition is implemented. These contracts are conditional on integrated validation.

## Required validation (Codex / authorized disposable checkout)

Record exact candidate SHA, toolchain versions, lockfile and exit codes. Run offline with existing toolchain and Cargo state confined to authorized workspace:

- cargo fmt --all -- --check
- cargo check --workspace --all-targets --offline --locked
- cargo test --workspace --offline --locked
- cargo build --workspace --offline --locked
- cargo build --workspace --release --offline --locked
- cargo clippy --workspace --all-targets --offline --locked -- -D warnings
- cargo run --offline --locked -p lardos-controller -- --status

Add regression coverage for allocator interleaving, non-reuse after cancellation/reopen, overflow, duplicate remote/location, receipt mismatch, stale lease/Stop, atomic rollback/revision, snapshot bounds, ordinary project compatibility, interrupted sync/reconciliation and schema reopen. Review frozen UI blob 994767a979f15888c5eaa1e187d5d9230eaf6c76 and dependency/lockfile diffs. Do not install tools or modify host if blocked. No acceptance claim without exact-revision evidence.

## Final status

Handoff documentation complete as a record of incomplete work; implementation and validation incomplete. Historical estimates: acquisition 65%, registration 86%, sync 94%, consolidation 95%, consolidated validation 0%. These are not acceptance metrics. Preserve original branches, protected refs, frozen UI, existing dependencies, synthetic-only execution and all security gates. No further functionality expansion. Owner/integration lead must resolve blockers before integration.
