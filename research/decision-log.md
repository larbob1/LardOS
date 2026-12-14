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
| D07 | GitHub | Agreed | Automatic dev work; explicit approval before main merge and separately before release; automatic discovery of all accessible repositories; inactive repositories read-only; only active repository writable. |
| D08 | Testing | Agreed | Auto-generate tests, optional owner criteria; pass required tests before requesting main merge; headless/virtual display, real desktop with permission. |
| D09 | Autonomy | Agreed | Continue useful in-scope small tasks, deep bug hunting and tests; standby if exhausted. Persistent recovery. |
| D10 | Security | Agreed | No purchases; scoped repos/tools, personal files protected; trusted free dependencies; dedicated configurable drive, minimum 2 GB free plus job headroom; no spillover. |
| D11 | Resources | Agreed principle | Hardware-aware scaling and defer demanding tests while PC busy; automatic gaming pause/resume with model unloaded; exact thresholds pending benchmarking. |
| D12 | UI | Agreed | Fullscreen minimal grayscale, status colors only; dashboard active-project progress and approvals/blockers; square repository grid; expandable project workspace including agents; separate clean chat; Settings; global red Stop All. |
| D13 | Concurrency | Agreed | Exactly one active project at a time, many workers within it; checkpoint before switching. |
| D14 | Self-development | Agreed | Dedicated LardOS project only, owner initiates; no automatic changes to live app; approval for merge/release/install; automatic rollback on failed installation. |
| D15 | Cloud access | Agreed goal / feasibility open | Maximum free cloud access, dedicated browser, one local interface; eligible authorized unattended integrations only, manual where required; provider failover, no extra spending. |
| D16 | Prototype | Agreed | First minimum usable app preconfigured with LardOS so owner can use it to develop itself. |

| D17 | Public-safe repository | Agreed | Keep source and documentation suitable for potential future publication; private runtime data and credentials stay outside Git; no separate publish mode or automatic visibility change. |
| D18 | Approvals | Agreed | Explain each proposal with research, exact changes, review/test evidence, risks and alternatives with pros/cons. |
| D19 | Model routing | Agreed | Research eligible models periodically, choose based on task fit and observed performance; independent reviewer required. |

## Research queue
1. Benchmark local coordinator candidates on a representative Linux PC (16 GB RAM, 8 GB VRAM). Measure structured tool reliability, latency, context memory and contention.
2. Verify current provider eligibility, authorized integration methods, quotas, hard zero-cost controls and privacy from primary documentation. Desired providers include ChatGPT/Codex, Claude, DeepSeek and others; none validated here. No unauthorized automation or bypass.
3. Select native UI/runtime, scheduler/tool schema, persistent storage and sandbox. Confirm licenses, exact resource thresholds and test isolation.
4. Prototype end-to-end task, provider failure/recovery, exclusive project lease, stop/restart, approval gate and zero-cost enforcement.
5. Validate dashboard progress against evidence; test layouts full-screen and smaller sizes. Final UI mockups are conceptual and may contain extra navigation or illustrative numbers; written specification takes precedence.
6. Choose license, packaging and release/update process.

Research only. No application implementation, actual live metrics or verified cloud integration claimed.

Public-safe repository and data-handling requirements: see [public-safety.md](public-safety.md).
