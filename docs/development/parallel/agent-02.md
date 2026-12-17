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
