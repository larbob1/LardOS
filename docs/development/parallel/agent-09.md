# Agent 09 — Repository workflow validation

## Batch 1: infrastructure inventory complete (static)
Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788. Planning pin: b3adfbd7f1d299b759d25f5402f6604f1128d54c. Agents 1, 3, 6 and 8 handoffs independently identify the same baseline; remaining peer confirmation pending. Branch feature/repo-validation only.

Reviewed AGENTS, STATUS, phase-1, pinned architecture and mandatory security acceptance, desktop-fixture and manual-local-model records, workflow, workspace and SQLite manifests, controller integration test inventory and supervised test inventory.

| Existing infrastructure | Reuse / limitation |
| --- | --- |
| bootstrap_cli.rs | Inert status, argument rejection, read-only resource probes |
| private_session.rs | Authenticated socket fixture, replay, disconnect and malformed bootstrap rejection |
| fixture_process.rs | Separate fixture process harness |
| stop_store.rs | Cargo scratch-only durable stop tests, interrupted replacement, missing/oversized record and failed staging |
| supervised/tests.rs | Candidate recovery, stale approval, stop and late result quarantine, model repository binding, cancellation |
| Desktop headless fixtures | Stand-in model, directory switching and invalid requests; not registered-project end-to-end evidence |
| SQLite candidate | Separate manifest, not active workspace storage |
| CI | Ubuntu 24.04, public dev only, pinned checkout, read-only token, 25-minute timeout |

Existing CI run 49918968099 is evidence for 8177224fd44998f3c8ad9b1adfca964568d66f59, not the new branch or integrated candidate. Historical descriptor failures and isolation preflight failures must not be dismissed. Local model READY prototype does not demonstrate live repository tool use or server cancellation. Native ext4, resource enforcement, authenticated production roles and live network remain unverified.

## Reproduction baseline (not executed here)
Use authorized disposable checkout, existing offline cache and toolchain, all managed scratch within authorized root. Record exact SHA/tree, toolchain, lockfiles, command exit codes and ignored tests.
- cargo fmt --all -- --check
- cargo check --locked --offline --workspace --all-targets
- cargo test --locked --offline --workspace --no-fail-fast
- cargo test --locked --offline --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --no-fail-fast
- cargo clippy --locked --offline --workspace --all-targets -- -D warnings
- cargo build --locked --offline --workspace
- cargo build --locked --offline --workspace --release

CI uses a Python subprocess wrapper with close_fds=True for workspace tests; retain that distinction when reproducing CI. Do not weaken production descriptor checks. Feature branch CI is not enabled by existing workflow. Missing cache/toolchain or isolation capability is a blocker, not permission to install or bypass.

## Integration risks for batch 2
Agents 1/2: acquisition publication versus registration atomicity; stable identity and exact revision. Agents 2/6: shared migration numbering and sole writer. Agents 3/4: stable IDs, controller-confirmed selection, frozen tile layout; no path or label authority. Agents 4/5/6/7/8: shared lease/stop generation, revision-bound reads, sync invalidation, bounded cancellation. Shared module exports and controller edits need serialized integration. No agreed API yet. No changes to other agents' code.

No tests executed, no production operations enabled, no protected refs or UI changed. Batch 2 next: shared acceptance matrix with positive/negative outcomes and fixture contracts; then implement integration fixtures in later batches. No tested promotion until exact candidate evidence and required independent approvals.

## Batch 2 — proposed shared acceptance contract
Reviewed peer handoffs 01, 03, 04, 06, 07, 08; all record baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788. Agents 02 and 05 branches not visible in branch listing. Peer acceptance of signatures is pending; this is a semantic contract, not an imposed Rust API.

