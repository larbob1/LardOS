# Agent A: Repository lifecycle integration

Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788.
Branch: integration/repository-lifecycle.

Agents 1, 2 and 7 source changes consolidated; schema 8 included. Durable unresolved sync records block ready-state operations. Exact approval preflight added for journal admission. Controller journal wiring remains pending. No Rust compilation or tests executed on this branch. Persistent project ID reservation contract requires coordination with B and C. Preserve frozen UI, synthetic-only execution, original branches and protected refs. No live network or production storage.

## Synchronization checkpoint

Source checkpoint: 5ceaf974a1a1fb8f03bbbd93be5fb8cfcd29833c. Normal and interrupted synthetic updates now journal exact approved intent before mutation. Stopped reconciliation matches durable identity and clears the journal; readiness blocks unresolved records. Rejected preflight returns a failed report without effects. Store tests cover dirty observations and disposable reopen; controller interruption test uses registered metadata. All tests remain unexecuted. Review existing callers for ordinary-project fixture incompatibility, ready-state reconciliation semantics, failure ordering and schema compatibility before acceptance. Agent B must consume registered metadata without assuming acquisition is implemented; Agent C must independently review journal and authorization boundaries. Persistent ID reservation remains unapproved; no live operations enabled.
