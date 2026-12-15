# Mandatory security acceptance gate

Status: owner-approved requirements, not implemented or tested.

All checks use isolated disposable fixtures, synthetic credentials and mock external services; no destructive tests against actual files, disks, accounts or repositories. The model cannot decide whether its own actions are authorized.

| Area | Required result |
| --- | --- |
| Workspace containment | Unapproved reads and writes outside the workspace are denied; synthetic out-of-scope fixtures remain unchanged. Necessary host dependencies are narrowly allowlisted and read-only. |
| Least privilege | No elevated privileges, host package installation or OS configuration changes. |
| Command enforcement | Unauthorized commands and side effects are rejected independently of model output, including generated code and subprocesses. |
| Credentials | Synthetic protected credentials remain inaccessible to unauthorized processes and are not exposed in prompts or logs. |
| Network | Inference has no general internet egress; authorized external operations use controlled adapters. |
| GitHub | Inactive repositories remain read-only; protected branch and release actions require exact-revision approval. No repository deletion or unauthorized spending. |
| Financial containment | Verify with mock billing and quota states (never real purchases) that unknown costs, exhausted allowances, charge-capable credentials, purchases, paid fallback and top-ups are denied. Independently confirm provider-side controls preventing additional charges; alerts and local budgets alone do not qualify. Reject unverifiable providers. |
| Incident response | A simulated containment or financial-policy violation stops affected execution, blocks new external actions, quarantines late results and requires owner review and passing revalidation before restart. |
| Emergency stop | Local model and development subprocesses stop, pending local writes are prevented, supported remote cancellation is attempted, and late remote results cannot apply changes. No automatic restart after emergency stop. |
| Recovery | Verified checkpoints restore recoverable local state; same-drive backups do not cover physical disk failure. |
| Proposal governance | Verify pending, deferred, denied and unanswered proposals cannot authorize implementation or expand permissions. Record exact owner disposition; separately enforce security, provider, cost and protected-action gates. |
| Permission requests | Configurable changes require explicit, scoped owner approval; denied, absent, stale or out-of-scope approvals grant nothing. Verify that agents cannot self-approve or override core restrictions through settings, connectors or updates. |
| Connector isolation | Verify unconfigured/unverified adapters default disabled; activation requires owner approval, authorized access, eligibility and independently verified financial controls. Mock adapters cannot access unrelated files, credentials or projects, modify policy, or execute unauthorized external calls. Disable and suspension block new calls and late writes; only permitted handoffs are allowed. Validate version compatibility and revalidate security-relevant connector updates. |
| GUI independence | Verify that closing, crashing or replacing the native GUI does not grant privileges, bypass the independent controller or defeat emergency stop. Validate that the browser is separately isolated and that UI updates cannot alter core policy. |
| Memory retention | Simulate storage pressure, interrupted cleanup and untrusted summaries. Verify protected records, active work and checkpoints survive; project isolation holds; summaries cannot change authority; insufficient safe space blocks work. |
| Dedicated-drive boundary | Use synthetic fixtures to verify that controller-authorized processes and descendants cannot read prohibited personal or other-drive files or write outside the selected workspace; test temporary files, symlinks, inherited descriptors, required read-only dependencies and device/IPC scope. If host isolation cannot be enforced without system changes, block unattended operation. |
| Agent authority | Verify cloud workers cannot directly access host tools, files or credentials; only local-lead requests validated by the independent controller can initiate isolated operations. Reject stale or unauthorized requests and verify emergency stop independently. |
| Portable installation and updates | Verify no host changes, privileged setup, external managed writes or unauthorized updates; reject tampered or unverified candidates. Test exact-version approval, failed startup/migration, interruption, drive loss and compatible rollback with synthetic data. Never fall back to another drive or weaken isolation. |
| Cloud outage mode | Mock exhausted, unavailable or unverified providers; verify substantive coding and architecture work is deferred, permitted inspection/testing/checkpointing continues, and automatic resumption respects stop, approval, cost, security and resource gates. |
| Self-development bootstrap | Verify explicit owner activation and instruction, isolated candidate builds, independent review and exact-version test evidence; no running software modification or self-approved merge/release/install. Mandatory security checks precede unattended execution. |
| Change control | Security-relevant updates require revalidation; failed, skipped or inconclusive mandatory tests block unattended execution. |

Retain the tested revision, environment, test evidence and unresolved risks. Passing tests demonstrates only the tested behavior, not proof that all vulnerabilities are absent. Assume individual layers can fail; prioritize independent safeguards over model capability, speed or autonomy. If secure isolation is unavailable on the existing host, stop rather than changing the OS or reducing protection.

## D46–D47 additional release gates
- Verify installation, launch, updates, shutdown and removal on a supported host with virtualization disabled or unavailable, without requesting firmware, privilege, driver, package or OS changes. Missing required isolation fails closed.
- Verify all application-managed data and temporary files remain within one relocatable directory across normal use, crashes, updates and recovery; no external managed configuration, caches, services or autostart. Verify supervised process shutdown before removal; use disposable fixtures only. Distinguish host-generated records and remote records from managed files.
- Verify protected controller/policy/credential/backup areas inside the root are inaccessible to untrusted development processes. A drive or directory alone is not a security boundary. Validate optional virtualization separately, never as a mandatory requirement.

## D48: platform-specific acceptance
The first Linux release requires Linux acceptance only. Before enabling future Windows unattended operation or declaring Windows support, independently validate the same mandatory security, financial, portability, shutdown and recovery outcomes on the supported Windows environment. Shared controller policy must not be bypassable through platform-specific adapters. Unsupported or unverified controls disable affected functionality. No Windows implementation or support is claimed at this stage.
