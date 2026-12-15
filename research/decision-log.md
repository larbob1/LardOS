# LardOS — Decision log and research queue

2026-12-14. Confirmed product decisions; technical choices remain subject to validation.

| ID | Area | Status | Decision |
|---|---|---|---|
| D01 | Local lead | Agreed | Semi-autonomous, single point of contact; park blockers and continue same-project work. |
| D02 | Workforce | Agreed | Dynamic scaling within resources, quotas and coordination capacity. |
| D03 | Reasoning | Agreed | Cloud does complex reasoning/coding; local model plans and coordinates. Defer cloud-dependent tasks when eligible capacity is exhausted. |
| D04 | Planning | Agreed | Start automatically after enough requirements; escalate significant changes. |
| D05 | Memory | Agreed | Durable local project history; share verified lessons, isolate private data. |
| D06 | Development | Agreed | GitHub-first, local PC mainly testing/coordination. |
| D07 | GitHub | Agreed | Automatic dev work; explicit approval before main merge and separately before release; automatic discovery of all accessible repositories; inactive repositories read-only; only active repository writable. |
| D08 | Testing | Agreed | Auto-generate tests, optional owner criteria; pass required tests before requesting main merge; headless/virtual display, real desktop with permission. |
| D09 | Autonomy | Agreed | Continue useful in-scope small tasks, deep bug hunting and tests; if approved development is completely blocked, research potential proposals within permitted resources; standby if exhausted. Persistent recovery. |
| D10 | Security | Agreed | No purchases; scoped repos/tools, personal files protected; trusted free dependencies only inside workspace; no host OS modifications or privilege elevation; dedicated configurable drive, minimum 2 GB free plus job headroom; no spillover. |
| D11 | Resources | Agreed principle | Hardware-aware scaling and defer demanding tests while PC busy; automatic gaming pause/resume with model unloaded; exact thresholds pending benchmarking. |
| D12 | UI | Agreed | Frozen corrected Revision 7: deep black/charcoal, off-white controls and meaningful status colors; dashboard active-project progress and approvals/blockers; square repository grid; permanent three-column workspace with integrated chat and Expand Chat, no collapsible or separate GitHub panel; nine-category Settings; logo returns to Dashboard; global red Stop All. |
| D13 | Concurrency | Agreed | Exactly one active project at a time, many workers within it; checkpoint before switching. |
| D14 | Self-development | Agreed | Dedicated LardOS project only, owner initiates; no automatic changes to live app; approval for merge/release/install; automatic rollback on failed installation. |
| D15 | Cloud access | Agreed goal / feasibility open | Maximum free cloud access, dedicated browser, one local interface; eligible authorized unattended integrations only, manual where required; provider failover, no extra spending. |
| D16 | Prototype | Agreed | First minimum usable app preconfigured with LardOS so owner can use it to develop itself. |

| D17 | Public-safe repository | Agreed | Keep source and documentation suitable for potential future publication; private runtime data and credentials stay outside Git; no separate publish mode or automatic visibility change. |
| D18 | Approvals | Agreed | Explain each proposal with research, exact changes, review/test evidence, risks and alternatives with pros/cons. |
| D19 | Model routing | Agreed | Research eligible models periodically, choose based on task fit and observed performance; independent reviewer required. |

| D20 | Pending approvals | Agreed | Continue unblocked development while waiting; refresh rationale and evidence; changed candidate requires fresh approval. |
| D21 | Scope and presence | Agreed | Work on explicitly activated project while owner is away; implement approved features and in-scope fixes/optimizations; ask before new features or changed intent. |
| D22 | Notifications | Agreed | Dashboard and workspace approvals/blockers; no desktop notifications. |
| D23 | Cloud context | Agreed | Automatically share relevant authorized active-project code when necessary with permitted providers, protecting secrets, personal and unrelated data. |
| D24 | Recovery | Agreed | Automatic backups and recovery of memory, settings, work and agent state on dedicated drive; same-drive backup cannot protect against disk failure. |
| D25 | Branch cleanup | Agreed | Automatically delete obsolete temporary branches only after successful verified integration; protect permanent branches and preserve untested or unique work. |
| D26 | Host isolation | Agreed | No host OS changes, privileged installs or system modifications; provision free tools inside dedicated workspace; block if impossible. |

| D27 | Refusal handling | Agreed | Resolve misunderstandings and technical failures for legitimate tasks; use permitted alternatives or safe local work when suitable; respect genuine safety and authorization limits and park unresolved tasks. |
| D28 | Replaceable local model | Agreed | Stable interchangeable model adapter; prioritize planning intelligence, reliable tool calls and legitimate task completion over speed while reserving resources for the host and tools. |

