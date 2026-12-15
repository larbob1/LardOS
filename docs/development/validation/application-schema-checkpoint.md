# Consolidated application-schema validation

The disposable application schema now has a repeatable check for the migration chain through version 6, review constraints and proposal decision history. The native store's best-effort fault recovery also clears the selected project and requires the singleton scheduler row to be updated. This avoids stale selection metadata when the independent core has already locked down.

## Executed remotely

Python 3.13.5 / SQLite 3.46.1; source checkpoint c60773fbef9edeb0465e6d269710f295d6aef86c. Local Git hashes for migrations 1–6 and all four Python scripts matched the repository blobs. New validation script blob 6f026dcc8b857ec4475f07f9544e03d3cab7ad00.

Run from the repository root:

```sh
python tools/application_preview.py
python tools/scheduler_preview.py
python tools/scheduler_regression.py
python tools/validate_application_schema.py
```

All four commands exited zero. The consolidated check exercises upgrading with interrupted assignments, review constraints and rollback, dependency readiness, proposal history, approval rollback, expiry and selection/stop invalidation. A separate disposable SQLite exercise of the revised recovery SQL passed: selected project cleared, session rotated, running assignment parked, pending proposal invalidated, no scheduler-ready rows, and integrity and foreign key checks passed.

## Native validation gate

Cargo, rustc and rustfmt were not found in the current environment. The Rust candidate is uncompiled, including its fault recovery change. The existing isolated demonstration uses fixed sample text, not live AI or an execution service. Native dependency resolution, the Rust minimum version decision and the license/provenance/advisory review remain open. Do not activate or download the proposed dependency until the review is accepted. No CI activation, provider implementation, external effects, UI change, spending or promotion to tested. The validation gap takes precedence over adding further uncompiled subsystems; the five qualitative estimates remain unchanged.
