# Agent 08 — Repository security

## Batch 1: baseline static review
Baseline: `5a5c7ae094d54b8b94d9296aa7f11787adbe3788` (dev). Proposed common baseline; other agents have not confirmed. Planning pin: `b3adfbd7f1d299b759d25f5402f6604f1128d54c`. Reviewed AGENTS, STATUS, phase-1, pinned architecture/final-planning-specification.md and security/acceptance-criteria.md, and relevant source interfaces. Static review only; no new runtime evidence.

| Existing boundary | Finding |
|---|---|
| core authorization.rs | MockRole, ProjectLease, exact expiring request approval; not authenticated production authority |
| core stop_gate.rs / controller stop_store.rs | Persistent generation/latch and restart checks; storage failure blocks work |
| application_controller.rs | Fixture owner/lead checks, active project selection, repository handle and read dispatch; no production authorization |
| repository_reader.rs / tool_proposal.rs | Descriptor-relative bounded read/list and typed proposals; parser is not authorization |
| supervised/isolation.rs and state.rs | Candidate preflight, stage cancellation and resource supervision; target host and live inference acceptance outstanding |
| supervised/repository.rs | Disposable generated Git only, sealed candidate evidence; not arbitrary repository execution |
| private_probe/owned_child.rs | Owned child cancel/reap; not proof of universal descendant cleanup |

## Proposed integration contract (not implemented)
Use existing central controller, not a second authority. Trusted transport establishes caller identity; model input never supplies trusted role or approval. Request binds protocol version, request ID, operation, project identity, lease generation, stop generation, typed parameters, expiry and budget. Controller independently resolves root handle and required capabilities; reject unknown, stale, duplicate, malformed, unauthorized or unverified requests. Recheck before effects and result publication; quarantine stale results. No raw shell, arbitrary paths, credentials or general network capability. Keep all managed files in verified portable root. Fail closed on missing isolation, storage loss, uncertain effects or stop. No live adapters or production DB activation.

- Agent 1: acquisition through disabled-by-default controlled adapter, bounded isolated staging; no model credentials.
- Agent 2: controller-owned project identity and verified storage handle; no raw model database access.
- Agent 3: UI consumes controller data, grants no authority.
- Agent 4: active project lease, trusted session and invalidation on switch/stop.
- Agent 5: typed bounded read-only exploration, descriptor-relative access; no implicit Git execution.
- Agent 6: project/revision-scoped index and bounded retrieval; untrusted summaries cannot change policy.
- Agent 7: exact authorized Git/network operations, candidate identity and effect reconciliation; live execution disabled.
- Agent 9: integration verifies deny paths, stale results, storage loss, cancellation and protected state.

## Status
Batch 1 static inventory complete; coordination confirmation outstanding. No functional code, compilation or new tests in this batch. Prior fixture validation does not establish production security. Next: Batch 2 shared permission and capability types, align with other agents before integration. No merges, UI changes, dependencies, host changes or spending.

## Batch 2 — candidate permission interface
Implemented and exported `lardos_core::repository_permissions` in commits cc4fdc684dc3524e8dc34786777e2721a1d6759b and c12b7f0d7ca8c1e2bc7c8c1464a08190853ca1fa. Public types: RepositoryOperation, Capability, Evidence, Disposition, Requirements, CapabilityEvidence, PreflightDenial. Use operation.requirements() for classification and candidate_preflight(mode, operation, &evidence) for preliminary policy checks only. Default evidence is Unknown. All nonoperational modes, unknown operations and network/protected operations deny; registration and candidate writes require exact approval and remain denied by this preflight. Index read/write separate. Evidence must originate from trusted controller, never model input. No dispatch permit is returned. Batch 3 must bind authenticated identity, active lease, stop generation, request ID, expiry, exact typed parameters, approval and replay checks to actual controller dispatch. No live operations enabled. Four unit tests authored; not compiled or run in this environment (Rust compiler unavailable). Static implementation complete; cross-agent agreement and build validation outstanding. No new dependencies or UI changes.

## Batch 3 — synthetic controller integration
Commit b6cf199dc59bb23b937ab5432150b1f3ad5e746d adds repository_preflight to existing synchronous fixture read methods and new admit_fixture_repository_request / execute_fixture_repository_request methods. One pending exact parsed request, controller-generated monotonically increasing ID, active lease, acknowledged stop generation and 30-second expiry. Ticket consumed before read, rechecked after read; clear pending on stop, restart, fail-closed, project switch and root replacement. Synthetic evidence only; no production identity or verified portable root implied. Existing direct read and handle APIs remain for compatibility and are not replay-protected; callers must migrate to ticketed dispatch, and unlocked handle users require separate revalidation. Tickets are instance-local and not transport credentials. Registration/write approval remains denied, not implemented. Added fixture regression test for replay, wrong role, busy, root replacement and stop. No compilation/runtime validation performed. Batch 3 candidate implementation complete for synchronous read path; production auth, exact approval integration and migration remain open. Next Batch 4 filesystem/storage containment. No UI/dependency/host changes or merges.

## Batch 4 — filesystem/storage candidate
Commits ac8b787dbd5789261f153f6a465aece7ba89d47b and 301fa768519dec1684c17782020358613e02e0ea. Reuse storage_probe mount identity from Linux fdinfo to deny cross-mount descriptor traversal even when device IDs match. Repository reader checks mount for each opened component and file metadata before/after bounded reads; this is not an immutable snapshot guarantee. Added VerifiedStorageRoot::open_project_repository(project: u64), fixed proposed layout projects/<numeric-id>/repository, descriptor-relative no-follow directory opens, owner/private-root checks, same mount/device and root revalidation. Layout requires agreement with Agents 1/2. Primitive is not wired into production or fixture controller registration; existing fixture root selection remains synthetic. Directory listing names are not verified handles; concurrent renames, same-user mutation and process isolation remain separate concerns. No claim of credential filtering inside repository contents or complete host confinement. No compile or runtime validation. Next Batch 5 controlled network/Git candidate policy; live execution remains disabled. No dependencies, UI changes, spending or merges.
