# DEV-02H Linux peer identity validation

Candidate based on GitHub `dev` commit `80b30885e55fc1b172d0478ae021281593d30a1c`.

## Implementation

The private child session reads `SO_PEERCRED` on each inherited unnamed Unix socket. Both credentials must identify the current process's direct parent, the same positive PID, UID and GID, with UID/GID matching the child's effective IDs. The launcher must also acknowledge each per-reply receipt on the status stream before the controller sends a reply; this closes the disconnect race where a receipt write could complete just before the launcher close became visible. The one-shot test adapter also checks a positive peer PID and current effective UID. The launch token remains required. Workload and live-provider capabilities remain disabled.

Dependency: exact-pinned `nix 0.32.0` with only `net`, `process` and `user` features, plus the exact transitive versions in Cargo.lock. Provenance, features, licenses and advisory limitations are recorded in [dependency policy](../dependency-policy.md).

## Validation

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets --offline --locked`: passed.
- `cargo test --workspace --offline --locked`: 99/99 tests passed, including refusal to reply after launcher disconnect or an invalid acknowledgement.
- Debug and release workspace builds with `--offline --locked`: passed.
- Strict Clippy with `--offline --locked -- -D warnings`: passed.
- Debug and release `--probe-private-status`: both passed with two replies and successful child exit.
- Dependency inventory: `cargo metadata --locked` confirmed crate.io sources, versions and declared licenses; exact crate checksums are in Cargo.lock.
- Manual advisory review: Nix's historical `getgrouplist` advisory is patched in `>=0.23.0` and the project uses 0.32.0 without that API. The `memoffset` advisory is patched in `>=0.6.2` and the project uses 0.9.1. The `cargo-audit` executable is absent, so no automated full-lockfile scan is claimed.

These tests validate a same-user parent/child launcher arrangement on this Linux host. They do not establish a trusted GUI executable, durable controller service, production authorization boundary, storage confinement, or workload safety.
