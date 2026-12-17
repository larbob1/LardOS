# Agent 2: Local project registration

Baseline: `5a5c7ae094d54b8b94d9296aa7f11787adbe3788` (cross-agent agreement pending).
Branch: `feature/local-projects`. Source checkpoint: `7b0217959f673939031060a7617c502725d65aec`.

## Implemented source
- Shared local_projects types and syntax validation in controller crate.
- Candidate migration 0007, fresh schema version 7, atomic project and metadata registration.
- Canonical HTTPS GitHub remote identity, duplicate remote/path errors, lowercase revision.
- Bounded persistent listing, owner-only controller registration/listing and scoped active metadata.
- Regression tests for canonicalization, invalid metadata, duplicates, rollback, reopen and checkpoint lockdown.

## Integration contract
Agent 1 supplies RepositoryMetadata observations only. register_fixture_repository(actor, metadata, now) returns a project ID. Agents 3 and 4 consume local_projects_after(actor, after) and active_local_project(actor). Listing pages contain at most 100 records. Agent 7 may consume sync status types; no sync mutation API is provided. Agent 8 must independently validate repository identity, revision, storage containment and real authorization. Metadata never grants filesystem authority. These APIs are isolated synthetic candidate interfaces, not native desktop production integration.

## Codex validation
On the assigned branch, inspect AGENTS.md, STATUS.md, pinned planning specification and dependency policy. Confirm baseline with all agents and inspect migration-number conflicts before integration. Run existing approved toolchain only:
```sh
cargo check --workspace --locked
cargo test --workspace --locked
cargo check --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --locked
cargo test --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --locked
```
If dependencies or lockfiles are unavailable, report blocker rather than installing or changing dependencies without approval. Review formatting, exhaustive StoreError matches, fixture recovery and schema checks. Record exact tested revision and results. Verify frozen UI and no production DB changes. No merge or promotion without owner authorization.

## Outstanding limitations
No compilation or tests executed by Agent 2. Existing v6 databases are rejected rather than upgraded; fresh disposable v7 fixtures only. Real filesystem aliases, symlinks, repository identity and authenticated authorization remain unresolved. Cross-agent baseline agreement and pinned specification verification outstanding. Native desktop binding and actual acquisition are outside scope. No production database, live network execution, new dependencies, UI changes or unattended execution authorized.

## Second-pass audit and peer reconciliation
Source checkpoint: 473dfdcd6ce33a7e7088df86664512d8638ed97b. Subsequent hardening includes fail-closed unexpected registration errors, persisted timestamp/revision validation, exact-ID active lookup and isolation regression coverage. Tests remain unexecuted.

Reviewed handoffs from Agents 1, 3, 4, 7 and 8; each names the same baseline as Agent 2. This confirms matching documented pins, not merge compatibility or formal agreement.

- Agent 1/8: proposed projects/<numeric-id>/repository layout conflicts with allocation at registration. Recommend controller-owned durable ID reservation before acquisition, verified promotion, then atomic registration using that reserved ID. Reconcile abandoned reservations and uncertain effects; never reuse an ID with unresolved storage. Do not implement independently before shared contract approval.
- Agent 3: pagination alone is not an ordered registry snapshot. Define controller-owned registry generation and consistent bounded snapshot semantics; distinguish unavailable from empty, reject stale refreshes.
- Agent 4: exact-ID metadata is descriptive only. Resolve verified handle independently, bind active lease and revision, revoke on switch/Stop.
- Agent 7: status enum is descriptive; no persistent synchronization mutation API yet. Agree on exact-revision compare-and-set and reconciliation before adding writes.
- Agent 8: registration remains synthetic; real approval, verified portable root and repository identity are prerequisites. No live registration or filesystem authority from metadata.
- Agent 9: integrate on authorized separate branch, reconcile overlapping controller edits and migration numbers, validate exact combined revision. No protected branch merges.

These are proposals and blockers, not implemented capabilities. Preserve frozen UI and existing dependency policy.
