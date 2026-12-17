# Agent C — Security and validation

Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788.
Inherited security: ad66e342b26cbf3f9ef5d0af38241f3a2883faa7 (47 commits).
Inherited validation: 2b990fdd69e9859ab333069b20615d3a98e4cc17 (17 commits).
Consolidation: 94857eed8cfd38efcd3874fe23cab903cacff30f; 18 distinct changed files, both histories preserved.

Remote revision syntax now accepts full SHA-1 and SHA-256 hexadecimal identifiers, rejecting zero and malformed identifiers. This does not verify object format, existence, remote identity or approval. Live dispatch remains unconditionally disabled. Regression authored, not run.

Shared contracts pending: durable positive project ID, verified storage handle, exact lease/Stop generation, durable approval consumption, canonical remote identity, independently verified object format, serialized revision publication and shared migration numbering. Agent 5 handoff unavailable at branch baseline. Agents A/B not integrated here. No protected branch promotion, UI changes, dependencies or live operations.

Next: inspect controller ticket admission and cumulative budgets, reconcile peer interfaces, then validate exact candidate with locked offline workspace checks and target-host security acceptance. No compilation or runtime evidence yet.

## Ticket admission accounting
Provisional eight admitted tickets per owner-selected fixture activation, no refund on expiry/failure/rebind. Only owner selection renews allowance. Regression authored, not run. Legacy and supervised paths still require integration; this is not cumulative byte or OS resource enforcement. No production authentication.

## Cumulative ticket payload accounting
Provisional activation limits: 128 KiB combined path and returned payload, 512 returned entries. Charge input before read and output before publication; output exhaustion disables further admissions. Rebind does not replenish. This is publication accounting, not pre-read filesystem byte enforcement; legacy and supervised routes remain outside it. No compilation or tests executed.

## Dynamic reader ceilings
Ticketed reader now receives remaining payload and returned-entry limits, capped by existing hard ceilings. File metadata and bounded read reject oversized files (one-byte overflow probe); listing checks output size and returned entries before accumulation. Fixed scan ceiling remains separate. Four regression assertions authored, not executed. Legacy/supervised paths still use fixed ceilings; no production activation.

## Supervised reservation candidate
Reserve worst-case bounded bytes and entries plus one attempt under controller lock before supervised read. No refunds; conservative availability tradeoff. Existing unlocked I/O and post-read checks retained. Remaining race: bind reservation to exact snapshot captured under same lock before dispatch; legacy routes still unaccounted. No compilation/tests executed.

## Atomic reservation snapshot
Supervised read captures handle, lease and epoch under the same controller lock as reservation, passes captured snapshot to unlocked read helper, and retains post-read identity validation. Revocation after unlock can still allow in-flight local I/O before cooperative cancellation; publication remains gated. No compilation/tests executed. Legacy routes pending.

## Legacy accounting candidate
Raw legacy reads delegate to ticket admission/execution; typed legacy reads reserve bounded allowance before I/O. Both APIs now require mutable controller access; downstream callers must be checked during compilation. Typed legacy path remains synchronous and uses conservative non-refundable reservations. No tests executed.

## Cross-route regression
Authored fixture_routes_share_activation_allowance: three attempts consumed through ticket, raw legacy and supervised reservation; all routes denied after exhaustion and rebind; owner activation renews. Tests not executed. Directory scan accounting and downstream compile compatibility remain pending.

## Cumulative directory scan reservation
Provisional 2048 scan slots per activation; reserve 512 per listing before I/O on ticket and shared reservation routes, including failed/empty listings. Rebind does not replenish. Reader retains fixed 512-entry ceiling plus overflow detection; kernel buffering and one overflow entry are not strictly bounded by this accounting. Added shared exhaustion regression, not executed.

## Cooperative read deadlines
Added 30-second elapsed-time checks to typed legacy and supervised reads at traversal and final result boundaries. Supervised cancellation and snapshot validation retained. Deadline starts after reservation; blocked kernel calls remain non-interruptible, synchronous legacy Stop remains limited. No compilation/tests executed.

