# LardOS — Product vision and requirements

Status: Research / pre-development. Baseline: 2026-12-14.

## Vision

A single local-first desktop application that manages autonomous software development projects. The owner describes a project, answers necessary questions, and the system researches, plans, delegates, develops, tests and prepares a working deliverable. One persistent local coordinator acts as the owner's interface; cloud models provide most difficult reasoning and coding. GitHub is the primary development record; the local PC is primarily for coordination, builds and testing.

## Owner-confirmed decisions

1. Semi-autonomous operation: routine engineering decisions are automatic. Major requirement changes, significant architecture changes and irreversible actions are escalated to the owner. Blocked tasks must not prevent unrelated useful work.
2. Dynamic workforce: no arbitrary fixed worker count. Scale within actual hardware resources, provider quotas, coordination capacity, task dependencies and safety constraints.
3. Cloud-assisted reasoning: the modest local model primarily communicates, coordinates and delegates. Cloud models provide most complex reasoning, research, planning, coding and debugging. Cloud output is untrusted and subject to deterministic policy and verification.
4. Automatic start: gather sufficient requirements, research and plan, then begin development without a separate plan approval. Ask only material owner questions.
5. Persistent memory: shared verified technical lessons and owner preferences; isolate project files, private conversations, credentials and sensitive information. Checkpoint work and recover context across sessions.
6. GitHub-first: cloud workers develop primarily against GitHub repositories; the local PC primarily builds, tests, benchmarks and coordinates. Workers lacking repository tools may return patches through the controller.
7. Zero additional service spending: existing ChatGPT subscription only; use eligible, authorized free cloud access and local models. No purchases, subscription upgrades, billing changes, paid API calls or automatic top-ups. Agents must not have the ability to purchase anything.
8. One clean interface: manage multiple projects and workers, view progress and logs, stop/pause/restart individual workers or all work.
9. Automatic project testing: build, launch, run applicable tests, collect evidence, send failures back to workers, and iterate. Never claim completion without evidence.

## Behavioral requirements

- Keep the coordinator service independent of the GUI; resume durable jobs after restart. Idle when no useful permitted work exists.
- Maintain an owner-question queue, dependency-aware task graph, bounded retries, and clear blocked/ready/running/verified states.
- Use authorized provider interfaces only; no account switching to bypass limits, undocumented extraction, or claims of unlimited free cloud inference. When cloud access is exhausted, execute known local work or park difficult tasks until access returns.
- Support a built-in browser for permitted provider use; unattended automation is conditional on documented authorization. Free web access is not equivalent to an authorized free API.
- Enforce zero-spending rules outside model prompts: no billing credentials, purchasing tools, unrestricted authenticated browser, or paid-capable autonomous endpoints unless demonstrably hard-disabled from incurring charges. Deny unknown costs.
- Restrict project access and execution via scoped credentials, isolated workspaces and mediated tools. No unrelated personal files, secrets or system modification by default.
- Completion is based on accepted requirements, test evidence, and documented limitations. Complex projects cannot be guaranteed to finish unattended or be bug-free.

## Provisional target and scope

Linux-first, free/open-source application proposed. Reference hardware for private benchmarking: Ryzen 7 3700X, RTX 5060 Ti 8 GB, 16 GB RAM, CachyOS. These details are planning assumptions, not minimum requirements. The repository is currently private. Research only; no implementation authorization yet.

## Not yet decided

GitHub main/release approval policy, local test isolation and dependency installation, detailed restart/pause semantics, security permissions, resource budgets, UI details, license and final technology stack. See decision log and research plan.
