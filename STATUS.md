# LardOS development status

## Local Projects integration checkpoint (2026-12-17)

Candidate branch: `feature/local-projects-completion`, based on `integration/repository-workflow` (which descends from `dev` at `5a5c7ae094d54b8b94d9296aa7f11787adbe3788`).

- The controller-side SQLite repository registry and bounded metadata listing are present on the integration baseline, but desktop startup still initializes `fixture_snapshot()` and `RegisteredProjects::default()`. The registered-project cache is not connected to a real controller-backed list-and-open path; repository chat still uses the manual `/repo` selection and fixture authorization. This is **not** an operational persistent-project selection flow.
- Candidate fix: reject non-positive, malformed, fixture and other non-registered identities in desktop registry snapshots, and add an unexecuted Rust regression test for malformed or fixture IDs.
- Verification environment: GitHub source access only; no direct repository checkout, Cargo/rustc or Rust test executor in the editing environment. No compilation, formatting, Clippy, desktop interaction or security acceptance is claimed for this candidate revision. Existing CI evidence on `dev` does not validate this branch.
- Important verified gap: the native desktop's `Supervisor::open()` currently reaches a synthetic `Engine::open_in()` that constructs `ApplicationController::new_fixture()`, not a production, restart-persistent project registry. The existing metadata-only controller listing does not return an authorized repository handle. Connecting its tile names directly to `/repo` would bypass the required persistent ID, registry revision and authorization checks, so this shortcut is deliberately not implemented.
- Remaining implementation: persistent controller-backed desktop list; activation keyed by positive durable ID plus registry revision; controller-owned lease and read-only scope binding; restart, Stop and cross-project isolation tests using real integration adapters instead of reference state machines; target-PC acceptance.
- Frozen Revision 7 UI and dependency manifests unchanged. No production identity or live provider approval. Do not promote or merge before full validation.
- Six qualitative estimates remain **90% research/planning, 58% Phase 1 implementation, 40% Phase 1 validation, 43% minimum usable application, 20% full application, 35% self-development readiness**. These are historical estimates retained without claiming new verified progress.


**2026-12-16 · Foreground repository chat candidate.** The desktop can select a user-supplied local directory for read-only foreground chat through the existing local Ollama connection. The path and model-request flow are candidate code awaiting validation on the real host. The supervised development job still stops at isolation preflight. Unattended execution, repository writes, self-development integration, release, update and installation are not enabled. Ollama network isolation and server-side cancellation are not verified.

[Use the supervised desktop](docs/development/desktop-fixture.md) · [Exact-revision validation and blockers](docs/development/validation/desktop-fixture.md) · [Development authorization](docs/development/phase-1.md) · [Dependency policy](docs/development/dependency-policy.md) · [Mandatory security criteria](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/security/acceptance-criteria.md)

## Local model repository access

Owner direction 2026-12-16: the local model should be able to access the active project's repository to understand and help develop it. Implement access through the controller and a scoped working copy, with candidate changes subject to review and testing. This is a development requirement, not a claim that repository access or local inference is currently operational. Existing restrictions on unattended execution, installed software, protected branches and releases remain in effect.

The owner also wants the local model to have its own browser for research. This capability remains unimplemented. The browser requires controller supervision, a separate profile and protection for credentials and spending. No live browser access is enabled by this record.

## Structured local-model and repository-read candidates

Candidate development connects cancellable local-model text generation to the existing structured proposal parser and adds a bounded handler for read-file proposals against a controller-supplied directory handle. These helpers do not independently authorize or dispatch work, select an active project, provide isolation, or activate the desktop model path. Verify the exact revision and security boundaries before use.

Repository-read fixture progress: the supervised controller can bind an owner-supplied fixture directory and route bounded, structured file-read and directory-listing requests over its private channel. A stand-in model exchange exercises that path. This does not yet connect the desktop project tile to a real repository, authenticate a real owner, or enable local inference beyond isolation preflight. Real-host acceptance remains open.

The owner requested local-model access to the active repository and explicitly directed a foreground working connection. Candidate desktop chat accepts `/repo /absolute/canonical/path`, selects a user-owned directory through the fixture controller, and dispatches bounded file reads and listings. Only the user selects the directory. This is read-only and manual, uses synthetic controller roles and the existing Ollama service, and must not be represented as authenticated or isolated execution. Review confidential data exposure and validate cancellation and the model on the target host. The supervised self-development path is not activated.

