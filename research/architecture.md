# LardOS — Proposed architecture

Status: hypothesis, not implementation or feasibility proof.

## Components and boundaries

- Desktop UI: owner requirements interview, question inbox, project list, worker sessions, logs, tests, provider status, pause/stop/restart and resource monitor.
- Persistent controller: deterministic scheduler and policy engine independent of model inference and GUI. Owns task graph, leases, retries, cancellation, checkpoints and recovery.
- Local model: lightweight communication and coordination layer; uses cloud experts for most hard reasoning. Does not own security or spending decisions.
- Provider adapters: interchangeable supported APIs, SDKs, CLIs and permitted browser integration; expose capability, authentication, quota and cost status. Unknown cost or authorization means autonomous requests disabled. No quota circumvention.
- Cloud workers: planning, research, code generation, debugging, review and team-lead recommendations. They may propose actions; only controller can authorize execution.
- GitHub gateway: scoped repo operations, work branches, review/integration queue, patch relay for workers without direct repo access.
- Local execution gateway: disposable checkout at immutable commit, sandboxed builds, automated tests, GUI launches, benchmarks and logs. Treat repository code and worker instructions as untrusted.
- Memory: SQLite/project files, provenance, decisions, session summaries, test artifacts, searchable verified lessons; no shared secrets or private project material without permission.

## Lifecycle

Owner prompt -> requirements interview -> feasibility research -> architecture and task plan -> automatic development -> independent review -> integration -> local build/test -> repair loop -> acceptance evidence -> release preparation.

Tasks requiring owner input are parked; independent tasks continue. Failed attempts have bounded retries, then escalate or park. When all meaningful permitted work is blocked, wait for a state change rather than busy-looping.

## Proposed GitHub model (pending owner decision)

main: stable verified code. dev: integrated work. Short-lived feature/fix branches: bounded worker assignments. GitHub issues/PRs carry work records. Integration serialized against tested commit SHAs; protect stable branch and prevent stale writes. Whether automatic stable merges or public release publication are allowed is undecided. GitHub Actions only where zero cost can be enforced; local testing is the default.

## Proposed stack (not selected)

Rust/Tokio controller, Rust desktop UI (egui candidate), SQLite, Ollama or another local inference runtime, Git/GitHub, rootless Podman or equivalent sandbox, OS credential store, structured RPC, Playwright for relevant web testing. Compare reusable agent runtimes and supported provider integrations before committing.

## Security invariants

No model has purchasing authority. Financial lock cannot be disabled by agents. No secrets in prompts/logs, unrestricted shell, personal browser profile, or blanket administrative access. External content and model outputs cannot grant permissions. Project data sent to providers must be scoped and approved according to owner policy. Stop/pause enforcement belongs to the controller, not a model prompt.

## Testing and evidence

Compile exact commit; run unit/integration/regression and applicable GUI, performance, installation and security checks. Capture environment, commands, exit status, logs and reproducible artifacts. Report skipped/blocked tests honestly. A passing test suite alone does not prove every requirement; map acceptance criteria to evidence.
