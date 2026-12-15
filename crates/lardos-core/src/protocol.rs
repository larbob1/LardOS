//! Versioned, typed, in-process status request contract.
//! Not an IPC transport, authentication system or authorization boundary.
use crate::{lifecycle::Mode, BootstrapStatus};
use std::collections::VecDeque;

pub const VERSION: u16 = 1;
pub const MAX_PENDING: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub version: u16,
    pub id: u64,
    pub operation: Operation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    UnsupportedVersion,
    InvalidId,
    DuplicateOrOutOfOrderId,
    QueueFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusReply {
    pub version: u16,
    pub id: u64,
    pub mode: Mode,
    pub execution_enabled: bool,
    pub live_providers_enabled: bool,
}

#[derive(Debug, Default)]
pub struct StatusQueue {
    pending: VecDeque<Request>,
    last_id: u64,
}

impl StatusQueue {
    pub fn submit(&mut self, request: Request) -> Result<(), Reject> {
        if request.version != VERSION {
            return Err(Reject::UnsupportedVersion);
        }
        if request.id == 0 {
            return Err(Reject::InvalidId);
        }
        if request.id <= self.last_id {
            return Err(Reject::DuplicateOrOutOfOrderId);
        }
        if self.pending.len() >= MAX_PENDING {
            return Err(Reject::QueueFull);
        }
        self.last_id = request.id;
        self.pending.push_back(request);
        Ok(())
    }

    pub fn next_reply(&mut self, mode: Mode) -> Option<StatusReply> {
        let request = self.pending.pop_front()?;
        match request.operation {
            Operation::Status => Some(StatusReply {
                version: VERSION,
                id: request.id,
                mode,
                execution_enabled: BootstrapStatus.execution_enabled(),
                live_providers_enabled: BootstrapStatus.live_providers_enabled(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: u64) -> Request {
        Request {
            version: VERSION,
            id,
            operation: Operation::Status,
        }
    }

    #[test]
    fn rejects_invalid_versions_and_ids() {
        let mut queue = StatusQueue::default();
        let mut wrong = request(1);
        wrong.version = VERSION + 1;
        assert_eq!(queue.submit(wrong), Err(Reject::UnsupportedVersion));
        assert_eq!(queue.submit(request(0)), Err(Reject::InvalidId));
        assert_eq!(queue.submit(request(1)), Ok(()));
    }

    #[test]
    fn rejects_duplicate_and_old_ids_after_reply() {
        let mut queue = StatusQueue::default();
        queue.submit(request(2)).unwrap();
        queue.next_reply(Mode::Initializing).unwrap();
        for id in [1, 2] {
            assert_eq!(
                queue.submit(request(id)),
                Err(Reject::DuplicateOrOutOfOrderId)
            );
        }
        assert_eq!(queue.submit(request(3)), Ok(()));
    }

    #[test]
    fn queue_capacity_is_bounded_and_preserves_order() {
        let mut queue = StatusQueue::default();
        for id in 1..=MAX_PENDING as u64 {
            queue.submit(request(id)).unwrap();
        }
        let overflow = request(MAX_PENDING as u64 + 1);
        assert_eq!(queue.submit(overflow), Err(Reject::QueueFull));
        assert_eq!(queue.next_reply(Mode::Initializing).unwrap().id, 1);
        assert_eq!(queue.submit(overflow), Ok(()));
        for id in 2..=overflow.id {
            let reply = queue.next_reply(Mode::Initializing).unwrap();
            assert_eq!(reply.id, id);
        }
        assert!(queue.next_reply(Mode::Initializing).is_none());
    }

    #[test]
    fn status_never_enables_workloads_even_in_operational_mode() {
        let mut queue = StatusQueue::default();
        queue.submit(request(1)).unwrap();
        let reply = queue.next_reply(Mode::Operational).unwrap();
        assert_eq!(reply.version, VERSION);
        assert_eq!(reply.mode, Mode::Operational);
        assert!(!reply.execution_enabled);
        assert!(!reply.live_providers_enabled);
    }
}
