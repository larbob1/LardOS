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
