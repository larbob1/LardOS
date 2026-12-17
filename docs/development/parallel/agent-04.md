# Agent 04: Active project and AI connection

## Batch 1: inspection complete
Pinned development baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788.
Verified common merge base with feature/project-ui, feature/repo-security and feature/repo-acquisition. Registration and exploration branches were not present at inspection; their agreement remains pending.
Canonical planning revision: b3adfbd7f1d299b759d25f5402f6604f1128d54c. Reviewed AGENTS.md, STATUS.md, Phase 1 specification, final planning specification, backlog and mandatory security acceptance criteria.

## Existing path
- Desktop main.rs: /repo selects a user-provided directory; foreground chat calls supervision::repository_chat and local_model::generate_cancellable. Projects tiles are static at baseline.
- Desktop supervision.rs: Session tracks repository_chat fixture ID; selection, stage refresh and Stop govern its availability. Chat checks cancellation around generation and reads.
- Controller supervised/ipc.rs: Supervisor exposes bounded private-channel requests, fixture repository binding/read and Stop. Dispatch rejects unknown/stale/unauthorized operations. Existing channel tests cover Stop revocation and malformed frames.
- Controller application_controller.rs: active project and repository File handle are controller-owned; selection revokes previous handle; fixture read checks project and scope. Do not assume this is already wired to the supervised foreground path.
- repository_reader.rs: bounded handle-relative read/list; rejects traversal and symlinks; caller must authorize and control lifetime.
- core authorization.rs: synthetic ProjectLease and MockPolicy invalidate old generations; not authenticated production authorization.
- supervised/state.rs and supervised/repository.rs: fixture workflow, not registered repository identity.
- local_model.rs: client cancellation exists; server-side cancellation and isolation remain unverified.

## Integration direction for batch 2 (proposed, not implemented)
Reuse existing UI and foreground chat. Agent 2 supplies stable registered identity and controller-resolved handle metadata; Agent 3 sends selected identity, not arbitrary path. Controller owns active lease, revision and permitted tool scope; model receives descriptive context only. Agent 5 consumes scoped read requests; Agent 8 supplies independent authorization and resource enforcement. Bind requests and replies to activation generation, reject stale results including same-project reactivation, revoke on switch/Stop, and fail closed on missing authorization or storage. No production activation through fixture roles. Keep manual fixture path separate.

## Evidence and limitations
Source inspection only; no new compilation or runtime tests. STATUS records previous candidate validation, not evidence for this branch. No UI, dependency, storage or functional source changes in batch 1. No live providers, unattended execution, merges or host modifications.
Next: batch 2, define candidate typed context interface and focused synthetic tests, coordinating shared contracts before integration.

## Batch 2: candidate interface implemented
Added core project_context module, using existing synthetic ProjectLease identity and equality (including session and activation generation). Context validates bounded descriptive branch metadata and full hexadecimal revision, supports detached HEAD, and scopes read/list operations. Exact context comparison rejects changed revision, permissions or lease. No handles or paths in context. Branch validation is descriptive, not full Git ref validation. Tests authored for scope, same-project reactivation, cross-project switching, invalid metadata and revision changes. No compilation or runtime validation performed in this session. Context is not an authorization grant; controller must check current lease and independent policy before dispatch and result delivery. Registration identity mapping and security contract remain pending coordination. Next: batch 3 controller integration.

## Batch 3: partial integration
ApplicationController now binds a controller-supplied directory File and descriptive ProjectContext to its active synthetic project lease. Owner-only binding checks readiness and project identity; lead-only snapshot checks scope. Context binding cannot replace an existing handle within one activation; legacy binding cannot overwrite a context-bound handle. Existing switch, stop, restart and fail-closed paths clear context alongside handle. Added synthetic test for role denial, duplicate binding, reactivation and Stop. No compilation or tests executed. Agent 2 feature/local-projects was absent at inspection, so persistent registration resolution and verification of actual Git metadata remain blocked; caller-supplied fixture metadata is not evidence of repository identity. Existing foreground supervisor path is not connected yet. Existing fixture read APIs are unchanged; scoped request enforcement is batch 5. No production authorization, live execution or UI changes. Next: coordinate registration contract, then connect foreground model context in batch 4 without activating live capabilities.

## Batch 4: partial model context integration
Added ProjectContext::model_description and ApplicationController::fixture_project_prompt. Prompt includes bounded task, descriptive identity, branch, revision and read tool flags; no lease or filesystem handle is rendered. Extended fixture test for prompt contents, owner denial and oversized input. No inference starts. Existing desktop Supervisor IPC does not yet carry registered context; do not attach a context to an unrelated fixture job or claim end-to-end connection. Agent 2 branch remains absent. Next: coordinate registration and supervised transport, implement scoped request dispatch and result revalidation. Compilation and tests pending.

## Batch 5: scoped fixture dispatch implemented
Added read_fixture_context_request: trusted caller retains issued context, controller checks active project and lead role, parses bounded proposal, permits read/list only, compares exact context before and after synchronous handle-relative read. Legacy read, typed read and handle duplication reject context-bound repositories to prevent bypass. Extended fixture test for successful read, stale generation, owner denial, legacy bypass and command rejection. No new compilation or runtime tests. Existing supervisor IPC still needs context-aware dispatch; production registration and authorization remain blocked. Synchronous borrow is not proof of cancellation during I/O. Next: switching and late-result invalidation.

## Batch 6: candidate late-result validation
Added validate_fixture_context and finish_fixture_project_chat. Exact active context must match trusted issued snapshot; lead role/readiness checked, response bounded to 64 KiB. Extended tests for same-project reactivation, cross-project switch, Stop and oversized response. Existing selection clears old handle/context and rotates lease. Actual foreground cancellation/drain and serialized UI delivery remain unconnected; validation alone cannot prevent a race after returning text. No compilation or tests run. Next batch: cancellation and recovery candidate integration; registration and supervisor dependencies remain open.

## Batch 7: candidate cancellation signal
Added activation-scoped Arc<AtomicBool> cancellation signal compatible with existing foreground client. Revocation on switch, Stop, restart, fail-closed and controller drop sets signal before discarding context. New binding allocates fresh signal; cancelled context lookup denies access. Trusted caller only; mutable atomic is cooperative, not an independent security boundary. Extended synthetic test assertions for switch and Stop signal. No compilation or runtime tests. Actual supervisor transport, worker drain, server-side cancellation, process isolation and registration integration remain pending. Review Drop compatibility with any field moves during batch 8. No UI changes or live execution.