## Traversal revocation checks
Supervised read checkpoints now revalidate active job approval and captured lease/epoch in addition to cancellation and deadline. Final snapshot identity validation retained. Short controller lock and descriptor duplication at each checkpoint add overhead; blocked kernel calls remain cooperative only. No compilation/tests executed.

## Inventory budget candidate
Added separate InventoryBudget with 256 directory admissions, depth 16, 4096 returned entries, 1 MiB each input/output, 30 seconds, terminal exhaustion and cancellation. Two regression tests authored. No controller authorization or dispatch wiring yet; not a grant of authority. Limits provisional; no compilation/tests executed.

## Inventory binding validation candidate
Added controller-side validation of existing project lease and binding epoch using fixture snapshot authority. Regression covers worker denial, rebind and Stop revocation. This is a validation helper only, not independent job approval or executable inventory dispatch. No compilation/tests executed.

## Fixture inventory approval candidate
Added owner-only approval bound to project, lease, epoch and 30-second expiry; consuming non-cloneable approval transfers ownership and constructs inventory budget after lead binding validation. No dispatch, persistent replay ledger, or production identity. Multiple owner approvals remain possible; controller job exclusivity pending. No compilation/tests executed.

## Controller-owned inventory lifecycle
Pending approval and active budget now retained in controller, checked monotonic approval ID, exclusive admission, owner cancellation, clearing on repository removal/Stop/fail-closed. No executable dispatch yet. Rebind paths not removing repository and expiry cleanup need review. No compilation/tests executed.

## Inventory revocation cleanup
Clear pending and active inventory state at project activation and repository binding replacement. Owner approval admission discards expired pending approval before exclusivity check. Active jobs still require explicit cancellation/completion; no dispatch yet. No compilation/tests executed.

## Registry contract coordination with Agent A
Reviewed A 714d761464dd23ad02e7d9acd9b7ac4c91cf6acb and B 7ef92f32e62503f3e8141309677116d0ffb6cc2b handoffs. C agrees conditionally:
- Reserve 0009 exclusively for A's persistent registry revision migration; C introduces no migration. A owns schema changes; B consumes the shared contract. Confirm numbering with B before implementation.
- Positive persistent i64 project IDs allocated by controller/store transaction, never caller-chosen, never reused after committed reservation/deletion; exhaustion fails closed. No path-derived identity or implicit adoption of orphan directories.
- Registry metadata and checked monotonic persistent revision commit in one transaction; rollback leaves both unchanged. Increment for every visible mutation including removal and recovery state changes, not read-only queries. No wraparound. Durable unresolved filesystem intent remains separate; database atomicity does not imply filesystem atomicity.
- Snapshot rows and revision must come from one consistent read transaction; bounded row count and serialized bytes, stable project-ID ordering. Pagination must bind expected revision and cursor, reject stale continuation and restart rather than mix revisions. Empty snapshot includes revision; truncation explicit. No absolute storage paths or credentials exposed.
- Connection epoch, active lease, repository binding epoch, Stop generation and persistent registry revision are distinct. Registry revision is not approval, repository object revision or authority. Reconnect invalidates old messages even if registry revision unchanged. Restore/rollback requires explicit reconciliation; never silently accept lower revision on same registry identity.
- Owner-authorized metadata access only under existing Stop policy; lead receives active-project scoped metadata. Snapshot must not open storage or grant read/execute authority. Revalidate exact lease, binding, verified handle and independent approval at dispatch/publication. Unresolved sync intent blocks readiness.
- Conflict: A has schema 8 and unresolved-intent journal; B lacks versioned producer. C's fixture inventory IDs are transient approval IDs, not persistent project IDs. C will not allocate project IDs or modify A/B branches. A/B must agree on wire DTO and bounded pagination; no production enablement.
Independent development: reclaim expired/terminal fixture inventory budget at owner approval admission; safe only while no inventory dispatch exists. Future unlocked I/O requires confirmed cleanup before reclaim. No compilation/tests executed.

## Guarded fixture inventory listing
Added synchronous controller listing method: exact active approval ID, lead and binding checks, directory/depth/input reservation, confined existing reader with 16 KiB/256 entry per-call limits and job deadline checkpoints, cumulative result charging and final binding validation. No live dispatch. Cumulative output limits currently checked after bounded per-call I/O; synchronous lock prevents independent Stop during call. No compilation/tests executed.

