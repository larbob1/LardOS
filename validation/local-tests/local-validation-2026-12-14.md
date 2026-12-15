LardOS Phase 0 local validation

December 14, 2026 · Prepared for the cloud research lead · Research and validation only

## 1. Executive summary

**Phase 0 remains open.** This session verified read-only access to synthetic fixtures on the dedicated exFAT drive and the mounted fuse2fs image, exercised SQLite 3.55.0 in memory, measured a small monitoring loop, and checked the frozen Revision 7 source and host dependency inventory. The strongest remaining blockers are writable tests on the authorized drive, combined native containment and cgroup supervision, and GPU and browser execution. The environment exposes both test mounts read-only, rejects access to the user systemd manager, and omits the NVIDIA device nodes. Historical normal-terminal results show that the latter two capabilities were available on the host.

**Recommendation for research** is native ext4 as the leading Linux data-volume candidate and Btrfs as the alternative. Both need dedicated-drive validation. Keep direct exFAT as the existing comparison baseline and fuse2fs as a research fixture. Carry RES-01 forward and use transient user services for the next integrated containment test. Preserve Iced as the provisional UI lead and compare egui under the same acceptance criteria.

## 2. Reference hardware, environment, and baseline

| Item | Observation |
| --- | --- |
| Host | CachyOS x86-64, Linux 7.3.8-1-cachyos, AMD Ryzen 7 3700X, 8 cores and 16 logical CPUs |
| Headroom at preflight | 15,903 MiB RAM total, 9,901 MiB available. Swap 15,902 MiB total, 1 MiB reported used. CPU PSI some avg10 0.02%, memory and I/O some avg10 0.00%. Single snapshot. |
| GPU | Reference RTX 5060 Ti, 8 GB nominal. Prior normal terminal reported 8,151 MiB VRAM and a sample with 762 MiB used. Kernel driver version 620.85.02 visible locally and matches historical evidence. Current free VRAM unknown. Codex `nvidia-smi` exit 9, with `/dev/nvidiactl` and the checked DRM render node absent. |
| Authorized storage | Dedicated exFAT `LardOS-Test` and existing `test-mount` submount are readable, read-only, `nosuid,nodev` in this session. Free bytes 1,984,656,572,416 on exFAT and 158,594,048 in the FUSE ext4 image. These are independent capacity checks. |
| OS boundaries | Effective capabilities zero, no-new-privileges 1, seccomp filter mode 2 with one inherited filter. Namespace handles for user, mount, PID, network, IPC and UTS visible. Installed Bubblewrap 0.13.1 and `unshare`; nested namespace creation carried forward from prior evidence only. `/dev/fuse` absent here despite an existing FUSE submount and prior host FUSE access. `/dev/kvm` absent; prior host evidence attributes KVM unavailability to firmware-disabled SVM. |
| Host services and desktop | systemd 262 installed. `systemctl --user show-environment` exit 1, local transport returned “Operation not permitted”; standard output discarded. Wayland session metadata and both display variables visible. Read-only display queries failed. |
| Research checkpoint | Research head `82264cc762a7f0d5c951783826fc8b1be2b8fa6f`. Read all eight files listed under `research/` at the checkpoint and checked all 48 entries, D01–D48. The dev and version preview copies both report the frozen blob `994767a979f15888c5eaa1e187d5d9230eaf6c76`. |

