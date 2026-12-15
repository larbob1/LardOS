# DEV-01 — First build validation

Evidence: owner-supplied local Codex report and command log, dated 2026-12-15 (local validation report). Exact tested commit: [727db2c](https://github.com/larbob1/LardOS/commit/727db2c0d435ec730dac240aab930ecde13da0ff). Results were reported by the local validator, not independently rerun by the cloud lead. Personal absolute paths omitted.

Verdict for tested revision: PARTIAL. First debug and release builds and all five tests passed; required formatting check failed. No compiler warnings or Clippy findings reported. Formatting-only patch and generated lockfile are incorporated in the follow-up commit; that changed revision requires validation before closing DEV-01.

## Environment and integrity

CachyOS x86_64, kernel 7.3.8-1-cachyos; Rust 1.100.1 (20ddd0171 2026-11-25), Cargo 1.100.1 (3acc79c0c 2026-11-05), LLVM 23.1.7, rustfmt 1.11.0, Clippy 0.1.100. 92 GiB available in authorized development workspace. Minimum Rust 1.85 remains provisional and untested. Direct HTTPS clone blocked by DNS/authentication; Codex reported reconstruction of isolated detached shallow checkout using authorized connector Git objects, exact blob/tree/commit verification and git fsck --full --strict exit 0 before and after. Initially clean. Cargo home, build output and temporary state inside checkout target directory. Cargo offline; zero external crates, one internal path dependency.

| Command | Exit | Wall time |
| --- | ---: | ---: |
| cargo generate-lockfile --offline | 0 | 0.024 s |
| cargo fmt --all -- --check | 1 | 0.076 s |
| cargo check --workspace --all-targets --offline --locked | 0 | 0.323 s |
| cargo test --workspace --offline --locked | 0 | 0.298 s |
| cargo build --workspace --offline --locked | 0 | 0.016 s |
| cargo build --workspace --release --offline --locked | 0 | 0.154 s |
| cargo clippy --workspace --all-targets --offline --locked -- -D warnings | 0 | 0.170 s |

Tests: 2 core unit + 3 CLI integration, 5 passed, 0 failed, 0 skipped. Debug executable 522504 bytes (reused test build artifacts); release executable 450272 bytes. Timings are sequential invocations, not clean-build benchmarks.

Both debug and release executables returned identical expected results. Default/status/version/help exit 0 with empty stderr; unknown, extra and unsupported arguments exit 2 with empty stdout. Status: `LardOS bootstrap: execution=disabled; live_providers=disabled; security_acceptance=not_tested`. No workload/provider operation implemented. Production acceptance not tested.

UI committed blob and local unfiltered hash before/after matched 994767a979f15888c5eaa1e187d5d9230eaf6c76. Tracked diff empty, generated untracked Cargo.lock and ignored target only. GitHub access read-only during local test. Proposed formatting patch passed git apply --check and remained unapplied in validator checkout.

## Follow-up

Apply exact rustfmt wrapping in core test only; whitespace-stripped source equivalence checked by lead. Commit Cargo-generated version-4 lockfile reproduced from supplied report; no new dependency. Retest corrected exact revision (format, locked check/test/build debug and release, Clippy, UI integrity); confirm lockfile unchanged by Cargo. No test pass claimed for follow-up before results. DEV-02 remains next, not started. No UI, host configuration, live provider or production permission change.
