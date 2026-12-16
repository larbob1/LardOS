# Graphical local model prototype

The foreground controller serves a development copy of the Revision 7 preview on an ephemeral IPv4 loopback port. The archived HTML remains unchanged. The served copy permits same-origin requests and loads a small script that connects the Workspace composer, model selector and Stop All button.

Start with `cargo run --offline --locked -p lardos-controller -- --serve-local-ui` and open the printed URL. An existing local Ollama server and installed GGUF model are required. The model selector uses installed names and digests. Each message is an independent generation. The prototype does not save conversations or implement the other project controls.

The bridge checks the Host, Origin and a random session token for API calls and limits concurrent connections. Stop All latches the bridge closed and interrupts its active client request. Restart the controller to resume. Server-side cancellation and resource cleanup remain unverified. This bridge does not provide production caller authentication, durable stop enforcement, OS isolation or native GUI packaging. The local server and its metadata are trusted.

## Validation

Firefox 162 headless smoke testing opened the served interface, selected an installed local model, submitted a prompt and displayed READY from the real model. Stop All then disabled the composer. An initial browser test failed because the preview's content security policy blocked fetch. The served copy now permits same-origin connections and the test passed.

The optional `tools/validate_local_ui_browser.py` smoke test requires an existing Firefox installation, a built controller and an installed local Ollama model. It uses a temporary browser profile under the build directory. Rust tests cover cross-origin rejection, cancellation signaling and rejection after stopping.
