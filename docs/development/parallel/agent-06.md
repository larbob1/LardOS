# Agent 06 — Repository knowledge
Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 (dev observed unchanged). Cross-agent confirmation pending.
Planning baseline: b3adfbd7f1d299b759d25f5402f6604f1128d54c, ARCH-05.
## Batch 1 inspection
AGENTS.md, STATUS.md, phase-1.md, DEV-06 record, application_store.rs (interface inspection), application_candidate.rs, migration 0001, SQLite candidate manifest and demo, repository_reader.rs and supervised/repository.rs (relevant boundary) inspected.
- Existing isolated SQLite candidate uses rusqlite 0.44 bundled, Rust 1.89, migrations 1–6; not active workspace storage. Existing memory records have project ID, title, body, kind, FTS5 triggers, but no repository revision provenance. Search limits 20 results.
- Reader accepts controller-owned directory handle, 64 KiB UTF-8 reads, 240-byte paths, 512 scanned/256 returned directory entries, 16 KiB listing output; rejects hidden paths, symlinks, cross-device reads and hard-linked files. It does not prove immutable revision identity. Generated Git fixture is not a general repository gateway.
- Controller remains sole writer; production storage, live execution and authenticated roles remain gated.
## Proposed integration boundaries (not agreed APIs)
Agent 2: stable project/repository identity, shared storage ownership and migration allocation; no competing writer or separate production DB.
Agent 5: bounded paginated immutable revision inventory and verified content reads; never label mutable working tree bytes as committed source.
Agent 7: revision-change notification with old/new immutable IDs, invalidation and cancellation; no independent sync.
Agent 8: active lease, authorization, resource limits and Stop enforcement.
Agent 6: derived inventory, literal source/symbol search, summaries with source references, bounded retrieval, atomic publication and incremental invalidation. Separate source facts from generated summaries; all records carry exact revision. No paid embeddings, new dependencies, autonomous indexing, UI or host changes. Use disposable fixtures only. Do not allocate migration number before coordination.
## Evidence and next work
Static inspection only; no compilation or runtime tests, no functional code yet. Batch 1 inspection complete; common baseline and interfaces awaiting other agents. Batch 2: define revision-aware types, limits and interfaces without activating storage. No merges or promotion. Other agent branch ancestry could not be verified through compare endpoint.

## Batch 2 — candidate interfaces
Added repository_knowledge.rs and exported it from the isolated SQLite candidate. Validated constructors for project/repository identity, full SHA-1/SHA-256 identifiers, source paths and per-record limits; distinct source facts and generated summaries; exact snapshot checks; read/search traits and two unit tests. Repository identity token format and path restrictions are provisional pending Agents 2/5. Constructors check syntax, not actual Git object existence. Aggregate query budgets, authorization, cancellation, immutable source verification and persistence remain implementation obligations. No tests executed. Batch 2 code authored; compilation and cross-agent contract confirmation pending. Next: persistent inventory schema and transactional staging, after migration allocation coordination.

## Batch 3 — fixture inventory
Implemented repository_inventory.rs (8533f12), included in candidate module tree (af04339), authored rollback, pagination, cross-project and revision isolation tests (1e7ccdd). SQLite composite primary keys scope rows by project/repository/revision/path; atomic replacement and ready marker share a transaction. Publication capped at 10,000 files, retrieval at 100 rows. Existing connection borrowed; no production database opened or migration number allocated. Tests not compiled or run. Reopen test only reborrows an in-memory connection, not disk persistence. File-type metadata, incremental staging for larger repositories, actual disk recovery, controller authorization and shared migration integration remain outstanding. Do not treat fixture publication as verified Git inventory. Next: finish metadata and persistence coverage, then bounded literal source/symbol indexing. Agent 2/5/7/8 interfaces remain provisional.

