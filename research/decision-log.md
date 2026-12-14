# LardOS — Decision log and research queue

Date: 2026-12-14. Owner-confirmed decisions are distinct from assistant proposals.

| ID | Area | Status | Decision |
|---|---|---|---|
| D01 | Local lead | Agreed | Semi-autonomous; continue unrelated useful work when blocked; queue owner questions. |
| D02 | Workforce | Agreed | Dynamic number of cloud workers within PC, provider and coordination capacity. |
| D03 | Reasoning | Agreed | Local coordinator communicates for owner; use cloud models for most reasoning and coding. |
| D04 | Planning | Agreed | Begin development automatically after sufficient requirements gathering. |
| D05 | Memory | Agreed | Share verified technical learning; isolate project files and sensitive information. |
| D06 | Development | Agreed | GitHub-first; local PC primarily for project testing and coordination. |
| D07 | GitHub policy | Open | Stable-branch merges and release publication authority. |
| D08 | Automated testing | Open | Detailed validation scope, sandbox and acceptance gates. |
| D09 | Autonomous execution | Open | Pause/stop/restart and recovery semantics. |
| D10 | Security | Open | Detailed permissions; zero purchase authority is already mandatory. |
| D11 | Resource management | Open | Resource thresholds, quota scheduling and concurrency controls. |
| D12 | UI | Open | Dashboard, owner inbox, project controls and session views. |

## Non-negotiable constraints

Existing ChatGPT subscription is the only intended paid AI service. Free cloud agents are a core goal, not optional. No additional purchases or authority to purchase. Use provider-supported free access only; do not bypass account limits. Persistent local lead, automatic testing and easy stop/restart are required.

## Research questions (not yet verified)

- Which current ChatGPT/Codex subscription interfaces permit programmatic access and what quotas/fallback behavior are supported?
- Which Claude, DeepSeek, Gemini, Copilot, Groq and other providers have authorized free programmatic interfaces, and what eligibility, terms, data handling, quotas and hard cost controls apply? Free websites may only support manual use; verify each before implementation.
- Can a lightweight local model reliably route structured requests and resume jobs within reference hardware constraints? Benchmark candidate models, context lengths, VRAM and CPU contention.
- Can cloud workers reliably operate on GitHub via scoped APIs or patch relay, including conflict resolution and evidence-based merge gates?
- How to ensure agents cannot incur charges indirectly via CI, package registries, hosted services or billing-enabled provider accounts?
- What existing open-source agent runtimes, workflow engines and test systems can be reused? Check licensing and maintenance.
- How to isolate untrusted builds/GUI testing and handle project secrets, malicious instructions and resource exhaustion?

## Research exit criteria (proposed)

Document provider matrix with dated primary sources and authorized integration methods; validate zero-cost safeguards and security design; benchmark local coordinator; prototype one delegated task, durable recovery and test-feedback loop; resolve remaining owner decisions before full implementation.

No application code, implementation claims, or provider feasibility claims are established by these notes.
