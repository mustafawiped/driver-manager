//! Framing of the helper pipe's messages (CONTRACTS.md 17, ARCHITECTURE.md 4.2). Pure.
//!
//! The pipe runs in message mode, and every pipe message carries exactly one frame: a
//! 4-byte little-endian length, then that many bytes of one UTF-8 JSON object. The length
//! is at most `MAX_MESSAGE_BYTES`. The prefix lets the reader check that it received the
//! whole message, independent of how the pipe split the reads.

use dm_core::{error::PlatformError, helper_proto::MAX_MESSAGE_BYTES};
use serde::{Serialize, de::DeserializeOwned};

/// Bytes of the length prefix.
pub const HEADER_BYTES: usize = 4;

/// The largest pipe message either side accepts: the prefix and the largest body.
pub const MAX_FRAME_BYTES: usize = HEADER_BYTES + MAX_MESSAGE_BYTES;

/// `ERROR_INVALID_DATA`: a frame that is too large, truncated or not the expected JSON.
pub const ERROR_INVALID_DATA: u32 = 13;

const API: &str = "helper pipe message";

fn invalid(message: String) -> PlatformError {
    PlatformError {
        api: API,
        code: ERROR_INVALID_DATA,
        message,
    }
}

/// One frame around `body`. Fails when the body is larger than `MAX_MESSAGE_BYTES`.
pub fn encode(body: &[u8]) -> Result<Vec<u8>, PlatformError> {
    if body.len() > MAX_MESSAGE_BYTES {
        return Err(invalid(format!(
            "message of {} bytes exceeds the limit of {MAX_MESSAGE_BYTES}",
            body.len()
        )));
    }
    let len = u32::try_from(body.len()).map_err(|_| invalid("message too large".into()))?;
    let mut frame = Vec::with_capacity(HEADER_BYTES + body.len());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(body);
    Ok(frame)
}

/// The body of one complete pipe message. Fails when the prefix is missing, larger than
/// `MAX_MESSAGE_BYTES`, or does not equal the number of bytes that follow it.
pub fn decode(message: &[u8]) -> Result<&[u8], PlatformError> {
    let (header, body) = message
        .split_first_chunk::<HEADER_BYTES>()
        .ok_or_else(|| invalid(format!("message of {} bytes has no prefix", message.len())))?;
    let len = u32::from_le_bytes(*header) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(invalid(format!(
            "prefix announces {len} bytes, more than the limit of {MAX_MESSAGE_BYTES}"
        )));
    }
    if len != body.len() {
        return Err(invalid(format!(
            "prefix announces {len} bytes, but {} arrived",
            body.len()
        )));
    }
    Ok(body)
}

/// `value` as JSON in one frame.
pub fn encode_json<T: Serialize>(value: &T) -> Result<Vec<u8>, PlatformError> {
    let body = serde_json::to_vec(value).map_err(|e| invalid(e.to_string()))?;
    encode(&body)
}

/// The JSON value in one complete pipe message.
pub fn decode_json<T: DeserializeOwned>(message: &[u8]) -> Result<T, PlatformError> {
    let body = decode(message)?;
    serde_json::from_slice(body).map_err(|e| invalid(format!("not a valid message: {e}")))
}

#[cfg(test)]
mod tests {
    use dm_core::helper_proto::{FromHelper, ToHelper};

    use super::*;

    #[test]
    fn frames_round_trip() {
        let msg = ToHelper::Hello {
            protocol: 1,
            nonce: "00ff".into(),
        };
        let frame = encode_json(&msg).expect("encode");
        assert_eq!(
            u32::from_le_bytes(frame[..4].try_into().expect("prefix")) as usize,
            frame.len() - 4
        );
        let back: ToHelper = decode_json(&frame).expect("decode");
        assert_eq!(back, msg);
        assert_eq!(decode(&encode(b"").expect("empty")).expect("empty"), b"");
    }

    #[test]
    fn bad_frames_are_refused() {
        // No prefix, a short body, a long body, a prefix over the limit.
        assert!(decode(b"").is_err());
        assert!(decode(&[1, 0, 0]).is_err());
        assert!(decode(&[5, 0, 0, 0, b'{', b'}']).is_err());
        assert!(decode(&[1, 0, 0, 0, b'{', b'}']).is_err());
        let over = ((MAX_MESSAGE_BYTES + 1) as u32).to_le_bytes();
        assert!(decode(&over).is_err());
        // The right size, but not the message type.
        let frame = encode(b"{\"type\":\"nope\"}").expect("encode");
        assert!(decode_json::<FromHelper>(&frame).is_err());
    }

    #[test]
    fn bodies_over_the_limit_are_not_encoded() {
        let body = vec![b' '; MAX_MESSAGE_BYTES + 1];
        let err = encode(&body).unwrap_err();
        assert_eq!(err.code, ERROR_INVALID_DATA);
        assert!(encode(&body[..MAX_MESSAGE_BYTES]).is_ok());
    }
}