## Batch 3 follow-up
Regular/executable metadata (62b2dfd), transaction-backed staging in 100-row batches with 100,000-file ceiling (c4376b6), disk reopen test and missing-kind schema rejection (6e138dc). Candidate authoring complete; tests not run. Long transaction, schema migration, authorization and verified enumeration remain integration concerns.
## Batch 4 — source and symbol index
Source index (fa3a268), heuristic Rust declarations (8ab77ad), module inclusion (539e305), regression tests (35c25d1), aggregate limits (4c2b89e). Literal case-sensitive search and exact symbol lookup scoped to project/repository/revision and joined to published inventory. Fixture ceilings: 4096 source files, 64 MiB text, 100000 symbols, 64 KiB per file, 2048 candidates per file. These are provisional and not total disk quotas. No new dependencies. Source identity and size checks do not cryptographically verify content; Agent 5 verified reads and Agent 8 authorization remain prerequisites. Heuristic declarations may miss or misidentify symbols. Search scans and aggregate counting need performance validation; no compilation or tests executed. Candidate authoring complete only. Next Batch 5: persistent generated summaries with explicit provenance, bounded source references and revision isolation. No production activation.

## Batch 5 — generated summaries
Summary storage f610bab, module inclusion 2dbcf68, regression tests 95586a9. Transactional topic replacement, exact revision and inventory provenance, 1024 summaries, 16 KiB each, 32 references. Generated interpretations remain distinct from source facts. Tests authored but not executed; generation and controller authorization not connected. Candidate authoring complete. Batch 6: bounded unified retrieval.

## Batch 6 — bounded retrieval
Unified fixture query and response types (e6cd8a9), module inclusion (60c4c9f), tests (471dfc0), inventory lookahead (24b8483). Payload budgets and cancellation checkpoints only; no mid-query interruption or serialized envelope bound. Literal/symbol truncation conservative. Tests not executed. Candidate authoring complete. Batch 7: transactional invalidation and bounded cleanup, with controller revision notifications still required.

## Batch 7 — revision lifecycle
Invalidation and bounded cleanup b3e8508; unchanged source reuse 0f76b09; module inclusion a735deb; guarded transition dd8bff2; regression coverage 0e24a3b. Reuse requires both inventories published and same project/repository/path/blob/size; summaries are not copied. Retirement removes readiness; cleanup is retryable in transactions of at most 1000 rows. All fixture schemas must be initialized first. Replacement inventory readiness is not derived-index completeness. Controller must serialize operations, authorize revision transitions and prevent retired snapshot republication during cleanup. Crash recovery and compilation not executed. Batch 8 must review these contracts and prepare integration acceptance gates.

## Batch 8 integration review
Agent 7 and 8 handoffs inspected: shared baseline stated, not independently proven. Agent 7 requires serialized revision publication/invalidation and durable recovery; Agent 8 requires independent lease/ticket admission, cumulative budgets and Stop checks. Agent 2 and 5 attempted handoff paths returned 404; concrete compatibility remains unverified. Resolve canonical repository identity, positive project ID, revision hash format and protected path rules centrally. Never treat cached source as authorization or expose raw SQLite to models. Review fixes: unpublished snapshot rejection 00878ce, NUL validation 2857cf8, aggregate inventory ceilings e0f4d0e and 7e72726, regression assertions e83ce33 and 1e7517e. Provisional caps: 200000 inventory rows and 2048 published snapshots. No compile or runtime claims.
### Codex acceptance gates
- Confirm baseline ancestry and peer branch tips; integrate only in authorized candidate checkout.
- Review candidate manifest and run locked cargo check/test for sqlite-candidate plus existing workspace checks; record exact commands and results.
- Resolve shared migrations with Agents 2 and 7; do not activate fixture tables as production schema.
- Bind every operation to controller-owned storage, independently verified immutable bytes, active lease and Stop generation; reject stale results before publication.
- Validate aggregate caps, restart recovery, concurrent revision transitions, cancellation, source provenance and protected content exclusion.
- Keep frozen UI, no new dependencies or live providers, no protected branch merges without owner approval.
