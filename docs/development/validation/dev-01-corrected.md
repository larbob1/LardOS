# DEV-01 — Corrected revision acceptance

Owner-supplied Codex validation on 2026-12-15; exact revision [5ebb17d](https://github.com/larbob1/LardOS/commit/5ebb17db602e9dba3da8d5d7777d82314ccc3d4d). Fresh hash-verified checkout in authorized development workspace. All results are reported local evidence; not independently rerun in cloud. Personal paths omitted. Original [first-build evidence](dev-01-first-build.md) retained unchanged.

| Command | Exit | Wall time |
| --- | ---: | ---: |
| cargo fmt --all -- --check | 0 | 0.042 s |
| cargo check --workspace --all-targets --offline --locked | 0 | 0.136 s |
| cargo test --workspace --offline --locked | 0 | 0.267 s |
| cargo build --workspace --offline --locked | 0 | 0.017 s |
| cargo build --workspace --release --offline --locked | 0 | 0.143 s |
| cargo clippy --workspace --all-targets --offline --locked -- -D warnings | 0 | 0.159 s |

5 tests passed (2 core, 3 integration), no failures, skips, compiler warnings or Clippy findings. Both debug/release executables passed seven invocation cases: default/status/version/help exit 0; unknown, multiple unsupported and extra arguments exit 2. Output explicitly reports execution/live providers disabled, security acceptance untested. Cargo.lock unchanged byte-for-byte, tracked tree clean, approved UI blob 994767a979f15888c5eaa1e187d5d9230eaf6c76 unchanged.

DEV-01 acceptance PASS for this exact revision. Provisional minimum Rust version 1.85 remains untested; no production runtime security or portable install claim. New code requires fresh validation.
