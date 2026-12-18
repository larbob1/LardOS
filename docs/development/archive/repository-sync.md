# Historical repository synchronization handoff

Archived for provenance only. Former assignments and next steps are not active instructions.

# Agent 07 — Repository synchronization

## Batch 1: static infrastructure inspection
Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 (dev, verified before branch creation).
Branch: feature/repo-sync. Cross-agent baseline agreement remains unverified; compare endpoint rejected requests. Do not rebase or merge independently.

Reviewed current AGENTS.md, STATUS.md, phase-1 development guidance, relevant sections of pinned planning specification, backlog and security acceptance criteria (planning revision b3adfbd7f1d299b759d25f5402f6604f1128d54c), and controller/Git infrastructure.

## Findings
- supervised/repository.rs: generated disposable SHA-256 Git fixtures, fixed Git binary, cleared environment, network protocols disabled, manifest verification, cancellation and timeout. Not a general repository executor. Preserve restrictions.
- supervised/mod.rs and journal.rs: controller-owned operation lifecycle, durable intent, root checks, headroom, cancellation and recovery. Reuse policy concepts; do not introduce an independent authority.
- application_controller.rs: project selection, scoped repository handles, simulated roles and stop/recovery. Real project authority is not yet established.
- application_store.rs: existing project and memory persistence; no independent synchronization database.
- private_probe/owned_child.rs: direct-child ownership and bounded reap; not evidence of descendant containment.
- Existing SHA-256 fixture parser is insufficient for GitHub SHA-1 repositories. Candidate interfaces must distinguish object formats.

## Proposed integration boundaries (not implemented)
Agent 1 supplies controller-owned repository handle and approved Git execution boundary. Agent 2 supplies stable project/repository identity and revision metadata. Agent 6 supplies revision-keyed invalidation. Agent 8 supplies independently enforced authorization, resource, network and cancellation boundaries. Confirm shared signatures before integration.

Fetch and local revision updates are separate operations. Fetch must not modify worktree, index, local branches or HEAD; use explicitly scoped remote metadata/ref handling, no implicit pruning or arbitrary refspecs. Local update requires distinct exact-revision approval and fresh worktree/lease checks. No automatic push, merge, force-update, discard or protected branch modification. Dirty or divergent state blocks update. Unknown outcomes require reconciliation before retry. No raw model-supplied command, URL or filesystem authority.

## Status
Batch 1 static inspection complete; shared baseline agreement pending. No functional code, compilation or runtime validation yet. Live network remains disabled; no production database, UI changes, new dependencies or host modifications. No merges.
Next: Batch 2 typed synchronization request/status contracts, fixture-only and fail-closed. Batches 3–8 pending.

## Batch 2: candidate interfaces
Implemented repository_sync.rs and exported it from lib.rs. Typed scope, operation ID, expiry, protocol version, separate fetch and local update, SHA-1/SHA-256 revisions, conservative branch parser, status/error/effect reports, structural validation and unconditional live denial. Unit tests authored for parsing and denial. No authorization is granted by these types; trusted controller must supply scope and clock, bind exact approvals and prevent replay. Numeric IDs and branch subset are provisional pending Agents 1/2/8 integration. No network or storage effects. Compilation, formatting and tests not run; Codex validation pending. Batch 2 implementation complete, validation pending. Next Batch 3: controller-managed fixture fetch boundary.

## Batch 3: controller-managed synthetic fetch
Added bounded in-memory remote snapshot and fetch state, duplicate/ref format validation, remote ID and replay checks. ApplicationController owns the fixture, requires synthetic owner configuration and active lead fetch, uses controller clock and a monotonically increasing session-local synchronization generation. Stop, fail-closed, project switch and repository rebinding clear the fixture. Fetched metadata is readable only within matching scope. No Git process, actual object transfer, network, persistence or worktree mutation. This is a mock adapter, not a working live fetch; actual Git transport and durable intent/reconciliation remain blocked on shared security/acquisition interfaces. Generation is provisional and not a durable lease across restart. Compilation and runtime tests not run. Batch 3 synthetic implementation committed; live implementation and validation pending. Next Batch 4 remote revision detection.

