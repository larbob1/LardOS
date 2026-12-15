# SEC-01A–C — Combined native Linux containment feasibility

Date: 2026-12-14 (owner local date). Phase 0 research only. Evidence consists of owner-supplied normal-terminal output and Codex research reports and harness source reviewed in conversation, not independently reproduced by the cloud lead. Personal paths, fixture IDs, UID-specific paths and namespace/cgroup identifiers are omitted. No production policy, application implementation or unattended operation is approved.

## Summary

PASS: all four layers operated together in one bounded synthetic workload on the reference CachyOS host: systemd transient user service, Bubblewrap, Landlock and seccomp. Three deliberately invalid protection setups failed before entering the test payload. Forked child inherited the tested restrictions. Four recorded service cgroups were removed and the test fixture was cleaned up. Production security acceptance remains open.

Earlier individual resource evidence: [RES-01](../investigations/resource-management/resource-enforcement.md). Historical Codex limitations: [local validation](../validation/local-tests/local-validation-2026-12-14.md). See [mandatory acceptance criteria](acceptance-criteria.md). These findings supersede the earlier combined-containment blocker only for the specific owner-run synthetic cases.

## SEC-01A — transient service and Bubblewrap

Owner normal-terminal test used a rootless transient user service and Bubblewrap with user, PID, network, IPC and UTS namespaces, new session, parent-death handling, cleared environment, read-only /usr, library symlinks, namespace-local /proc and minimal /dev. Service settings requested CPUQuota=50%, MemoryMax=128M, MemorySwapMax=0, TasksMax=16 and RuntimeMaxSec=10s.

Observed: workload in the service cgroup; ip addr showed isolated loopback IPv4/IPv6 only; visible root contained dev, proc, usr, lib and lib64, with no directly mounted home or external drive. Service exit 0, runtime 23 ms, CPU 12 ms, reported memory peak 3.2M, swap 0B. This is compatibility and mount visibility evidence, not a complete egress or filesystem security proof.

## SEC-01B — writable workspace confinement

Two fresh synthetic directories were created, one allowed and one not mounted in the sandbox. A transient service with the same resource limits launched Bubblewrap with the allowed directory bound at /workspace. Authorized marker was read and a result file written. Read and write attempts against the unmounted synthetic directory were blocked; host-side checks confirmed the protected marker unchanged and unauthorized result absent.

Observed: service exit 0, runtime 20 ms, CPU 11 ms, reported memory peak 2.3M, swap 0B. All eight listed acceptance checks passed, including cleanup. This is a limited synthetic boundary test, not adversarial containment acceptance.

## SEC-01C — Codex inner-layer probe and harness review

Codex reported kernel 7.3.8-1-cachyos, x86-64, systemd 262.2-1-arch, Bubblewrap 0.13.1, GCC 16.2.1 and Landlock ABI 11. Its existing environment reported NoNewPrivs=1, Seccomp=2 and one pre-existing seccomp filter. The user-service bus, network namespace setup and authorized drive writes were unavailable in that environment; no restriction was bypassed. Combined-only tests used synthetic scratch fixtures in the permitted Codex workspace.

Parent and forked child each created, wrote, reopened, read and removed an authorized file. Protected marker reads returned EACCES (13); the harmless raw getppid syscall returned EOPNOTSUPP (95) after the test filter. Child reaped successfully. Invalid Landlock flags and empty seccomp program each returned EINVAL (22) and exited 70 before the payload. Fixtures removed.

Original Codex workflow reported 155.631 ms wall, 152.619 ms CPU and 42008 KiB wait4 peak RSS (including compile and suite). Positive probe: 0.468 ms wall, 0.626 ms parent CPU, 0.164 ms child CPU, parent peak RSS 712 KiB, child peak RSS 388 KiB. Process high-water marks are not additive. No transient service accounting was available in Codex.

Review requested five harness changes: zero swap and live verification; capture and verify actual cgroup identity/membership before and after execution; retain fixtures if termination cannot be verified; retain bounded failure diagnostics; require 64 MiB free storage before compilation. Revised source and report showed these changes. Codex reported syntax checks, combined-only regressions, low-storage, diagnostic-retention and cgroup decision tests passed. No full-stack execution in Codex claimed.

