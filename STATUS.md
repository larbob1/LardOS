# Development status

Phase 1 authorized: DEV-01–05 on dev. [Authorization and plan](docs/development/phase-1.md).

| Task | State |
| --- | --- |
| DEV-01 Rust foundation | PASS on 5ebb17d. [Corrected validation](docs/development/validation/dev-01-corrected.md) |
| DEV-02 controller lifecycle | Partial: Phase 1 batch on 4873cf9, 21/26 DEV-02 tests passed; five Unix stream tests still failed with PermissionDenied. Previous rustfmt correction verified. [Diagnostics](docs/development/validation/dev-02a-c-diagnostics.md). Read-only multi-request subprocess and manually invoked launcher/probe authored; actual authenticated service and validation outstanding. [Validation](docs/development/validation/dev-02a-c-batch.md) · [Checkpoint](docs/development/dev-02-controller.md) |
| DEV-03 independent authorization | In progress: DEV-03A/B synthetic tests 14/14 passed on 4873cf9; exact rustfmt patch applied, retest pending, production integration and DEV-02 acceptance outstanding. [Checkpoint](docs/development/dev-03-authorization.md) |
| DEV-04 platform supervision | In progress: synthetic preflight tests 7/7 passed on 4873cf9; exact rustfmt patch applied, retest pending, actual enforcement and DEV-02/03 acceptance outstanding. [Checkpoint](docs/development/dev-04-platform.md) |
| DEV-05 emergency stop | In progress: synthetic latch/restart tests 8/8 passed on 4873cf9; exact rustfmt patch applied, retest pending, actual durable storage, cancellation and DEV-03/04 acceptance outstanding. [Checkpoint](docs/development/dev-05-stop.md) |

Latest [Phase 1 batch validation](docs/development/validation/phase-1-batch.md): PARTIAL, 55/60 passed. Both builds, check and strict Clippy passed; exact new formatting patch applied; retest pending.

Cross-component checkpoint: [synthetic controller composition](docs/development/phase-1-composition.md) authored after formatting corrections; six composition tests, four runtime observation tests and four Linux-only filesystem fixture tests pending; expected Linux inventory 78 including four new subprocess/probe tests. No real IPC, OS supervision or production durability implied.

No production security acceptance, live providers, autonomous execution or stable release. The frozen UI is [corrected Revision 7](ui-preview/LardOS-Dev0.0.01.html), blob 994767a979f15888c5eaa1e187d5d9230eaf6c76. The local research/ directory is historical D01–D48. Canonical planning D01–D56 is pinned in the Phase 1 record; its pre-authorization status is superseded only by this explicitly authorized scope. No further work beyond DEV-01–05 without approval.
