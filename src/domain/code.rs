//! Short 3-digit per-seat arrival codes that rotate every minute.
//!
//! Each seat in a sesh holds its own slot, chosen when the seat is taken. A seat's code
//! depends only on the sesh, its slot, and the minute, so it never shifts when someone else
//! arrives or leaves. A per-sesh multiplier that shares no factor with 900 maps distinct
//! slots to distinct codes, so two people on the way never see the same code. Each minute's
//! offset is chosen to differ from the previous minute's, so every code changes at every
//! minute.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::types::{SeshId, Timestamp, hmac_sha256};
use crate::error::AppError;

/// Minimum numeric arrival code (inclusive). Codes are always exactly 3 digits.
pub const MIN_CODE_VALUE: u16 = 100;

/// Maximum numeric arrival code (inclusive, 3 digits).
pub const MAX_CODE_VALUE: u16 = 999;

/// How many distinct codes exist (`100..=999`).
const CODE_SPAN: u32 = 900;

/// How many earlier minutes may be consulted to keep a minute's offset distinct from the
/// one before it. Each extra level is needed with odds of about 1 in 450, so this depth is
/// never exhausted in practice.
const MAX_LOOKBACK: u8 = 16;

/// Short 3-digit arrival code shown beside a joiner's name on the host screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArrivalCode(u16);

impl ArrivalCode {
    /// Parses a user-entered 3-digit arrival code string.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if the input is not a 3-digit number.
    pub fn parse_input(input: &str) -> Result<Self, AppError> {
        let invalid = || {
            AppError::Validation(String::from(
                "enter the 3-digit code shown beside your name on the host's screen",
            ))
        };
        let val: u16 = input.trim().parse().map_err(|_parse_err| invalid())?;
        if !(MIN_CODE_VALUE..=MAX_CODE_VALUE).contains(&val) {
            return Err(invalid());
        }
        Ok(Self(val))
    }

    /// Computes the code shown in the minute containing `now` for the seat holding `slot`
    /// in `sesh_id`.
    ///
    /// Seats with different slots in the same sesh always get different codes, and the code
    /// for a slot always differs from the one it had the minute before.
    #[must_use]
    pub fn for_slot(secret: &[u8; 32], sesh_id: SeshId, slot: u16, now: Timestamp) -> Self {
        let offset = minute_offset(secret, sesh_id, now.minute_bucket(), MAX_LOOKBACK);
        let spread = multiplier(secret, sesh_id)
            .saturating_mul(u32::from(slot))
            .wrapping_rem(CODE_SPAN);
        let value = spread.saturating_add(offset).wrapping_rem(CODE_SPAN);
        Self(
            u16::try_from(value)
                .unwrap_or(0)
                .saturating_add(MIN_CODE_VALUE),
        )
    }

    /// Returns the numeric code value.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl fmt::Display for ArrivalCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Four bytes of `HMAC(secret, label, sesh, minute)` as a number.
fn digest_u32(secret: &[u8; 32], label: u8, sesh_id: SeshId, minute: u64) -> u32 {
    let mut msg = [0_u8; 17];
    msg[0] = label;
    msg[1..9].copy_from_slice(&sesh_id.get().to_le_bytes());
    msg[9..17].copy_from_slice(&minute.to_le_bytes());
    let digest = hmac_sha256(secret, &msg);
    u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]])
}

/// A per-sesh number sharing no factor with 900 (none of 2, 3, or 5), so multiplying
/// distinct slots by it never lands two of them on the same code.
fn multiplier(secret: &[u8; 32], sesh_id: SeshId) -> u32 {
    let mut candidate = digest_u32(secret, b'm', sesh_id, 0).wrapping_rem(CODE_SPAN);
    while candidate.is_multiple_of(2) || candidate.is_multiple_of(3) || candidate.is_multiple_of(5)
    {
        candidate = candidate.saturating_add(1).wrapping_rem(CODE_SPAN);
    }
    candidate
}

/// The raw offset for `minute`, before keeping it distinct from the previous minute's.
fn raw_offset(secret: &[u8; 32], sesh_id: SeshId, minute: u64) -> u32 {
    digest_u32(secret, b'o', sesh_id, minute).wrapping_rem(CODE_SPAN)
}

/// The offset every code in a sesh shares during `minute`, never equal to the previous
/// minute's. A minute's offset is its raw value or the number after it, so the previous
/// minute only needs checking when the raw values are that close.
fn minute_offset(secret: &[u8; 32], sesh_id: SeshId, minute: u64, lookback: u8) -> u32 {
    let raw = raw_offset(secret, sesh_id, minute);
    let (Some(earlier), Some(depth)) = (minute.checked_sub(1), lookback.checked_sub(1)) else {
        return raw;
    };
    let earlier_raw = raw_offset(secret, sesh_id, earlier);
    let after_earlier_raw = earlier_raw.saturating_add(1).wrapping_rem(CODE_SPAN);
    if raw != earlier_raw && raw != after_earlier_raw {
        return raw;
    }
    if raw == minute_offset(secret, sesh_id, earlier, depth) {
        raw.saturating_add(1).wrapping_rem(CODE_SPAN)
    } else {
        raw
    }
}
