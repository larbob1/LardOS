# Research queue

Canonical operational queue; no new approval. Original queue from the D01–D50 decision log preserved below, with current disposition separately stated. [Original snapshot](https://github.com/larbob1/LardOS/blob/81276d53360b1ca55febf270299c877c37975cd0/research/decision-log.md).

## Current priorities (owner-agreed research direction)

Prioritize application specifications rather than additional reference-PC experiments. This reorders research only, not approved product scope, phase gates or implementation authorization.

| Order | Research deliverable | Priority |
| --- | --- | --- |
| 1 | Controller architecture and component interfaces; capability and platform boundaries | Critical |
| 2 | Agent coordination and communication | Critical |
| 3 | Durable task scheduling and autonomous workflow | Critical |
| 4 | Authorized cloud provider integration, eligibility, privacy and independently verified zero-cost enforcement | Critical |
| 5 | Permissions, approvals and authorization | Critical |
| 6 | Persistent memory and database design | High |
| 7 | Portable installation and dependency management | High |
| 8 | Failure recovery and self-development | High |
| 9 | Cross-platform compatibility design (Linux first; Windows later under D48) | High |
| 10 | Final architecture audit and development plan for explicit owner approval | Critical |

SEC-01 and SEC-02 synthetic feasibility passed. SEC-03 monitoring and reclamation evidence preserved; unprivileged hard VRAM enforcement unresolved. Further device-specific experiments, actual model performance, native ext4 validation (D49; authorized existing target required), native GUI/browser/accessibility, Gaming Mode under load and full production security/resource validation remain outstanding; schedule them at the appropriate prototype/acceptance stage. Do not waive any mandatory gate or assume universal compatibility from one host. Resolve any pre-development feasibility blocker before authorizing affected work. No host changes, downloads or functional implementation authorized. Keep approved visual baseline unchanged; D50 voice research deferred.

## Original research queue (preserved)

1. Benchmark local coordinator candidates on a representative Linux PC (16 GB RAM, 8 GB VRAM). Measure planning quality, structured tool reliability, unnecessary refusals on legitimate development tasks, correct handling of restricted operations, latency, RAM/VRAM and contention. Compare candidates without assuming benchmark results or choosing a final model before validation. Compare each single-model baseline with dynamic routing on the same workload and quantization settings; record task success, tool errors, cold/warm load and switch times on the dedicated HDD, end-to-end time, memory peaks, contention, state continuity and gaming pause/resume. Validate model artifacts, licenses and runtime support before installation. Test existing NVIDIA driver compatibility, portable deployment, controller-only communication, filesystem/network restrictions, malicious or malformed artifact rejection, shutdown/resource release and security update/rollback behavior without modifying the host.
2. Verify current provider eligibility, authorized integration methods, quotas, hard zero-cost controls and privacy from primary documentation. Desired providers include ChatGPT/Codex, Claude, DeepSeek and others; none validated here. No unauthorized automation or bypass.
3. Select native UI/runtime, scheduler/tool schema, persistent storage and sandbox. Confirm licenses, exact resource thresholds and test isolation.
4. Prototype end-to-end task, provider failure/recovery, exclusive project lease, stop/restart, approval gate and zero-cost enforcement.
5. Validate dashboard progress against evidence; test layouts full-screen and smaller sizes. Use the owner-approved corrected Revision 7 HTML as the visual baseline; neutral placeholders only. Earlier concepts are historical.
6. Choose license and exact package format; validate portable deployment, staged updates, migration/rollback and drive-disconnection recovery under D39.

7. Validate native ext4 on an existing authorized writable Linux target; carry forward the completed comparison and SQLite evidence without repeating settled alternative-filesystem tests. No formatting or host changes.
8. Research D50 future voice dictation and spoken responses: offline/local speech recognition and synthesis candidates, consent, audio isolation, resource budgets, licensing, portability, Gaming Mode and accessibility. Propose exact design separately; preserve the frozen UI and first-milestone scope.