| D29 | Dynamic local model routing | Agreed provisional plan | Compare LFM2.5 8B for routine coordination and Qwen3.5 9B for complex planning/visual tasks under one consistent local lead identity. Shared durable state; one resident model by default; switch only when justified by benchmarks. Existing cloud worker and permission boundaries remain unchanged. |

| D30 | Inference runtime security | Agreed safeguards / provisional candidate | Evaluate llama.cpp with CUDA as the leading candidate; trusted and pinned artifacts, enforced filesystem and process isolation, least privilege, no public service or unnecessary network access, security patch review, owner-approved updates and rollback. No system modifications or fallback that weakens isolation. Runtime choice remains subject to validation. |

| D31 | Mandatory containment gate | Agreed | Unattended execution requires independent, non-destructive containment and permission tests to pass; fail closed on missing or failed evidence, revalidate relevant changes, and preserve emergency stop and recovery. No claim of zero risk. |

| D32 | Security-first governing rule | Agreed | Security and financial protection override model intelligence, performance, autonomy and convenience. Assume containment can fail; require independent protections including provider-side prevention of additional charges. On detected violation halt, isolate, review and revalidate before explicit restart. No unattended operation without validated safeguards. |

| D33 | Permission and rule-change requests | Agreed | Local lead may propose changes to configurable permissions, resource limits, workflows and feature scope with reasons, risks and alternatives. Owner approval is required and controller-enforced; no self-granting authority. Core security, zero spending, authorized access, host isolation and containment cannot be overridden by ordinary requests. |

| D34 | Modular cloud connectors | Agreed architecture | Central provider manager with stable versioned adapter contract, isolated built-in browser, task routing, security/financial gateway and durable recovery. Add approved compatible modules without rebuilding core; individually enable only verified authorized, zero-additional-cost connections. Codex and Copilot are provisional candidates. No unauthorized automation or restriction evasion. |

| D35 | Programming stack | Approved provisional choice | Rust core and Iced native UI preferred for maintainable continuous development; compare egui, keep isolated browser on demand, separate controller and GUI. Final UI selection requires prototype measurements and portable deployment validation; no self-approved installation or weakening security. |

| D36 | Layered memory and adaptive retention | Agreed policy / provisional implementation | Preserve important decisions, preferences, security rules, significant lessons, unfinished work and recovery evidence. Summarize or remove older low-value information as needed. Prefer SQLite with full-text and optional semantic retrieval; validate thresholds, project isolation and recovery. |

| D37 | Agent coordination | Agreed | One local lead is the only AI authorized to request computer operations through the independent controller. Dynamic cloud workers propose changes and tests, independent review and isolated testing precede integration, preserve checkpoints and require owner approval for main merges/releases. |
| D38 | Dedicated-drive isolation | Agreed boundary / provisional mechanisms | Confine LardOS-managed data and work to the selected 2 TB drive; deny other-drive and personal-file access, with only narrowly scoped read-only runtime dependencies and required devices/IPC. No external writes or weakening core safeguards via ordinary approvals. Evaluate existing rootless Linux isolation such as Bubblewrap and Landlock; block unattended operation until validated. |

| D39 | Portable installation and updates | Agreed policy / provisional implementation | Run from dedicated drive with no OS modifications, host services or elevated privileges. Stage and validate updates separately, require exact-version owner approval, retain last-known-good software and compatible recovery state, and roll back failures. Shut down and safely unmount before removal; recover unexpected disconnection. Packaging and host compatibility remain to be validated. |

| D40 | Self-development-first roadmap | Agreed | First functional milestone is a secure minimum usable app capable of developing its own repository after explicit owner activation and instruction. Build containment, local coordination/memory, cloud assistance, development/review/testing and minimal UI first; preserve all security and approval gates. Defer nonessential features. |
| D41 | Cloud-first reasoning and maintenance mode | Agreed | Cloud agents perform substantive reasoning, coding, debugging and review whenever eligible and available. With no eligible cloud, local lead inspects the project, runs existing tests, collects evidence, prepares tasks/prompts and checkpoints; defer substantive changes and complex reasoning. Resume only when authorized capacity and normal gates permit. No paid fallback or restriction evasion. |

| D42 | Phase 0 authority | Agreed | Research/planning/UI mockups only; explicit owner approval for any present repository, documentation, UI, architecture or functional change. Future autonomy does not apply to the current planning assistant. |
| D43 | Branch organization | Agreed | main stable, dev current approved development, version historical snapshots, research approved scope planning, proposals potential scope expansions. Legacy cleanup and branch protection remain separate. |
| D44 | Proposal governance | Agreed | Owner and AI may originate ideas; research when approved development is completely blocked within authorized capacity; surface mature proposals in Approvals & blockers. Owner approves, defers or denies; retain dispositions; no automatic scope or permission expansion. |
| D45 | Visual baseline | Agreed | Preserve corrected Revision 7 HTML, seven original revisions and the exact correction archive. No visual edits without explicit owner approval; only Projects grid and chat conversation may scroll. |

