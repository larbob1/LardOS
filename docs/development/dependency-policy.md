# Dependency and license policy — DEV-01

## Markdown chat candidate

The desktop enables the existing Iced 0.14 `markdown` feature for private development. Cargo.lock records crates.io checksums for the added graph: pulldown-cmark 0.12.2 and pulldown-cmark-escape 0.11.0 (MIT), and getopts 0.2.24, unicase 2.10.0, and unicode-width 0.2.3 (MIT OR Apache-2.0). The targeted RustSec reviews RUSTSEC-2026-0414 and RUSTSEC-2026-0433 list versions below 0.13.0 as unaffected. This is not a complete advisory or redistribution review. Model messages are capped before parsing. Production dependency and license acceptance remains open.

The original DEV-01 checkpoint used no external Rust crates and did not authorize package installation or dependency acquisition. The owner has since approved the one narrow dependency recorded below. No model download or new spending is authorized. Workspace minimum Rust 1.85 is a provisional choice, not tested compatibility. No final project license chosen; packages explicitly non-publishable.

Before adding a third-party component, record exact name/version, trusted source, integrity/provenance evidence, purpose, license and transitive compatibility, security advisories, supported platforms and resource/portability impact. Resolve license compatibility before adoption/distribution; seek owner decision if unresolved. Pin versions and retain generated Cargo.lock for application builds. Prefer offline reproducible validation after authorized dependency acquisition. No automatic host changes, paid services or unverified artifacts. Dependencies must never receive authority beyond the controller's independently enforced policy.

Ignore rules are defense in depth, not secret storage or containment. Keep credentials, private runtime data and personal paths out of Git and prompts. Inspect staged changes for accidental data. No publishing or stable release before owner approval.

## Approved Linux peer-credential dependency

Owner-approved for the DEV-02 Linux caller-identity implementation and DEV-05 stop-store confinement: `nix = 0.32.0`, exact-pinned, `default-features = false`, features `fs`, `net`, `process`, and `user`. Its safe wrappers provide `SO_PEERCRED`, descriptor-relative `openat`/`renameat`, and directory `flock` without unsafe code in LardOS. Source is the `nix` crate from crates.io, maintained at [nix-rust/nix](https://github.com/nix-rust/nix). Cargo.lock records the exact package checksums.

Locked runtime graph: `nix 0.32.0` (MIT), `libc 0.2.191` (MIT OR Apache-2.0), `bitflags 2.13.2` (MIT OR Apache-2.0), `cfg-if 1.0.5` (MIT OR Apache-2.0), and `memoffset 0.9.1` (MIT). Build-time graph: `autocfg 1.5.2` (Apache-2.0 OR MIT) and `cfg_aliases 0.2.2` (MIT). This dependency set is approved for private development use; it does not authorize redistribution or publication.

The RustSec advisory review found the historical `nix::unistd::getgrouplist` advisory patched in versions `>=0.23.0`; this project uses 0.32.0 and does not call that function. The `memoffset` advisory is patched in versions `>=0.6.2`; the lockfile has 0.9.1. The lockfile was reviewed against the RustSec advisory site, but `cargo-audit` is not installed in the existing toolchain, so no automated full-lockfile audit is claimed. Continue pinning and reviewing future updates before adoption.

## DEV-06 native SQLite dependency candidate (not activated)

Selected for evaluation: exact `rusqlite = 0.44.0`, default features disabled, feature `bundled`; upstream [release documentation](https://docs.rs/crate/rusqlite/0.44.0) and [manifest](https://docs.rs/crate/rusqlite/0.44.0/source/Cargo.toml.orig). MIT binding, bundled SQLite 3.55.0 public-domain engine, native C compilation; expected libsqlite3-sys 0.41 series (MIT). Bundling avoids relying on a possibly older host SQLite installation. [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) identifies affected earlier bundled versions and a fix starting at SQLite 3.54.0 / libsqlite3-sys 0.39.0. This is a targeted advisory review, not a security audit of the resolved dependency graph.

The selected Rusqlite requires Rust 1.89, higher than the provisional workspace 1.85. No workspace MSRV change is made. Candidate code and an isolated manifest are staged under crates/lardos-controller; no dependency resolution, acquisition, build scripts, or installation performed. Main workspace manifests and Cargo.lock remain untouched. Before activation: resolve and record the complete lockfile on an authorized toolchain; verify checksums, licenses, all transitive advisories, bundled FTS5 support and native toolchain availability; resolve project license and MSRV decision; validate in a disposable authorized environment. Never manually invent lockfile checksums or claim the candidate is approved for production.


## DEV-06 isolated private-development review

The supervised disposable-patch milestone authorizes evaluation of the
existing SQLite candidate. Its initial separate Cargo.lock resolved 11 registry
packages. The crates.io version metadata checksums matched every locked
checksum and none was yanked. All declared licenses are MIT, Apache-2.0 or
their dual-license alternatives. These are compatible for this private,
non-published evaluation. The project license and redistribution decision
remain open.

The resolved graph is rusqlite 0.44.0, libsqlite3-sys 0.41.0, bitflags
2.13.2, fallible-iterator 0.3.0, fallible-streaming-iterator 0.1.9,
smallvec 1.16.6, cc 1.14.0, find-msvc-tools 0.1.18, shlex 2.0.1,
pkg-config 0.3.34 and vcpkg 0.2.15. Exact checksums are in the candidate
lockfile. Sources are the crates.io registry and upstream repositories linked
in its version metadata. OSV's crates.io version queries returned no
vulnerabilities for these versions during this review. The targeted
[RustSec SQLite advisory](https://rustsec.org/advisories/RUSTSEC-2026-0459.html)
identifies libsqlite3-sys 0.39 and later as patched. This review is not a
security audit.

The isolated candidate requires Rust 1.89 and a native C compiler for bundled
SQLite. The current development toolchain is Rust 1.100.1 on Linux x86_64.
The active workspace's Rust version remains unchanged. Only private,
disposable fixture evaluation is approved here. Production storage,
distribution and a workspace-wide MSRV change require further review.


The supervised fixture subsequently added the existing controller as a local
path dependency. Its six additional registry packages match the active
workspace lockfile checksums and its previously reviewed dependency graph.
The candidate lockfile records the combined graph. The controller remains
unchanged in its dependency selection.

## Owner decision: development workspace integration (2026-12-16)

The owner approved integration of the existing pinned rusqlite 0.44.0 dependency into the development workspace, raising the workspace minimum Rust version to 1.89, and connecting persistent scheduling to the desktop controller within the disposable fixture scope. This supersedes the earlier approval restriction for development integration only. Preserve exact dependency pins, generate the workspace lockfile using Cargo, and validate the resolved graph before promotion. Production storage, unattended execution, live providers, spending, UI changes, and release remain unauthorized. Implementation and validation are pending.
