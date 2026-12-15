# Phase 1 — Batch validation

Owner-supplied local Codex report, 2026-12-15. Exact tested revision [4873cf9](https://github.com/larbob1/LardOS/commit/4873cf92f497cebc139d89a96d4cdcdfb1f01945). Cloud lead did not rerun commands. Personal local paths omitted.

**Verdict: PARTIAL.** 60 expected Linux tests executed; 55 passed, five failed, zero skipped.

| Component | Pass | Fail |
| --- | ---: | ---: |
| DEV-01 bootstrap and CLI | 5 | 0 |
| DEV-02 controller and communication | 21 | 5 |
| DEV-03 authorization and leases | 14 | 0 |
| DEV-04 platform preflight | 7 | 0 |
| DEV-05 stop/restart | 8 | 0 |

| Check | Exit |
| --- | ---: |
| Rustfmt | 1 |
| Offline locked all-target check | 0 |
| Offline locked tests, no-fail-fast | 101 |
| Offline locked debug build | 0 |
| Offline locked release build | 0 |
| Strict offline locked Clippy | 0 |

No compiler warnings or Clippy findings reported. Debug build: 0.019 s, 805008 bytes, reused artifacts. Release build: 0.321 s, 453768 bytes. Both binaries preserved prior CLI behavior, unsupported arguments exit 2, execution and live providers disabled. Cargo.lock byte-identical to DEV-01, zero external Rust dependencies, tracked tree clean, frozen UI blob 994767a979f15888c5eaa1e187d5d9230eaf6c76.

Previous three formatting corrections passed. New formatting findings in authorization.rs, platform.rs and stop_gate.rs; proposed patch reportedly passes git apply --check, remains unapplied. Full report/patch is referenced by a local path, not supplied in this chat; exact diff unavailable to lead. Obtain the exact patch before applying it.

Five Unix stream failures repeat prior [diagnostics](dev-02a-c-diagnostics.md): three client read-timeout setup denials, one client write denial, one adapter PermissionDenied with underlying operation unknown. Sandbox policy suspected, not confirmed. No restriction changed or bypassed. Five tests remain failed/unverified; do not skip or treat as passing.

DEV-03–05: all 29 synthetic model tests passed. This does not establish authenticated identity, actual OS enforcement, durable latch or cancellation, persistent controller operation or production acceptance. DEV-01 remains accepted; DEV-02–05 remain open. Next: apply exact whitespace patch and verify, then connect independent models via an inert synthetic composition; actual transport and platform acceptance require permitted compatible test evidence. No live operation or later-phase authorization implied.

## Formatting follow-up

Owner supplied the complete ten-hunk rustfmt patch for authorization.rs, platform.rs and stop_gate.rs. Applied exact replacements after verifying each old fragment occurred once; normalized source comparison confirms only whitespace and Rust optional trailing commas changed. No logic or tests altered. Rustfmt/build retest on the corrected revision remains pending. Five Unix stream tests remain unresolved; all production gates remain open.
