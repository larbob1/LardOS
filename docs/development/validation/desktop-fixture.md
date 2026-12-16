# Desktop fixture validation • 2026-12-16

**Disposition — partial, supervised development only.** The desktop can turn an approved synthetic or pasted response into a checked Git patch and record an owner decision. The isolated compiler and local-model job did not run successfully. The full workspace is red. No production, independent product review, tested-branch promotion or activation is authorized by this report.

[Owner workflow](../desktop-fixture.md) · [Status](../../../STATUS.md) · [Approved specification](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/architecture/final-planning-specification.md) · [Mandatory acceptance](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/security/acceptance-criteria.md)

## Revision-bound isolation check

From clean dev `0b0ed7ffade69dcb811a1b28bba2f999a1e69e37`, local `65cfcdb49bc2f13e7a14d41d36775f25edb410c0` and GitHub [30ec408](https://github.com/larbob1/LardOS/commit/30ec408492c4fe50c508643fad63e68ccbe42306) share tree `92000fc9fc0703f96b9a4d0d238bb91c39ee8c67`. A clean detached checkout of the GitHub commit ran the full 17-command validation set below on the same CachyOS host and offline toolchain. Both profiles passed 37 controller tests with one ignored, 15 desktop tests with two ignored, the separate process harness and 13 SQLite tests. Formatting, checks, builds, status and strict lint passed. Workspace exit 101 with 182 passes, 20 failures and three ignored. The sorted failure names still matched d251462. Nested child tests count once.

The explicit isolated test exited 101. It generated base `8a5fe299855937d5a17863d80150aa1cf6ef544b3e18051ddbc7f80473dc1a95` and candidate `e7039cd1204f5be8923a8d3cf75edc8872eb5cee045c189b206218e7079d776c` and observed readiness `00`. The worker stopped before launch because cgroup v2 membership and limits were unverifiable. Separately, `stat -c '%n %u %a' /usr/bin/bwrap /usr/bin/rustc` showed UID 65534 and mode 755 for both in this sandbox. This view cannot establish the required root ownership. No ownership or host setting changed.

The new diagnostic record binds the two observations to the job, proposal, exact Git evidence and manifest. All four observation combinations block review. Tests covered an edited draft after approval was queued, restored reports, tampering, stale results after Stop All and a real controller child refusing acceptance. A compiled result can only be constructed in memory after the isolated runner verifies both named tests and rechecks the checkout. Its positive path and replay-resistant storage are unverified. The journal has no compiled-success event. Never treat the diagnostic as an independent review.

## Direct source editing follow-up

Verified live dev at `248d2731b898f51d75c724f145b23defdcc20dd5`. The GitHub candidate [0f6da5a](https://github.com/larbob1/LardOS/commit/0f6da5ac6c5224caa533f159379ef373c12144a9) and local `386992da4a0766ea20cc643d4934f1a2408930cb` have identical tree `a5b415364592c5dd5a3105ea0308c076262a76fd`. A clean detached checkout of the GitHub commit ran the full command set below on the same host, versions and offline cache. Formatting, check, strict lint, debug and release builds, status, the child harness and SQLite checks retained their previous passing results. Both profiles passed 34 focused controller tests with one ignored and 14 desktop tests with two ignored. Workspace exit 101 with 178 passed, 20 failed and three ignored. Comparing sorted failure names against the initial d251462 run produced no difference. Nested child tests are counted only in their parent. Explicit isolation still exited 101 because cgroup v2 membership and limits could not be verified.

At 900 × 600 the headless test opened the base file, rejected a stale rehearsal, edited the source, denied changed tests and stale approval, reverted, switched formats, then submitted and accepted the valid edit. Controller tests rejected unrelated source changes, missing history and a mismatched index. Initial strict fsck attempted unavailable helper programs. The final object check uses built-in loose object verification with the manifest checking both refs separately. Pack indexes and commit graphs remain outside the fixture file allowlist. Git reverse application uses check-only mode. These checks do not provide independent human review, isolated compilation or authority to edit GitHub projects.

## Source and environment

The starting checkout was clean. `git status --short --branch`, `git rev-parse HEAD HEAD:ui-preview/LardOS-Dev0.0.01.html` and `git ls-remote --heads origin` confirmed `dev` at `d2514623d2a2314b6a96f5eb84ade029c9c57e02` and frozen blob `994767a979f15888c5eaa1e187d5d9230eaf6c76`. Work used a separate clone and generated repositories. The GitHub connector created different commit IDs from local Git. Full trees were compared and the GitHub revisions themselves were tested. Only `dev` was updated, using expected-parent, non-force updates. No model or LardOS process performed a push.

| Milestone | Exact GitHub revision | Exact tree | Local commit with identical tree |
| --- | --- | --- | --- |
| Desktop and disposable Git | [ec92577](https://github.com/larbob1/LardOS/commit/ec9257703125107234527ed2af67b47b4e12ade4) | `0cda0da212109bdef596081e47716af33b14d96d` | `376a5e989467e1f86e6440c3f949cec04e27fba8` |
| Controller subprocess, mock providers, recovery and review fixes | [acf9dc8](https://github.com/larbob1/LardOS/commit/acf9dc869f74ec5a000e7cdf9511a2ef31c8f816) | `b7de0e4ca3bcd96b88776a8a55cd9774d60427a4` | `9309f2a8d407923edd152cf5fc1b03098dae8865` |

Both milestones used CachyOS Linux 7.3.8-1-cachyos x86_64, Btrfs, Git 2.56.1, Rust 1.100.1 (20ddd0171), Cargo 1.100.1 (3acc79c0c), Clippy 0.1.100 and rustfmt 1.11.0. Cargo ran offline with the existing reviewed cache copied into the disposable workspace. Cargo home, target directories and temporary storage were within the development workspace. Debug and release used separate Cargo profiles. No new Rust dependencies, packages, models, accounts, services or host settings. No CI, live cloud or billable operation. MSRV, native ext4 and cross-host operation were not demonstrated.

Unchanged SHA-256 digests, measured with `sha256sum Cargo.lock crates/lardos-controller/sqlite-candidate/Cargo.lock`

| Lock | SHA-256 |
| --- | --- |
| Workspace | `c0b2fb48b5dc66e8db006476edee7024ce4bb1928b784428869e34d17aef7d44` |
| Isolated SQLite | `4e5a0ab02688b505ada1ad8fb8adfda9ee582247fa3c431b51b89bfefcd58026` |

## Commands and results

On both `376a5e9` and the clean GitHub checkpoint `ec92577`, `cargo test --locked --offline -p lardos-controller --lib supervised:: -- --nocapture` exited 0 with 21 passes and one ignored positive isolation probe. `cargo test --locked --offline -p lardos-desktop` exited 0 with ten passes and two ignored timing/render benchmarks. These checks established the first single-process fixture path. They did not validate isolation or production authorization.

The following were executed against both `9309f2a` and the clean GitHub object `acf9dc8`. These counts exclude repeated child-harness output. Focused counts overlap the workspace suite. They must not be added to it.

| Command | Exit | Result |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | Active workspace formatting passed |
| `cargo check --workspace --all-targets --offline --locked` | 0 | Passed |
| `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` | 0 | Passed |
| `cargo build --workspace --offline --locked` | 0 | Debug build passed |
| `cargo build --workspace --release --offline --locked` | 0 | Release build passed |
| `cargo run --offline --locked -p lardos-controller -- --status` | 0 | Execution and live providers disabled, security acceptance untested |
| `cargo test --workspace --offline --locked --no-fail-fast` | 101 | 175 passed, 20 failed, 3 ignored, separate process harness passed |
| `cargo test --offline --locked -p lardos-controller --lib supervised:: -- --nocapture` | 0 | 32 passed, 1 ignored |
| `cargo test --offline --locked -p lardos-desktop` | 0 | 13 passed, 2 ignored |
| `cargo test --offline --locked -p lardos-controller --test fixture_process` | 0 | Same-executable child handshake, Git check, stale denial, decision, restart and GUI loss passed |
| `cargo test --offline --locked -p lardos-controller --lib supervised::isolation::tests::actual_isolated_toolchain_preflight -- --ignored --exact` | 101 | Failed before worker launch. Cgroup v2 membership and ceilings could not be verified |
| `cargo test --release --offline --locked -p lardos-controller --lib supervised::` | 0 | 32 passed, 1 ignored |
| `cargo test --release --offline --locked -p lardos-controller --test fixture_process` | 0 | Passed |
| `cargo test --release --offline --locked -p lardos-desktop` | 0 | 13 passed, 2 ignored |
| `cargo test --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --offline --locked` | 0 | 12 library tests and 1 standalone grammar test passed |
| `cargo clippy --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --all-targets --offline --locked -- -D warnings` | 0 | Passed |
| `cargo test --manifest-path crates/lardos-controller/sqlite-candidate/Cargo.toml --release --offline --locked` | 0 | 12 library tests and 1 standalone grammar test passed |

The identical workspace command on the clean `d251462` baseline exited 101 with 135 passed, 20 failed and two ignored. Comparing sorted failed test names gave an empty diff. The 20 failures comprise two synthetic local-model listener tests, one browser bridge listener test, six private-channel tests, one owned-child socket test and ten private-session tests. The sandbox denied socket operations or peer identity checks. The private-status probe also returned permission denied. These are unresolved failures. Existing tests and acceptance thresholds were preserved. The two desktop ignores are benchmarks. The third ignore was run explicitly and failed as shown above.

A direct disposable Bubblewrap probe (`bwrap --unshare-all --die-with-parent --ro-bind /usr /usr --symlink usr/lib /lib --symlink usr/lib /lib64 -- /usr/bin/true`) separately failed during loopback setup with a denied NETLINK_ROUTE socket. Automatic approval review rejected host-level isolation/model probing and rerunning private-socket tests outside the sandbox. No workaround or host reconfiguration was used. The new desktop protocol uses inherited anonymous pipes, with no socket endpoint. It does not certify the existing socket services.

## What the tests establish

- Headless Iced pointer events drove project selection, one-attempt approval, dispatch, review and explicit disposition, including at 900 × 600. They distinguished chat from pasted proposals, denied stale decisions and stopped queued work. The independent executable harness exercised the same bounded protocol in a real child process. No real desktop session, GUI automation against personal windows or installed model was used.
- The only generated history is SHA-256 Git base `8a5fe299855937d5a17863d80150aa1cf6ef544b3e18051ddbc7f80473dc1a95` and successful detached candidate `e7039cd1204f5be8923a8d3cf75edc8872eb5cee045c189b206218e7079d776c`. The controller reads the committed blob and checks five arithmetic cases in its fixed grammar. It verifies the exact diff, source, required paths, refs and bounded manifest before a decision. Git is a trusted controller tool with fixed arguments and cleared configuration. No generic shell, model command, checkout import, remote or branch integration is available.
- The append-only fixture journal synchronizes intent, state, evidence, decisions and cancellation. Tests covered stale work, missing or altered files, links, writer conflicts, directory substitution, interrupted journal data, an unclean child exit, incomplete cancellation, worker start failure and Stop during acceptance. The checksum detects ordinary corruption. It cannot authenticate state against same-user replacement, deletion of the entire directory or rollback to an earlier complete journal.
- The isolated SQLite candidate remains outside the desktop dependency graph. A child exited while a rollback journal and dirty database pages existed. Committed project and search state survived, uncommitted data disappeared and recovery locked. A private checkpoint restored into a new locked copy, retained old data and denied the stale assignment. The reference bytes and database identity live only for the life of that disposable fixture. No production backup, physical disk recovery or hostile shared-directory guarantee.
- The rehearsal uses one of two mock connectors. Tests deny missing, stale, incompatible, exhausted or charge-capable contracts, paid fallback and top-ups. Revocation, late results, unsupported cancellation, unresolved effects, explicit reconciliation and maintenance-only availability are simulated. Only generated input can be handed off. No real authentication, isolation of live credentials, zero-cost entitlement or production outage handling was proven.
- A separate code reviewer inspected both exact objects and their identical tree, without rerunning the tests. Findings led to cancellable acceptance, worker-start reconciliation, pinned SQLite identity, mandatory Git files and rejection of arithmetic-only evidence for local-model runs. The reviewer found no remaining critical issue in the offline disposable scope. This is development review of the controller. It does not supply an authenticated independent reviewer for future jobs or authorize integration.

## Remaining mandatory gates

| Gate | Evidence still required before enabling the affected operation |
| --- | --- |
| Isolation and resources | Demonstrate workspace and dedicated-drive confinement, protected files, inherited descriptors, devices, credential and IPC boundaries, network denial, process and descendant cleanup on cancellation or controller loss, and hard CPU, memory, storage, runtime and applicable GPU limits. Check both allowed and denied operations with synthetic witnesses. |
| Compiler and inference | Validate the narrowly mounted Linux toolchain, compiler output transfer, both named compiled tests and exact-revision compiled evidence. Verify installed model and runtime source, license, digest, advisories, egress denial, trusted controller-only transport, resource release and server-side cancellation. Existing chat cannot attest these. The fixture v1 state machine rejects local-model success records. |
| Authority, GUI and incident recovery | Verify trusted human and launcher identity, leases across project switches, scoped permission changes, GUI loss and replacement, independent emergency control, isolated browser, stale-result quarantine, durable lockdown, revalidation and controlled restart. Resolve all private socket failures. |
| Storage and portability | Validate native ext4 and a single relocatable directory with no external managed writes or fallback. Demonstrate storage reservation, retention and pruning under pressure, protected records, trusted rollback protection, backups across process restarts, migration and interruption recovery, drive loss, compatible update rollback and clean removal on supported Linux hosts without mandatory virtualization or host changes. |
| Providers, privacy and cost | Verify at least one independently eligible official integration, owner-authorized use, scoped context and credentials, no overage or charge-capable fallback enforced by the provider, suspension, cancellation, uncertain effects and safe resumption. Validate provider changes separately. Keep substantive autonomous work parked without eligible capacity. |
| Repository and self-development | Validate inactive-repository read-only behavior, isolated candidate builds, independent reviewer identity distinct from the implementer, exact-SHA test and review evidence, and serialized integration. Preserve all protected branches. A running installation must never be edited. Main merge, release, update and installation require separate exact-action approvals. |
| Change control | Resolve every failed, skipped or inconclusive mandatory check. Repeat evidence after relevant changes. A sufficiently verified live provider, all required security evidence and explicit owner activation plus project instruction are prerequisites. No activation step has been prepared. |

The proposed sandbox uses the existing Linux tools, with two CPUs, 2 GiB aggregate memory, 32 tasks, a 64 MiB scratch filesystem, a 16 MiB output ceiling and 20 seconds per compile/test pass. These are configured rejection thresholds, not measured enforcement. The host inventory included Bubblewrap 0.13.1 (SHA-256 `a7adb079800910ff28fc05c7e1dd2441ff87fb09b369dbb7e82bcededdab079b`) and util-linux prlimit 2.42.4 (`84643075132b361f03d41228856d26e354e700eda4afe411428d366e256fa8a6`). Neither is bundled. Runtime hashes, complete toolchain dependency and advisory review, packaging compatibility and all positive confinement outcomes remain open. No installation or change in host policy was made.
