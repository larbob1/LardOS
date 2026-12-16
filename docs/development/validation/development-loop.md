# Development-loop fixture validation

Linux x86_64, Rust and Cargo 1.100.1. Validation used the existing cached
workspace dependencies and the locked dependency graph. No provider,
repository tool or unattended service was invoked.

| Check | Result |
| --- | --- |
| Workspace tests | 155 passed, 2 ignored manual benchmarks |
| Formatting | Passed |
| Workspace all-target check | Passed |
| Strict workspace Clippy | Passed |
| Debug and release workspace builds | Passed |
| Development-loop CLI demo | Passed, including two-project automatic batch |
| Frozen Revision 7 HTML | Git blob 994767a979f15888c5eaa1e187d5d9230eaf6c76 |

The active workspace is validated here. The isolated SQLite candidate remains
outside the workspace and is uncompiled. The tests use synthetic identities,
revision values and evidence. Production acceptance, durable recovery and real
unattended execution remain open. The tested branch is unchanged.
