# Supervised desktop fixture

This Linux development app includes a supervised disposable Git fixture and a separate foreground, read-only repository chat candidate. It cannot merge changes or update the installed application.

## Read-only repository chat candidate

In the existing chat, send `/repo /absolute/canonical/path` with a user-owned directory. Then select an installed local model and ask it to inspect files. To select another directory, send the command again while no response is running. **Stop all** revokes the selection. The model can request bounded file reads and directory listings. It cannot execute commands or modify files through this path. The response lists the paths actually requested, or says that none were read.

This foreground path uses the existing local Ollama server. The controller roles are synthetic and do not authenticate a human identity. Server network isolation and server-side cancellation are unverified. Repository contents are supplied to Ollama when the model requests them. Use only data you are comfortable providing to that local service. Client cancellation and Stop reject later controller requests, but they do not prove that Ollama has stopped processing.

The selected directory must be absolute and canonical, without symlink components. Hidden paths, symlinks, hard-linked files, cross-device traversal, binary files and oversized responses are rejected. A selection expires after five minutes and can be made again. The development job and self-update path remain separate and disabled. Real-model and target-host validation remain open.

## Run a supervised check

Use a private development checkout with an existing Rust toolchain, the reviewed offline Cargo cache and a compatible Git at `/usr/bin/git`. Use a separate disposable build folder for this candidate. Rust and Git versions actually tested are in the [validation record](validation/desktop-fixture.md). The offline path needs no model, account, network access or external service.

```sh
cargo run --offline --locked -p lardos-desktop
```

1. Open **Projects** and choose **Addition fixture**. The task is to fix the addition function in `src/lib.rs`. The controller report shows the scope and limits. Decline to record a refusal.
2. To edit the source directly, choose **Edit src/lib.rs** with an empty proposal box. The editor loads the full pinned base file, including tests. Replace the minus sign in `left - right` with a plus sign, check the changed line in the report and choose **Approve edit**. **Revert** discards the unsaved edit. **Back to JSON** is available on a clean buffer. A changed test, extra code or altered formatting blocks approval. The editor accepts multiplication as a negative example for the checks. Drafts exist only in memory. Only the normalized expression proposal enters the controller journal.

   Alternatively, choose **Rehearse** to approve one mock proposal, or paste a proposal in the fixture editor and press **Approve JSON**. The editor is separate from chat. A valid example follows.

   ```json
   {"tool":"propose_patch","path":"src/lib.rs","patch":"left + right"}
   ```

3. Choose **Start rehearsal** or **Start checks** within five minutes. The controller generates its own private repository and constructs fixed source from the permitted expression. It never interprets the response as a command, path or Rust program. Multiplication fails the cases. Subtraction leaves the original bug and is rejected. Extra fields, other files and other operations confer no authority.
4. Choose **Inspect patch**. Check the changed lines, full base and candidate hashes, checks and controller history in the central report. **Accept** revalidates the exact evidence and records the fixture decision. **Reject** closes this attempt. A decision cannot apply to another job, even if it produced the same commit. Acceptance expires after 30 minutes. A new task requires fresh approval.

Before review, the controller compares the base blob with the editor template, checks loose Git objects with strict fsck, compares the staged tree with the pinned candidate and verifies the displayed diff in reverse using Git's check-only mode. These checks run only during construction. The existing manifest pins the branch and detached HEAD and excludes pack indexes and commit graphs. A compatible Git with `fsck --no-references` is required. This avoids external helper dispatch in the restricted Git environment. No request can select a GitHub repository, credential, path, command or branch.

The five checks evaluate the fixed arithmetic grammar against the bytes read from the committed blob. They do not compile or run model-authored code. The only Git branch in the generated repository stays on its base commit. The proposal uses a detached HEAD. No remote is configured. Each attempt retains its own files for inspection.

**Approve local job** binds the selected installed model name and digest when a model is listed. **Start local job** checks readiness and reports a blocker. The current fixture cannot establish model artifact trust, isolated inference or owned cancellation. Even a host with finite resource limits cannot activate this route in this build. It never substitutes a mock answer. The previous standalone model run and manual chat do not establish these controls.

## Check build isolation for an edit

With a valid change in **Edit src/lib.rs**, choose **Approve preflight** and then **Check isolation**. This spends the one approved attempt. It creates the same disposable Git candidate and runs the same arithmetic cases. A failed arithmetic case stops the job before the host checks. The controller records two observations for a passing candidate. One covers cgroup v2 membership and resource ceilings. The other covers toolchain paths, ownership and private descriptors. “Observed” means those checks passed at that instant.

The build stays **Blocked** even if both observations pass. The desktop does not launch a compiler. Containment, toolchain provenance and process cleanup need independent validation. The report shows the diff and commit hashes for diagnosis. There is no decision button or fallback. Choose **New task** for another attempt. On reopening a blocked job the controller checks the saved repository again. Changes lock the fixture for investigation.

Use a disposable build folder for this version. Older versions cannot decode the new diagnostic events. A stopped or locked journal must never be discarded to resume work.

## Stop and recovery

**Stop All** cancels pending fixture work and chat requests, revokes approvals and persists a latch. Wait for the worker to exit. **Acknowledge stop** returns a clean stop to idle only. It does not resume work. Losing the GUI connection while approved, running or verifying causes the controller to stop. A crash during an unfinished operation or cancellation leaves an incident on reopening. A stale approval cannot start a job. An incident cannot be cleared through ordinary controls.

The controller creates `.lardos-supervised/` beside the executable and keeps a bounded, synchronized journal and generated repositories there. The report is scoped to the current task. A second cooperating controller is denied. It checks 2 GiB reserve plus 128 MiB of job headroom and locks on ambiguous storage. It never falls back to a different path. The journal is private development data. Do not put it in Git. Keep the same build directory for recovery. A deleted directory, replacement build directory or complete rollback cannot be distinguished reliably without a separate trusted anchor.

The CLI and browser prototypes use other entry points and are outside this fixture controller. Stop All does not prove that a previously running Ollama service, unrelated launcher or remote service has shut down. The [security gates](validation/desktop-fixture.md#remaining-mandatory-gates) prevent unattended use.