## Inventory remaining ceilings and retirement
Reader now receives remaining cumulative output and entry ceilings capped per call, denies zero before filesystem traversal. Added exact-ID lead completion with binding and deadline checks and retirement. Completion does not certify full inventory or publish an index; B must verify completeness and revision separately. Synchronous fixture only; no tests executed.

## Inventory lifecycle regression
Authored controller regression exercising owner-only issuance, exclusivity, worker denial, replay, real fixture listing, traversal rejection, completion, rebind and Stop. Not executed. Agent B interface: approve owner, consume lead, list exact ID/path, finish exact ID; all crate-private synchronous fixture methods. No index completeness claim or live dispatch.

## Independent synchronization review and integration gate
Reviewed Agent A controller at 8aac4a8cf1d23e5156a90890caf08c95f4b656a5. Intent precedes synthetic update; unresolved intent blocks require_ready and restart; stopped owner-only reconciliation checks exact retained record. Ready-state reconcile API cannot resolve a durable unresolved intent because require_ready denies it; designate stopped recovery as authoritative and remove/deprecate misleading route. Stopped reconciliation load_sync_recovery errors should route through fail_closed consistently. Caller-supplied observed revision/dirty flag remains synthetic, never production evidence. A must independently verify repository identity, object format, worktree/index state and cleanup before production recovery.
### Integration order (proposal only; no merge authorization)
1. Pin exact A/B/C heads and common baseline; preserve original branches and frozen UI blob.
2. Integrate A schema and durable registry/recovery first; verify migration 0009 ownership and B schema compatibility. No competing migrations.
3. Reconcile application_controller.rs manually: union state and initialization; require_ready must retain durable unresolved-intent gate; stop/fail_closed must clear context, tickets, inventory and sync authority while retaining durable recovery evidence. Project selection/rebinding must revoke old leases/epochs and never replenish read allowance on rebind.
4. Integrate B context and index interfaces; validate context and reserve budget under same lock, bind exact handle/lease/epoch; inventory uses separate exact owner approval and controller-owned budget, not ordinary read tickets. Reject stale results and incomplete inventory; no index publication merely because finish succeeds.
5. Review supervised/mod.rs, repository_reader.rs and core exports; check all mutable caller signatures, error conversions, fixture role variants, snapshot tuple types and lock ordering. No synchronous lock held across future asynchronous filesystem dispatch; confirmed cleanup before retirement.
6. Run locked offline formatting/check/build/test with approved dependencies; validate migrations from prior fixture versions and rollback/reopen, replay, Stop, rebind, stale context, interrupted sync and registry snapshot consistency. Run target-host confinement/resource tests separately. Record exact commit, command, output and environment. No claim of passing before execution.
7. Keep live providers, downloads, production identity and unattended execution disabled. Failed integration stays on candidate branch; rollback via owner-approved revert, never rewrite protected history.

## Registry implementation review
A f4124146491ec3e61cd660d8b18dea30ce19dad3 includes migration 0009 and checked revision increments in registration, sync intent admission and resolution transactions. Internal owner-only snapshot uses one read transaction and rejects count above 256. B 5e5294b28d24393b9063ff01a705585f1c557e5f agrees on migration ownership, signed i64 revision, bounded atomic projection and stale selection rejection. C confirms no migration collision on its branch. Require coverage of every future visible mutation, no-op semantics, overflow rollback, aggregate wire byte limits and trusted registry identity before acceptance. No compilation/tests executed; no live operations or merge.

## Terminal inventory reader failure
Any confined listing error now cancels the inventory budget, preventing further reads or successful completion under the same approval. Updated lifecycle regression to distinguish successful completion from failed traversal and require a fresh owner approval after terminal failure. Synchronous fixture only; no compilation/tests executed.

## Inventory approval deadline
Budget construction now uses the remaining original approval lifetime, capped at 30 seconds, rather than granting a fresh 30-second window on consumption. Added deadline regression; unexecuted. No live dispatch.

## Inventory publication boundary
Retirement is explicitly not completeness evidence or publication authority. B must establish independently verified repository revision, complete bounded traversal and current context at atomic index publication. No production publication interface is authorized. Documentation-only clarification; tests not executed.

