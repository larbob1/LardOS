# Repository workflow integration and validation
Status: candidate preparation only. No merge or promotion authorization.

## Observed branch pins
These are observed snapshots, not final approved integration inputs. Refresh and freeze all nine before integration; record any changes and review diffs.
| Agent | Branch | Observed SHA |
| --- | --- | --- |
| 1 | feature/repo-acquisition | 4ad6d4b052aaf70b8b98860a5cc3a297c687f735 |
| 2 | feature/local-projects | a3a64cebfac98e32ff3ee34996ce92bd7cdc7796 |
| 3 | feature/project-ui | 3038f27d9a366e8d6b7d4ac388efe834d762391b |
| 4 | feature/project-context | bb4b13d6041151a10d46640f687a01a702dae606 |
| 5 | feature/repo-exploration | absent; blocking |
| 6 | feature/repo-index | af043393379a94f571e04513411ecff06fc83a8e |
| 7 | feature/repo-sync | b0b9edfe4eeadab2e847dfa970ca66975b5b5e07 |
| 8 | feature/repo-security | ab779cb56f8b9579cc93b0c1d330eec964153774 |
| 9 | feature/repo-validation | eabb86538832a5eeeed479bbec1f732abb2cf9b4 (before this plan) |

Baseline dev 5a5c7ae094d54b8b94d9296aa7f11787adbe3788; planning b3adfbd7f1d299b759d25f5402f6604f1128d54c. Verify ancestry, actual file inventory and every handoff; do not assume peer claims correct. Agent 1 reports parser absent; inspect exact tree and reconcile rather than creating competing parser. Agent 2 now visible but metadata only; Agent 6 persistence pending.

## Codex execution instructions
Use authorized disposable integration checkout on a separate candidate branch only after owner approves integration. No changes to dev/tested/main, frozen UI, host, dependencies, production DB or live network. No spending. Read AGENTS.md, STATUS.md, phase-1 and pinned security criteria first. Do not install missing tools. Stop on unresolved scope or security conflicts.

1. Record baseline and all peer SHAs, tree hashes, git status and changed paths. Verify common ancestry using git merge-base; inspect git diff --name-status BASE SHA for each peer. Review overlapping controller, lib.rs, storage and migration changes before applying. Do not blindly merge or select ours/theirs.
2. Reconcile controller-owned identity (checked mapping between opaque UI ID, positive i64 SQLite ID and u64 lease), distinct list sequence and Git revision, object format, canonical remote identity, verified root layout and exact authorization envelope. Allocate one migration sequence, one writer and one dispatch authority. Keep fixture and production provenance separate.
3. Integrate Agent 8 security contracts, then 1/2 acquisition and registration, 4/3 context and UI, 5/6 exploration and knowledge, 7 sync, 9 tests. After each group compile and run focused tests. Missing agent code is a blocker, not permission to invent a passing adapter. Preserve all existing denial tests.
4. Implement controller-backed disposable adapters to replace reference oracles in acceptance tests. Use actual generated local repositories and isolated SQLite candidate only; no external network. Test both object formats where supported, exact revision and source provenance, canonical aliases, publication/registration transaction and interrupted recovery, bounded pagination, actual cancellation barriers, stale response quarantine, sync invalidation and restart. Explicitly label unsupported paths. Reference tests alone never pass E2E.
5. Run exact candidate checks below using pre-existing approved offline toolchain/cache. Use Cargo-provided scratch only. Record stdout/stderr, exit status, counts, ignored tests and environment; no bypass of isolation or descriptor checks.

## Commands (not executed)
```sh
git rev-parse HEAD
git rev-parse HEAD^{tree}
git status --porcelain
rustc --version
cargo --version
cargo fmt --all -- --check
cargo check --locked --offline --workspace --all-targets
cargo test --locked --offline -p lardos-controller --test repository_workflow_fixture --test project_context_workflow_fixture --test repository_knowledge_workflow_fixture --test repository_sync_workflow_fixture --test repository_recovery_gate --test stop_store
cargo test --locked --offline --workspace --no-fail-fast
cargo test --locked --offline --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --no-fail-fast
cargo clippy --locked --offline --workspace --all-targets -- -D warnings
cargo build --locked --offline --workspace
cargo build --locked --offline --workspace --release
git status --porcelain
```
Check candidate manifest still exists; if changed, document approved equivalent, not silent skip. Reproduce existing CI Python close_fds=True wrapper separately. Existing CI only dev; do not push there to trigger tests. Frozen HTML blob must remain 994767a979f15888c5eaa1e187d5d9230eaf6c76; compare native layout and interaction with approved design separately.

## Acceptance and evidence
Use agent-09.md matrix ACQ-01 through E2E-01. Record each as not implemented, authored, compiled, executed pass/fail, or independently operational; no skipped pass. A failed mandatory assertion blocks promotion. Capture exact candidate SHA/tree, command, fixture, expected/actual result, failure and cleanup. Any source fix changes SHA and requires rerun. Full E2E must use actual candidate adapters, not reference state machines. Separately authorized target-host checks required for ext4 root loss, OS resource limits, descendant cleanup, authenticated roles, live Git and Ollama cancellation. Do not activate those capabilities in this phase.

## Deliverable
Commit integration report on candidate branch with exact input/output revisions, conflict resolutions, tests, blockers, rollback/recovery notes and five evidence-based progress estimates. Request independent review and owner approval before protected branch promotion. No merge or release as part of this task.
