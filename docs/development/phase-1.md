# Phase 1 — Secure-core development

Owner authorization: following final planning review, explicit instruction "ok lets begin development". Scope interpreted as the previously presented initial Phase 1 (DEV-01–05) on dev. No authority for later tasks, live provider use, unattended execution, self-development activation, main merge, release, installation, host changes, purchases, scope expansion or UI edits.

Pinned planning baseline: [final specification](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/architecture/final-planning-specification.md), [development backlog](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/development-backlog.md), [decision log](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/decision-log.md), [mandatory security gate](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/security/acceptance-criteria.md). The research branch remains the historical planning checkpoint; this record documents subsequent development authorization.

## Execution order

1. DEV-01: Rust workspace, dependency/license inventory, secret-safe ignore policy and build/tests.
2. DEV-02: controller lifecycle and authenticated, typed, versioned IPC contracts; initially synthetic.
3. DEV-03: authorization and one active project lease; deny stale/unknown/unauthorized requests.
4. DEV-04: portable-root and platform supervision; synthetic fixtures only; verify fail-closed behavior including controller crash. Real primary storage requires an existing authorized compatible target.
5. DEV-05: emergency stop, pause, lockdown, bounded cleanup and restart controls. Specify and test minimal durable stop/incident state before full SQLite persistence, with no automatic restart following manual stop or incidents.

Final review clarifications: investigate provider eligibility early as read-only feasibility when needed, never activate providers in Phase 1; assess local lead reliability at its applicable milestone; demonstrate disposable synthetic project workflow before self-development. All mandatory security acceptance precedes unattended operation. Do not infer product security from bootstrap output.

## DEV-01 first checkpoint

Two crates: lardos-core for shared vocabulary and lardos-controller for an inert binary. CLI supports status, version and help only. No networking, process execution (other than test harness launching the CLI), AI, actual policy enforcement, host resource changes or GUI integration. Rust 2021 with provisional minimum Rust 1.85; workspace version 0.1.0 is internal, not a release. No external crate dependencies. Tokio and other dependencies deferred until their integration tasks and provenance/license review. Packages have publish=false; final project license is unresolved, no license grant or publication implied. See [dependency policy](dependency-policy.md).

Test inventory: two core unit tests and three CLI integration tests. Owner-supplied local Codex validation on 727db2c confirms both builds, 5/5 tests and Clippy passed; rustfmt check failed. See [first build evidence](validation/dev-01-first-build.md). The formatting-only fix and actual generated Cargo.lock are now committed; corrected revision 5ebb17d subsequently passed all required checks; see [corrected acceptance](validation/dev-01-corrected.md). DEV-01 complete on that revision. Minimum Rust version compatibility remains untested. DEV-02 has begun; see [controller checkpoint](dev-02-controller.md).

From a disposable checkout of the exact candidate revision on an authorized existing development volume, with an existing Rust toolchain and all Cargo-managed state inside the authorized workspace, run offline:
```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --offline --locked
cargo test --workspace --offline --locked
cargo build --workspace --offline --locked
cargo build --workspace --release --offline --locked
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo run --offline --locked -p lardos-controller -- --status
```
If the toolchain or rustfmt is missing, report the blocker; do not install tools or alter host configuration automatically. Record exact revision, toolchain versions, exit codes and lockfile. No test pass claimed before actual evidence. These development commands are not a finished portable installer or runtime.
