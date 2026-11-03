//! Short 3-digit per-seat arrival codes that rotate every minute.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::types::{SeatId, SeshId, Timestamp, hmac_sha256};
use crate::error::AppError;

/// Minimum numeric arrival code (inclusive). Codes are always exactly 3 digits.
pub const MIN_CODE_VALUE: u16 = 100;

/// Maximum numeric arrival code (inclusive, 3 digits).
pub const MAX_CODE_VALUE: u16 = 999;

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

    /// Deterministically computes the current minute's 3-digit arrival code (`100..=999`)
    /// for `seat_id`, guaranteeing no collision with `prior_codes` in the same sesh.
    #[must_use]
    pub fn generate(
        secret: &[u8; 32],
        sesh_id: SeshId,
        seat_id: SeatId,
        now: Timestamp,
        prior_codes: &[Self],
    ) -> Self {
        let minute = now.minute_bucket();
        let mut msg = [0_u8; 24];
        msg[..8].copy_from_slice(&sesh_id.get().to_le_bytes());
        msg[8..16].copy_from_slice(&seat_id.get().to_le_bytes());
        msg[16..24].copy_from_slice(&minute.to_le_bytes());

        let digest = hmac_sha256(secret, &msg);
        let raw_u32 = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]);
        let rem_u16 = u16::try_from(raw_u32.wrapping_rem(900)).unwrap_or(0);
        let mut candidate = rem_u16.saturating_add(100);

        while prior_codes.contains(&Self(candidate)) {
            let offset = candidate
                .saturating_sub(100)
                .saturating_add(1)
                .wrapping_rem(900);
            candidate = offset.saturating_add(100);
        }

        Self(candidate)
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
