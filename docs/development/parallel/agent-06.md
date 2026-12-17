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