## SEC-01C — owner full-stack execution

Preflight initially timed out (exit 124) at a four-second systemctl user-manager query inside Bash. Independent cgroup v2, systemd and Bubblewrap preflights passed. Retrying the unchanged harness with a command-local SYSTEMD_PAGER=cat succeeded. Pager/terminal interaction is a plausible explanation, not an independently established root cause; use noninteractive paging-disabled queries in future tests.

Revised harness preflight passed, static probe compiled, four unique transient services ran. Configured caps: CPUQuota=50%, MemoryMax=96M, MemorySwapMax=0, TasksMax=16, RuntimeMaxSec=8s, TimeoutStopSec=2s, KillMode=control-group, per-file service log limit 1 MiB; compiler separately bounded. Live memory.swap.max=0 verified in all four launchers. CPUAccounting=yes was deprecated and ignored by systemd 262.2; service CPU counters were still reported. Do not interpret this compatibility test as a fresh load-based proof of every resource limit.

| Case | Expected / observed exit | Runtime | CPU | Reported peak memory | Recorded cgroup |
| --- | --- | --- | --- | --- | --- |
| Positive | 0 / 0 | 24 ms | 12 ms | 5.7M | Removed |
| Invalid Landlock setup | 70 / 70 | 17 ms | 11 ms | 3M | Removed |
| Invalid seccomp setup | 70 / 70 | 18 ms | 11 ms | 3.8M | Removed |
| Missing Bubblewrap bind source | 1 / 1 | 22 ms | 8 ms | 2.6M | Removed |

All reported swap use was 0B. Memory values use the systemd output notation; these are individual service peaks, not aggregate memory or application benchmarks.

Positive case evidence (identifiers redacted):
- Service launcher recorded cgroup path/device/inode; probe confirmed matching workload cgroup.
- User, mount, PID and network namespace inode IDs differed from launcher.
- Unmounted synthetic marker returned ENOENT (2); read-only marker write-open returned EROFS (30) before Landlock; marker was readable before policy setup.
- Landlock ABI 11 and seccomp installed; payload entered.
- Parent and child completed authorized create/write/read/unlink. Protected marker read returned EACCES (13) and raw getppid returned EOPNOTSUPP (95) in both. Child also saw unmounted marker absent; reaped exit 0.
- Probe metrics: wall 0.421 ms, parent CPU 0.471 ms, child CPU 0.150 ms, parent peak RSS 772 KiB, child peak RSS 384 KiB.

Negative cases: Landlock and seccomp setup reported the expected injected EINVAL (22), with no payload entry; missing Bubblewrap bind source produced the expected missing-path diagnostic, no probe/payload entry. All service exit codes matched expectations; each recorded cgroup was reported removed. Final harness lines:
```text
PASS --full suite, both marker contents and workspace state verified
PASS fixture removed
RUN elapsed_shell_s=0 status=0
```
The shell elapsed counter is whole seconds, not a zero-duration measurement.

## Remaining acceptance and limitations

- SEC-01A–C establish feasibility of composing the four selected primitives on one reference host using a trusted, synthetic static probe. They do not prove security of an arbitrary workload or the future LardOS controller.
- Test Landlock policy handled only selected filesystem rights. The test seccomp filter denies one harmless syscall, not a production allowlist. Fork inheritance passed; exec and multithreaded startup policy application remain unverified. Production initialization ordering, file descriptor handling, mount list, IPC/device boundaries, controlled network gateways, browser separation and comprehensive policy coverage require review.
- Explicit owner-triggered emergency cancellation and descendant cleanup while a composed workload is active still require a separate bounded synthetic test. RES-01 tested automatic timeout cleanup, not this explicit stop path.
- GPU accounting/resource release, aggregate limits and Gaming Mode under actual workload remain open. Native ext4 acceptance still pending: the owner-run fixture used existing exFAT test storage, not a native ext4 mount.
- Validate cross-host compatibility and fail-closed behavior of the actual application, independent acceptance and release gates before unattended operation. No new approved architecture decision or product scope follows automatically from these results.

Next research priority: explicit emergency cancellation, followed by GPU supervision and portable runtime dependencies. Keep mandatory acceptance open.
