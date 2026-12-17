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

## Batch 5 — remote Git intent policy
Added repository_remote.rs and exported module in commits 6775a3699c151794459f64c07355fbf512b2b392 and a01934684a63c6c9a8866f99bb9210fcf967ff65. Typed Acquire/Fetch/PushCandidate intent; fixed GitHub HTTPS origin, conservative ASCII target validation, optional SHA-1 revision, candidate push requires exact revision and lardos/candidate/<suffix> namespace. Context checks operational mode, active lease, stop generation, expiry, replay watermark, verified storage/isolation/adapter/no-additional-cost evidence and exact owner approval. Even fully matching intent returns LiveDisabled. No adapter, credential handling, approval consumption, durable replay or network dispatch implemented. Remote identity and redirects require independent verification before future activation. Branch namespace and SHA-1-only format are proposed defaults pending Agents 1/7 agreement. Regression test authored, not compiled/run. Candidate policy implementation complete; actual remote authorization and integration remain blocked. Next Batch 6 resource budgets and cancellation.

## Batch 6 — resource accounting candidate
Added repository_budget.rs (94669a72975848fdba4d4ea5793da93bfcc002a6), exported in b207abe46b13d543674b201c27d471eca3afb372. RepositoryJob tracks monotonic deadline, cumulative input/output/entry budgets, terminal cancellation on exhaustion, and explicit pending-child cleanup gate. Ticketed synchronous read dispatch now charges path bytes before read and result bytes/entries before publication; defaults 64 KiB each, 256 entries, remaining ticket lifetime. Existing reader limits remain. No interruption of blocking filesystem calls; no OS resource enforcement or descendant cleanup proof added. Existing OwnedChild only reaps direct child; supervised isolation still needs bounded cleanup and independent descendant evidence. Do not use confirm_cleanup without verified controller evidence. Two unit tests authored, uncompiled/unrun. Candidate accounting implemented; full Batch 6 process cleanup and async cancellation remain open. No UI/dependency/host changes or merges.

### Batch 6 follow-up
14289ff8d5bb3561f4c149b25989319dad3e87be adds cooperative check callbacks at directory traversal, enumeration, and 4 KiB read boundaries; bc70196bea3a69925f399263c1cbc4f0311e6c83 wires the ticketed controller deadline to those checkpoints. Existing reader entry points remain compatible. This does not interrupt blocked syscalls or provide an independent asynchronous Stop channel. Reviewed supervised/isolation.rs: error cleanup currently calls child.kill then blocking wait; replacing with a timeout that drops the child would lose ownership, so left unchanged pending controller-owned retained cleanup state and independent descendant evidence. Batch 6 remains partial; no runtime validation or compilation. No live process dispatch enabled. Next implement retained cleanup ownership with Agent 9 coordination, then Batch 7.

### Batch 6 retained launcher cleanup
Commit f9b96b125a3be849376ed4764508cb464b490e3f replaces blocking wait in supervised isolation Stage::run with a two-second bounded direct-child cancellation/reap loop. Process-local mutex retains actual Child on timeout/error, rejects concurrent launch and subsequent launch while retained, and denies on poison. No automatic retry or reset. This is intentionally a fixture-only quarantine; no durable recovery, controller-wide incident latch, independent descendant evidence, or reconciliation interface yet. Controller loss and asynchronous Stop during blocked filesystem calls remain unverified. No compilation or runtime tests performed. Batch 6 candidate cleanup path implemented; Batch 7 must connect quarantine/recovery semantics, and Batch 8 must validate. No new dependencies, UI changes, live execution or merges.

## Batch 7 — persistent incident integration
Commits 1fa360ce312b2675fe1b5b3e428023345f8474e6 and fa8b50837312203a8497575c1fd67410481cf798 expose retained launcher state as fail-closed evidence and route unresolved cleanup to existing Controller::incident before worker retirement or reset. Existing incident path cancels active work, sets application incident stop and appends journal event; journal failure invokes lockdown. Existing durable Start and replay of Running/Verifying or draining Stopped records protects interrupted fixture sessions. No new recovery override, no automatic retries, no raw process data in journal. Conservative process-global contention can trigger incident across fixture engines; intentional pending ownership redesign. Durable journal is synthetic only, not production storage acceptance; independent descendant proof and explicit reconciliation still missing. Compilation/runtime validation pending. Batch 7 candidate integration implemented; Batch 8 review/test/handoff next. No UI, dependency, host or live execution changes.

