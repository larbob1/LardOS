//! Fixed-size wire vocabulary for synthetic read-only status requests.
//! This codec does not establish caller identity or provide an IPC transport.
use crate::protocol::{Operation, Request};

pub const REQUEST_BYTES: usize = 11;
const STATUS_OPCODE: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    WrongLength,
    UnknownOperation,
}

pub fn encode(request: Request) -> [u8; REQUEST_BYTES] {
    let mut bytes = [0; REQUEST_BYTES];
    bytes[..2].copy_from_slice(&request.version.to_be_bytes());
    bytes[2] = match request.operation {
        Operation::Status => STATUS_OPCODE,
    };
    bytes[3..].copy_from_slice(&request.id.to_be_bytes());
    bytes
}

pub fn decode(frame: &[u8]) -> Result<Request, DecodeError> {
    let bytes: &[u8; REQUEST_BYTES] =
        frame.try_into().map_err(|_| DecodeError::WrongLength)?;
    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    let operation = match bytes[2] {
        STATUS_OPCODE => Operation::Status,
        _ => return Err(DecodeError::UnknownOperation),
    };
    let mut id_bytes = [0; 8];
    id_bytes.copy_from_slice(&bytes[3..]);
    Ok(Request {
        version,
        id: u64::from_be_bytes(id_bytes),
        operation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::VERSION;

    fn sample() -> Request {
        Request {
            version: VERSION,
            id: 0x0102_0304_0506_0708,
            operation: Operation::Status,
        }
    }

    #[test]
    fn canonical_big_endian_encoding() {
        assert_eq!(encode(sample()), [0, 1, 1, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(decode(&encode(sample())), Ok(sample()));
    }

    #[test]
    fn rejects_every_truncated_length_and_trailing_data() {
        let frame = encode(sample());
        for length in 0..REQUEST_BYTES {
            assert_eq!(decode(&frame[..length]), Err(DecodeError::WrongLength));
        }
        let mut oversized = frame.to_vec();
        oversized.push(0);
        assert_eq!(decode(&oversized), Err(DecodeError::WrongLength));
        assert_eq!(decode(&[0; 1024]), Err(DecodeError::WrongLength));
    }

    #[test]
    fn rejects_all_unknown_opcodes() {
        let mut frame = encode(sample());
        for opcode in 0..=u8::MAX {
            frame[2] = opcode;
            if opcode == STATUS_OPCODE {
                assert_eq!(decode(&frame), Ok(sample()));
            } else {
                assert_eq!(decode(&frame), Err(DecodeError::UnknownOperation));
            }
        }
    }

    #[test]
    fn boundary_values_round_trip_for_policy_validation() {
        for version in [0, VERSION, u16::MAX] {
            for id in [0, 1, u64::MAX] {
                let request = Request {
                    version,
                    id,
                    operation: Operation::Status,
                };
                assert_eq!(decode(&encode(request)), Ok(request));
            }
        }
    }
}
