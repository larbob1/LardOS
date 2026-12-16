# Native desktop development window

The owner approved Iced for the native GUI subject to dependency and security review. The Linux development window uses the Rust controller's local Ollama adapter. The frozen Revision 7 HTML remains byte-identical at blob `994767a979f15888c5eaa1e187d5d9230eaf6c76`.

## Run

```sh
cargo run --release --locked -p lardos-desktop
```

Select an installed local GGUF model in the Workspace chat. Enter a message and press Enter or Send. Shift+Enter inserts a new line. Each request is independent. Expand chat fills the window width between the top navigation and Stop All, matching the preview. Restore layout or Escape returns to the workspace. Stop All cancels the active client request and latches this window until restart.

For an explicit live smoke test, run `cargo run --locked -p lardos-desktop -- --smoke-test`. This sends one fixed READY prompt to the first installed local model and prints the result of the check. Close the window afterward.

## Dependencies

Iced 0.14.0 is pinned with default features disabled and advanced widgets, tiny-skia, X11, Wayland and thread-pool enabled. The advanced widget feature adds no packages to the locked graph. Iced is MIT licensed. The complete registry package inventory, declared licenses, compiler requirements and checksums is in [the inventory](iced-dependency-inventory.csv). Cargo.lock pins the resolved graph. The workspace now declares Rust 1.88, the Iced minimum. Only Rust 1.100.1 was tested here.

The graph has 271 registry packages, including 264 additions. All have declared licenses and registry checksums. A version-range comparison against RustSec advisory database revision `e6a4960f44887d97ef7978baf51dbfcb12c89ef2` found one informational notice, RUSTSEC-2026-0192 for ttf-parser 0.25.1 (unmaintained). No matching security advisories were found in that snapshot. The font parser remains a maintenance risk. This review covers the locked Rust graph, including other target platforms, and does not certify system libraries or runtime security.

Iced's upstream license and release documentation are available at https://github.com/iced-rs/iced/blob/0.14.0/LICENSE and https://docs.rs/iced/0.14.0/iced/. The software renderer avoids a mandatory GPU backend.

## Scope and limitations

The native window has a development workspace, dashboard, project entry and settings navigation. Project storage, task activity and approval controls are still unconnected. The native Dashboard, Projects, Workspace and Settings layouts follow the frozen Revision 7 preview. The Workspace and the other three pages were visually compared with Firefox screenshots at 1440 × 900 on Linux X11. The native mark uses scanlines and the system Noto Sans font when available, so antialiasing and typography can differ from the browser. The model picker and editable composer are native additions. Window resize handling adjusts spacing and panel proportions. Full accessibility and cross-platform visual acceptance remain open. The GUI session's stop latch is not durable. Ollama server-side cancellation and resource cleanup remain unverified. The local service and its metadata are trusted. No generated text is executed.

Linux X11 window rendering and a real local Qwen response were checked. Wayland, other hosts, native packaging and production security acceptance remain unverified. The isolated SQLite candidate remains uncompiled.

The final Linux workspace run passed 141 tests with zero failures and two manually invoked benchmarks ignored. Formatting, all-target checks, strict Clippy, and debug and release builds passed. An explicit native smoke test printed `native_inference_smoke=passed` and the window displayed READY from Qwen. The initial compile exposed Iced API type errors, which were corrected before the final checks.

## Rendering performance

The logo and dashboard marks now use one stateless widget each, with shared cached geometry. Development builds optimize dependency code at level 2. The first build can take longer. The release command above gives the fastest available build.

On Linux x86_64, AMD Ryzen 7 3700X, Rust 1.100.1, construction of 100 workspace views took approximately 137 ms before this change and 5.1 ms afterward in the development profile. These measurements include view construction and disposal. They do not measure input latency or guarantee a frame rate. A headless benchmark of ten full 1440 × 900 render and framebuffer readback cycles took approximately 217 ms for the workspace and 138 ms for expanded chat in the development profile. The release build took approximately 87 ms and 48 ms respectively. Results vary by machine and display configuration.

The benchmarks can be repeated with `cargo test --locked -p lardos-desktop bench_ -- --ignored --nocapture`. A layout test checks the expanded content area. Live input latency, other display scales and Wayland performance still need measurement.