## Batch 4: branch/revision detection (synthetic)
Implemented bounded deterministic comparison of complete local and fetched remote ref snapshots, distinguishing unchanged, remote-only, local-only and changed with unknown ancestry. Reject duplicate branches, mixed object formats and invalid revisions; require successful fetch before scoped controller comparison. Local input is synthetic and informational, not trusted update evidence. No ahead/behind/diverged claims without actual ancestry evidence. Real Git ref enumeration and ancestry remain blocked on acquisition/security integration; no compilation or runtime validation performed. Next Batch 5: separately authorized synthetic local revision update, fail closed on missing ancestry evidence.

## Batch 5: synthetic local revision update
Controller-owned synthetic local revision and dirty state; owner seeds mock fast-forward evidence and separately approves exact request; lead executes only matching unexpired request, fetched target and expected local revision. One-use approval and request replay checks; fetch or local reseeding invalidates approval. Only feature/ branches permitted in fixture; actual protected branch policy pending. No checkout, real ancestry verification, Git write or durable effects. Mock ancestry is owner-supplied fixture evidence only. Compilation and tests not run. Next Batch 6: interrupted operations and conflict/reconciliation handling.

## Batch 6: synthetic interruption and reconciliation
Added explicit uncertain-outcome latch for admitted mock update, consumes approval and replay ID, blocks fetch/update/reseed/comparison and controller project switching or fixture replacement while uncertain. Owner-only reconciliation accepts exact old or target revision on clean synthetic branch; clears fetched metadata and requires fresh fetch, never retries automatically. Stop still revokes and discards in-memory fixture; uncertainty is NOT durable across Stop/restart. No real process interruption, conflict inspection or Git recovery; durable journal and independent observations required before live use. Compilation/tests pending. Next Batch 7: metadata/index invalidation candidate interfaces.

## Batch 7: candidate knowledge invalidation
Added KnowledgeState with exact local revision, scope, checked generation, usability and remote freshness. Local reseed, update, interruption and reconciliation rotate generation; dirty/uncertain state is unusable. Controller exposes scoped polling; missing scope must invalidate consumers. Fetch alone does not change local revision generation. Agent 6 handoff at 8533f12313f02f341faf48242ef03a6b71f2cc20 confirms same stated baseline and revision-keyed invalidation intent, but API agreement remains pending; Agent 2 handoff path returned 404. No cross-branch edits. Polling is provisional, session-local and not atomic with index publication; no persistent metadata or actual index integration. Production needs durable identity, transactional invalidation, old/new revision notification and cancellation before publication. Compilation/tests pending. Next Batch 8: review, tests and Codex handoff.

## Batch 8: review and Codex handoff
Fixed raw snapshot getters exposing uncertain or never-fetched metadata; controller propagates denial. Added three lifecycle regression tests (exact approval/replay/invalidation, interruption/reconciliation, dirty/unknown ancestry), in addition to two existing contract tests. Rust compiler, Cargo and rustfmt unavailable in current runtime; no test execution or compile claim. Static review is partial, not security acceptance.

### Integration checklist for Codex
- Review feature/repo-sync against pinned dev baseline; coordinate shared controller edits with Agents 1–8 before any integration. No merge authorized by this document.
- Run cargo fmt --all -- --check, cargo check --workspace --locked, cargo test --workspace --locked from the workspace root, then project-specific fixture tests; fix failures on candidate branch. Review formatting before applying changes.
- Add controller integration tests for role denial, project switch, Stop, expiry, stale scope and interrupted recovery. Session-local IDs can repeat across restart; replace with durable controller lease/identity before live use.
- Replace synthetic snapshots with approved Git transport and independently verified refs/ancestry. No arbitrary model commands, URLs or refspecs. Enforce exact approved remote and bounded execution, cancellation and descendant containment.
- Persist operation intent and uncertain outcome before effects; preserve recovery requirement across Stop/restart. Verify worktree/index/HEAD and protected refs, dirty/conflict state and exact fast-forward evidence before any real update.
- Integrate Agent 2 metadata and Agent 6 revision index atomically with cancellation and stale publication rejection; current polling token is not sufficient. Agent 8 independent authorization remains mandatory.
- Validate actual network and local update on approved disposable repositories only after explicit authorization. No production activation or promotion until independent security acceptance and owner approval.

