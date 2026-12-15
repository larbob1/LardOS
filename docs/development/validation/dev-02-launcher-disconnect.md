# DEV-02 launcher-disconnect validation — 2026-12-15

Baseline `8da42eb7f832c5f5bc04f5a3ebfedcb8e7653553` passed 83 Linux tests and the debug subprocess probe. The new regression exercised separate status and launcher sockets in a real subprocess. After a successful status request, the harness closed the launcher socket while retaining the status socket. The baseline returned another status reply. The fix produced EOF without a reply and a failing subprocess exit.

The candidate passed 84 Linux tests, formatting, the offline locked all-target check, debug and release builds, strict Clippy, and both subprocess probes using Rust and Cargo 1.100.1. The existing replay, malformed-credential and request-limit checks also passed. The lockfile and frozen UI blob matched the baseline.

Production OS caller identity and role binding remain open. The installed stable Rust compiler rejects the standard-library peer credentials API as experimental. This batch used the existing Unix sockets and added no dependencies. [Rust API status](https://doc.rust-lang.org/std/os/unix/net/struct.UnixStream.html#method.peer_cred)