### Common fixture and interfaces
Use disposable controller-owned portable root, two generated repositories A and B, nested text files, binary and oversized files, hidden entries, synthetic outside-root sentinel, two revisions A1/A2 with changed/deleted/added files, and mock remote with no external network. Include SHA-1 and SHA-256 object-format cases; never assume equal digest lengths. No actual user data, credentials or production database. Use deterministic barriers/fault injection rather than sleeps for cancellation races.
- Acquisition -> registry: canonical repository identity, controller-resolved storage handle, object format, verified commit, resolved branch, completed acquisition receipt. Partial staging is never registered.
- Registry -> desktop/context: stable opaque project ID, bounded snapshot, display metadata and observed revision; unavailable is not empty. Selection by ID, never display name or arbitrary path. Controller confirms selection before navigation.
- Context -> exploration/index: authenticated caller from trusted transport, operation/request ID, project ID, lease generation, stop generation, exact revision, typed bounded parameters, expiry and budget. Controller independently authorizes before effect and before publication. Same-project reactivation revokes old generation. Model cannot supply authority.
- Exploration -> index: revision-bound inventory and content provenance, deterministic bounded pagination; cursor scoped to project/revision/operation. Mutable bytes never represented as committed content. Summaries untrusted and separate from source facts.
- Sync -> registry/context/index: distinct fetch and exact-revision local update; old/new revision, operation receipt and invalidation. Fetch does not change HEAD/index/worktree/local branches. After update no old knowledge served as current; block reads while revision state uncertain. Persist intent, reconcile before retry. Dirty/divergent state blocks update.
- Security crosscutting: controller sole authority/writer, verified root and storage headroom, no arbitrary commands or general model network, no unapproved dependencies, no spending. Stop revokes generations, cancels owned work, rejects late results, durable latch blocks restart. Unknown capability denies affected operation.

### Acceptance matrix (planned, not run)
| ID / batch | Positive expected result | Negative / failure expected result |
| --- | --- | --- |
| ACQ-01 / 3 | Authorized mock acquisition publishes verified repository in root | malformed identity, denied request, interrupted transfer, invalid object, insufficient space: no published registration |
| REG-01 / 3 | Register once; restart restores same ID and revision | duplicate aliases, failed transaction, substituted path: no duplicate or phantom record |
| UI-01 / 4 | Committed project appears in existing tile style, open uses stable ID | unavailable snapshot not empty; failed open does not navigate; frozen HTML blob unchanged and native layout reviewed |
| CTX-01 / 4 | Open A; scoped model request returns A data | B access, stale lease, same-project reactivation, Stop: deny or quarantine; no cross-project result |
| EXP-01 / 5 | Paginated nested inventory, text search, history/diff and historical read return known fixture facts | traversal, symlink, hardlink, oversized/binary handling, malformed cursor and revision mismatch: reject or bounded explicit unsupported result |
| IDX-01 / 5 | Index A1, retrieve source-provenanced facts, reopen and retrieve same revision | interrupted index, cross-project query, untrusted summary, stale revision: no false current results |
| SYN-01 / 6 | Mock fetch A2 leaves HEAD unchanged; separately approved update advances revision and invalidates A1 | dirty/divergent state, stale approval, unauthorized fetch/update, uncertain effect: no unsafe update/retry |
| STOP-01 / 6 | Stop during each operation revokes lease, blocks publication and records terminal state | late response, duplicate request, old reset acknowledgement: rejected; no automatic restart |
| REC-01 / 7 | Restart restores verified registry/index and reconciles staged intent | corrupt DB, root loss, interrupted publication: fail closed; no spillover or blind retry |
| RES-01 / 7 | Bounded work under verified fixture budget; clean owned process termination | exhausted disk/time/output/process limits, unknown enforcement: deny/cancel; outside sentinel unchanged |
| E2E-01 / 8 | Full A acquisition -> registry -> tile -> open -> exploration -> index -> restart -> approved sync -> A2 retrieval -> Stop | repeat with injected failure at every effect boundary; no stale/unauthorized effect, no protected ref or real network change |

Every test records candidate SHA/tree, fixture identity, expected/actual result, exit code, skipped checks and cleanup. Failure of any mandatory assertion blocks acceptance; skipped or unimplemented paths are not passes. Keep fixture, compiled, executed and operational evidence distinct. Real network, production authentication, native ext4, target isolation and Ollama server cancellation require separately authorized target validation.

### Integration order and conflicts
Freeze all agent SHAs before integration; use disposable integration checkout, not dev/tested/main. Resolve shared core module exports and controller dispatch centrally. Agents 2/6 coordinate one migration sequence after existing 1–6; no independent DB writers. Agents 3/4 reconcile ProjectId/revision representations and selection response. Agents 1/7/8 reconcile controlled adapter ownership and object formats. Agents 4/5/6/7/8 reconcile revision/lease/stop semantics. Integrate security contracts first, then acquisition/registry, context/UI, exploration/index, sync, and Agent 9 fixtures; run focused tests after each dependency group, then full offline checks. Do not change peer files from Agent 9 branch.

