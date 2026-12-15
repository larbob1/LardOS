//! In-process controller composition for the inert development build.
//! No production service, process supervision or authorization.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
pub mod private_channel;
#[cfg(target_os = "linux")]
pub mod stop_store;
#[cfg(target_os = "linux")]
pub mod storage_probe;

use lardos_core::{
    lifecycle::Lifecycle,
    protocol::{Reject, StatusQueue, StatusReply},
    wire::{self, DecodeError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    Decode(DecodeError),
    Queue(Reject),
}

#[derive(Debug, Default)]
pub struct Controller {
    lifecycle: Lifecycle,
    status_queue: StatusQueue,
}

impl Controller {
    pub fn submit_status_frame(&mut self, frame: &[u8]) -> Result<(), SubmitError> {
        let request = wire::decode(frame).map_err(SubmitError::Decode)?;
        self.status_queue
            .submit(request)
            .map_err(SubmitError::Queue)
    }

    pub fn next_status(&mut self) -> Option<StatusReply> {
        self.status_queue.next_reply(self.lifecycle.mode())
    }
}

/// Errors from the provisional filesystem-backed controller.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub enum PersistedControllerError {
    Store(stop_store::StoreError),
    Gate(stop_store::PersistedGateError),
    Lifecycle(lardos_core::lifecycle::InvalidTransition),
}

/// Development-only composition of status and durable stop handling.
/// It exposes no restart, execution, provider, or privileged IPC operation.
/// The store root and stop authority still need independent enforcement.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct PersistedController {
    controller: Controller,
    gate: stop_store::PersistedMockStopGate,
}

#[cfg(target_os = "linux")]
impl PersistedController {
    /// Restore the current latch without arming or provisioning a record.
    /// A missing or interrupted record prevents construction.
    pub fn restore(store: stop_store::StopStore) -> Result<Self, PersistedControllerError> {
        use lardos_core::{lifecycle::Event, stop_gate::Latch};

        let (gate, record) = stop_store::PersistedMockStopGate::restore_with_record(store)
            .map_err(PersistedControllerError::Store)?;
        let mut controller = Controller::default();
        let event = match record.latch {
            Latch::Stopped => Event::EmergencyStop,
            Latch::Incident | Latch::Armed => Event::SecurityIncident,
        };
        controller
            .lifecycle
            .transition(event)
            .map_err(PersistedControllerError::Lifecycle)?;
        Ok(Self { controller, gate })
    }

    pub fn submit_status_frame(&mut self, frame: &[u8]) -> Result<(), SubmitError> {
        self.controller.submit_status_frame(frame)
    }

    pub fn next_status(&mut self) -> Option<StatusReply> {
        self.controller.next_status()
    }

    /// Internal development stop operation, not exposed over IPC.
    /// Reflect the stop immediately, then persist; errors escalate to lockdown.
    pub fn stop(
        &mut self,
        incident: bool,
    ) -> Result<lardos_core::stop_gate::StopRecord, PersistedControllerError> {
        use lardos_core::lifecycle::{Event, Mode};

        let incident = incident || self.controller.lifecycle.mode() == Mode::SecurityLockdown;
        let event = if incident {
            Event::SecurityIncident
        } else {
            Event::EmergencyStop
        };
        self.controller
            .lifecycle
            .transition(event)
            .map_err(PersistedControllerError::Lifecycle)?;
        match self.gate.stop(incident) {
            Ok(record) => Ok(record),
            Err(error) => {
                self.controller
                    .lifecycle
                    .transition(Event::SecurityIncident)
                    .map_err(PersistedControllerError::Lifecycle)?;
                Err(PersistedControllerError::Gate(error))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lardos_core::{
        lifecycle::{Event, Mode},
        protocol::{Operation, Request, MAX_PENDING, VERSION},
    };

    fn frame(id: u64, version: u16) -> [u8; wire::REQUEST_BYTES] {
        wire::encode(Request {
            version,
            id,
            operation: Operation::Status,
        })
    }

    #[test]
    fn status_is_read_only_and_correlated() {
        let mut controller = Controller::default();
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        let reply = controller.next_status().unwrap();
        assert_eq!(reply.id, 1);
        assert_eq!(reply.version, VERSION);
        assert_eq!(reply.mode, Mode::Initializing);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
        assert!(controller.next_status().is_none());
    }

    #[test]
    fn malformed_frames_do_not_consume_ids_or_change_state() {
        let mut controller = Controller::default();
        let mut bad = frame(1, VERSION);
        bad[2] = 0;
        assert_eq!(
            controller.submit_status_frame(&bad),
            Err(SubmitError::Decode(DecodeError::UnknownOperation))
        );
        assert_eq!(
            controller.submit_status_frame(&[]),
            Err(SubmitError::Decode(DecodeError::WrongLength))
        );
        assert_eq!(
            controller.submit_status_frame(&frame(1, VERSION + 1)),
            Err(SubmitError::Queue(Reject::UnsupportedVersion))
        );
        assert_eq!(
            controller.submit_status_frame(&frame(0, VERSION)),
            Err(SubmitError::Queue(Reject::InvalidId))
        );
        assert!(controller.next_status().is_none());
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        assert_eq!(controller.next_status().unwrap().mode, Mode::Initializing);
        assert_eq!(
            controller.submit_status_frame(&frame(1, VERSION)),
            Err(SubmitError::Queue(Reject::DuplicateOrOutOfOrderId))
        );
    }

    #[test]
    fn controller_queue_rejects_overflow_and_allows_retry_after_drain() {
        let mut controller = Controller::default();
        for id in 1..=MAX_PENDING as u64 {
            controller.submit_status_frame(&frame(id, VERSION)).unwrap();
        }
        let next = frame(MAX_PENDING as u64 + 1, VERSION);
        assert_eq!(
            controller.submit_status_frame(&next),
            Err(SubmitError::Queue(Reject::QueueFull))
        );
        assert_eq!(controller.next_status().unwrap().id, 1);
        controller.submit_status_frame(&next).unwrap();
        for id in 2..=MAX_PENDING as u64 + 1 {
            assert_eq!(controller.next_status().unwrap().id, id);
        }
        assert!(controller.next_status().is_none());
    }

    #[test]
    fn queued_status_observes_current_incident_state() {
        let mut controller = Controller::default();
        controller.submit_status_frame(&frame(1, VERSION)).unwrap();
        controller
            .lifecycle
            .transition(Event::SecurityIncident)
            .unwrap();
        let reply = controller.next_status().unwrap();
        assert_eq!(reply.mode, Mode::SecurityLockdown);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
    }
}
