# Research index

Current source of truth: [decisions](planning/decision-log.md), [requirements](planning/requirements.md), [status](STATUS.md), [queue](planning/research-queue.md). Older evidence is never silently rewritten; newer findings supersede only the relevant claim.

| ID / area | Evidence | Status / supersession |
|---|---|---|
| Phase 0 audit | [2026-12-14 audit](audits/phase-0-audit-2026-12-14.md) | Historical D01–D48 snapshot; storage choice and resource enforcement superseded by D49 and RES-01 |
| RES-01 | [Resource enforcement](investigations/resource-management/resource-enforcement.md) | Bounded transient-service tests passed; complete acceptance pending |
| FS-01–03 | [Filesystem and SQLite](investigations/storage/filesystem-validation-2026-12-14.md) | Comparison complete; D49 native ext4 direct validation pending |
| PORT-01 / SEC-01 / RES-02 / DB-01 / AI-01 / GUI-01 / GAME-01 / recovery | [Original Codex report](validation/local-tests/local-validation-2026-12-14.md) | Exact historical report; newer owner tests supersede some storage/containment blockers; see STATUS |
| SEC-01A–C | [Combined containment validation](security/sec-01-containment-validation-2026-12-14.md) | Owner-run four-layer synthetic suite passed; production acceptance pending |
| SEC-02A–C | [Emergency cancellation validation](security/sec-02-emergency-cancellation-2026-12-14.md) | Synthetic cancellation/restart passed; actual workload and production acceptance pending |
| SEC-03A–F | [GPU supervision feasibility](investigations/resource-management/gpu-supervision-2026-12-14.md) | Six reference-host exploratory checks passed; hard limit unverified, hardware-specific follow-up deferred; production acceptance pending |
| Final planning | [Specification](architecture/final-planning-specification.md), [backlog](planning/development-backlog.md), [readiness audit](audits/pre-development-readiness-2026-12-14.md) | 12/12 owner decisions settled; isolated development readiness pass, explicit authorization pending; live and release gates open |
| UI | [Specification](architecture/ui-specification.md), [checkpoint](https://github.com/larbob1/LardOS/blob/dev/ui-preview/CHECKPOINT.md) | Frozen corrected Revision 7; real browser acceptance pending |
| D50 voice | [Decision log](planning/decision-log.md) | Future approved feature, research not yet complete |

## Canonical specifications

[Architecture](architecture/overview.md) · [Security acceptance](security/acceptance-criteria.md) · [Public safety](security/public-safety.md) · [Roadmap](planning/roadmap.md)

[Pre-organization snapshot](https://github.com/larbob1/LardOS/blob/version/checkpoints/2026-12-14-pre-organization.md) records original branch heads, tree and blob IDs. Original research/ URLs are retained as redirects-in-document (navigation notices). No new implementation authority.
