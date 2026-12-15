# DEV-02A–C — Batch validation

Owner-supplied local Codex report, 2026-12-15. Exact tested revision: [dfca520](https://github.com/larbob1/LardOS/commit/dfca520f302daece6733be8e93e9e82c7ded7ec4). Cloud lead did not rerun the commands. Local absolute paths omitted.

**Verdict: PARTIAL.** Both builds passed; 26 of 31 tests passed. Five Unix stream tests failed with PermissionDenied before expected behavior could be verified. The detailed error location and policy cause are not established by the supplied summary. These are unvalidated transport tests, not evidence that the transport passes or proof of a logic defect. Keep failures visible; do not skip tests or bypass sandbox policy.

| Check | Exit |
| --- | ---: |
| Rustfmt | 1 |
| Offline locked workspace check | 0 |
| Offline locked workspace tests (no-fail-fast) | 101 |
| Offline locked debug build | 0 |
| Offline locked release build | 0 |
| Strict Clippy | 0 |

26 passed, 5 failed, 0 skipped. Passing tests covered lifecycle and lockdown precedence, request rejection, queue limits, request/reply codecs, disabled capabilities and CLI regressions. Both executables matched prior CLI behavior; unsupported arguments exit 2. No compiler warnings or Clippy findings reported. Debug build 0.016 s (reused test artifacts), 738144 bytes; release build 0.279 s, 453784 bytes. Lockfile unchanged, zero external Rust crates, tracked working tree clean; frozen UI blob 994767a979f15888c5eaa1e187d5d9230eaf6c76.

Three rustfmt findings were reported; Codex produced a proposed unapplied patch. Patch and full command log were referenced by local filesystem links, not attached or accessible to the lead. Exact diff and failure locations are pending; no source correction claimed.

## Next steps

Obtain exact formatting diff and relevant five failure excerpts (redact personal paths); apply only verified whitespace corrections. Retest formatting and portable tests. Keep Unix transport acceptance blocked until tests can run in an explicitly authorized compatible test environment with its existing security controls intact. If socket support is denied, report the blocker; do not relax restrictions or use alternate execution to evade them. Pure mock-based transport tests may supplement coverage but cannot replace OS transport evidence. DEV-02 authentication, persistent service and actual communication remain incomplete. No production security claim or workload execution authorization.
