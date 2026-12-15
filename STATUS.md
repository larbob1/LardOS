# Development status

Phase 1 authorized: DEV-01–05 on dev. [Authorization and plan](docs/development/phase-1.md).

| Task | State |
| --- | --- |
| DEV-01 Rust foundation | PASS on 5ebb17d. [Corrected validation](docs/development/validation/dev-01-corrected.md) |
| DEV-02 controller lifecycle | Partial. The read-only subprocess verifies a one-use launch credential, matches both socket peers to the same direct parent and current user, and requires a launcher acknowledgement before replies. Launcher executable provenance, production service lifecycle and workload role binding remain open. [Checkpoint](docs/development/dev-02-controller.md) |
| DEV-03 independent authorization | Partial. Synthetic authorization and leases passed. Freshly restored controller instances reject leases from the previous session. Production integration remains open. [Checkpoint](docs/development/dev-03-authorization.md) |
| DEV-04 platform supervision | Partial. The read-only Linux probe checks mount type, read/write state and directory identity. The status probe confirms cancellation and reaping of its direct child. Native ext4 acceptance, storage confinement, resource enforcement, descendant cleanup and controller-loss cleanup remain open. [Checkpoint](docs/development/dev-04-platform.md) |
| DEV-05 emergency stop | Partial. Synthetic latch/restart and Linux file-fixture tests passed. A provisional Linux file-backed store now persists fixed stop records with synced replacement and fail-closed recovery. It is not connected to the runtime or desktop. Trusted root confinement, multi-process writer control, rollback detection and production Stop All integration remain open. [Checkpoint](docs/development/dev-05-stop.md) and [store implementation](docs/development/dev-05-stop-store.md) |

The [owned-child cancellation validation](docs/development/validation/dev-05-owned-child.md) passed 90/90 Linux tests, formatting, offline locked check and builds, strict Clippy, and the debug and release IPC probes. The stop-store and peer-credential candidate passes 99 Linux tests, formatting, offline locked check and debug/release builds, strict Clippy, and debug/release private-status probes. It has not been validated on an authorized production storage target or against a production desktop launcher. [Current validation](docs/development/validation/dev-02-peercred.md). The [previous storage-root probe validation](docs/development/validation/dev-04-storage-probe.md) passed 89/89 Linux tests.

No production security acceptance, live providers, autonomous execution or stable release. The frozen UI is [corrected Revision 7](ui-preview/LardOS-Dev0.0.01.html), blob 994767a979f15888c5eaa1e187d5d9230eaf6c76. The local research/ directory is historical D01–D48. Canonical planning D01–D56 is pinned in the Phase 1 record; its pre-authorization status is superseded only by this explicitly authorized scope. No further work beyond DEV-01–05 without approval.
