# Agent 4 candidate acceptance

Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788.
Reviewed candidate code through 3a4c4a0deae89b54aede8111faee34137508f52c.
Status: uncompiled, unexecuted, not operational.

## Integration order
1. Pin all agent heads and review shared controller conflicts on an explicitly authorized integration branch.
2. Integrate Agent 2 registry lookup and independently verified root/revision. Never accept model paths or metadata as authority.
3. Reconcile Agent 8 verified root, one-use tickets, cumulative budgets, cancellation and epoch checks with Agent 4 session correlation. Remove duplicate bypass paths.
4. Connect Agent 3 epoch-bound selection confirmation and existing desktop generator adapter. Serialize publication with Stop and switching. Keep controls disabled until acceptance.
5. Preserve frozen UI, one active project, portable storage, synthetic scope and independent authorization.

## Validation commands
Run only in authorized validation environment:
- cargo fmt --all -- --check
- cargo check --workspace --all-targets --locked
- cargo test --locked -p lardos-core project_context
- cargo test --locked -p lardos-controller fixture_context_binding_is_scoped_and_revoked
- cargo test --locked -p lardos-controller resolved_fixture_selection_switches_roots_and_fails_closed
- cargo test --locked -p lardos-controller scoped_context_crosses_channel_and_rejects_retired_sessions
- cargo test --workspace --locked

Record exact revision, toolchain, exit codes and failures. Correct compile and test defects; no passing evidence currently exists.

## Acceptance
Prove correct repository reads, wrong-role denial, stale activation/session rejection, budget exhaustion, Stop/restart/disconnect, no legacy bypass, and no stale desktop result publication. Verify registration recovery and UI equivalence. Real identity, host isolation and server cancellation remain separate mandatory gates. No live providers, production database, unattended execution or protected branch merges.
