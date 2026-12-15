# DEV-05 stop-store confinement validation — 2026-12-15

Validation of the descriptor-pinned Linux stop store and the previously added controller peer-identity checks. The `nix 0.32.0` dependency is exact-pinned; the `fs` feature was enabled for safe descriptor-relative filesystem operations.

- `cargo fmt --all -- --check`, `cargo check --workspace --all-targets --offline --locked`, and strict Clippy (`cargo clippy --workspace --all-targets --offline --locked -- -D warnings`) passed.
- `cargo test --workspace --offline --locked`: all 100 tests passed. Store tests cover a pinned directory surviving replacement of its original path, rejection of a second cooperating writer, refusal to follow a symlink record, explicit initialization, synchronized replacement, generation checks, and interrupted staging.
- Locked offline debug and release builds passed. The private-status probe passed in both profiles with two replies and successful child exit. Bootstrap output continues to say execution and live providers are disabled and security acceptance is not tested.
- The workspace is on Btrfs, so this did not provide a positive live ext4 acceptance or exercise a selected production storage root. The store remains disconnected from controller startup, the desktop preview, and Stop All. Advisory locking does not constrain a same-user process that ignores it; anti-rollback remains unimplemented.
