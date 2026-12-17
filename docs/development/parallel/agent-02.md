# Agent 2: Local project registration

Baseline: `5a5c7ae094d54b8b94d9296aa7f11787adbe3788` (cross-agent agreement pending).
Branch: `feature/local-projects`.

## Candidate interface

`lardos_controller::local_projects` exports ProjectId, RepositoryMetadata, LocalProject, RepositorySyncStatus and RegistrationError. Metadata is untrusted and syntax validation is not authorization. Paths are relative to the controller-owned portable root. Branch is optional for detached HEAD; revision is a full hexadecimal object ID. Agent 1 supplies acquisition observations, not authority. Controller independently verifies identity, path containment, revision and authorization before registration. Agents 3 and 4 consume controller-provided records, never direct database access or metadata-derived authority.

## Persistence plan

Extend existing isolated SQLite candidate with repository metadata linked to the existing project ID. Atomic registration, duplicate handling, bounded listing and restart recovery are subsequent batches. No production database, live network, UI changes, new dependencies or unattended execution.

## Evidence and limitations

Batch 1 static inspection complete; pinned planning specification verification and cross-agent baseline agreement outstanding. Batch 2 metadata source committed in bbd60f217b184fa39c395a411234668ae572cd3b; module export in adaba46deed7369b10673acd0e5ace7c541d51bb. No compilation or runtime evidence. Controller registration method and real authorization are not implemented. No promotion or merge authorized. Next: verify candidate interface, then design migration and fixture tests.
