# DEV-11 — Manually reviewed synthetic drafts

The isolated native fixture controller now distinguishes submission, separate fixture review, and explicit synthetic owner approval. A direct success result is rejected; failure/retry remains available. A draft and review are bound to the exact pending assignment, cannot be replaced, and expire with the existing request. Stop or incident invalidates both. The reviewer must have a different fixture worker label from the assigned worker. This is not authenticated independence, real approval, or real test evidence.

Migration 5 retains the approved review metadata and requires it before a new successful attempt. The native store inserts review metadata and completes the attempt/task in a single transaction. Earlier migrations and Python previews are unchanged; historical successes are not retroactively certified. The native demo exercises missing review, self-review, wrong role, successful approval and invalidation by incident. No actual model, provider, executable action, or external integration was implemented. The model-independent lead/provider adapters remain pending.

## Validation

Candidate b9c47dcdcb8daa90d373f2c7507876305d1073d1. Python 3.13.5 and SQLite 3.46.1. The local migration 5 Git blob matches ab473b97014f7342fa4f1ded658d3a5a51bd1d9a; migrations 1–4 and three preview scripts match their previous recorded blobs. The application preview, scheduler preview and scheduler regression scripts all exited zero. A separate disposable in-memory migration-chain exercise verified:

- Unreviewed success, self-review and missing owner approval rejected.
- Injected rollback removed the review and preserved the running attempt.
- Reviewed success unlocked the dependent task; evidence updates and deletion rejected.
- Late review after cancellation/stopped scheduler rejected; integrity and foreign-key checks passed.

These checks exercise SQLite constraints and transactions, not the Rust facade. Rust/Cargo remain unavailable. The isolated candidate has not been compiled, its dependencies remain unresolved, and the database is not production durable storage. No promotion or new spending.
