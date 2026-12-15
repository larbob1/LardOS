//! Fixed-size response contract for the read-only development protocol.
use crate::{
    lifecycle::Mode,
    protocol::{StatusReply, VERSION},
};

pub const REPLY_BYTES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyError {
    WrongLength,
    UnsupportedVersion,
    InvalidId,
    UnknownMode,
    CapabilityNotDisabled,
}

fn mode_byte(mode: Mode) -> u8 {
    match mode {
        Mode::Initializing => 0,
        Mode::Operational => 1,
        Mode::LimitedMaintenance => 2,
        Mode::Gaming => 3,
        Mode::Paused => 4,
        Mode::EmergencyStopped => 5,
        Mode::SecurityLockdown => 6,
        Mode::Shutdown => 7,
    }
}

pub fn encode_reply(reply: StatusReply) -> Result<[u8; REPLY_BYTES], ReplyError> {
    if reply.version != VERSION {
        return Err(ReplyError::UnsupportedVersion);
    }
    if reply.id == 0 {
        return Err(ReplyError::InvalidId);
    }
    if reply.execution_enabled || reply.live_providers_enabled {
        return Err(ReplyError::CapabilityNotDisabled);
    }
    let mut frame = [0; REPLY_BYTES];
    frame[..2].copy_from_slice(&reply.version.to_be_bytes());
    frame[2] = mode_byte(reply.mode);
    frame[3..11].copy_from_slice(&reply.id.to_be_bytes());
    // Final byte reserved: no enabled capabilities in this protocol.
    Ok(frame)
}

pub fn decode_reply(frame: &[u8]) -> Result<StatusReply, ReplyError> {
    let bytes: &[u8; REPLY_BYTES] = frame.try_into().map_err(|_| ReplyError::WrongLength)?;
    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    if version != VERSION {
        return Err(ReplyError::UnsupportedVersion);
    }
    let mode = match bytes[2] {
        0 => Mode::Initializing,
        1 => Mode::Operational,
        2 => Mode::LimitedMaintenance,
        3 => Mode::Gaming,
        4 => Mode::Paused,
        5 => Mode::EmergencyStopped,
        6 => Mode::SecurityLockdown,
        7 => Mode::Shutdown,
        _ => return Err(ReplyError::UnknownMode),
    };
    let mut id_bytes = [0; 8];
    id_bytes.copy_from_slice(&bytes[3..11]);
    let id = u64::from_be_bytes(id_bytes);
    if id == 0 {
        return Err(ReplyError::InvalidId);
    }
    if bytes[11] != 0 {
        return Err(ReplyError::CapabilityNotDisabled);
    }
    Ok(StatusReply {
        version,
        id,
        mode,
        execution_enabled: false,
        live_providers_enabled: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(mode: Mode) -> StatusReply {
        StatusReply {
            version: VERSION,
            id: 42,
            mode,
            execution_enabled: false,
            live_providers_enabled: false,
        }
    }

    #[test]
    fn all_modes_round_trip() {
        for mode in [
            Mode::Initializing,
            Mode::Operational,
            Mode::LimitedMaintenance,
            Mode::Gaming,
            Mode::Paused,
            Mode::EmergencyStopped,
            Mode::SecurityLockdown,
            Mode::Shutdown,
        ] {
            let reply = sample(mode);
            assert_eq!(decode_reply(&encode_reply(reply).unwrap()), Ok(reply));
        }
    }

    #[test]
    fn malformed_length_and_fields_are_rejected() {
        let frame = encode_reply(sample(Mode::Initializing)).unwrap();
        for length in 0..REPLY_BYTES {
            assert_eq!(decode_reply(&frame[..length]), Err(ReplyError::WrongLength));
        }
        assert_eq!(decode_reply(&[0; 13]), Err(ReplyError::WrongLength));
        let mut bad = frame;
        bad[1] = 2;
        assert_eq!(decode_reply(&bad), Err(ReplyError::UnsupportedVersion));
        bad = frame;
        bad[2] = 255;
        assert_eq!(decode_reply(&bad), Err(ReplyError::UnknownMode));
        bad = frame;
        bad[3..11].fill(0);
        assert_eq!(decode_reply(&bad), Err(ReplyError::InvalidId));
    }

    #[test]
    fn capabilities_cannot_be_advertised_as_enabled() {
        let mut reply = sample(Mode::Operational);
        reply.execution_enabled = true;
        assert_eq!(encode_reply(reply), Err(ReplyError::CapabilityNotDisabled));
        reply.execution_enabled = false;
        reply.live_providers_enabled = true;
        assert_eq!(encode_reply(reply), Err(ReplyError::CapabilityNotDisabled));
        let frame = encode_reply(sample(Mode::Operational)).unwrap();
        for flags in 1..=u8::MAX {
            let mut bad = frame;
            bad[11] = flags;
            assert_eq!(decode_reply(&bad), Err(ReplyError::CapabilityNotDisabled));
        }
    }

    #[test]
    fn encoder_rejects_invalid_version_and_id() {
        let mut reply = sample(Mode::Initializing);
        reply.version = VERSION + 1;
        assert_eq!(encode_reply(reply), Err(ReplyError::UnsupportedVersion));
        reply.version = VERSION;
        reply.id = 0;
        assert_eq!(encode_reply(reply), Err(ReplyError::InvalidId));
    }
}
