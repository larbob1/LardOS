# Dependency and license policy — DEV-01

The original DEV-01 checkpoint used no external Rust crates and did not authorize package installation or dependency acquisition. The owner has since approved the one narrow dependency recorded below. No model download or new spending is authorized. Workspace minimum Rust 1.85 is a provisional choice, not tested compatibility. No final project license chosen; packages explicitly non-publishable.

Before adding a third-party component, record exact name/version, trusted source, integrity/provenance evidence, purpose, license and transitive compatibility, security advisories, supported platforms and resource/portability impact. Resolve license compatibility before adoption/distribution; seek owner decision if unresolved. Pin versions and retain generated Cargo.lock for application builds. Prefer offline reproducible validation after authorized dependency acquisition. No automatic host changes, paid services or unverified artifacts. Dependencies must never receive authority beyond the controller's independently enforced policy.

Ignore rules are defense in depth, not secret storage or containment. Keep credentials, private runtime data and personal paths out of Git and prompts. Inspect staged changes for accidental data. No publishing or stable release before owner approval.

## Approved Linux peer-credential dependency

Owner-approved for the DEV-02 Linux caller-identity implementation and DEV-05 stop-store confinement: `nix = 0.32.0`, exact-pinned, `default-features = false`, features `fs`, `net`, `process`, and `user`. Its safe wrappers provide `SO_PEERCRED`, descriptor-relative `openat`/`renameat`, and directory `flock` without unsafe code in LardOS. Source is the `nix` crate from crates.io, maintained at [nix-rust/nix](https://github.com/nix-rust/nix). Cargo.lock records the exact package checksums.

Locked runtime graph: `nix 0.32.0` (MIT), `libc 0.2.191` (MIT OR Apache-2.0), `bitflags 2.13.2` (MIT OR Apache-2.0), `cfg-if 1.0.5` (MIT OR Apache-2.0), and `memoffset 0.9.1` (MIT). Build-time graph: `autocfg 1.5.2` (Apache-2.0 OR MIT) and `cfg_aliases 0.2.2` (MIT). This dependency set is approved for private development use; it does not authorize redistribution or publication.

The RustSec advisory review found the historical `nix::unistd::getgrouplist` advisory patched in versions `>=0.23.0`; this project uses 0.32.0 and does not call that function. The `memoffset` advisory is patched in versions `>=0.6.2`; the lockfile has 0.9.1. The lockfile was reviewed against the RustSec advisory site, but `cargo-audit` is not installed in the existing toolchain, so no automated full-lockfile audit is claimed. Continue pinning and reviewing future updates before adoption.