## Independent B index audit and publication contract
Reviewed B f38ae4780e9d6a1b7c33f7fbc5e024643c73c58d repository_inventory.rs and repository_source_index.rs. Transactional staging and rollback, scoped keys and storage ceilings are present. publish_scoped accepts arbitrary supplied file lists, including empty; lease callback does not prove completeness or serialize commit. ingest_scoped checks identity metadata and length, not actual Git object bytes; reuse_unchanged relies on caller verification. These are fixture adapters, not production authority.
Proposed integration contract: controller privately owns a single-use publication permit bound to persistent project ID, verified repository identity, object format/full revision, active lease, binding epoch, Stop generation, inventory approval ID and original expiry. Issue only after independent complete traversal and verified object evidence; failure, truncation, revision change or cancellation denies issuance. Do not infer completeness from retirement or an empty list. Stage only verified rows; serialize final permit consumption and transaction commit against revocation, with bounded commit duration and fail-closed recovery. Source ingestion must verify bytes against expected object identity before staging; reuse requires verified prior provenance. Keep raw fixture adapters out of live dispatch. No permit implementation until A/B shared context and verified immutable source contracts are integrated. Required tests: incomplete/empty distinction, same-length wrong content, stale lease at commit, replay, rollback and Stop. No tests executed or peer branch changes.

## Independent ticket sequence
Separate monotonic read ticket identifiers from repository binding epoch. Ordinary ticket admission no longer revokes unchanged binding snapshots. Added regression assertion; unexecuted. No live dispatch.

## Fixture admission exclusivity
Ordinary ticket and model reservations reject pending/active inventory; owner inventory approval rejects an unexpired outstanding ticket and discards expired tickets. Added reciprocal admission regression. Owner must cancel or retire inventory before ordinary reads resume. This does not track already-dispatched unlocked supervised reads; combined controller must serialize those separately. No compilation/tests executed.

## Final integration handoff — feature freeze
C source checkpoint 03f284b2831cc3556489b220d2f754c0861b17d3; baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788. Reviewed A f4124146491ec3e61cd660d8b18dea30ce19dad3 and B ec251c25e445b1745ac3ccf26fb802f494f63c97. B final handoff confirms freeze; A final handoff not yet observed. B reports exact path coverage candidate after earlier C audit; independently verify during integration. C development frozen, candidate ready for consolidation only, not acceptance. No compilation or tests executed.
Integration sequence (owner approval required): create disposable integration branch at pinned dev; integrate A schema 8/9 and durable journal first; reconcile C controller fields, initialization, authorization, fail-closed, Stop and rebind paths manually; integrate B context, registry and index adapters; preserve original branches and frozen UI. Do not activate live operations. Resolve B direct read bypass by shared reservation and same-lock context capture. Separate binding epoch, ticket ID, persistent registry revision and connection correlation. Inventory admission currently blocks pending tickets and new ordinary reads, but not already dispatched unlocked reads: implement in-flight tracking with cleanup on all outcomes before enabling combined dispatch. Expired inventory may require explicit owner cancellation; verify bounded recovery. Publication requires complete verified traversal, actual object bytes, current lease and serialized commit; retirement is not proof. No new dependencies. A unresolved journal and persistent ID reservation, B request-first registry protocol and source verification remain gates.
Validation: on authorized development host use cargo fmt --all -- --check, cargo check --workspace --locked --offline, cargo test --workspace --locked --offline; compile isolated candidate targets and explicitly run repository fixtures. If cache missing, report blocker; no unapproved dependency fetch. Test migrations/reopen/rollback, registry framing and stale selection, exact approval/replay, read budget and in-flight cleanup, Stop/switch/rebind, confinement, cancellation, source integrity, incomplete traversal and atomic publication. Verify frozen UI blob and target host isolation, authenticated owner identity, process cleanup, storage and resource enforcement. Record exact revisions, commands and exit codes. Roll back disposable integration branch to pinned checkpoint on failure; preserve unresolved durable intents and original refs. No merge into dev/tested/main, release or production enablement without explicit owner approval. No further C feature development until consolidation authorized.
