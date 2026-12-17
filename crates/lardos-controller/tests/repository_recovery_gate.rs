//! Tests the existing synthetic core gate, not production repository recovery.
#![forbid(unsafe_code)]

use lardos_core::{
    authorization::MockRole,
    stop_gate::{Latch, MockStopGate, RestartChecks, StopRecord},
};

fn ready_checks() -> RestartChecks {
    RestartChecks {
        root_and_storage_verified: true,
        prior_work_quiesced: true,
        outstanding_effects_reconciled: true,
        authorization_revalidated: true,
        platform_revalidated: true,
        incident_reviewed: false,
    }
}

fn restored() -> MockStopGate {
    let record = StopRecord { generation: 1, latch: Latch::Stopped };
    MockStopGate::restore(Some(&record.encode()))
}

#[test]
fn repository_restart_requires_every_recovery_prerequisite() {
    let base = ready_checks();
    for checks in [
        RestartChecks { root_and_storage_verified: false, ..base },
        RestartChecks { prior_work_quiesced: false, ..base },
        RestartChecks { outstanding_effects_reconciled: false, ..base },
        RestartChecks { authorization_revalidated: false, ..base },
        RestartChecks { platform_revalidated: false, ..base },
    ] {
        let mut gate = restored();
        assert!(gate.request_restart(MockRole::Owner, checks).is_err());
        assert!(!gate.mock_ready());
    }
}

#[test]
fn repository_restart_requires_confirmed_durable_write() {
    let mut gate = restored();
    let pending = gate.request_restart(MockRole::Owner, ready_checks()).unwrap();
    assert!(!gate.mock_ready());
    gate.storage_failed();
    assert!(gate.confirm_write(pending).is_err());
    assert!(!gate.mock_ready());
}

#[test]
fn repository_stop_survives_record_restore() {
    let mut gate = restored();
    let pending = gate.request_restart(MockRole::Owner, ready_checks()).unwrap();
    gate.confirm_write(pending).unwrap();
    assert!(gate.mock_ready());
    let stopped = gate.stop(false).unwrap();
    gate.confirm_write(stopped).unwrap();
    let recovered = MockStopGate::restore(Some(&stopped.encode()));
    assert!(!recovered.mock_ready());
}