| D46 | No mandatory virtualization | Agreed | Never require BIOS/UEFI changes, hardware virtualization, administrator privileges, host package installations, kernel/driver or OS configuration changes. Native sandboxing is the primary research direction; VM acceleration is optional only when already available. Block unsupported capabilities instead of weakening protections. |
| D47 | Single-folder portable installation | Agreed | Extract and launch from one owner-selected LardOS directory. Keep all application-managed binaries, dependencies, settings, models, browser profiles, logs, caches, workspaces, backups and updates within it. Shut down and delete that directory to uninstall; no persistent host services, autostart, external managed files or system installation. Host-generated records and remote service data are outside direct control. |

| D48 | Linux-first cross-platform architecture | Agreed | Linux is the initial development and release platform; native Windows support is a mandatory future milestone after Linux stability. Maximize shared Rust code, modularize OS-specific security, preserve the approved UI, functional goals and single-folder portability; never weaken security for compatibility. Windows implementation is deferred, not authorized now. |

| D49 | Linux storage filesystem | Agreed support direction; native validation pending | Native ext4 is the primary supported Linux storage target. Direct exFAT is unsupported for primary application storage; FUSE-backed ext4 remains experimental only; Btrfs is deferred and NTFS may be reconsidered during Windows planning. No automatic formatting, repartitioning, elevated mounting or host configuration changes. Require an existing authorized compatible target; fail closed otherwise. Native ext4 portability, Git, persistence and recovery acceptance remain pending. See [filesystem validation](filesystem-validation-2026-12-14.md). |

| D50 | Built-in voice interaction | Agreed future feature; design and implementation deferred | Provide built-in voice dictation (speech-to-text) and spoken responses (text-to-speech) for the local AI lead. Preserve text interaction and existing security, financial and portability invariants. Research local/offline speech engines, microphone consent and privacy, resource consumption, audio lifecycle and accessibility before selecting an implementation. Not required for the first secure self-development milestone; no change to frozen Revision 7 or development authorization. Exact UI, activation mode, speech models, data retention and implementation schedule require further owner review. |

## Research queue
1. Benchmark local coordinator candidates on a representative Linux PC (16 GB RAM, 8 GB VRAM). Measure planning quality, structured tool reliability, unnecessary refusals on legitimate development tasks, correct handling of restricted operations, latency, RAM/VRAM and contention. Compare candidates without assuming benchmark results or choosing a final model before validation. Compare each single-model baseline with dynamic routing on the same workload and quantization settings; record task success, tool errors, cold/warm load and switch times on the dedicated HDD, end-to-end time, memory peaks, contention, state continuity and gaming pause/resume. Validate model artifacts, licenses and runtime support before installation. Test existing NVIDIA driver compatibility, portable deployment, controller-only communication, filesystem/network restrictions, malicious or malformed artifact rejection, shutdown/resource release and security update/rollback behavior without modifying the host.
2. Verify current provider eligibility, authorized integration methods, quotas, hard zero-cost controls and privacy from primary documentation. Desired providers include ChatGPT/Codex, Claude, DeepSeek and others; none validated here. No unauthorized automation or bypass.
3. Select native UI/runtime, scheduler/tool schema, persistent storage and sandbox. Confirm licenses, exact resource thresholds and test isolation.
4. Prototype end-to-end task, provider failure/recovery, exclusive project lease, stop/restart, approval gate and zero-cost enforcement.
5. Validate dashboard progress against evidence; test layouts full-screen and smaller sizes. Use the owner-approved corrected Revision 7 HTML as the visual baseline; neutral placeholders only. Earlier concepts are historical.
6. Choose license and exact package format; validate portable deployment, staged updates, migration/rollback and drive-disconnection recovery under D39.

7. Validate native ext4 on an existing authorized writable Linux target; carry forward the completed comparison and SQLite evidence without repeating settled alternative-filesystem tests. No formatting or host changes.
8. Research D50 future voice dictation and spoken responses: offline/local speech recognition and synthesis candidates, consent, audio isolation, resource budgets, licensing, portability, Gaming Mode and accessibility. Propose exact design separately; preserve the frozen UI and first-milestone scope.

Research only. No application implementation, actual live metrics or verified cloud integration claimed.

Public-safe repository and data-handling requirements: see [public-safety.md](public-safety.md).
