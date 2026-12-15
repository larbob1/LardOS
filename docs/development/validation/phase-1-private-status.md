# Phase 1 validation — 2026-12-15

The exact starting revision was `fbb2ba19f84316d2d725fd255316ba4a2d51a743` on `dev`. The tested implementation revision was `17563f7b07f56d4a57933f43c2eb4320a539c5de`. Validation used the installed Linux toolchain (Rust and Cargo 1.100.1, rustfmt 1.11.0, Clippy 0.1.100). Git fetch used authorized network access. Cargo ran offline with its home, build output and test scratch space inside the disposable workspace. The workspace filesystem was Btrfs.

| Check | Starting exit | Implementation exit |
| --- | ---: | ---: |
| Rustfmt check | 1 | 0 |
| Offline locked all-targets check | 0 | 0 |
| Offline locked workspace tests, no fail-fast | 0 | 0 |
| Offline locked debug build | 0 | 0 |
| Offline locked release build | 0 | 0 |
| Strict offline locked Clippy | 0 | 0 |
| Debug private-status probe | 0 | 0 |
| Release private-status probe | — | 0 |

The starting revision passed all 78 tests. The five previously reported Unix `PermissionDenied` failures did not recur. Their original cause remains unconfirmed. Rustfmt reported differences in the CLI help, controller composition and stop-store fixture. The implementation passed all 83 tests, with zero failures or skips. The new tests cover credential rejection, descriptor reuse, the request limit and stale leases after controller restoration. The stale-lease regression was also run before the fix and reproduced acceptance of an old lease. Both candidate probes verified two correlated disabled-capability replies and clean child exit.

No external Rust dependencies were added. The lockfile blob was `22db1d707780784cb08ac9d99d03dc12c36194fb` for both revisions. The frozen UI blob was `994767a979f15888c5eaa1e187d5d9230eaf6c76` for both revisions.

Production caller identity and role binding, native ext4 acceptance, actual enforcement and cancellation, and trusted stop-record durability remain open. The Rust 1.85 minimum remains unverified. Phase 1 acceptance remains pending.
