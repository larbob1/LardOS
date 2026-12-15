# LardOS — Development

Phase 1 secure-core development has begun following explicit owner authorization. This branch contains a frozen UI preview and initial Rust workspace, not a working AI application.

[Agent instructions](AGENTS.md) · [Development status](STATUS.md) · [Phase 1 scope and validation](docs/development/phase-1.md) · [Frozen UI preview](ui-preview/LardOS-Dev0.0.01.html) · [UI checkpoint](ui-preview/CHECKPOINT.md)

The workspace contains lardos-core and lardos-controller. Initial executable supports status/version/help and now an experimental Unix-only --serve-private-status mode for a launcher-supplied unnamed connected socket. No workload or provider operations. The new subprocess mode is unvalidated. On Linux, the manual development diagnostic `cargo run --offline --locked -p lardos-controller -- --probe-private-status` launches the fixed read-only service, checks two status replies and its exit. It is not an AI runtime or production security boundary. [First build evidence](docs/development/validation/dev-01-first-build.md): debug/release builds and five tests passed on initial revision, [corrected revision passed all checks](docs/development/validation/dev-01-corrected.md). DEV-02 lifecycle, status queue and bounded read-only subprocess communication are in progress; no authenticated production IPC or workload execution yet. No stable release or unattended operation.

Planning baseline: [final specification](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/architecture/final-planning-specification.md), [development backlog](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/development-backlog.md), [decisions](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/decision-log.md). Local research/ is a retained D01–D48 snapshot; do not synchronize it automatically. Preserve frozen HTML blob 994767a979f15888c5eaa1e187d5d9230eaf6c76.

## Branch navigation

- [main](https://github.com/larbob1/LardOS/tree/main): stable owner-approved releases.
- [dev](https://github.com/larbob1/LardOS/tree/dev): approved development and frozen UI.
- [research](https://github.com/larbob1/LardOS/tree/research): canonical planning and research.
- [proposals](https://github.com/larbob1/LardOS/tree/proposals): unapproved scope proposals.
- [version](https://github.com/larbob1/LardOS/tree/version): historical checkpoints and releases.

Legacy branches remain preserved. No UI redesign, live provider activation, additional spending, host modifications or release authorized.
