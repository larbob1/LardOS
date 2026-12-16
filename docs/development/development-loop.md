# Synthetic development loop

The controller contains an in-memory fixture for developing the workflow toward
self-development and work on other repositories. It does not access repositories,
run a model, launch tools or perform unattended work.

Run the demonstration from the repository root.

```sh
cargo run --locked -p lardos-controller -- --demo-development-loop
```

The demonstration exercises two project scopes, a resource pause and stale
ticket rejection, and a bounded automatic batch. The fixture accepts
owner-approved tasks with project-local dependencies and priorities. Each task
moves through development, testing, independent review and development-branch
integration using synthetic revision and identity evidence. Failed attempts are
bounded. Uncertain outcomes and interrupted work are parked for owner
reconciliation. A manual stop never automatically resumes the fixture.

## Structured proposals

The fixture accepts bounded JSON suggestions during a current development
ticket. Supported suggestions are read_file, list_files, propose_patch and
run_checks. Check suites are limited to format, tests and clippy. The parser
rejects unknown fields, duplicate keys, unsafe lexical paths and arbitrary
commands. The project and task come from controller state.

Suggestions have no execution authority. Path validation is lexical only.
A production dispatcher would need independently authenticated identities,
descriptor-based confinement, protected-path rules, patch target validation,
allowlisted isolated checks and independently verified evidence.

## Remaining gates

- Compile and review the isolated SQLite candidate, resolve dependency and
  toolchain compatibility, and validate durable transactions, recovery and backups.
- Bind real identities and project leases to a separate controller. Validate
  filesystem, process, resource and controller-loss confinement on the target.
- Implement scoped repository access, disposable builds, independent review and
  exact-revision development-branch integration with crash reconciliation.
- Validate an eligible local model adapter and structured proposals against real
  inference in isolation. Keep credentials and unrelated repositories out of
  model access.
- Connect durable scheduling, desktop status and Stop All. Complete the
  mandatory security acceptance criteria and obtain separate owner activation
  before any unattended run. Main, releases and installation remain separate
  approval gates.

Fixture identities and evidence are trusted test inputs. Passing these tests
does not establish production security or authorize live execution.