Candidate coding batches 1–8 addressed; final validation incomplete and live synchronization NOT operational. No new dependencies, UI changes or merges.

## Follow-up integration review
Inspected current handoffs for Agents 1, 2, 4, 6 and 8. All state baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788; ancestry not independently verified. Agent 1 supplies normalized remote identity and acquisition observations, not authority. Agent 2 uses positive i64 project IDs and full hexadecimal revision with optional branch; replace provisional numeric repository ID with shared verified identity. Agent 4 activation lease must supersede independent sync generation for authority. Agent 6 inventory uses composite project/repository/revision keys and transactional ready marker; integrate invalidation and publication under controller serialization, not polling alone. Agent 8 ticket admission, budgets, Stop and incident journal must govern actual sync. Shared application_controller.rs edits require manual integration. No agreed concrete API or live execution yet. Next inspect concrete type definitions and propose adapter contracts; no other branch modifications or merges.

## Follow-up adapter and activation lease
Commit f058379 adds checked positive i64 project ID and canonical revision conversion, with two unexecuted tests. Commit 8853938 binds fixture synchronization to the existing controller ProjectLease, checks equality at synchronization entry points and clears binding with fixture revocation. Generation remains correlation only. This is synthetic lease binding, not Agent 4 branch integration or Agent 8 independent ticket admission. Compile and lifecycle tests pending. Next reconcile ticket admission and remote identity contracts; live operations remain disabled.

## Remote security compatibility review
Inspected Agent 8 core repository_remote.rs at f9f312a6e3a2a0a4b1259e2b96689f5c7e64121b. RemoteIntent carries exact lease, stop generation, request ID, owner/repository, operation and expiry. Fetch requires no candidate branch; use revision None for full remote discovery. RemoteContext requires verified storage, isolation, adapter, no-cost evidence and exact owner approval; check_remote_intent always denies live dispatch. Do not duplicate or bypass it. Agent 1 canonical URL includes .git, Agent 2 omits it; normalize via shared RepositoryIdentity after integration, not raw string equality. Agent 8 currently rejects repository names ending .git and requires alphanumeric initial component, unlike Agent 1; revision validation is SHA-1 only. Resolve intersection and canonical naming centrally before accepting any live request. Proposed adapter: controller resolves numeric fixture remote ID to registered normalized identity, supplies active lease and stop generation, maps request ID/expiry, constructs Fetch intent with no candidate branch or revision, independently checks exact approval. Local update is a separate storage authorization operation, never PushCandidate. No concrete adapter compiled because peer modules are absent from this branch; no functional changes this review. No merges or live operations.

## Recovery follow-up checkpoint
Lifecycle hardening commits d0c5f44, 31a5b02, 3726d05, f8babf1 and dc54894 introduce stricter fixture metadata, retained in-memory uncertainty, stopped reconciliation, regression assertions and RecoveryRecord. None compiled or executed. Agent 2 tip 473dfdcd6ce33a7e7088df86664512d8638ed97b contains migration 0007_local_projects.sql. Reserve proposed migration 0008 for synchronization recovery only after shared integration approval. Existing schema verification requires coordinated version and schema updates. Persist intent before effects, reject replacement of unresolved records, restore without granting authority, resolve only against exact independently verified observations. Do not claim durable recovery until storage and restart integration are tested. No live operations.
