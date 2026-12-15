# SEC-03 — GPU supervision feasibility and deferred hardware validation

Owner local date: 2026-12-14. Phase 0 research only. Evidence: owner-supplied normal-terminal outputs; not independently reproduced by the cloud lead. Personal paths, GPU UUID, process IDs and service invocation IDs omitted. No production acceptance, new hardware requirement or implementation authority implied.

## Conclusion

Six of seven exploratory GPU checkpoints passed on the reference NVIDIA Linux host. Hard VRAM enforcement without administrator access is unverified. The owner agreed to stop further hardware-specific research for now and prioritize application specifications. Preserve the evidence, defer additional device-specific experiments to prototype validation, and design capability discovery rather than assuming NVIDIA, a specific VRAM size, or a particular Linux distribution. Mandatory security and resource acceptance is not waived.

## SEC-03A/B — discovery and direct library access

Reference GPU: GeForce RTX 5060 Ti, driver 620.85.02, NVIDIA-reported CUDA UMD version 13.5, 8151 MiB reported total, 735 MiB used, 7025 MiB free (reported values do not sum exactly to total), utilization 4%, memory utilization 6%, 45 C, 18.93 W. Unprivileged nvidia-smi query and compute process listing worked. Desktop graphics processes also appeared in the general process table; compute-only listing did not include every graphics process. Existing libnvidia-ml.so.1 and libcuda.so.1 were found, and NVIDIA device nodes were visible; device mode bits alone do not prove all operations authorized. Python ctypes loaded NVML, initialized successfully, enumerated one device and read its name; shutdown returned 0. No packages installed.

## SEC-03C — query overhead

Direct NVML memory query at 250 ms intervals, 40 samples, 10.01 s elapsed, 0.007756 s process CPU, 0.0775% of one logical CPU, average query 0.1773 ms, maximum 0.2179 ms, final used memory 1121 MiB, shutdown 0. This is one small idle-host benchmark of memory queries only; no full monitoring loop, graphics impact or other vendor measured.

## SEC-03D — allocation and process attribution

A bounded owned Python worker used the existing CUDA driver API to allocate 64 MiB, emitted readiness after successful allocation, then slept. NVIDIA compute accounting identified its PID and reported 192 MiB total for the worker (128 MiB above requested allocation, not a universal context overhead guarantee). Terminating and reaping only the owned process removed its GPU accounting entry after 130.81 ms from termination initiation. No intensive GPU computation. Entry disappearance alone did not establish global VRAM reclamation.

## SEC-03E — service cancellation and reclamation

Unique rootless transient systemd service, Type=exec, KillMode=control-group, CPUQuota=50%, MemoryMax=512M, MemorySwapMax=0, TasksMax=64, RuntimeMaxSec=30s, TimeoutStopSec=2s. Used an existing Python/CUDA worker with one 64 MiB requested allocation. This isolated GPU reclamation behavior: no Bubblewrap/Landlock/seccomp production containment exercised.

| Measurement | First run | Revised readiness run |
| --- | --- | --- |
| Baseline global used | 731 MiB | 732 MiB |
| Owned process reported | 10 MiB | 192 MiB |
| Active global used | 759 MiB | 933 MiB |
| Increase | 28 MiB | 201 MiB |
| Stop command wall time | 163.89 ms | 163.92 ms |
| GPU accounting removal from stop initiation | 182.23 ms | 185.41 ms |
| Final global used | 731 MiB | 733 MiB |
| Global reduction | 28 MiB | 200 MiB |
| Final minus baseline | 0 MiB | 1 MiB |
| Recorded process/cgroup absent | Pass | Pass |
| Reclamation acceptance | Inconclusive | Pass |

First run detected a process before verified allocation readiness; do not claim full allocation reclamation from that run. Revised worker emitted ALLOCATION_READY_64_MIB after successful CUDA allocation, and controller observed that journal signal and at least 64 MiB of owned GPU accounting before stopping. The revised test passed its provisional threshold (global increase at least 64 MiB and final within 32 MiB of baseline). Observed reduction was 200/201 = 99.5% of global increase, not proof of exactly that percentage of the worker allocation; other desktop workloads can change. No intensive compute, actual model inference, adversarial workload, gaming latency or multi-GPU tests.

## SEC-03F — hard enforcement capability discovery

Read-only owner output: root cgroup.controllers includes dmem, dmem.capacity reports NVIDIA vidmem capacity 8546942976 bytes, nvidia-smi memory-limits help advertises get and soft/hard limit options. Query of current user cgroup returned Not Supported. Root controller existence and CLI support do not prove delegated access or working limits. No limit writes or privilege changes attempted. The proposed next hierarchy inspection (SEC-03F-2) was deferred before execution at the owner's change of priorities. No hard VRAM cap claimed; exact reason for Not Supported unresolved.

## Architecture implications (recommendations, not new approved decisions)

- Define platform-neutral resource discovery with explicit supported/unavailable/unknown states. NVIDIA NVML is one validated reference adapter for basic queries; other vendors, CPU-only operation and future Windows adapters are not validated.
- Separate observations, cooperative budgets, admission control and reactive cancellation from kernel/driver-enforced hard ceilings. A polled threshold cannot prevent temporary overshoot. Do not promise hard limits or bypass mandatory requirements when unavailable.
- Attribute only controller-owned workloads using verified process/service identity; never terminate arbitrary GPU processes. Account for context and runtime headroom, shared desktop consumption and unavailable telemetry.
- If a required budget or isolation guarantee cannot be established, block the affected capability. Design the fallback policy for owner review; no host modifications, administrator dependency or weakened security.
- Validate actual model unload, compute contention, complete isolation with GPU devices, multi-vendor and multi-host behavior, hard-limit support/delegation and controller-level stop/recovery during the appropriate prototype/release acceptance stage. Gaming Mode remains unverified under actual load.
- Existing [SEC-01](../../security/sec-01-containment-validation-2026-12-14.md), [SEC-02](../../security/sec-02-emergency-cancellation-2026-12-14.md) and [mandatory gate](../../security/acceptance-criteria.md) remain authoritative for their respective scope.

Next priority: application controller specification, agent coordination, scheduling, authorized provider and zero-cost policy, permission/approval system, durable memory, portability, recovery and final architecture review. Further reference-hardware experiments deferred; no implementation approval.
