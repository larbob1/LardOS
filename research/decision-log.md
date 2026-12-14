# LardOS — Decision log and research queue

2026-12-14. Confirmed product decisions; technical choices remain subject to validation.

| ID | Area | Status | Decision |
|---|---|---|---|
| D01 | Local lead | Agreed | Semi-autonomous, single point of contact; park blockers and continue same-project work. |
| D02 | Workforce | Agreed | Dynamic scaling within resources, quotas and coordination capacity. |
| D03 | Reasoning | Agreed | Cloud does most complex reasoning/coding; local model coordinates and can code locally for permitted tasks. |
| D04 | Planning | Agreed | Start automatically after enough requirements; escalate significant changes. |
| D05 | Memory | Agreed | Durable local project history; share verified lessons, isolate private data. |
| D06 | Development | Agreed | GitHub-first, local PC mainly testing/coordination. |
| D07 | GitHub | Agreed | Automatic dev work; explicit approval before main merge and separately before release; imported repositories only. |
| D08 | Testing | Agreed | Auto-generate tests, optional owner criteria; pass required tests before requesting main merge; headless/virtual display, real desktop with permission. |
| D09 | Autonomy | Agreed | Continue useful in-scope small tasks, deep bug hunting and tests; standby if exhausted. Persistent recovery. |
| D10 | Security | Agreed | No purchases; scoped repos/tools, personal files protected; trusted free dependencies, 50 GB reserve. |
| D11 | Resources | Agreed principle | Hardware-aware scaling and defer demanding tests while PC busy; exact thresholds pending benchmarking. |
| D12 | UI | Agreed | Fullscreen minimal grayscale, status colors only; dashboard active-project progress and approvals/blockers; square repository grid; expandable project workspace including agents; separate clean chat; Settings; global red Stop All. |
| D13 | Concurrency | Agreed | Exactly one active project at a time, many workers within it; checkpoint before switching. |
| D14 | Self-development | Agreed | Dedicated LardOS project only, owner initiates; no automatic changes to live app; approval for merge/release/install. |
| D15 | Cloud access | Agreed goal / feasibility open | Maximum free cloud access, dedicated browser, one local interface; eligible authorized unattended integrations only, manual where required; provider failover, no extra spending. |
| D16 | Prototype | Agreed | First minimum usable app preconfigured with LardOS so owner can use it to develop itself. |

## Research queue
1. Benchmark local coordinator candidates on primary PC (Ryzen 7 3700X, RTX 5060 Ti 8 GB, 16 GB RAM). Measure structured tool reliability, latency, context memory and contention. Alternate Atom PC not in scope.
2. Verify current provider eligibility, authorized integration methods, quotas, hard zero-cost controls and privacy from primary documentation. Desired providers include ChatGPT/Codex, Claude, DeepSeek and others; none validated here. No unauthorized automation or bypass.
3. Select native UI/runtime, scheduler/tool schema, persistent storage and sandbox. Confirm licenses, exact resource thresholds and test isolation.
4. Prototype end-to-end task, provider failure/recovery, exclusive project lease, stop/restart, approval gate and zero-cost enforcement.
5. Validate dashboard progress against evidence; test layouts full-screen and smaller sizes. Final UI mockups are conceptual and may contain extra navigation or illustrative numbers; written specification takes precedence.
6. Choose license, packaging and release/update process.

Research only. No application implementation, actual live metrics or verified cloud integration claimed.