Batch 2 acceptance specification authored; peer signature agreement remains open. No new tests executed or runtime claims. Next batch 3: implement acquisition/registration fixture tests against available candidate interfaces; keep absent interfaces explicitly blocked.

## Batch 3 — acquisition and registration fixture candidate
Agent 1 inspected at 44016f19b5487f1332b5e28c7f60b531ede5e207: public identity and request validation, inert clone plan, execution disabled. Agent 2 branch returned 404. No registration API available.
Added crates/lardos-controller/tests/repository_workflow_fixture.rs (01c96d0b4598d001c2e381120cccb6703e631b5f): reusable adapter assertions and scratch-only reference oracle, two test entrypoints covering stable ID after reload, duplicate canonical identity, five injected failures, no staged residue and unchanged snapshot after reload. Oracle uses synthetic text records, not SQLite, Git, actual authorization, verified revision or crash-safe transaction. No product acceptance, alias normalization, real persistence, publication atomicity or path substitution proof.
Run cargo test --locked --offline -p lardos-controller --test repository_workflow_fixture and cargo fmt --all -- --check on exact candidate. Not compiled or executed; formatting review pending. Bind controller-backed adapter when peer APIs exist and add alias, revision and path substitution checks. Batch 3 reference fixture authored; actual integration acceptance blocked. Batch 4 independent UI/context fixture work can proceed. No production or protected ref changes.

### Batch 3 follow-up
Commit 302383d71b8f38eb8e7e04398c19685820d3f113 adds publication-state assertions and a third reference test for failed initial acquisition with empty registry. Agent 2 branch still absent; Agent 1 unchanged. Reference fixture is not production acceptance. Actual controller adapter, alias/revision/path substitution tests, compilation and execution remain open. No batch completion claim until these are resolved.

## Batch 4 — project selection reference fixture
Reviewed Agent 3 project_binding.rs and Agent 4 project_context.rs and current handoffs. Agent 3 uses string ProjectId and u64 snapshot sequence; Agent 4 uses u64 project identity, ProjectLease and full hexadecimal commit. Snapshot sequence is not Git revision. Require explicit registry mapping, controller-confirmed open and lease binding; never parse display names into IDs. Agent 3 open_confirmed returns ID only, not authoritative lease; real adapter must verify selection and current context. Agent 4 foreground supervisor connection pending. Added project_context_workflow_fixture.rs at 00e2ea0d4ee9ded6adc974d6adef84f4f1454bbf, reference contract for denied/stale/unknown selection, switch, same-project reactivation, late results and Stop. Reference uses synthetic numeric revision and owner bool, not real auth or UI. No peer code copied. Run cargo test --locked --offline -p lardos-controller --test project_context_workflow_fixture. Not compiled or executed. Actual UI/controller adapter and visual equivalence remain blocked; batch 3 remains open. Next: batch 5 exploration/index fixtures or bind actual adapters when available.

## Batch 5 — knowledge reference fixture
Agent 6 at f416dfbf4eb7e66de709f7d728131490c4b6788f exposes Snapshot(i64 project, repository token, full revision), SourceRef, Limits, KnowledgeRecord and read/search traits. Agent 5 branch not visible; Agent 2 still absent. Reconcile signed project ID with Agent 4 u64 and Agent 3 opaque string; reject overflow/invalid mapping. Repository token is not canonical URL; require controller-owned mapping. Limits currently validate individual records, aggregate query accounting remains required. SourceRef syntax does not prove immutable content.
Added repository_knowledge_workflow_fixture.rs at 45bddd337083fabad0b1f5665a19eff2603c1548: reference adapter contract for exact revision/project retrieval, bounded output, mixed-project rejection, interrupted publication and stale index invalidation. Uses in-memory synthetic facts and short revision labels; no actual Git, pagination, SQLite persistence, authorization or source provenance verification. Run cargo test --locked --offline -p lardos-controller --test repository_knowledge_workflow_fixture. Not compiled or executed. Real exploration and persistent knowledge tests remain blocked pending peer APIs; add verified source fixtures, pagination, aggregate limits including metadata, restart and cancellation when available. Next batch 6 synchronization and Stop contract; earlier acceptance gates remain open.

