# LardOS — Development

The Linux development desktop can check a restricted patch in a generated Git project under owner supervision. Live coding models, production repositories, integration and unattended operation remain disabled. [Try the supervised fixture](docs/development/desktop-fixture.md).

[Agent instructions](AGENTS.md) · [Development status](STATUS.md) · [Phase 1 scope and validation](docs/development/phase-1.md) · [Frozen UI preview](ui-preview/LardOS-Dev0.0.01.html) · [UI checkpoint](ui-preview/CHECKPOINT.md)

The workspace contains lardos-core, lardos-controller and lardos-desktop. On Linux, `cargo run --offline --locked -p lardos-controller -- --probe-private-status` starts the read-only controller, provisions a one-use launch credential over a dedicated inherited Unix socket, and verifies two status replies and a clean exit. The status service exposes a single read-only operation. Production caller identity, workload execution, and provider access remain pending. [Latest Phase 1 validation](docs/development/validation/phase-1-private-status.md) · [DEV-02 checkpoint](docs/development/dev-02-controller.md).

Planning baseline: [final specification](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/architecture/final-planning-specification.md), [development backlog](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/development-backlog.md), [decisions](https://github.com/larbob1/LardOS/blob/b3adfbd7f1d299b759d25f5402f6604f1128d54c/planning/decision-log.md). Local research/ is a retained D01–D48 snapshot; do not synchronize it automatically. Preserve frozen HTML blob 994767a979f15888c5eaa1e187d5d9230eaf6c76.

## Manual local model prototype

The development controller can send one text prompt to an already-installed local Ollama GGUF model. The existing Ollama server must be reachable at `127.0.0.1:11434`. No models are downloaded by LardOS.

```sh
cargo run --offline --locked -p lardos-controller -- --list-local-models
cargo run --offline --locked -p lardos-controller -- --local-model MODEL_NAME SHA256_DIGEST
```

Copy the name and full digest from the first command, then enter a prompt and press Enter. Each invocation handles one prompt. The adapter checks the selected model metadata before and after generation. It requests immediate model unloading after generation, which can affect other users of the same Ollama server.

This is a foreground CLI prototype. The server is trusted to run locally. The adapter limits prompt size, context and output tokens and applies a request deadline. These limits do not enforce operating-system resource isolation. Ctrl+C stops the client; server-side cancellation and cleanup are not independently verified. The frozen UI, durable Stop All integration and production security acceptance remain unfinished. Generated text has no execution authority.

[Implementation and validation record](docs/development/validation/manual-local-model.md)

## Native desktop development window

### GitHub repository chat candidate

The Projects screen can discover repositories using an already installed GitHub CLI (`gh`) signed in to github.com. Use `gh auth login` to sign in before starting the desktop, then choose **Projects → Sync GitHub** and select a listed repository. Git and GitHub CLI must be on PATH, and the signed-in account must have access to the repository. Organization access can require additional authorization. The selection makes a shallow checkout in a private temporary directory and opens it in the existing read-only chat; it does not push, open pull requests, or enable autonomous development. The app attempts to remove its temporary checkout on normal close or replacement; an abnormal exit can leave private data in the temporary directory. Local model output remains untrusted; the existing Ollama isolation and server-side cancellation limitations apply.

This is a development candidate, not a production GitHub integration. Live private repository discovery, desktop selection, credential handling on the target host, download size limits and complete process-tree cancellation remain unverified. The CLI integration uses the user's existing `gh` configuration and does not implement an in-app GitHub App sign-in. Do not put credentials in chat or repository files.

Local candidate evidence: desktop compilation passed; five catalog fixture tests and a headless selection/stop test passed. A public checkout of `larbob1/LardOS` produced its README and was removed on release, and a simulated GitHub CLI response produced two catalog entries. These checks did not validate a real account, private repository, live model or target-host GUI. The prior desktop suite passed 17 tests with two ignored before the new selection test was added.

Start the native Iced desktop with the reviewed dependencies already cached.

```sh
cargo run --offline --locked -p lardos-desktop
```

Open **Projects** and select **Addition fixture**. Rehearse a mock job or approve an offline JSON proposal, start checks, inspect the exact patch and record a decision. Stop All persists across reopening the same build directory. The separate local text chat uses a previously installed Ollama server. No model is needed for the fixture rehearsal. [Owner workflow and recovery](docs/development/desktop-fixture.md) · [Current evidence and limitations](docs/development/validation/desktop-fixture.md).

## Graphical local model prototype

From the repository, run

```sh
cargo run --offline --locked -p lardos-controller -- --serve-local-ui
```

Open the printed loopback URL in your browser. The Workspace chat selects an installed local model and sends each prompt through the controller. Enter sends and Shift+Enter adds a line. Stop All blocks further requests and cancels the client connection. Restart the command to resume.

The served interface uses the frozen Revision 7 layout. The archived HTML remains unchanged. This is a browser-based development prototype. Chat turns are independent and are not saved. Server-side model cleanup and durable emergency-stop enforcement remain unverified. The existing Ollama server must be running with an installed local model. No downloads are performed.

An optional live Firefox smoke test can be run after building the controller with `python3 tools/validate_local_ui_browser.py`. It sends a short prompt to the first installed local model.

## Branch navigation

- [main](https://github.com/larbob1/LardOS/tree/main): stable owner-approved releases.
- [dev](https://github.com/larbob1/LardOS/tree/dev): approved development and frozen UI.
- [research](https://github.com/larbob1/LardOS/tree/research): canonical planning and research.
- [proposals](https://github.com/larbob1/LardOS/tree/proposals): unapproved scope proposals.
- [version](https://github.com/larbob1/LardOS/tree/version): historical checkpoints and releases.

Legacy branches remain preserved. No UI redesign, live provider activation, additional spending, host modifications or release authorized.
