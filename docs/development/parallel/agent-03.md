# Agent 03 — Projects page integration

Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788 (dev, observed 2026-12-17). Proposed common baseline; Agents 2 and 4 have not confirmed. Branch: feature/project-ui.

## Batch 1 — static inspection
Read AGENTS.md, STATUS.md, phase-1 authorization and pinned final planning specification. Native main.rs App::projects (line 783) renders a fixed row of two 254x254 tiles, spacing 18, with existing tile style, progress bar, status and Open project label. LardOS dispatches Action::Chat gated by chat_available; Addition fixture dispatches Action::Open gated by no active inference. Sync GitHub and New project have no press action. No explicit Local Projects section label in native view; do not add one without owner approval. App::update handles navigation and Job actions; Session in supervision.rs owns a controller handle and display snapshot, not authoritative storage. Existing /repo path selection is foreground fixture-only and is not a registry or authenticated selection API.

## Proposed coordination (not agreed)
Agent 2: controller-owned bounded project-list snapshot, stable opaque IDs, display name, scope/status, refresh after committed registration; errors distinguish unavailable from empty. Agent 4: owner-triggered selection by stable ID, controller revalidates lease and stop state, desktop navigates only on confirmed success. Preserve existing fixture actions separately; never treat display labels or paths as authority. No new storage, dependencies, network or UI redesign.

## Validation
Static source inspection only. No code changed, compilation, runtime or visual tests performed. Existing native row does not implement scalable wrapping; reconcile with frozen design before changing layout. No live provider or real repository operations authorized by this checkpoint.

## Next
Batch 2: confirm common baseline and data contract with Agents 2 and 4 via their branch handoffs; use synthetic fixtures pending implementation. Do not merge or promote.

## Batch 2 — provisional binding implementation
Added desktop project_binding.rs and included it in main.rs. Contract: ProjectId, ProjectTile, ProjectList, ProjectSnapshot, OpenProject, OpenOutcome and ProjectBinding. Agent 2 should supply controller-owned snapshots after committed registration; Agent 4 should implement controller-mediated open by ID and observed revision. Refresh is a new snapshot request, not a local database mutation. Controller must enforce bounds, authorization, lease and Stop; desktop contract does not enforce these. Revision and IDs are provisional representations, not authority. Only navigate after confirmed matching selection. No adapter or rendering changes yet.

Both feature/local-projects and feature/project-context returned 404 on handoff lookup. Baseline and contract agreement remain pending. Reconcile types before integration; do not create competing controller APIs. Commits 5453eab7766e4a4104808e6519988d65133a2080 and 64bb5c6ad8d84ce57e9499b584e683b880594fc0. Two synthetic unit tests authored, not compiled or executed. Batch 2 local implementation complete; cross-agent agreement outstanding. Batch 3: connect synthetic snapshot presentation to existing tiles without changing frozen styling; real adapter pending Agent 2.

## Batch 3 — typed fixture rendering
Agent 4 handoff now confirms common baseline 5a5c7ae094d54b8b94d9296aa7f11787adbe3788; Agent 2 branch still returns 404. Added fixture_snapshot and App.project_snapshot; Projects renders records using the existing tile styling, dimensions, labels, spacing and action gates. Unknown IDs have no action. Current snapshot is exclusively synthetic; never mix registered records into this fixture action dispatch (separate provenance required before real adapter). No controller registry connected yet. No layout redesign or new dependencies. Commits 6024c6169eb7334d7e6d83888ec9d822a6078c6e and 87e778a0236e6a606eef53b9b73a7546f492d482. Static inspection only; compile, tests and visual equivalence unverified. Local batch 3 implementation complete, real controller integration pending. Batch 4: design refresh on committed registration, with synthetic fixtures and explicit provenance; coordinate Agent 2.
