# Integration inputs
Baseline: 5a5c7ae094d54b8b94d9296aa7f11787adbe3788
Agent 5 branch absent. Pins are observed, not verified ancestry or final approval. No peer code merged. Tree differences (not semantic merge conflicts):

## Agent 1: 4ad6d4b052aaf70b8b98860a5cc3a297c687f735
- crates/lardos-core/src/acquisition.rs
- crates/lardos-core/src/lib.rs
- crates/lardos-core/src/mock_controller.rs
- docs/development/parallel/agent-01.md

## Agent 2: 764a2e459bdb249c515f87698f41c073d12686ba
- crates/lardos-controller/migrations/0007_local_projects.sql
- crates/lardos-controller/src/application_candidate.rs
- crates/lardos-controller/src/application_controller.rs
- crates/lardos-controller/src/application_store.rs
- crates/lardos-controller/src/lib.rs
- crates/lardos-controller/src/local_projects.rs
- docs/development/parallel/agent-02.md

## Agent 3: c4f2b0a430a18f249cefd8cc4cf1eb0ee140f1ce
- crates/lardos-desktop/src/main.rs
- crates/lardos-desktop/src/project_binding.rs
- docs/development/parallel/agent-03.md

## Agent 4: 611344ba3942f35eefacb690f38ffb78caece16b
- crates/lardos-controller/src/application_controller.rs
- crates/lardos-controller/src/supervised/ipc.rs
- crates/lardos-controller/src/supervised/mod.rs
- crates/lardos-core/src/authorization.rs
- crates/lardos-core/src/lib.rs
- crates/lardos-core/src/project_context.rs
- crates/lardos-desktop/src/supervision.rs
- docs/development/parallel/agent-04.md

## Agent 6: 6e138dc016d0b067b1f16e1271cd8f0e94697843
- crates/lardos-controller/src/application_candidate.rs
- crates/lardos-controller/src/repository_inventory.rs
- crates/lardos-controller/src/repository_knowledge.rs
- docs/development/parallel/agent-06.md

## Agent 7: bb8fa92cbaab9794a7405fc27212b79bd7d3666b
- crates/lardos-controller/src/application_controller.rs
- crates/lardos-controller/src/lib.rs
- crates/lardos-controller/src/repository_sync.rs
- docs/development/parallel/agent-07.md

## Agent 8: 42c6136b3d8e6b6a293e269b10cfea5491723198
- crates/lardos-controller/src/application_controller.rs
- crates/lardos-controller/src/repository_reader.rs
- crates/lardos-controller/src/storage_probe.rs
- crates/lardos-controller/src/supervised/isolation.rs
- crates/lardos-controller/src/supervised/mod.rs
- crates/lardos-core/src/lib.rs
- crates/lardos-core/src/repository_budget.rs
- crates/lardos-core/src/repository_permissions.rs
- crates/lardos-core/src/repository_remote.rs
- docs/development/parallel/agent-08.md

## Agent 9: 2b990fdd69e9859ab333069b20615d3a98e4cc17
- crates/lardos-controller/tests/project_context_workflow_fixture.rs
- crates/lardos-controller/tests/repository_knowledge_workflow_fixture.rs
- crates/lardos-controller/tests/repository_recovery_gate.rs
- crates/lardos-controller/tests/repository_sync_workflow_fixture.rs
- crates/lardos-controller/tests/repository_workflow_fixture.rs
- docs/development/parallel/agent-09.md
- docs/development/parallel/integration-validation-plan.md

## Shared paths
- crates/lardos-core/src/lib.rs: agents 1, 4, 8
- crates/lardos-controller/src/application_candidate.rs: agents 2, 6
- crates/lardos-controller/src/application_controller.rs: agents 2, 4, 7, 8
- crates/lardos-controller/src/lib.rs: agents 2, 7
- crates/lardos-controller/src/supervised/mod.rs: agents 4, 8

Review shared controller and module exports manually before applying changes. No live activation or protected branch promotion.

## Active context reconciliation blocker
Agent 4's read_fixture_context_request directly calls repository_reader::read_structured and takes &self; Agent 8 introduces mutable ticket admission/execution and budget accounting. Do not transplant the direct dispatch unchanged. Bind issued context to ticket admission and execution, revoke both on Stop/switch, and test legacy entrypoints cannot bypass the gate. Supervisor foreground session methods depend on this reconciliation. Project binding source can be staged independently; do not enable selection until controller wiring is reviewed.
