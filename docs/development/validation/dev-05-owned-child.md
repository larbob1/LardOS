# DEV-05 owned-child cancellation validation — 2026-12-15

Baseline `17ca12776bfb9ccaf9e834cb61528f02160467c6`. Validation ran on Linux with installed Rust and Cargo 1.100.1. Cargo ran offline with build, home and scratch state inside the authorized disposable workspace.

- 90 of 90 Linux tests passed. Format, offline locked all-target check, debug and release builds, strict Clippy, and both private-status probes passed.
- The new fixture tested the real probe finish path in debug and release. On an expired exit deadline, the probe returned the timeout, terminated its direct child and confirmed reaping. A repeated cancellation returned the same exit status. A separate live witness survived cancellation and later exited successfully.
- Tests exercised the direct owned child on an available Linux process API. Descendant cancellation, forced controller loss and kernel refusal to terminate a child remain unverified.
- The frozen UI and lockfile matched the baseline. No dependencies were added.