## Foreground repository chat validation

[Commit 8177224](https://github.com/larbob1/LardOS/commit/8177224fd44998f3c8ad9b1adfca964568d66f59) passed the [GitHub development validation](https://github.com/larbob1/LardOS/actions/runs/49918968099), including workspace checks, workspace tests and SQLite candidate tests. Headless desktop tests selected a temporary directory using the existing chat control, passed its contents through a stand-in model dialogue, switched directories, rejected invalid paths and commands, and checked Stop and cancellation. No live model, target GPU or target-host isolation was tested in that run.

This is foreground read-only chat using the existing local Ollama service. It uses synthetic controller roles and does not authenticate an owner. The Ollama server's network confinement and server-side cancellation remain unverified. The model development and self-update path remains disabled.

## Candidate and branch boundaries

The owner authorized this supervised development pass on `dev`, including native desktop controls, disposable Git, recovery and isolated execution candidates. Only the owner may expand scope. No approval to run unattended, modify installed software, contact live cloud services, change host configuration or promote to another branch. The [previous status index](https://github.com/larbob1/LardOS/blob/d2514623d2a2314b6a96f5eb84ade029c9c57e02/STATUS.md) preserves earlier task reports, authorizations and historical test counts.

- [Build readiness for the edited revision](https://github.com/larbob1/LardOS/commit/30ec408492c4fe50c508643fad63e68ccbe42306) passed 37 controller tests, 15 headless desktop tests, the child harness and 13 SQLite tests in debug and release. The workspace recorded 182 passes, 20 baseline failures and three ignored tests. The explicit compiler probe verified the generated Git revision and stopped at cgroup checks. Both host readiness groups were unverified. No compiled result, model execution or independent review. Estimates unchanged.
- [Direct source editing and Git checks](https://github.com/larbob1/LardOS/commit/0f6da5ac6c5224caa533f159379ef373c12144a9) passed 34 focused controller tests, 14 desktop tests, the child process and 13 SQLite checks in debug and release. The workspace recorded 178 passes, 20 unchanged failures and three ignored tests. The isolated toolchain probe failed at cgroup verification. No GitHub access from the app. The five estimates remain unchanged.
- The implementation at [acf9dc8](https://github.com/larbob1/LardOS/commit/acf9dc869f74ec5a000e7cdf9511a2ef31c8f816) passed the focused controller, desktop, subprocess and isolated SQLite checks in debug and release. The workspace suite recorded 175 passes, 20 failures and three ignored tests, plus a passing standalone process harness. The same 20 tests failed at the starting SHA in this sandbox. The separately requested positive isolation probe also failed. Security acceptance remains open.
- [Tested](https://github.com/larbob1/LardOS/tree/tested) remains at `c425003997c45b552f02c566857d8201632c0a0b`. Its association with the historical 100-test report remains provisional. No promotion. Main and all historical refs are preserved.
- [Frozen Revision 7](ui-preview/LardOS-Dev0.0.01.html) retains blob `994767a979f15888c5eaa1e187d5d9230eaf6c76`. The native Iced window uses the existing project, workspace, chat, progress, approval, activity and Stop All areas. No frozen HTML changes.

## Current engineering evidence

| Work | Current state | Remaining gate |
| --- | --- | --- |
| DEV-01–03 foundation, lifecycle and authorization | Offline builds and strict Clippy pass. The fixture controller runs separately over bounded, sequenced, inherited pipes. It checks the direct parent, executable and pipe identities. It owns job IDs, expiry, validation and decisions. | Production launcher and human identity, authenticated workload roles, replacement resistance and the legacy socket suite. |
| DEV-04–05 isolation and emergency stop | The controller revokes work, persists Stop All, waits for cancellation and rejects late results. Incomplete stops and interrupted work lock recovery. A Linux sandbox candidate denies unavailable resource controls. | Positive isolation, owned descendants and controller-loss cleanup, inference cancellation, protected durable root and rollback resistance. |
| DEV-06–08 storage, scheduling and recovery | The desktop has a separate, bounded, single-writer fixture journal. The isolated SQLite candidate validates schema and foreign keys, pins file identity, rejects a second writer, restores an owner checkpoint into a locked copy and rolls back a child exit during an uncommitted transaction. | Production database, restart-persistent backup trust, migration and drive-loss acceptance, protected retention and adaptive scheduling. |
| DEV-09–11 lead and providers | A full-file fixture editor with preview and revert, one expression grammar, strict proposal validation, two simulated connectors, cost and eligibility denial, revocation, uncertain effects and maintenance-mode tests. [Synthetic development loop](docs/development/development-loop.md) remains separate. | Authenticated roles, independent review and real connector evidence. No live provider is eligible. |
| DEV-12–14 repositories, testing and review | Only a fresh generated Git repository is writable. The controller checks the base source, loose objects, index and reverse diff before review. Each passing proposal is bound to the exact commit, diff, five arithmetic cases and a checked file manifest. Owner accept or reject is fixture-only. | Verified providers, a protected Git gateway, isolated compilation and independent exact-revision review before any integration. |
| DEV-15–16 desktop and inference | Headless Iced pointer tests and a separate process harness pass. Existing local chat is an independent foreground prototype. The [older standalone experiment](docs/development/supervised-fixture.md) ran a local model and compiled two tests. | The desktop local-model job is explicitly disabled beyond preflight. Artifact provenance, egress denial, resource enforcement and runtime cleanup remain unverified. Native accessibility, real display and hardware acceptance remain open. |
| DEV-17–18 self-development and portability | No activation or update mechanism. No production storage target was used. | All mandatory gates, eligible provider, approved project and owner instruction, portable native ext4 validation, exact-version rollback and separate protected action approvals. |

## Development estimates

These are qualitative estimates, never acceptance results. Report all five in development updates. The previous estimates were 90 / 56 / 30 / 38 / 18. The separate controller process, cancellation and recovery regressions, native owner workflow, real disposable Git history and mock cost controls support the changes below. The blocked execution and review gates keep the application figures low.

| Research and planning | Phase 1 implementation | Phase 1 validation | Minimum usable application | Full application |
| --- | --- | --- | --- | --- |
| 90% | 58% | 40% | 43% | 20% |

## Next supervised checkpoint

Keep the controller responsible for approval, cancellation and exact-revision evidence. The diagnostic record and in-memory compiler result are separate from arithmetic review. Next, demonstrate isolated execution on an eligible host and establish authenticated, persistent test and review evidence before any live job. Keep platform launchers behind the isolation boundary, scheduling separate from resource enforcement, and additional providers behind eligibility and cost checks. Keep backup and migration versioning with storage. A future browser must use the same restricted controller protocol as the desktop. These deferred features remain in scope and grant no permissions.

From `d6cde74`, isolation source blob `bf1e2e8e1bf5bd5eb3ec8ee21241771ae39d6bc9` now rejects extra, conflicting or malformed test reports. Same CachyOS x86-64 environment, Rust 1.100.1. `cargo test --offline --locked -p lardos-controller --lib supervised::isolation::` passed five tests with one ignored host probe. `cargo clippy --offline --locked -p lardos-controller --all-targets -- -D warnings` passed. No new full-suite or live isolation result. Estimates unchanged.

## Remote validation and self-development readiness

[Remote run 49864512133](https://github.com/larbob1/LardOS/actions/runs/49864512133): workspace compilation passed, 201 tests passed, one failed, three ignored; SQLite candidate 13 passed. The descriptor test fails its initial private-descriptor check; cause unverified. No production isolation acceptance.

Self-development readiness: **35%** (reduced milestone scope, not new implementation) (qualitative). Prioritize persistent scheduling, central controller integration, independent authorization, cancellation, recovery and exact-revision review. Unattended execution remains unauthorized. Report this sixth estimate alongside the existing five. Continue independent work while tests run; inspect results before promotion.

## Local-first self-development milestone

Owner direction 2026-12-16: prioritize local-model candidate development with restricted read-only internet research; cloud AI is optional for this milestone. Preserve the full product requirements. First integrate controller-owned persistent scheduling, fixture storage, bounded proposal validation, exact-revision testing, cancellation and recovery. Keep the running controller and policy outside candidate write authority. Research access is a future separately reviewed boundary; no live network or unattended execution is enabled by this planning change. Stop at missing permissions, resource limits or uncertain results. No spending, UI changes, installation, or protected branch actions. Validate a complete disposable fixture cycle before requesting authorization for real candidate work.
