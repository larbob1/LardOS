# Historical repository acquisition handoff

Archived for provenance only. Former agent assignments and next steps below are obsolete and are not active instructions. Original branch tip: 4042e040f019fd4ac91d3486c7adba2da621ae7a.

# Agent 01: Repository acquisition

Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 (proposed shared baseline; peer agreement pending).
Branch: feature/repo-acquisition.

Batch 1: architecture planning complete.
Batch 2: candidate typed URL and branch validation implemented, tests authored, compilation and execution pending.
Batch 3: inert clone argument construction and synthetic controller readiness integration implemented; live process adapter deliberately absent pending independent authorization and isolation. Batch 4: synthetic portable path reservations and duplicate detection implemented. Batch 5: synthetic exact one-use owner approval required for reservation; expiry and revocation implemented. Batch 6: synthetic reservation lifecycle and terminal events implemented; actual progress, timeout clock, process cancellation and durable recovery pending. Batch 7: typed model proposal and synthetic controller review interface implemented. Actual model parser/dispatch integration blocked: tool_proposal.rs absent at pinned baseline. Batch 8: source review and portable-name hardening complete; compilation and integration validation pending.

The acquisition module is pure validation, not authorization. No network, process, filesystem or database operations. No dependencies added.
Conservative HTTPS GitHub-only input; case-normalized identity, optional branch, no user-controlled destination. Unsupported URL/ref forms fail closed. Repository existence is not verified.

Agent 2 interface proposal: canonical URL and normalized owner/repository from RepositoryIdentity; controller supplies approved local path, resolved branch, exact revision and acquisition status only after successful authorized acquisition. Agent 8 must independently authorize network and storage. Agent 9 validates end-to-end. No live clone or registration is enabled.

Codex validation: cargo fmt --check; cargo test -p lardos-core acquisition; cargo test --workspace (confirm package names against manifests). Review integration and Git ref restrictions before enabling execution. No protected branch promotion.

Clone plan uses full history, no checkout or submodule recursion, HTTPS-only protocol policy, no redirects, empty credential helper and fixed staging-relative destination. Before live execution, require trusted Git binary, sanitized environment/config, verified staging directory, independent authorization, resource limits and process cleanup. Mock readiness is not permission. Checkout and LFS materialization remain separate gated work. Tests authored, not executed.

Batch 4 uses normalized identity, one in-memory reservation, fixed relative staging and destination paths, and Stop/storage-fault invalidation. Existing inventory is a fixture, not authoritative registration. Real filesystem creation, symlink-safe confinement, durable reservation IDs across restarts, Windows reserved names, and atomic promotion remain blocked on storage/security integration. No filesystem writes or live execution. Tests authored, not run.

Batch 5 approval is bound to the exact normalized request and branch, consumed before reservation (including failed reservation), invalidated on Stop, storage fault and project revoke. Roles and clock remain fixtures; production authenticated authority, durable replay prevention, active-project binding and Agent 8 enforcement are pending. No live execution. Tests authored, not run.

Batch 6 exposes controller status and owner-only synthetic terminal events; rejects stale reservation events within one controller instance. Stop and storage failure mark active reservations interrupted. No actual process, timer, progress measurement, or persistent recovery exists. Tests authored, not executed.

Batch 7 deliberately adds no competing wire protocol. Integrator must locate the current model parser on the agreed integration baseline and route a strict acquisition proposal to review only. No model-supplied role, approval, destination or executable. Tests authored, not run.

## Integration handoff

Candidate only; do not merge to protected branches. Review the baseline mismatch first: the pinned commit lacks the expected model parser. Reconcile with Agents 2, 4, 8 and 9 before integration. Run formatting, core and workspace tests; inspect exhaustive GateError matches. Review session-bound reservation IDs, authoritative inventory, exact branch resolution (Git --branch can select tags), authenticated approval, single active project scheduling, durable staging and atomic promotion. Implement the supervised Git adapter only behind verified independent authorization, isolation and resource controls; test with local fixtures before any authorized live operation. Verify checkout and LFS/submodule policy separately. No successful acquisition has been demonstrated.

Review fix: reject Windows device names and trailing dots in portable path components. Added controller-level proposal/approval/Stop regression test. No tests executed in this session.

## Cross-agent contract follow-up
Read Agents 2, 4, 8 and 9 handoffs; all identify the same baseline. Agent 2's RepositoryMetadata accepts canonical URL, optional branch, full 40/64 hexadecimal revision and controller-owned relative path. Added AcquisitionObservation as syntax-only metadata, not a receipt or proof of completed acquisition. Explicit requested branch must match resolved branch; tags must still be independently excluded. No path or authority fields. Agent 8 proposes projects/<numeric-id>/repository, conflicting with Agent 1's provisional name-based destination. Prefer numeric ID layout subject to peer agreement; no path change yet. Agent 2 must independently verify metadata and resolve storage before registration. Tests authored, not executed. No live execution.

Added provisional ProjectStorageLocation using positive i64 IDs compatible with Agent 2 and the numeric layout proposed by Agent 8. This is a pure path description, not allocation or a verified handle. Existing reservation destination remains unchanged until peer agreement. Controller must allocate stable IDs, check authoritative inventory, and resolve beneath verified storage before promotion. No filesystem effects. Test authored, not run.

RegistrationCandidate now combines the observation and provisional numeric location, exposing fields matching Agent 2 RepositoryMetadata plus project ID. No cross-crate dependency, registration call, completion receipt or authorization. Controller must verify actual repository and allocate ID independently; candidate must not be accepted as proof of publication. Test authored, not run.

Synthetic controller owner-only registration review now requires readiness, current reserved identity and matching observation identity. Cancelled/stale reservations deny review; Stop closes readiness and invalidates reservations. Review does not establish completed acquisition, branch provenance, durable identity, or permission to register. Test authored, not executed. Production integration remains blocked.

Reservation identity now includes acknowledged Stop generation and exact requested branch; staging paths include generation and counter. Session changes invalidate reservations and controller restart acknowledgement clears pending acquisition approvals. Registration review rejects explicit branch mismatch. This uses synthetic Stop records; durable production replay prevention and actual repository verification remain pending. Tests authored, not run.

## Batch 9.1
Candidate check_branch_observation added in 4ae46f822c3734fb31c8eab11506bf1e28dd6ed5. Requires symbolic refs/heads branch, requested branch match and equal normalized full HEAD and remote-tracking revisions. Two regression tests authored, not executed. Helper is not wired into registration or a trusted Git collector; remote identity, commit object type, provenance and authorization remain independently required. No live execution enabled. Next: supervised fixture adapter and controller integration subject to existing gates.

## Batch 9.2
Commit d6a1bb9b32270446d896612b0ffdcf09b3562cb7 adds synthetic clone outcomes and a test-only reservation result handler. It checks remote identity, symbolic branch, matching revisions and current reservation before returning descriptive registration metadata; terminal failures invalidate the reservation. Regression authored, not run. This is not a process adapter, does not perform Git or storage I/O, and is not connected to the native controller. Next integrate the fixture route with controller readiness and independently reviewed storage/security interfaces. Live execution remains disabled.

## Batch 9.3
Commits 688d8785f327d868f3d7a007d0442c383bb42f2d and 350a8a8cab51cb1febf8b9b53c09f1efb087eaf8 expose synthetic outcome routing to MockController. The entry point requires readiness and fixture Owner role, and delegates to current-reservation and observation checks. No production authorization, Git process, native controller integration or registration. Existing tests not executed; controller-specific regression still required. Next verify owner/Stop rejection and reconcile storage contract with Agents 2 and 8.
