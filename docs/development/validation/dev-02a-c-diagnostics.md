# DEV-02A–C diagnostic clarification and formatting correction

Follow-up to [batch validation](dev-02a-c-batch.md), tested revision dfca520f302daece6733be8e93e9e82c7ded7ec4. Owner supplied the exact rustfmt patch and five failure excerpts. All five UnixStream::pair() calls succeeded. Earlier uncertainty about locations is superseded by this report. No rerun has occurred.

| Test | Confirmed failing operation |
| --- | --- |
| disconnected_peer_is_rejected | Adapter returned Io(PermissionDenied), expected WrongLength; underlying operation unknown |
| complete_frame_without_half_close_times_out | Client write_all failed with OS error 1 before timeout test |
| invalid_version_and_opcode_produce_no_reply | Client set_read_timeout failed with OS error 1 |
| private_stream_returns_correlated_disabled_status | Client set_read_timeout failed with OS error 1 |
| truncated_or_oversized_request_produces_no_reply | Client set_read_timeout failed with OS error 1 |

PermissionDenied is confirmed. Sandbox enforcement is suspected, not established. No specific sandbox rule is identified. These tests remain failed/unverified, not waived or reclassified as passed.

Applied all three exact supplied rustfmt hunks in controller lib.rs, core lifecycle.rs and core wire.rs. Lead verified each old hunk matched exactly once and all three files were unchanged when whitespace was removed. No changes to socket behavior, dependencies, lockfile, UI or security controls. Formatting retest remains pending.

## Remaining work

Retest formatting and locked builds in the existing authorized environment. Keep all five socket tests present. Do not bypass or modify sandbox policy; if operations remain denied, report them as blocked. An independently authorized compatible validation environment may eventually supply transport evidence, without reducing security controls. Future pure/in-memory tests can supplement but not substitute for real transport validation. Actual authenticated IPC and persistent service remain outstanding; DEV-02 remains PARTIAL. Workload execution stays disabled.
