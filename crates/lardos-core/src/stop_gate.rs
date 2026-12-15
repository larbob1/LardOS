//! Synthetic stop/restart persistence contract. No actual file or process operations.
//! Storage acknowledgements and restart checks are trusted test fixtures, not proof.
use crate::authorization::MockRole;

pub const RECORD_BYTES: usize = 16;
const MAGIC: [u8; 4] = *b"LSTP";
const VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Latch {
    Stopped,
    Incident,
    Armed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopRecord {
    pub generation: u64,
    pub latch: Latch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopError {
    InvalidRecord,
    StorageFault,
    GenerationExhausted,
    WrongRole,
    AlreadyReady,
    WritePending,
    MissingChecks,
    ReviewRequired,
    NoPendingWrite,
    WrongAcknowledgement,
}

impl StopRecord {
    /// Strict versioned format with reserved zero bytes. Not an integrity MAC.
    pub fn encode(self) -> [u8; RECORD_BYTES] {
        let mut bytes = [0; RECORD_BYTES];
        bytes[..4].copy_from_slice(&MAGIC);
        bytes[4] = VERSION;
        bytes[5] = match self.latch {
            Latch::Stopped => 1,
            Latch::Incident => 2,
            Latch::Armed => 3,
        };
        bytes[8..].copy_from_slice(&self.generation.to_be_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, StopError> {
        let bytes: &[u8; RECORD_BYTES] = bytes.try_into().map_err(|_| StopError::InvalidRecord)?;
        if bytes[..4] != MAGIC || bytes[4] != VERSION || bytes[6..8] != [0, 0] {
            return Err(StopError::InvalidRecord);
        }
        let latch = match bytes[5] {
            1 => Latch::Stopped,
            2 => Latch::Incident,
            3 => Latch::Armed,
            _ => return Err(StopError::InvalidRecord),
        };
        let mut generation_bytes = [0; 8];
        generation_bytes.copy_from_slice(&bytes[8..]);
        let generation = u64::from_be_bytes(generation_bytes);
        if generation == 0 {
            return Err(StopError::InvalidRecord);
        }
        Ok(Self { generation, latch })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartChecks {
    pub root_and_storage_verified: bool,
    pub prior_work_quiesced: bool,
    pub outstanding_effects_reconciled: bool,
    pub authorization_revalidated: bool,
    pub platform_revalidated: bool,
    pub incident_reviewed: bool,
}

impl RestartChecks {
    fn prerequisites_met(self) -> bool {
        self.root_and_storage_verified
            && self.prior_work_quiesced
            && self.outstanding_effects_reconciled
            && self.authorization_revalidated
            && self.platform_revalidated
    }
}

/// In-memory model of a stop latch and explicit write/acknowledgement protocol.
/// A ready state means only that the synthetic restart gate passed.
#[derive(Debug)]
pub struct MockStopGate {
    record: Option<StopRecord>,
    awaiting_write: bool,
    ready: bool,
    review_required: bool,
    storage_fault: bool,
}

impl MockStopGate {
    /// Startup always blocks, even if a valid record is present.
    /// An armed record indicates an unclean or unreconciled prior session.
    pub fn restore(bytes: Option<&[u8]>) -> Self {
        let record = bytes.and_then(|bytes| StopRecord::decode(bytes).ok());
        Self {
            record,
            awaiting_write: false,
            ready: false,
            review_required: record.is_some_and(|r| r.latch != Latch::Stopped),
            storage_fault: record.is_none(),
        }
    }

    pub fn mock_ready(&self) -> bool {
        self.ready && !self.storage_fault && !self.awaiting_write
    }

    /// A fault or unreconciled incident requires lockdown rather than ordinary stop.
    pub(crate) fn lockdown_required(&self) -> bool {
        self.storage_fault || self.review_required
    }

    /// Stop immediately in memory before requesting the record write.
    /// An incident or unreconciled startup cannot be downgraded to manual stop.
    /// Superseding a pending intent assumes it has not been submitted to storage.
    /// An uncertain or in-flight write must instead be treated as a storage fault.
    pub fn stop(&mut self, incident: bool) -> Result<StopRecord, StopError> {
        self.ready = false;
        self.review_required |= incident;
        let latch = if self.review_required {
            Latch::Incident
        } else {
            Latch::Stopped
        };
        self.stage(latch)
    }

    /// Owner-only mock restart. No restart becomes ready before write confirmation.
    pub fn request_restart(
        &mut self,
        actor: MockRole,
        checks: RestartChecks,
    ) -> Result<StopRecord, StopError> {
        if actor != MockRole::Owner {
            return Err(StopError::WrongRole);
        }
        if self.storage_fault {
            return Err(StopError::StorageFault);
        }
        if self.awaiting_write {
            return Err(StopError::WritePending);
        }
        if self.ready {
            return Err(StopError::AlreadyReady);
        }
        if !checks.prerequisites_met() {
            return Err(StopError::MissingChecks);
        }
        if self.review_required && !checks.incident_reviewed {
            return Err(StopError::ReviewRequired);
        }
        self.stage(Latch::Armed)
    }

    /// Synthetic acknowledgement of the exact current write intent.
    /// A real store must establish durability and root identity independently.
    pub fn confirm_write(&mut self, record: StopRecord) -> Result<(), StopError> {
        if self.storage_fault {
            return Err(StopError::StorageFault);
        }
        if !self.awaiting_write {
            return Err(StopError::NoPendingWrite);
        }
        if self.record != Some(record) {
            self.storage_failed();
            return Err(StopError::WrongAcknowledgement);
        }
        self.awaiting_write = false;
        self.ready = record.latch == Latch::Armed;
        if self.ready {
            self.review_required = false;
        }
        Ok(())
    }

    /// Loss, uncertain write or disconnect blocks this instance permanently.
    pub fn storage_failed(&mut self) {
        self.ready = false;
        self.awaiting_write = false;
        self.storage_fault = true;
        self.review_required = true;
    }

    fn stage(&mut self, latch: Latch) -> Result<StopRecord, StopError> {
        if self.storage_fault {
            return Err(StopError::StorageFault);
        }
        let previous = self.record.ok_or(StopError::StorageFault)?;
        // An unsubmitted intent has already reserved the next generation.
        // Replacing it must not skip the store's exact-next-generation check.
        let generation = if self.awaiting_write {
            previous.generation
        } else if let Some(next) = previous.generation.checked_add(1) {
            next
        } else {
            self.storage_failed();
            return Err(StopError::GenerationExhausted);
        };
        let record = StopRecord { generation, latch };
        self.record = Some(record);
        self.awaiting_write = true;
        self.ready = false;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(latch: Latch) -> StopRecord {
        StopRecord {
            generation: 1,
            latch,
        }
    }

    fn checks() -> RestartChecks {
        RestartChecks {
            root_and_storage_verified: true,
            prior_work_quiesced: true,
            outstanding_effects_reconciled: true,
            authorization_revalidated: true,
            platform_revalidated: true,
            incident_reviewed: false,
        }
    }

    fn stopped() -> MockStopGate {
        MockStopGate::restore(Some(&record(Latch::Stopped).encode()))
    }

    #[test]
    fn strict_record_codec() {
        for latch in [Latch::Stopped, Latch::Incident, Latch::Armed] {
            let original = record(latch);
            assert_eq!(StopRecord::decode(&original.encode()), Ok(original));
        }
        let bytes = record(Latch::Stopped).encode();
        for length in 0..RECORD_BYTES {
            assert_eq!(
                StopRecord::decode(&bytes[..length]),
                Err(StopError::InvalidRecord)
            );
        }
        assert_eq!(StopRecord::decode(&[0; 17]), Err(StopError::InvalidRecord));
        for index in [0, 4, 5, 6, 7] {
            let mut bad = bytes;
            bad[index] = 255;
            assert_eq!(StopRecord::decode(&bad), Err(StopError::InvalidRecord));
        }
        let mut bad = bytes;
        bad[8..].fill(0);
        assert_eq!(StopRecord::decode(&bad), Err(StopError::InvalidRecord));
    }

    #[test]
    fn missing_or_invalid_records_block_restart() {
        for input in [None, Some(&[0_u8; RECORD_BYTES][..])] {
            let mut gate = MockStopGate::restore(input);
            assert!(!gate.mock_ready());
            assert_eq!(
                gate.request_restart(MockRole::Owner, checks()),
                Err(StopError::StorageFault)
            );
        }
    }

    #[test]
    fn owner_restart_requires_checks_and_exact_write_confirmation() {
        let mut gate = stopped();
        assert!(!gate.mock_ready());
        assert_eq!(
            gate.request_restart(MockRole::Lead, checks()),
            Err(StopError::WrongRole)
        );
        let incomplete = RestartChecks {
            platform_revalidated: false,
            ..checks()
        };
        assert_eq!(
            gate.request_restart(MockRole::Owner, incomplete),
            Err(StopError::MissingChecks)
        );
        let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
        assert_eq!(armed.latch, Latch::Armed);
        assert!(!gate.mock_ready());
        assert_eq!(
            gate.request_restart(MockRole::Owner, checks()),
            Err(StopError::WritePending)
        );
        gate.confirm_write(armed).unwrap();
        assert!(gate.mock_ready());
    }

    #[test]
    fn manual_stop_blocks_before_write_and_after_restart() {
        let mut gate = stopped();
        let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
        gate.confirm_write(armed).unwrap();
        let stopped_record = gate.stop(false).unwrap();
        assert!(!gate.mock_ready());
        assert_eq!(stopped_record.latch, Latch::Stopped);
        gate.confirm_write(stopped_record).unwrap();
        let restored = MockStopGate::restore(Some(&stopped_record.encode()));
        assert!(!restored.mock_ready());
    }

    #[test]
    fn incident_and_unclean_session_require_review() {
        for latch in [Latch::Incident, Latch::Armed] {
            let mut gate = MockStopGate::restore(Some(&record(latch).encode()));
            assert_eq!(
                gate.request_restart(MockRole::Owner, checks()),
                Err(StopError::ReviewRequired)
            );
            let incident = gate.stop(false).unwrap();
            assert_eq!(incident.latch, Latch::Incident);
            gate.confirm_write(incident).unwrap();
            let reviewed = RestartChecks {
                incident_reviewed: true,
                ..checks()
            };
            let armed = gate.request_restart(MockRole::Owner, reviewed).unwrap();
            assert!(!gate.mock_ready());
            gate.confirm_write(armed).unwrap();
            assert!(gate.mock_ready());
        }
    }

    #[test]
    fn stop_supersedes_unconfirmed_restart() {
        let mut gate = stopped();
        let stale = gate.request_restart(MockRole::Owner, checks()).unwrap();
        let stop = gate.stop(true).unwrap();
        assert_eq!(stop.latch, Latch::Incident);
        assert_eq!(stop.generation, stale.generation);
        assert!(!gate.mock_ready());
        assert_eq!(
            gate.confirm_write(stale),
            Err(StopError::WrongAcknowledgement)
        );
        assert_eq!(gate.confirm_write(stop), Err(StopError::StorageFault));
        assert!(!gate.mock_ready());
    }

    #[test]
    fn superseded_unsubmitted_restart_can_persist_without_generation_gap() {
        let mut gate = stopped();
        let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
        let stop = gate.stop(true).unwrap();
        assert_eq!(stop.generation, armed.generation);
        assert_eq!(stop.generation, 2);
        assert_eq!(gate.stop(false).unwrap(), stop);
        gate.confirm_write(stop).unwrap();
        assert!(!gate.mock_ready());
        assert_eq!(
            gate.request_restart(MockRole::Owner, checks()),
            Err(StopError::ReviewRequired)
        );
        let reviewed = RestartChecks {
            incident_reviewed: true,
            ..checks()
        };
        let next = gate.request_restart(MockRole::Owner, reviewed).unwrap();
        assert_eq!(next.generation, 3);
    }

    #[test]
    fn storage_failure_cannot_be_cleared_by_restart_or_late_ack() {
        let mut gate = stopped();
        let armed = gate.request_restart(MockRole::Owner, checks()).unwrap();
        gate.storage_failed();
        assert!(!gate.mock_ready());
        assert_eq!(gate.confirm_write(armed), Err(StopError::StorageFault));
        assert_eq!(
            gate.request_restart(MockRole::Owner, checks()),
            Err(StopError::StorageFault)
        );
    }

    #[test]
    fn generation_overflow_blocks_permanently() {
        let exhausted = StopRecord {
            generation: u64::MAX,
            latch: Latch::Stopped,
        };
        let mut gate = MockStopGate::restore(Some(&exhausted.encode()));
        assert_eq!(
            gate.request_restart(MockRole::Owner, checks()),
            Err(StopError::GenerationExhausted)
        );
        assert!(!gate.mock_ready());
        assert_eq!(gate.stop(false), Err(StopError::StorageFault));
    }
}