## Batch 6 — synchronization reference contract
Reviewed Agents 7 and 8 handoffs. Agent 7 synthetic fetch/update uses session-local generation and mock ancestry; Agent 8 remote intent remains LiveDisabled, proposed SHA-1-only remote policy versus Agent 7 SHA-1/SHA-256 metadata. Reconcile object formats, exact approval, replay and durable intent centrally. Agent 8 ticketed read budgets do not interrupt blocking calls or prove descendant cleanup. Shared controller edits require serialized integration.
Added repository_sync_workflow_fixture.rs at 932855cb75f215b29e8633d8883525084b6629d8: reference assertions for fetch leaving HEAD unchanged, distinct exact approval, wrong role, altered target, expiry, dirty state, fetch invalidating approval, replay, revision-bound publication and Stop. Numeric revision and owner bool are synthetic; no actual Git, production auth, cancellation race, durable intent or process cleanup. Run cargo test --locked --offline -p lardos-controller --test repository_sync_workflow_fixture. Not compiled or executed. Actual controller adapter and deterministic in-flight cancellation tests remain open. Next batch 7 recovery/resource contract; prior gates remain open.

## Batch 7 — existing core recovery gate regression tests
Added repository_recovery_gate.rs at 59b898c377c498bd03575372d785dc7a00556d83. Unlike reference oracles in batches 3–6, tests directly import existing lardos_core::stop_gate::{MockStopGate, RestartChecks, StopRecord}. Verified public signatures and Copy checks against branch source. Three tests cover each missing restart prerequisite, failed storage acknowledgement and restored Stop record. Existing stop_store.rs covers real scratch filesystem replacement, missing/oversized records and interrupted staging. New tests use synthetic acknowledgements, not actual repository durability. Run cargo test --locked --offline -p lardos-controller --test repository_recovery_gate --test stop_store. Not compiled/executed. Resource accounting, actual storage loss, SQLite recovery, interrupted Git effects and descendant cleanup remain blocked pending integrated adapters and target validation. Do not simulate OS enforcement as proof. Next batch 8 exact-revision integration plan; no promotion.

## Batch 8 — exact-revision integration plan
Created integration-validation-plan.md at a353ce20e7e2310fdfe490706d51a3fea5c9bb79 with observed branch pins, integration order, conflict resolution, offline commands and acceptance gates. Agent 2 now visible at a3a64cebfac98e32ff3ee34996ce92bd7cdc7796; metadata candidate only, registration persistence pending. Agent 5 still absent. Agent 1 final candidate remains inert, Agent 6 persistence pending. No integration branch created or peer code merged. All eight preparation batches addressed; only batches 1/2 static work and batch 8 plan complete, batches 3–7 actual acceptance open. Five test files, nine test entrypoints authored, zero compiled/executed here. Next: owner-authorized Codex integration after missing peer work, real adapters and exact pins available. No protected ref promotion.

## Post-batch readiness checkpoint
Observed peer heads: 1 4ad6d4b052aaf70b8b98860a5cc3a297c687f735; 2 f0f8f39873272d12332b496bfcc77ef1c7dd46aa; 3 c4f2b0a430a18f249cefd8cc4cf1eb0ee140f1ce; 4 88d0c9f20afd7dd4099f162598f4e9b0417acb60; 5 absent; 6 ac5683bd54caa933c1c82274ee2c85fb8ae2a205; 7 0c0a741859b17b3526193089488b94e0dced17f7; 8 b61e18dbf8d5597369440a6871aa13960c8b716f. These supersede earlier observed pins for readiness only, not approved integration inputs. Agent 3 now proposes registered:<i64> encoding matching Agent 2 positive IDs; controller lease conversion still required. Agent 6 has transactional fixture inventory, no disk reopen proof. Agent 8 adds fixture incident handling for unresolved direct-child cleanup; descendant evidence remains missing. Agents 4/7 static handoffs complete, actual adapters pending. Agent 2 handoff still reports metadata only; Agent 5 absent. No acceptance gate newly passed, no tests run. Stop adding redundant reference oracles; next useful work is actual adapter integration and compilation after owner authorization and peer readiness. No merge performed.
