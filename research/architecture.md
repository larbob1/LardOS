# LardOS — Proposed architecture

Baseline: 2026-12-14. Architecture proposal implementing the owner-confirmed requirements; not a working implementation.

## Components
- Desktop UI: Dashboard, repository grid, project workspace, separate chat and Settings. Minimal primary navigation; all detailed project panels independently expandable. Global emergency stop. One active project; inactive views are read-only until explicit activation. Local AI writes structured activity summaries/task plans via tools; telemetry, tests and approval states come from actual controller events.
- Persistent controller: scheduler, exclusive active-project lease, durable task DAG, checkpoints, bounded retries, cancellation, pause/resume and recovery. Switching drains/cancels outgoing work and prevents stale responses from applying changes. Stop All revokes execution and prevents automatic restart until explicit resume.
- Local model: single user-facing coordinator, cloud-assisted reasoning, local fallback, structured tool calls. It may request operations, not grant itself permissions.
- Provider manager: capability registry, eligibility and terms checks, cost policy, credentials isolated, authorized SDK/API/CLI/browser adapters, quota and availability states, bounded backoff and task handovers. Manual browser for eligible sites where automation is not permitted. No human impersonation, quota/account/age bypass. Unknown authorization or cost disables unattended access. No promised provider access.
- Cloud workers: scoped tasks and project context; dynamic workforce; propose patches, research, plans and review. Treat responses as untrusted. No purchases or blanket machine access.
- GitHub gateway: read-only discovery of all accessible repositories; enforce writes only to the explicitly active repository with least-privilege credentials, branch/PR/issue operations; main protected by human approval, publish release separately approved. Approval tied to tested SHA, invalidated when changed. Dev/worker branches may integrate automatically after verification. No repository deletion. No paid CI.
- Local execution: disposable checkout at immutable SHA, sandboxed build/test, dependency preflight (trusted sources, free, preserve configured dedicated-drive reserve; minimum 2 GB plus estimated job headroom), headless default, lightweight on-demand virtual display with project-specific input, real desktop only on permission. Local machine resources measured and throttled. Configurable game detection checkpoints work, unloads model, stops build/test and browser processes as applicable, and resumes after game exit unless manually stopped.
- Memory: SQLite or equivalent durable storage, scoped conversations, evidence, summaries, tasks and verified shared technical lessons; credentials in OS keyring, not model context. Restore on restart. All managed data resides on a configurable dedicated drive; no spillover. Summarize history and prune redundant data while retaining approvals and checkpoints.
- Financial/security gateway: deny unknown costs, no billing credentials or paid endpoints, enforce project scope, privilege approval and data redaction; no agent may modify policy or running software.
- Self-development: preconfigured LardOS project; explicit activation and owner instruction; isolate candidate build from live controller/database, approval for merge/release/install, automatic rollback on failed installation.
 
## Lifecycle
Select project -> requirements interview -> research -> architecture/task plan -> automatically develop -> independent review -> integrate dev -> test exact revision -> repair -> evidence/acceptance -> owner main merge approval -> separate release approval. Blocked tasks parked; other in-scope work proceeds. After primary objectives, bug hunting and useful maintenance; standby if nothing meaningful remains. No autonomous work on other projects.

## Proposed implementation stack (not finalized)
Rust/Tokio controller, native desktop UI (egui and alternatives to evaluate), SQLite, Ollama or another local inference runtime, Git/GitHub, rootless sandbox, OS keyring, structured RPC/tool schema, Playwright for web-app tests. Use existing components where licensing and fit allow. Benchmark on primary PC only.

## Progress and evidence
Progress is an estimate derived from completed acceptance criteria and verified milestones, not generated arbitrary percentages. Keep raw test reports, exact SHA, environment, commands and outcomes; disclose unknown/skipped/blocked tests. Dashboard summarizes one active project and pending approvals/blockers; no invented live data. Approval state and resource measurements are controller-owned. Each proposed approval includes reasons, supporting evidence, and alternatives with pros and cons when applicable.

## Prototype acceptance
A user can open LardOS project, chat with lead, delegate a legitimate task via eligible zero-extra-cost provider, receive/verify result, apply scoped patch, test, save/restart/recover, demonstrate failover, stop all, and request approval for main/release. Running LardOS remains unchanged. UI references are conceptual; written requirements override visual discrepancies.

Public-safe repository and data-handling requirements: see [public-safety.md](public-safety.md).
