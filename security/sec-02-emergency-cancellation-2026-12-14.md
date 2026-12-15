# SEC-02 — Explicit emergency cancellation feasibility

Date: 2026-12-14 (owner local date). Phase 0 research only. Evidence: owner-supplied normal-terminal command output, not independently reproduced by the cloud lead. Synthetic process IDs, invocation IDs, private paths and UID-specific cgroup paths omitted. No implementation or new requirements approved.

## Outcome

PASS for seven synthetic acceptance checks: active sandbox stop, cancellation below provisional two-second target, main process termination, cgroup removal, recorded descendant termination, unrelated witness survival and successful restart followed by another cancellation. This demonstrates feasibility of the selected Linux service-level mechanism, not production Stop All acceptance.

Prerequisites and prior evidence: [SEC-01](sec-01-containment-validation-2026-12-14.md), [RES-01](../investigations/resource-management/resource-enforcement.md). The SEC-02 tests used systemd and Bubblewrap; they did not load the SEC-01C Landlock/seccomp probe or production policy.

## Method and observations

SEC-02A: owner launched a transient user service (Type=exec, KillMode=control-group, CPUQuota=50%, MemoryMax=96M, MemorySwapMax=0, TasksMax=16, RuntimeMaxSec=60s, TimeoutStopSec=2s, collect). Bubblewrap unshared namespaces, cleared environment, bound /usr read-only with library symlinks, mounted /proc and minimal /dev, and launched a shell with two sleeping children. Service reported ActiveState=active, a main PID and ControlGroup. Explicit targeted systemctl stop returned; fish measured elapsed wall time 5.52 ms. Subsequent state inactive.

SEC-02B: independent ps query for recorded main PID returned column headings only; test for recorded cgroup directory returned status 1 (absent). No independent descendant inventory was collected before that first stop.

SEC-02C: Bash harness generated a unique unit name, started an unrelated shell-owned sleeping witness, and registered exit cleanup for only the test service and witness. The service used the same caps as SEC-02A except RuntimeMaxSec=30s. The harness waited for at least two sleeping children in the service cgroup, recorded all direct cgroup.procs entries, checked that the witness was not in that cgroup, and timed a bounded explicit stop. It checked every recorded /proc/PID absent, waited for the recorded cgroup directory to disappear and checked witness liveness. Repeated with the same unit name and a new service invocation. Both runs passed; five PIDs recorded in each invocation, all ten absent afterward. Witness survived both stops; harness reported PASS SEC-02C complete. Cleanup was registered, but post-exit witness reaping was not independently observed in the supplied output.

| Case | Wall elapsed | Recorded process check | Cgroup absent | Witness |
| --- | --- | --- | --- | --- |
| SEC-02A/B | 5.52 ms | Main PID absent | Yes | Not tested |
| SEC-02C first invocation | 7 ms | 5/5 absent | Yes | Alive |
| SEC-02C restart invocation | 6 ms | 5/5 absent | Yes | Alive |

Three successful explicit stops; arithmetic mean approximately 6.17 ms, range 5.52–7 ms. First timing used fish time; latter two Bash time around timeout/systemctl, rounded to milliseconds. These are command-return wall times on lightweight sleeping workloads, not complete controller-to-resource-release latency, stress benchmarks or guarantees. The two-second target is provisional research guidance, not a new owner-approved requirement.

## Outstanding limitations

- No CPU saturation, memory pressure, GPU context, browser, model, actual AI workload or full four-layer policy was exercised in SEC-02.
- Only direct service cgroup members recorded; no recursive nested cgroup inventory or adversarial escape test. PID absence and cgroup removal are point-in-time observations.
- One synthetic unrelated witness was checked for liveness, not all unrelated processes or their resource performance.
- No direct before/after CPU/RAM/VRAM usage benchmark, pending I/O durability, recovery of partially completed operations, forced-kill escalation, unresponsive controller, concurrent stop/start race or multi-service cancellation acceptance.
- Production controller must independently enforce target identity, authorization, bounded escalation, verified cleanup, durable state and fail-closed restart. These remain design and test requirements; no implementation authorized.

Next: SEC-03 GPU supervision research, then portable runtime and remaining security acceptance. Preserve all prior resource evidence and approved decisions.