Source records are the [research checkpoint](https://github.com/larbob1/LardOS/tree/82264cc762a7f0d5c951783826fc8b1be2b8fa6f/research), [decision log](https://github.com/larbob1/LardOS/blob/research/research/decision-log.md), [earlier Phase 0 audit](https://github.com/larbob1/LardOS/blob/research/research/phase-0-audit-2026-12-14.md) and [RES-01](https://github.com/larbob1/LardOS/blob/research/research/resource-enforcement.md).

## 3. Test inventory and evidence rules

**PASS** applies to the stated observation backed by direct results. **FAIL** means a check executed and failed its criterion. **BLOCKED** identifies a prerequisite or access failure. **UNTESTED** identifies an operation not performed. Historical results below retain their original test scope.

| Workstream | PASS this session | Remaining status |
| --- | --- | --- |
| Preflight | Inventory, mount flags, capacity, pressure counters, versions, driver metadata and frozen blob | **BLOCKED** user manager, current VRAM/device access and compositor queries |
| FS-01 | Read-only sequential/random access and shared lock API calls on two authorized prior fixtures | **BLOCKED** write semantics, contention, Git repository, SQLite durability and writable benchmarks |
| PORT-01 | ELF headers and direct library requirements, Git blob hashing through stdin, SQLite CLI, existing host runtime inventory | **BLOCKED** relocating and executing a bundle, tracing managed write paths, browser and CUDA launch |
| SEC-01 | Current inherited restriction inventory | **BLOCKED** combined host containment and enforced resource limits |
| RES-02 | Pressure reads and termination/reap of a single owned child | **BLOCKED** combined accounting, migration sampling under systemd, cgroup and GPU resource release, disk allocation |
| DB-01 | In-memory FTS5, transactions, migration, backup, integrity and two-connection lock behavior | **BLOCKED** persistent rollback/WAL, cross-process access, durable crash recovery and disk latency |
| AI-01 | Candidate identity, size, license and local prerequisite inventory | **BLOCKED** all inference metrics |
| GUI-01 | Frozen source identity and static viewport/keyboard analysis | **BLOCKED** render, keyboard, desktop, scale and accessibility tests |
| GAME-01 | Bounded idle-monitor sample, owned-child stop/continue and clean termination | **UNTESTED** configurable game recognition and controller budget; **BLOCKED** GPU samples and model unload |
| Recovery/update | SQLite logic in memory and orderly synthetic process shutdown | **BLOCKED** filesystem update and restore drills; real disconnect excluded |

Preflight used `uname`, `lscpu`, `free -m`, `findmnt -T`, `df -B1`, `stat -f`, `getconf`, executable lookup, and reads of named kernel counters. Probes ran with explicit timeouts where capability calls could wait. No test wrote to a volume, installed components or changed host settings.

## 4. FS-01 filesystem compatibility

| Capability | exFAT dedicated drive | Native ext4 | FUSE ext4 image | Btrfs | NTFS |
| --- | --- | --- | --- | --- | --- |
| Authorized target and free-space detection | **PASS** current read-only view, ~1.985 TB free | **BLOCKED** suitable authorized writable mount | **PASS** current read-only view, ~158.6 MB free | Root filesystem detected; **BLOCKED** dedicated-drive fixtures | Image present; **BLOCKED** mount |
| Read throughput and shared locking | **PASS** bounded reads, shared flock and POSIX lock calls | **UNTESTED** | **PASS** same bounded read and shared lock procedure | **UNTESTED** | **BLOCKED** mount |
| Create, chmod, owner and execute | Prior host file creation evidence. Current mount applies mount-wide uid/gid and masks; per-file POSIX modes/ownership unsupported as a storage design. Actual execution and mode changes **BLOCKED** this session. | Expected native Unix semantics; **UNTESTED** | Earlier creation, chmod 600 and execution passed. Owner change and full writable semantics **BLOCKED** this session. | Expected native Unix semantics; **UNTESTED** here | **BLOCKED**; behavior depends on driver and options |
| Symlink, hardlink, case, long names, sparse | exFAT lacks native POSIX symlinks/hardlinks, is case-insensitive by design, and offers no POSIX sparse-file guarantee. Kernel NAME_MAX 1530 is a byte-interface report; the format limits names to 255 UTF-16 code units. Actual boundary behavior **BLOCKED**. | Expected Unix links, default case sensitivity, sparse files and 255-byte names; **UNTESTED** | Prior symlink PASS. Hardlink, case, allocation and boundary tests **BLOCKED**. Reported NAME_MAX 255. | NAME_MAX 255 on root; usable semantics **UNTESTED** in authorized storage | **BLOCKED**; include mount-options-dependent case and link handling |
| Atomic replacement, exclusive writer contention, Git, SQLite persistence | **BLOCKED**. Git may operate with reduced semantics, especially case, modes and symlinks. Independent durable-update and SQLite proof required. | **UNTESTED** | **BLOCKED**. Prior fuse2fs run warned that the ext4 journal is unsupported. | **UNTESTED** | **BLOCKED** |
| Writes, metadata rates and relocation | Prior 64 MiB sequential fsync write 66.4 MB/s. Full writable matrix **BLOCKED**. | **UNTESTED** | Same prior write 13.0 MB/s, ~80% lower in the single earlier comparison. Full writable matrix **BLOCKED**. | **UNTESTED** | **BLOCKED** |

The exFAT specification and Linux filesystem documentation support the design expectations. The filesystem matrix reserves acceptance for direct evidence on the actual mount. [exFAT specification](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification), [ext4](https://docs.kernel.org/filesystems/ext4/index.html), [Btrfs](https://btrfs.readthedocs.io/en/latest/Introduction.html), [NTFS3](https://docs.kernel.org/filesystems/ntfs3.html).

**Read procedure and result.** Python opened each existing 64 MiB benchmark fixture twice with `O_RDONLY|O_NOFOLLOW`, verified it was a regular file on a read-only mount, acquired and released shared `flock` and POSIX record locks, and closed both descriptors. A single process with a 96 MiB address-space cap and an 18 s outer timeout read 3 × 8 MiB in 1 MiB blocks from offsets 0, 8 and 16 MiB, followed by 128 aligned 4 KiB reads from the same seeded offset sequence (`Random(41)`). Exit 0. exFAT sequential samples were 4,742 / 9,462 / 9,509 MiB/s; FUSE ext4 6,691 / 7,573 / 7,566 MiB/s. Random p50/p95 was 1.28/1.65 µs on exFAT and 9.61/18.82 µs on FUSE ext4. The rates reflect cached reads in this environment. One process acquiring POSIX shared locks provides no evidence of cross-process exclusion or SQLite write correctness.

**Storage ranking.** Native ext4 leads for Linux because of native Unix semantics and journaling. Btrfs is a viable alternate with copy-on-write behavior to characterize for database writes and space reservation. The strongest direct evidence here is for basic exFAT/FUSE access. Establish a supported storage list only after native-volume, lock, fsync, crash and recovery tests. Keep application-managed state on the selected drive and keep the existing drive outside any format or repartition procedure.

## 5. PORT-01 portable dependencies

Host glibc is 2.44. The sampled dynamically linked command binaries request `/lib64/ld-linux-x86-64.so.2`. The highest directly referenced GLIBC symbols below are observations for these builds. The transitive dependency chain and minimum viable target host require a separate check.

| Dependency | Current evidence | Bundle and host implications |
| --- | --- | --- |
| Rust | rustc 1.100.1 and Cargo visible. Compiler directly needs its versioned compiler driver and libc; direct GLIBC 2.34. | Bundle a pinned release executable and audited libraries if needed. Compiler requirements tell little about the final executable. Validate x86-64 CPU target, ABI, interpreter and runtime-loaded libraries on declared Linux versions. |
| Git | 2.56.1. A synthetic stdin blob hash succeeded with system and global Git config disabled. Direct GLIBC 2.38, PCRE2 and zlib-ng. | Offline use requires resolved helper paths and isolated configs. Transport helpers, TLS/CA trust and SSH need separate inventory and authorization. Git behavior on the target filesystem is still open. |
| Python | 3.14.10. Isolated mode `-I -B` with stdlib SQLite worked. Direct GLIBC 2.38. | Interpreter alone is insufficient. If needed, pin stdlib and extension modules, define managed write paths and validate imports after moving the directory. |
| SQLite | CLI and Python binding report 3.55.0. CLI ELF directly requires GLIBC 2.44, libz, libreadline and libm. | Prefer evaluating a pinned embedded build with FTS5 and audited options. The system CLI works locally and is a poor baseline for older glibc hosts. |
| Bubblewrap / fuse2fs | Bubblewrap 0.13.1, direct GLIBC 2.38, libcap/libgcc. Prior verified portable fuse2fs exists in test storage and its image is mounted. | Bundling binaries leaves kernel namespace policy, Landlock ABI, FUSE device access and mounts as host capabilities. A copied helper cannot supply them. Combined service launch is blocked here. |
| Firefox / browser | Firefox launcher and underlying ELF present. Direct ELF lists libstdc++, libm, libgcc, libc and the loader. GUI library inventory includes GTK 3/4, D-Bus, AT-SPI, X11 and Wayland. | Package the full approved runtime and inspect transitive and runtime-loaded libraries, fonts and backend. Use a disposable profile, explicit cache/temp/config paths and an isolated browsing session. Development and portability checks must use the declared browser version. |
| NVIDIA / CUDA | Driver and NVML libraries visible, no libcudart/libcublas in the sampled loader cache and no nvcc at the checked location. GPU query failed due to device access in this environment. | An approved prebuilt runtime can ship redistributable userspace components. Compatible host kernel driver, device and access remain prerequisites. Check the prebuilt artifact against the RTX 5060 Ti and driver/toolkit compatibility. |
| Iced / egui | Existing graphics loaders and window-system libraries visible. Specific pinned native builds unavailable. | Iced has wgpu and tiny-skia. eframe offers wgpu/glow, Wayland/X11 and AccessKit features. Software rendering still requires a display environment for interactive desktop use. Links below. |
| Temp, cache, config and data root | No disk writes in these probes; no bundle relocation test. | Verify actual paths for `TMPDIR`, `XDG_CACHE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, Git and browser profile with a synthetic root. Treat environment variables as routing hints and kernel write restrictions as the boundary. |

Portability remains blocked where a host lacks usable cgroup controllers and its user manager, compliant filesystem semantics, namespace/Landlock/seccomp support, the needed compositor or GPU access, or a compatible loader/ABI. Each capability needs preflight and fail-closed behavior for affected functions; a portable package cannot add host kernel facilities. [llama.cpp build options](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md), [CUDA compatibility](https://docs.nvidia.com/deploy/cuda-compatibility/index.html), [Iced](https://github.com/iced-rs/iced), [eframe feature flags](https://docs.rs/eframe/latest/eframe/#feature-flags).

## 6. SEC-01 containment matrix

**Combined containment remains BLOCKED.** The authorized fixture directory is read-only, and the user manager is unreachable from this execution environment. No combined configuration started. The defensible target is a rootless process under an authorized transient service with a limited synthetic workspace and independently enforced permissions, assessed against the repository acceptance matrix. [Security acceptance](https://github.com/larbob1/LardOS/blob/research/research/security-acceptance.md).

| Acceptance item | Prior evidence | Combined status and evidence needed |
| --- | --- | --- |
| Workspace and controller data | Bubblewrap exposed a permitted marker and omitted a protected one. Landlock ABI 11 and a protected read denial (EACCES) reported. | **BLOCKED**. Verify permitted reads/writes and denied access to protected synthetic data and credentials, including descendants. Check protected marker integrity after every run. |
| Read-only dependencies, temp and symlinks | Bubblewrap temp isolation reported; ext4 script ran via read-only Bubblewrap bind previously. | **BLOCKED**. Validate write denial to a synthetic dependency and temp confinement, local symlink behavior and denial of resolution to an out-of-scope synthetic marker. |
| Seccomp, descriptors, devices and IPC | Prior additional seccomp filter denied a selected syscall with EPERM. Earlier user/PID/IPC/UTS namespace tests passed. | **BLOCKED**. Check a benign syscall expected to deny, clean inherited descriptor set, approved device allowlist and a private synthetic IPC endpoint. |
| Network | Prior normal-terminal namespace showed isolated loopback only. | **BLOCKED**. Confirm network view and denial of a synthetic controller-adjacent endpoint under the exact composed profile. No external destination required. |
| Children, cgroup and cancellation | Prior PID namespace removed the test child on exit. RES-01 proved service child inheritance and timeout cleanup. | **BLOCKED**. Observe effective limits and membership for both layers, stop the owned tree by explicit unit cancellation and verify it exits. |
| Unexpected termination and recovery | No combined result. | **BLOCKED**. Kill only an owned synthetic worker, verify no leftover processes or pending writes, then reopen a verified checkpoint under the same policy. |
| Controller, approval, cloud and financial gates | Approved specification and individual feasibility evidence. | **UNTESTED**. Independent acceptance must cover authorization, emergency stop, exact-revision approval, provider-side financial controls, incident handling and recovery. |

## 7. RES-02 resource supervision

RES-01 reported stable membership for a transient user service, ~49.9% CPU utilization of one core under `CPUQuota=50%`, enforcement of `MemoryMax=128M`, zero swap with `MemorySwapMax=0`, and thread rejection at `TasksMax=8`. Descendant inheritance and bounded timeout cleanup passed. The terminal-launched scope migrated after roughly two seconds in an earlier probe. Use that failure as the migration-detection regression case. The current session did not repeat completed enforcement measurements. [RES-01 evidence](https://github.com/larbob1/LardOS/blob/research/research/resource-enforcement.md).

| Question | Finding |
| --- | --- |
| Aggregate CPU/RAM/tasks and inheritance | **BLOCKED** in combined execution. Record effective `cpu.max`, `memory.max`, `memory.swap.max` and `pids.max`, then collect deltas/peaks from the job cgroup for all descendants. Top-level controller visibility in this session does not establish enablement for the job. |
| Unexpected migration | **BLOCKED** under the service plus sandbox. Match job and descendant identities to expected membership over time, including after forks. Treat membership mismatch as failure. |
| Cancellation and release | **PASS** for one direct child via SIGTERM and reap. Combined stop, process-tree release and cgroup cleanup **BLOCKED**. |
| GPU accounting | **BLOCKED** for live NVML/`nvidia-smi`. Per-device and supported per-process measurements are candidate telemetry. CPU/RAM cgroups do not impose a CUDA VRAM quota. Compare owned process GPU usage and device baseline together. |
| Pressure | **PASS** for reading MemAvailable and CPU, memory and I/O PSI. The idle loop checked pressure before each wait. Production admission thresholds and contention behavior **UNTESTED**. |
| Disk reservations | **PASS** for free-space detection. Allocation, release and guarantees **BLOCKED**. Evaluate bounded `posix_fallocate` on each approved mount, verify actual allocation/backing storage headroom, and measure after release. Keep the D10 minimum 2 GB reserve plus per-job headroom; usable blocks alone do not reserve space. |

[cgroup v2 interfaces](https://docs.kernel.org/admin-guide/cgroup-v2.html), [Linux PSI](https://docs.kernel.org/accounting/psi.html), [NVML](https://docs.nvidia.com/deploy/nvml-api/index.html), [allocation semantics](https://man7.org/linux/man-pages/man2/fallocate.2.html).

## 8. DB-01 SQLite findings

- **PASS** Python 3.14.10 and SQLite CLI both used engine 3.55.0. CLI invoked with `-batch -bail -init /dev/null :memory:`; created an FTS5 table, matched one synthetic term and returned integrity `ok`, exit 0. The Python run used `-I -B`, `PRAGMA temp_store=MEMORY` and a 12 s time limit, exit 0.
- **PASS** Inserted a committed marker, rolled back an update, `ALTER TABLE` and `PRAGMA user_version` together, then committed the schema change in a new transaction. Backed up to a separate in-memory connection, changed the live marker and restored a third copy. Verified restored values, schema version and `integrity_check=ok`.
- **PASS** Opened two connections to `file:lardos_probe?mode=memory&cache=shared` with zero busy timeout. The competing read and second `BEGIN IMMEDIATE` returned `SQLITE_LOCKED_SHAREDCACHE` during an uncommitted write. Reader saw committed rows afterward. Closing a writer with an open transaction discarded its uncommitted row. These are shared-cache and orderly-close results.
- **PASS** Synthetic in-memory samples on this host. 64 transactions × 32 rows, 22.38/28.81 µs p50/p95 per batch. 512 deterministic primary-key reads, 1.75/2.41 µs p50/p95. Logical page size × page count was 151,552 bytes across all objects in the connection. These figures carry no fsync, disk latency or physical storage claim.
- **BLOCKED** Disk WAL and rollback journal. On the memory database the WAL request returned `memory`, as expected. Cross-process readers/writers, crash interruption, checkpoint and recovery, file size overhead, durable backup and busy/retry strategy need proof per candidate filesystem. Test WAL `synchronous=FULL` as a durability candidate and measure cost. Backups should use SQLite’s backup API and an integrity/readback check. [SQLite WAL](https://sqlite.org/wal.html), [connection isolation](https://www.sqlite.org/isolation.html), [online backup](https://sqlite.org/backup.html).

## 9. AI-01 local inference

| Item | Status and prerequisites |
| --- | --- |
| Runtime | **BLOCKED**. No `llama-cli`, `llama-bench` or `llama-server` on PATH, and no matching runtime/weights in the authorized directory search through depth seven. Need a pinned verified binary with both model architectures supported and a CPU baseline, compatible CUDA userspace, and accessible NVIDIA driver/devices for GPU runs. |
| LFM2.5 8B | Exact vendor candidate **LFM2.5-8B-A1B**. Official Q4_K_M GGUF 5.16 GB. LFM1.0 has attribution, redistribution and commercial-use conditions; review applicable terms before any distribution. [Vendor files](https://huggingface.co/LiquidAI/LFM2.5-8B-A1B-GGUF/tree/main), [license](https://huggingface.co/LiquidAI/LFM2.5-8B-A1B-GGUF/blob/main/LICENSE). |
| Qwen3.5 9B | Official base model Apache 2.0. LM Studio community Q4_K_M text GGUF about 5.63 GB; optional separate vision projector about 0.92 GB. Verify exact base and conversion revisions, hash, license and notices independently. [Qwen model card](https://huggingface.co/Qwen/Qwen3.5-9B), [quantizer files](https://huggingface.co/lmstudio-community/Qwen3.5-9B-GGUF/tree/main). |
| Capacity estimate | Text weights total about 10.79 GB, or 11.71 GB with the optional vision projector. Add runtime, staging/rollback and measurement space, plus existing free-space reserve. Disk weights provide no VRAM fit guarantee. KV cache and compute buffers depend on context, backend, quantization and offload. |
| Benchmarks | **BLOCKED** cold/warm loads, peak RAM/VRAM, prompt/prediction speed, context footprint, structured calls and planning, model switching, CPU/GPU comparison, controller-only transport and resource release. No inference launched. |

Use a single resident model for the initial comparison. Pin engine, model digest, quant, template and seed. Compare same short prompts and 512/2,048-token contexts first, up to 128 generated tokens, and measure the engine process separately from monitoring. Treat the first filesystem-cache state as observed and use repeated warm runs without dropping host caches. Score a fixed benign planning and structured-call suite against expected JSON and permission decisions using stub tools. Measure peak RAM and VRAM, switch and unload latency, and inventory restored headroom. Exercise controller-only transport in the composed sandbox with synthetic endpoints. [llama.cpp CUDA guide](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md).

## 10. GUI-01 native compatibility and frozen preview

Library inventory found Vulkan, GL, EGL, X11/XCB, Wayland, xkbcommon, GTK and AT-SPI. `wayland-info` exit 255 and `xrandr --current` exit 1 under a 3 s timeout each. Monitor count, fractional scale, active backends and accessibility are **BLOCKED** in this environment. Vulkan, OpenGL and EGL diagnostics are installed, with device-backed rendering untested. Xvfb and xvfb-run were absent at the checked locations. Headless browser rendering would require a writable disposable profile and a trusted local preview. Iced's native and software renderers remain promising. Compare pinned Iced and eframe builds for keyboard focus, screen-reader semantics, multi-monitor DPI and render overhead. Tray feasibility depends on a desktop watcher and the chosen GTK/AppIndicator or StatusNotifierItem backend. [Iced renderers](https://github.com/iced-rs/iced), [eframe](https://docs.rs/eframe/latest/eframe/), [tray-icon platform dependencies](https://github.com/tauri-apps/tray-icon).

| CSS viewport | Source-only reading | Browser acceptance |
| --- | --- | --- |
| 1280 × 720 | Baseline three-column width and compact-height override at ≤800 px. Prioritize the seven progress rows, dashboard cards, approval panel and Settings. | **BLOCKED** |
| 1366 × 768 | Same compact-height path with 48 px more height. Check fixed Stop All, chat header/composer and panel content visibility. | **BLOCKED** |
| 1600 × 900 | Wide three-column rule begins at 1550 px. Check gutter/column sizing and visible approval text. | **BLOCKED** |
| 1920 × 1080 | Wide rule and 1680 px wrapper max width. Verify margins and fixed controls. | **BLOCKED** |
| 2560 × 1440 | Wide rule at 100% CSS scale. Repeat with fractional scale and verify keyboard traversal. | **BLOCKED** |
| 3840 × 2160 | Wide rule at 100% CSS scale. Verify bounded content width, text and focus at higher DPI and across monitors. | **BLOCKED** |

Source has focus-visible rules, accessible labels for the logo and scroll regions, keyboard-focusable Projects and chat scroll areas, and Escape for expanded chat. No explicit focus handoff appears in route or chat expansion handlers. Stop All and the message composer are disabled in the HTML mockup, so functional emergency stop and chat keyboard acceptance require future authorized work. Clipped content is a risk in regions with `overflow:hidden`; compare content bounds and keyboard reachability in real renders. The approved three-column behavior also warrants a check at CSS widths reached by high display scaling, where the source has ≤900 px and ≤600 px responsive rules. [Frozen Revision 7 HTML](https://github.com/larbob1/LardOS/blob/dev/ui-preview/LardOS-Dev0.0.01.html), [UI specification](https://github.com/larbob1/LardOS/blob/research/research/ui-specification.md).

## 11. GAME-01 Gaming Mode

The component test used Python with bytecode disabled and an outer 26 s timeout. It started one 30 s synthetic sleep child and polled owned-child liveness, parent VmRSS, `MemAvailable` and three PSI files every 250 ms for 40 samples. It asserted >2 GiB available RAM and each sampled PSI `some avg10` below 10%, then waited for SIGSTOP acknowledgement, sent SIGCONT, verified the child was alive, and sent SIGTERM. The child exited −15 and was reaped about 1.15 ms after termination began. Probe exit 0.

| Target | Direct result | Product status |
| --- | --- | --- |
| Under 0.5% average CPU | 8.990 ms CPU in 10.011 s, **0.0898% of one logical core** | Component sample passes. Controller and monitor integrated CPU budget **UNTESTED**. |
| 20–100 MB RAM | Poller median 13,756 KiB RSS and max sampled 13,760 KiB, about 13.4 MiB | Component observation. Entire controller, child and GUI were outside this measurement; product target **UNTESTED**. |
| Zero model VRAM while suspended | No model ran. GPU samples unavailable. | **BLOCKED**. Pause must stop and reap the inference worker and verify GPU memory release. A stopped process can retain allocations. |
| Configurable detection and safe resume | Own synthetic child could stop, resume and terminate. | **UNTESTED** configurable recognition, debounce, automatic resume and full Gaming Mode. Test with allowlisted synthetic process identities and explicit resume rules. |

## 12. Recovery and update feasibility

| Scenario | Result |
| --- | --- |
| Backup, restore and schema rollback | **PASS** in memory for the synthetic logical transaction, versioned DDL, online backup/restore and integrity reading in §8. |
| Version staging, hash failure, activation and rollback | **BLOCKED** writable fixtures. Test staged version directory, manifest integrity, same-filesystem atomic replacement of a small active-version pointer, and a compatible last-known-good checkpoint. Record both rename atomicity and restart durability after syncing file and parent directory. |
| Interruption, write errors and simulated disappearance | **BLOCKED** writable drill. Inject a synthetic missing path or a controlled I/O error using only the freshly created fixture. Stop admitted work, preserve verified data, prohibit fallback to other storage and require explicit recovery validation. Real device disconnect was outside scope. |
| Cleanup and uninstall | **PASS** current audit’s descriptor/process cleanup. **BLOCKED** whole-folder removal trial. Validate shutdown first, then remove only the new disposable trial subtree and confirm zero application-managed artifacts outside it. |

Same-drive backups support logical recovery and rollback. A physical drive failure can take both working data and those backups. [Requirements](https://github.com/larbob1/LardOS/blob/research/research/requirements.md).

## 13. Remaining blockers

1. Codex exposes the authorized drive and image read-only. Writable filesystem, SQLite, relocation, managed-path and update tests need existing writable access on that drive in an authorized host session.
2. No authorized writable native ext4/Btrfs target was available on the dedicated drive. NTFS exists only as an unmounted test image here, and prior unprivileged mounting was blocked. Continue the research only if an existing authorized target becomes available.
3. The sandbox cannot talk to the user systemd manager or NVIDIA device. Host evidence supports prior service and GPU visibility; end-to-end systemd/containment and CUDA remain open.
4. No trusted llama.cpp runtime or candidate model files surfaced in the authorized inventory. Live browser profile, compositor, headless render and accessibility tests also need a permitted route.
5. Integrated security, provider eligibility and independent financial guarantees, project release/licensing, and product-state recovery need their own acceptance evidence.

## 14. Recommended architecture candidates

1. **Storage and recovery.** Research a native Linux filesystem with per-file Unix semantics, journaling and verified fsync behavior. Keep managed state, staged binaries, models, cache and checkpoints inside the selected root. Require actual free-space and capability checks on every managed mount. Use a versioned SQLite store with a controller-managed writer and independently verified recovery copies, subject to disk tests.
2. **Isolation and supervision.** Combine allowed workspace bindings, Landlock, seccomp and dedicated namespaces with transient user service supervision. Keep the trusted controller outside worker bindings. Verify placed descendants and effective limits, revoke admissions on a containment failure, and require verified cleanup and revalidation. Keep virtualization optional.
3. **Portable release.** Evaluate a versioned archive with pinned verified runtime artifacts, documented system ABI and graphics dependencies, and a single relocatable root. Use separately staged updates, approval for the exact digest, and last-known-good rollback tied to compatible data. Preserve platform interfaces for the later required Windows release.
4. **GUI and inference.** Keep Rust and Iced as the approved provisional stack and egui as the comparison. Keep the dedicated browser on demand. Evaluate one resident model behind a limited controller-only interface, launch it separately from the UI, and unload it for Gaming Mode only once cancellation and VRAM release are verified. These candidates require evidence and owner decisions before implementation. [Architecture](https://github.com/larbob1/LardOS/blob/research/research/architecture.md), [decision log](https://github.com/larbob1/LardOS/blob/research/research/decision-log.md).

## 15. Owner approvals required

| Action | Required owner authorization |
| --- | --- |
| Execute checks needing existing access beyond Codex | Owner may run the listed checks in the normal, non-privileged host session, or authorize that specific surface when available under its own permissions. Confirm each exact disposable directory or already available test mount and its access. |
| Acquire llama.cpp, weights, GUI/headless tooling or any dependency | Explicit approval of each exact artifact/source, version or revision, digest and local destination, after license and size review. Use no-cost artifacts and keep them inside the authorized directory. |
| Launch a real-desktop preview or native trial | Permission for the pinned preview and an isolated fresh browser profile or approved native test, at the specified viewport sizes. Avoid existing personal sessions. |
| Add this report or change official plans | Separate approval for the exact report, destination and GitHub revision, and for any architectural or supported-storage decision. Changes to UI, protected branch merges and releases retain their respective approval gates. |
| Begin product code, authorize unattended work, or enable cloud connectors | Explicit development authorization following Phase 0 review. Unattended operations separately require independent acceptance. Each approved provider also requires eligibility, authorized integration, verified provider-side financial controls and scoped activation. |
| Delete earlier evidence or alter the device | Separate, exact owner approval for legacy fixture cleanup, after identifying contents and mount state. Host configuration changes, formatting and privileged mounts are outside this audit and unnecessary for the procedures below. |

## 16. Safe manual terminal tests

Perform these only in a normal, authorized user terminal with existing access. Run serially and use synthetic fixtures exclusively. Set the placeholder to the exact existing disposable test directory, or to an explicitly authorized existing test submount on the same dedicated drive. Ensure it is writable, record its filesystem and device boundary locally, then redact private paths and identifiers in shared output. For write tests use an empty unique child, keep around 32 MiB or less per probe, and verify existing free space exceeds the 2 GB reserve plus the test allocation. Stop on unexpected pressure, access errors or desktop contention.

### Read-only host preflight

```bash
base='/replace/with/existing/authorized/LardOS-Test'
findmnt -n -T "$base" -o FSTYPE,VFS-OPTIONS
df -B1 --output=fstype,size,avail,pcent "$base"
free -m
for f in /proc/pressure/{cpu,memory,io}; do head -n 2 "$f"; done
timeout 3s systemctl --user show-environment >/dev/null
printf 'user manager exit=%s\n' "$?"
timeout 3s nvidia-smi --query-gpu=name,driver_version,memory.total,memory.free --format=csv,noheader
printf 'GPU query exit=%s\n' "$?"
```

### First writable filesystem and Git pass

This produces a unique fixture under the approved root and removes only its explicitly listed files on exit. Each feature prints its own result. Compare observed semantics against §4. The sample hash and repository operations use local synthetic data and no network.

```bash
(
  set -eu
  umask 077
  ulimit -c 0
  base='/replace/with/existing/authorized/LardOS-Test'
  case "$base" in /*/LardOS-Test|/*/LardOS-Test/*) ;; *) exit 2 ;; esac
  test -d "$base" && test -w "$base" && test ! -L "$base"
  test "$(realpath -e -- "$base")" = "$base"
  df -B1 --output=avail "$base" | awk 'NR==2 {exit !($1 > 2033554432)}'
  probe=$(mktemp -d -- "$base/phase0-fs.XXXXXXXX")
  cleanup() {
    rm -f -- "$probe/script" "$probe/link" "$probe/hard" "$probe/MARKER" \
      "$probe/marker" "$probe/new" "$probe/sparse" "$probe/reserve" "$probe/long-name"
    if test -d "$probe/repo/.git" && test ! -L "$probe/repo"; then
      rm -r --one-file-system -- "$probe/repo"
    else
      rmdir -- "$probe/repo" 2>/dev/null || true
    fi
    rmdir -- "$probe"
  }
  trap cleanup EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  timeout 10s python3 -I -B - "$probe" <<'PY'
import os, pathlib, stat, subprocess, sys

root = pathlib.Path(sys.argv[1])
assert root.parent.stat().st_dev == root.stat().st_dev
os.chdir(root)

def check(name, operation):
    try:
        print(name, operation())
    except OSError as error:
        print(name, "errno", error.errno)

script = pathlib.Path("script")
script.write_text("#!/bin/sh\nexit 0\n")
check("mode 0600", lambda: (script.chmod(0o600), oct(stat.S_IMODE(script.stat().st_mode)))[1])
check("created by current uid", lambda: script.stat().st_uid == os.getuid())
check("chown to own uid and gid", lambda: os.chown(script, os.getuid(), os.getgid()))
check("mode 0700", lambda: (script.chmod(0o700), oct(stat.S_IMODE(script.stat().st_mode)))[1])
check("direct script execution exit", lambda: subprocess.run(["./script"], timeout=2).returncode)
check("symlink", lambda: (os.symlink("script","link"), os.readlink("link"))[1])
check("hard link inode matches", lambda: (os.link("script","hard"), os.stat("hard").st_ino == script.stat().st_ino)[1])
pathlib.Path("marker").write_text("old")
print("case distinction", not pathlib.Path("MARKER").exists())
pathlib.Path("new").write_text("new")
os.replace("new", "marker")
print("replace content", pathlib.Path("marker").read_text())
with open("sparse","wb") as handle:
    handle.seek((4 << 20) - 1)
    handle.write(b"x")
st = os.stat("sparse")
print("sparse logical, allocated bytes", st.st_size, st.st_blocks * 512)
def long_name(length):
    file = pathlib.Path("a" * length)
    file.touch(exist_ok=False)
    try:
        return file.is_file()
    finally:
        file.unlink()
check("ASCII 255-byte filename", lambda: long_name(255))
check("ASCII 256-byte filename", lambda: long_name(256))
with open("reserve","wb") as handle:
    check("4 MiB fallocate", lambda: os.posix_fallocate(handle.fileno(), 0, 4 << 20))
    print("reservation allocated bytes", os.fstat(handle.fileno()).st_blocks * 512)
PY
  mkdir -- "$probe/repo"
  env GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TEMPLATE_DIR= \
    timeout 5s git -C "$probe/repo" -c init.defaultBranch=main init -q
  printf '%s\n' synthetic > "$probe/repo/marker"
  env GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
    timeout 5s git -C "$probe/repo" add marker
  env GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
    timeout 5s git -C "$probe/repo" -c user.name=Fixture -c user.email=fixture@example.invalid \
      -c core.hooksPath=/dev/null -c commit.gpgsign=false commit -qm fixture
  env GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
    timeout 5s git -C "$probe/repo" fsck --strict --no-progress
)
```

A same-user chown only checks that operation. Evaluating other ownership must stay within the normal user’s authority. The rename above checks the resulting contents. To check atomic visibility, loop 32 replacements with distinguishable old/new bodies while one owned reader samples the same file for missing/partial reads. To check filesystem I/O, use three 8 MiB sequential writes with sync timing, one seeded set of 128 aligned 4 KiB random reads and writes, and a separate batch of 128 tiny files. Record warm versus observed first-pass timing, close and measure space before cleanup, and avoid forcing cache eviction.

### Focused remaining procedures

| Test | Procedure and pass criteria |
| --- | --- |
| Persistent SQLite and lock contention | In a fresh child of the authorized mount, run `sqlite3 -batch -bail -init /dev/null ./fixture.db "PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; CREATE TABLE marker(id INTEGER PRIMARY KEY, body TEXT); INSERT INTO marker VALUES(1, 'committed'); PRAGMA integrity_check;"` from that child. For WAL repeat on a second filename and require `journal_mode` to return `wal`. Use two owned Python subprocesses with a pipe readiness signal and ≤2 s busy timeout. Hold `BEGIN IMMEDIATE` open in the first; attempt a competing writer and a reader in the second and record actual results. Run a separate file writer with two readiness points, after an acknowledged committed row and after an uncommitted insert. Terminate only that worker using its saved process handle at each chosen point in separate runs. Reopen, require committed rows and schema version intact, absent interrupted writes and `integrity_check=ok`. Test checkpoint and backup/restore using the SQLite API. Capture DB, journal, WAL and SHM sizes, commit/query latency and busy count. A process crash test provides no power-loss result. |
| SEC-01 fixture acceptance | Prepare a writable synthetic workspace and separate controller/credential/readonly-dependency markers within the new authorized child. Run a known bounded fixture checker with the proposed Bubblewrap bindings, user/mount/PID/network/IPC namespaces and explicit Landlock/seccomp policy. Use clean environment and descriptors. Assert the permitted read/write and temporary path work, protected reads/writes fail, marker checksums remain stable, only approved devices are visible, and unrelated synthetic IPC endpoints are inaccessible. Include one permitted workspace symlink and one synthetic out-of-scope marker reference. Verify descendants receive the same policy and that a benign policy-denied syscall returns the expected error. Inspect interfaces inside the isolated namespace and use only privately created local endpoints. Record each check under the exact combined profile and exit on failure. |
| RES-02 combined and explicit cancellation | After the previous fixture checker passes standalone, execute that same complete command as the payload of `systemd-run --user --unit="lardos-phase0-UNIQUE" --collect -p Type=exec -p CPUQuota=50% -p MemoryMax=128M -p MemorySwapMax=0 -p TasksMax=8 -p RuntimeMaxSec=15s -p TimeoutStopSec=2s -p KillMode=control-group -- COMMAND`. Substitute a fresh unit suffix and the exact approved checker command. Check `systemctl --user show UNIT -p ControlGroup -p MainPID -p ActiveState`. Sample effective file values and `cpu.stat`, memory peak/current and tasks current in that cgroup and each owned process membership every 250 ms. Keep a single bounded child and stop the exact test unit with `systemctl --user stop UNIT`; verify original processes are gone and group empty or collected. Repeat interruption in a fresh unit and validate workspace recovery. No migration should occur and no shared runtime state should be left behind. |
| Portable package | Use only a pinned existing artifact. Inspect `readelf -lW`, `readelf -dW` and `readelf -VW` for it and its resolved library set. Launch an offline smoke command in a disposable subtree with explicit per-app config/cache/temp/data paths, rename its synthetic containing directory on the same mount, and launch again. Compare expected outputs, executable modes, relative helper/library resolution and file manifest. Trace writes only if an existing permitted tool is available. |
| GUI and accessibility | Use the frozen blob verified by Git’s blob hash, a fresh authorized browser profile under the test fixture, and an existing authorized offline browser runner. At each requested viewport check Dashboard, Projects, workspace and all Settings categories. Record viewport CSS dimensions, zoom, scroll observations, fixed Stop All visibility, clipping, Tab and Shift+Tab order, focus after navigation and Expand Chat/Escape. Check that keyboard can reach content in the only two approved scroll areas. Repeat at representative scaling using viewport or browser emulation only. In the approved desktop session, read-only `wayland-info` and `xrandr --current` can establish actual outputs; share only counts and scale. |
| Inference and Gaming Mode | After artifact approval and verified containment, run the pinned runtime’s `--version` and `--help` locally and use its supported syntax with explicit local model path, limited threads, context and prediction count; avoid options that fetch weights. Repeat §9’s corpus on CPU and CUDA as permitted. Collect own worker memory and device baseline before, during and after, then start/stop an allowlisted synthetic trigger and verify the worker reaps and its VRAM retires. Measure controller-like overhead with enough idle samples and report CPU as percent of one logical core. |
| Updates, disk pressure and disappearance | In one new fixture directory stage two distinct text-only releases, a hash manifest and a tiny SQLite checkpoint. Verify recorded digests before activating. Replace only a small synthetic pointer on the same filesystem, syncing file and parent directory. At separate boundaries stop the one owned updater before pointer replacement and after activation but before simulated validation. Verify old or new pointer is complete, and test returning to the last-known-good version plus matching backup. Inject missing fixture data by renaming an owned child or supplying a synthetic I/O error, then verify failed operations leave the checkpoint intact and create no fallback files. Test low headroom with a stub value instead of filling a disk. Verify and remove only the new test subtree. |

The procedures in this section are follow-up tests. Their host-terminal outcomes remain pending.

## 17. Cleanup verification

The audit acquired only transient read descriptors for two existing benchmark files, released the locks, and closed both descriptors. In-memory databases and connections were closed and both SQLite runs exited 0. The owned synthetic sleep process was reaped and the monitor exited 0. No managed test files, profiles, mounts, loop devices or transient units were created this session. Historical ext4 and NTFS images, benchmark files and portable tools were left in place. The sole deliverable is this sanitized Markdown report. No commit or repository mutation was made.

## 18. Investigations required before development authorization

1. Establish a supported Linux storage target with writable permissions, links, Git, real SQLite journaling and bounded metadata/I/O, recovery, reserved capacity and relocation.
2. Validate combined native security and supervision on the normal host with explicit cancellation, descendants, migration detection, protected data, IPC/device/network boundaries and failure recovery. Carry forward the full independent acceptance matrix for unattended use.
3. Prove portable deployment and complete managed write-path confinement for pinned runtime dependencies, then exercise interrupted updates, backups and rollback.
4. Benchmark approved model/runtime builds on the reference GPU and CPU, including tool-call and planning quality, controller-only communication, process shutdown and VRAM release. Validate Gaming Mode budgets and resume behavior alongside the selected configuration.
5. Confirm frozen preview render and keyboard behavior at all target viewports, including scale and accessibility. Align Iced and egui evaluation with the authorized prototype policy.
6. Resolve provider eligibility and independently enforce zero additional cost, then close the release/licensing review and agree the next Phase 0 architecture checkpoint, milestone scope and explicit authorization.