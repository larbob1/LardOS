# Manual local model prototype

The owner authorized a local model path through the unfinished app. The controller CLI exposes `--list-local-models` and `--local-model NAME SHA256`. It sends one manually entered prompt to the existing loopback Ollama service. No new dependencies, model downloads or host configuration changes were made.

The adapter checks the exact installed name and digest, rejects cloud metadata and requires local GGUF metadata. It checks again after generation. The server and its metadata are trusted, and the checks cannot prevent a concurrent server-side model change. The adapter never pulls models, dispatches tools or executes generated text.

The prototype requests a 2,048-token context, 256 output tokens, no thinking output and immediate unload. Unloading can affect other users of the same server. Requests have a 180-second deadline and bounded responses. Interrupting the client does not establish server-side cleanup. OS resource enforcement, durable Stop All integration and independent security acceptance remain unverified.

## Validation

Linux, Rust 1.100.1, Ollama 0.40.22. The local server reported `qwen3.5:4b` with digest `d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`. A real controller invocation prompted for the word READY and returned READY. The first attempt produced empty visible text with the model's default thinking behavior; the request now disables thinking and rejects empty output.

Three synthetic Rust tests cover the local protocol, cloud rejection and invalid input. The full workspace validation results are recorded in the development response. The isolated SQLite candidate remains outside workspace validation.

The full offline locked workspace suite passed 134 tests with zero failures. Formatting, all-target checks, debug and release builds, and strict Clippy passed. Formatting was also applied to existing workspace files with prior formatting differences. No native SQLite candidate tests were run.
