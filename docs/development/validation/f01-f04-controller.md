# F01–F04 synthetic controller remediation

Baseline dev revision `04c5e6830b0aee0d831df8008e4466fc6d309761`. Changes are in the isolated SQLite candidate and do not enable production storage or execution.

- F01: An expired assignment consumes its exact core request and parks the matching database attempt as interrupted. Other eligible tasks can be claimed. Late results remain stale.
- F02: Proposal approval uses one clock reading for expiry checks and the database transaction. Expired proposals return a stale result without locking the controller.
- F03: Proposal and assignment admission both expire old work and exclude each other. Project selection also retires expired assignments.
- F04: Fail-closed recovery preserves both the initiating error and any cleanup error. Authority is revoked before cleanup.

Four native regression tests were added to the isolated candidate and have not been compiled or run. Its manifest requires dependency review and a compiler decision before building. The candidate remains outside the workspace.

## Validation

Linux, rustc 1.100.1 and Cargo 1.100.1. On the modified working tree, the active workspace passed 131 tests with zero failures, offline locked check and debug/release builds, strict Clippy and the status command. These checks exclude the isolated candidate. Rustfmt parsed both changed Rust files. The workspace formatting check failed on pre-existing differences in other files.

The application schema validator passed four checks, including exact-session expiry, repeated-update rejection and subsequent task eligibility. The scheduler regression, scheduler preview and application preview scripts also passed using disposable SQLite fixtures. These checks do not validate the Rust candidate.

Remaining blockers include native candidate compilation and tests, dependency approval and exact-revision acceptance. No tested-branch promotion or security acceptance is claimed. Progress estimates remain 90% research/planning, 56% Phase 1 implementation, 30% Phase 1 validation, 37% minimum usable application and 17% full application.
