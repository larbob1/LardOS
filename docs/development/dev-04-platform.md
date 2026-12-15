# DEV-04A — Synthetic platform capability preflight

Authorized Phase 1; independent pure model only while prerequisite DEV-02/03 acceptance remains open. Based on the pinned [planning specification](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/architecture/final-planning-specification.md). No runtime supervisor, file access, host changes, privilege requests, workload launch, sandbox changes or new dependencies. Not integrated into CLI or mock workflow.

Platform fixtures explicitly distinguish Unknown, Unsupported, Observed and Enforced. Only Enforced satisfies required capability checks. Synthetic portable-root identity/availability and native ext4 are required; exFAT, experimental and unknown filesystems fail closed. Free-space observation must be present and cover the reserve plus workload headroom; arithmetic overflow fails closed. Reserve chosen conservatively as 2 GiB (2,147,483,648 bytes), above the required 2 GB minimum. Zero requested budgets or storage headroom are rejected. CPU, memory and process enforcement, root confinement, owned-process cleanup and cleanup after controller loss are mandatory. If a GPU memory budget is requested, observed monitoring is insufficient; hard enforcement evidence is required.

Success is only synthetic preflight readiness, not an authorization token, production capability attestation, resource reservation or proof that a particular numeric limit is enforceable. Actual limit-specific evidence, aggregate available capacity, device selection, authentic root identity and enforcement, trusted observations, CPU-only isolation, dynamic resource scheduling, disconnect handling, OS-level containment and descendant cleanup remain future integration/testing work. Do not accept untrusted fixture values from agents. No formatting, mounting or configuration changes permitted. No automatic fallback to another storage root or weaker controls.

Seven new unit tests cover valid CPU fixture, root availability/identity, filesystems, reserve boundary, overflow/zero budgets, mandatory enforcement evidence and GPU monitoring versus enforced limit. Expected Linux inventory 52 tests; latest code not compiled or tested. Last reported 26/31 passes at dfca520, five Unix socket tests unresolved. DEV-03 and DEV-04 model work remains unvalidated. No tests removed, no acceptance waived. Batch local validation next; run all tests and report actual failures, do not bypass security restrictions.

## DEV-04B — Read-only Linux storage-root probe

Run the probe on an existing, explicitly authorized absolute directory:

```sh
cargo run --offline --locked -p lardos-controller -- --probe-storage-root /path/to/authorized-root
```

The probe opens the selected directory, reads the descriptor's kernel mount ID from `/proc/self/fdinfo`, and finds its unique entry in the current process's mount table. It requires kernel ext4 and a read/write mount and superblock. With the original directory held open, it then checks whether the selected path still resolves to the same mount, device and inode. Missing, ambiguous or oversized evidence blocks the probe. [Kernel procfs documentation](https://docs.kernel.org/filesystems/proc.html) · [Mount table format](https://man7.org/linux/man-pages/man5/proc_pid_mountinfo.5.html)

Success is a point-in-time mount and directory identity check. Write access, space and job headroom, confinement, physical storage identity, and revalidation at effect boundaries remain separate. The probe reads kernel metadata and leaves the selected filesystem intact. [Validation](validation/dev-04-storage-probe.md)

## DEV-04C — Descriptor-based storage capacity (candidate)

Code commits 488703d, f12ee69 and 1426a5e extend the existing read-only storage diagnostic with descriptor-relative fstatvfs evidence using the already pinned nix fs feature. The verified root retains the original selected path and mount/device/inode identity for revalidation before and after observation. Available bytes are based on blocks available to unprivileged callers and fundamental fragment size; inconsistent counts, zero fragment size, arithmetic overflow, read-only evidence and failed identity/mount checks are rejected. The CLI reports available bytes, the 2 GiB reserve, whether that reserve is satisfied, and execution disabled. A separate headroom check rejects zero headroom, overflow and insufficient bytes. No reservation, write-access test, confinement or workload admission is implied. This observation is not yet used at controller effect boundaries; converting the verified root into the store's directory descriptor still drops the selected-path revalidation state. Real platform evidence is not translated into synthetic Enforced flags.

Three additional tests cover arithmetic and invalid inputs, exact reserve/headroom boundaries and a real descriptor-capacity query against the test output filesystem. Expected cumulative Linux inventory 117; tests have not run. Rust, Cargo and rustfmt were not found in the chat execution environment. No CI, host changes, extra spending, new dependency, live workload or production ext4 acceptance. The existing CLI import of the Linux-only storage module is now target-gated; non-Linux compilation is not validated or declared supported. The tested branch is not advanced.
