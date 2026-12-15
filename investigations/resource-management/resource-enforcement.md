# RES-01 — Linux resource enforcement feasibility

Date: 2026-12-14. Phase 0 research only; no functional implementation authorized. This report supplements the [Phase 0 audit](../../audits/phase-0-audit-2026-12-14.md), which preserves the earlier evidence. All local measurements below are owner-supplied terminal output or a reported Codex result, not independently reproduced by the cloud research agent. Host: existing CachyOS Linux, KDE Konsole, cgroup v2; see audit for reference hardware. Personal paths, process identifiers and invocation IDs omitted.

## Environment and failed approach

- Codex environment: target test directory and visible cgroup mount read-only; user systemd manager unreachable (Operation not permitted). All enforcement probes blocked; no workers or transient units started. No bypass attempted.
- Normal terminal: systemd-run --user --scope with MemoryMax=128M, MemorySwapMax=0, CPUQuota=50%, TasksMax=8 returned effective cpu.max=50000 100000, memory.max=134217728, memory.swap.max=0, pids.max=8.
- Two three-second CPU probes in terminal-launched scopes lost the original cgroup path before final cpu.stat read. The second used a single Python process, excluding the extra timeout subprocess as a necessary cause. Neither measured enforcement.
- A five-second membership probe (20 samples, 250 ms apart) showed migration from the transient scope to Konsole's tab scope at sample 8 (~2 seconds). The process survived, so scope existence and initial settings alone are insufficient. The component responsible for migration was not independently proven. KDE bug 521080 (https://bugs.kde.org/show_bug.cgi?id=521080) was identified during discussion as a possible match, not an established host diagnosis. No service was disabled or host setting changed.

## Transient user service results

Use existing systemd user manager, transient service (not --scope), Type=exec, --wait --pipe --collect, CPUQuota=50%, MemoryMax=128M, MemorySwapMax=0, TasksMax=8, bounded RuntimeMaxSec. No persistent installed service, elevation, BIOS or host configuration change. All probes were synthetic, sequential and bounded.

| Test | Evidence | Result |
| --- | --- | --- |
| Stable membership | 20 samples at 250 ms; same service cgroup throughout; runtime 5.039 s, CPU 28 ms, peak 6.4 M, swap 0, exit 0 | PASS on tested host/window |
| CPU enforcement | cpu.max=50000 100000; cpu.stat usage_usec 20381 to 1512928, nr_periods 1 to 31, nr_throttled 0 to 30, throttled_usec 0 to 1495622; membership unchanged at final sample; service runtime 3.041 s, CPU 1.517 s (~49.9% of one core), peak 6.2 M, exit 0 | PASS |
| Memory enforcement | verified memory.max=134217728 and memory.swap.max=0; host headroom preflight >1 GiB; one child attempted at most 160 MiB allocation; OOMPolicy=continue; child exit -9; memory.events max 0 to 39, oom 0 to 1, oom_kill 0 to 1, oom_group_kill 0; service peak 128 M; parent exit 0 | PASS |
| Swap | effective memory.swap.max=0, memory.swap.current=0, reported peak swap 0 during memory probe | PASS for observed configuration and test; not a general swap-stress benchmark |
| Task enforcement | pids.max=8; seven worker threads created plus main thread; eighth rejected; pids.current=8, pids.events max 0 to 1; all workers joined, exit 0 | PASS |
| Inheritance and shutdown | parent and synthetic sleep child had identical service cgroup; KillMode=control-group, RuntimeMaxSec=5s, TimeoutStopSec=2s; expected timeout result, main SIGTERM, service runtime 5.070 s; subsequent ps returned header only and systemctl --user is-active returned inactive | PASS for tested child and automatic timeout path |

Initial RES-01 milestones complete: group creation, effective limit checks, stable service membership, CPU, RAM/zero-swap observation, task limit and descendant termination/cleanup. The scope creation/configuration milestones refer to earlier scope observations; terminal-launched scopes failed stability and are not recommended.

## Provisional recommendation (not an approved architectural change)

Transient systemd user services with cgroup v2 are the leading Linux workload supervision candidate on this host. Use the service manager to launch workloads instead of relying on terminal-launched scopes. A future controller must preflight required controllers and effective limits, verify workload and descendant placement, detect loss of containment and fail closed, bound lifetime and cancellation, and verify cleanup. Unexpected migration, unavailable user manager, or missing controllers must block affected jobs without host modifications or an unrestricted fallback. Avoid conflating cgroup resource limits with filesystem/network/credential isolation. A transient runtime unit is not a persistent host service; portability and single-folder management must still be validated.

## Outstanding evidence

- Production controller/GUI emergency Stop All, explicit cancellation (not just timeout), uncooperative children, race conditions, unexpected migration during long-running jobs, combined sandbox/service behavior and cross-host compatibility remain untested.
- CPU/RAM/task quotas are not GPU VRAM limits, disk quotas or independent security boundaries. Production budgets, aggregate workloads, Gaming Mode and GPU supervision remain open.
- Full native sandbox security acceptance, storage selection, portable dependency compatibility, cloud financial/eligibility controls and actual implementation remain open. No unattended execution authorization.
- Next task FS-01: non-destructive filesystem and portable dependency compatibility research; preserve exFAT drive and prior test evidence. No formatting, host changes or privilege elevation. No UI or other document changes authorized by this report.