## Batch 8 — review and integration handoff
Static review confirmed MockRole::Worker, ProjectLease equality/copy, MockPolicy::default/activate, fixture helper and controller error names. Corrected subsecond ticket deadline rounding (7a60c2c739f7a293e28f60808f10d7d467bbba23); added cooperative cancellation regression (b61e18dbf8d5597369440a6871aa13960c8b716f). No compile/test results claimed.
### Codex integration order
1. Pin baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 and coordinate feature branch revisions. Review diffs and resolve shared controller/lib conflicts without replacing other agents' work.
2. On authorized candidate integration branch, run cargo fmt --all -- --check, cargo check --workspace --all-targets, cargo test --workspace --locked. Fix compiler/test failures before acceptance. Run existing approved validation workflows; record exact commit and results.
3. Integrate registered project IDs and verified storage roots with Agents 1/2/4; migrate all direct/duplicated handle paths to controller-owned scoped requests. Confirm proposed layout and candidate branch namespace with agents.
4. Test stale tickets, replay, role mismatch, root replacement, symlink/hardlink, same-device bind mounts (only approved disposable environment), cancellation, resource exhaustion, journal failure, retained child cleanup, restart denial and late results. Verify frozen UI unchanged.
5. Require independent real identity, durable approval consumption, remote identity/transport, no-cost evidence, descendant cleanup and target host isolation before any live activation. Keep remote operations disabled, production database inactive, no host changes or merges to protected branches.
### Status
All eight batches have candidate work or review artifacts; Batch 8 validation incomplete. This branch is NOT verified merge-ready. No full line-by-line audit or runtime acceptance claimed. Remaining limitations from previous batches are binding. No spending, dependency additions or UI changes.

### Extended Batch 8 review
Reviewed storage mount helper and inert remote intent source. Connected existing supervised job AtomicBool to cooperative repository read checkpoints, preserving pre/post controller authority checks. This closes a cancellation integration gap in the supervised fixture path only; synchronous ticketed API and blocked syscalls still lack independent interruption. No live inference enabled. Compilation and tests remain pending.

### Binding epoch regression review
Commits 5cbecd33e6d0d2c0f40592a0a0fc475694c3c23a and 1b4a5f936c0cf33ed2d866ae74e0225a4d9190db bind unlocked supervised read results to lease and monotonic epoch in addition to device/inode. Epoch shares request sequence, so unrelated admissions may conservatively invalidate a read. Added regression assertions for same-directory rebind, same-project reselection, handle revocation and stale ticket rejection. Tests authored only, not run. No production authorization or live execution enabled.

### Directory enumeration containment
Commit 77e7bf689cffa78631ef0a49a4b4beb993a00421 inspects listed entries using Linux O_PATH|O_NOFOLLOW descriptor-relative open, checks owner/device/mount and rejects hardlinked files and nonregular/nondirectory entries. Added hardlink listing regression assertion. Listing remains a nonauthoritative snapshot; each subsequent read must independently validate. O_PATH support in approved nix configuration and tests require compilation. No credential classification or complete concurrent rename confinement claimed.

### Protected filename review
Commit 557ad4a4938f617df86a10a023cbf261b634c7ba adds a conservative case-insensitive fixture filename filter for common credential/key names and extensions, applied to reads, traversal and enumeration. Synthetic placeholder regression checks authored. This is not content classification, credential isolation or authorization; ordinary source may contain secrets, and legitimate key fixtures may be excluded. No external disclosure or live providers enabled. Compile and tests pending.

### Resource and remote intent review
Commits 1469c2228e4c9db1279713e199f4d1db848d9f and a6b5567fc2422beed6c7b21caca43f054de314a2 add cumulative budget boundary tests and enforce listing output limits before accumulation. Remote intent regression coverage now checks replay watermark, changed stop generation and malformed target names. Remote policy still always denies live execution; watermark is caller-supplied synthetic evidence, not durable approval consumption. Tests not executed. No network adapter added.

### Incident recovery review
Reviewed state transition guards: Incident cannot select, reset, start or accept; interrupted running/draining sessions already enter incident on reopen. Added synthetic regression covering active cancellation, late worker failure, reset/select denial and persistence across reopen. No new recovery override or runtime verification. Process-global cleanup ownership remains provisional; no descendant proof.

### Final compatibility correction
Distinguished normal launcher mutex contention from actual failed cleanup using a process-local atomic failure latch and mutex poison detection. Launch serialization and retained Child remain unchanged; no reset of the failure latch is provided. This avoids unrelated fixture completion/reset being classified as an incident merely because another launcher is running. Actual cleanup failure still conservatively affects all fixture engines. Compilation and runtime tests pending.

## Consolidated integration acceptance checklist
- [ ] Confirm common baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 with agents 1–7 and 9; review conflicting edits before integration.
- [ ] Agent 1/7: reconcile typed remote intents, candidate branch namespace and exact approvals; keep all live adapters disabled.
- [ ] Agent 2/3/4: reconcile registered project IDs, verified portable roots and lease/binding epoch; UI metadata grants no authority.
- [ ] Agent 5/6: reconcile typed read/search/index requests, bounded retrieval and protected names; no raw database or unrestricted filesystem access.
- [ ] Agent 9: verify actual source call sites and signatures, including supervised snapshot return types, reader filters, O_PATH support, ticket tests and cleanup latch.
- [ ] On an authorized integration checkout run cargo fmt --all -- --check, cargo check --workspace --locked and cargo test --workspace --locked using the approved toolchain. Record exact revision, environment and results; fix failures before acceptance.
- [ ] Verify stale tickets, same-root rebind, project reselection, stop/reopen, malformed targets, budget exhaustion, hardlinks, symlinks, mount boundaries, late results and incident recovery.
- [ ] Confirm no UI/dependency changes, no live adapters, no production DB activation, and no merge to protected branches without owner approval.
- [ ] Independently validate real authorization, durable approval consumption, host isolation and descendant cleanup before any future live activation.
Status: candidate code and handoff present; compilation, execution and cross-agent compatibility not verified. Do not treat this checklist as evidence of passing tests.
