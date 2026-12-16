# Standalone supervised disposable patch fixture

Historical experiment at `d251462`. The [new desktop fixture](desktop-fixture.md) has separate enforcement and evidence. Its installed-model path is blocked before inference.

The isolated SQLite candidate can run one manually invoked local-model proposal
against a generated Rust fixture. The desktop at this checkpoint did not dispatch this
workflow. It does not access user repositories or enable unattended work.

## Run

From the repository root, list installed local models with the existing
controller command.

```sh
cargo run --locked -p lardos-controller -- --list-local-models
```

Choose a listed model and its exact digest, then run the candidate.

```sh
cargo run --locked --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --bin supervised-fixture -- MODEL_NAME SHA256
```

The command creates a private temporary fixture, asks the selected local model
for one structured patch proposal, validates its path and expression, compiles
the generated source and runs two tests. A successful run prints the proposed
diff for review. The temporary directory is removed when the command exits.
A malformed proposal, unsupported expression or failed test stops the run.

The fixture accepts only three fixed arithmetic expressions. It cannot execute
model-written programs, arbitrary commands or arbitrary repository patches.
The local compiler and generated test executable are trusted for this fixture.
Process timeouts cover the direct child. General process-tree confinement and
resource enforcement remain unverified. Independent review and integration
remain pending.

## Storage and recovery

The isolated candidate also supports controller-created temporary SQLite
fixtures. SQLite uses a rollback journal and full synchronous writes. Reopening
preserves project, task and memory records and parks interrupted assignments
under an incident latch. Explicit synthetic owner review is required to
restart. The fixture lease prevents simultaneous controllers in one process.
Tests exercise reopening and an unclean child-process exit after a committed
assignment.

The temporary directory is managed by the fixture owner. Cross-process writer
exclusion, crash during a transaction, power-loss behavior, backup/restore,
production root confinement and rollback protection still require acceptance.
No production database path is accepted by the public fixture API.

## Validation

Linux x86_64, Rust/Cargo 1.100.1. The isolated candidate's eight tests passed in debug and release, and strict
Clippy passed. The active workspace passed 155 tests and strict Clippy.
A manually selected installed qwen3.5:4b model produced the accepted patch
for the generated addition fixture and both compiled tests passed. An earlier
response with a different JSON shape was rejected before any patch was applied.
The successful run required a more explicit JSON prompt. This establishes one
supervised fixture run, with no independent review or real repository write.
