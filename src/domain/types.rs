//! Validated domain newtypes and IST timestamp utilities.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::AppError;

/// Indian Standard Time offset from UTC in seconds (+05:30 = 19,800 seconds).
pub const IST_OFFSET_SECS: u64 = 19_800;

/// Maximum allowed characters in a sesh description.
pub const MAX_DESCRIPTION_CHARS: usize = 100;

/// Maximum allowed characters in a "how to find you" note.
pub const MAX_FINDER_NOTE_CHARS: usize = 60;

/// Maximum allowed characters in a place string.
pub const MAX_PLACE_CHARS: usize = 80;

/// Maximum allowed characters in an early-pilot feedback note.
pub const MAX_FEEDBACK_CHARS: usize = 500;

/// Fewest seats a sesh with a limit can offer.
pub const MIN_SEATS: u8 = 1;

/// Most seats a sesh with a set limit can offer; above this, a host picks "no limit".
pub const MAX_SEATS: u8 = 20;

/// Seats an open sesh can hold at once. Far above any campus group, and well under the 900
/// possible arrival codes, so codes always stay unique.
pub const OPEN_SEAT_CAP: u8 = 200;

/// Maximum scheduling horizon in seconds (7 days).
pub const MAX_SCHEDULE_AHEAD_SECS: u64 = 604_800;

/// Unique identifier for an active sesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SeshId(u64);

impl SeshId {
    /// Creates a sesh identifier from a raw numeric counter.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying numeric identifier.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SeshId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for an active seat hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SeatId(u64);

impl SeatId {
    /// Creates a seat identifier from a raw numeric counter.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying numeric identifier.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SeatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Opaque HMAC-derived user identifier. Never stores or reveals an email address.
/// Saved as hex, and checked when read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct UserId([u8; 32]);

impl UserId {
    /// Derives an opaque user identifier from a verified subject and the server HMAC secret.
    #[must_use]
    pub fn from_verified_subject(subject: &str, secret: &[u8; 32]) -> Self {
        let normalized = subject.trim().to_ascii_lowercase();
        let digest = hmac_sha256(secret, normalized.as_bytes());
        Self(digest)
    }

    /// Constructs a `UserId` from raw 32-byte digest bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the raw 32-byte digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Encodes the opaque identifier as a 64-character lowercase hexadecimal string.
    #[must_use]
    pub fn to_hex(self) -> String {
        encode_hex(&self.0)
    }

    /// Parses a 64-character lowercase hexadecimal string into a `UserId`.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        decode_hex_32(hex).map(Self)
    }
}

impl From<UserId> for String {
    fn from(id: UserId) -> Self {
        id.to_hex()
    }
}

impl TryFrom<String> for UserId {
    type Error = AppError;

    fn try_from(hex: String) -> Result<Self, Self::Error> {
        Self::from_hex(&hex).ok_or_else(|| AppError::Validation(String::from("invalid user id")))
    }
}

/// Validated first name shared only between a host and seat holders while active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstName(String);

impl FirstName {
    /// Validates and constructs a first name (1 to 40 characters, first word kept).
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if the name is empty or exceeds 40 characters.
    pub fn try_new(raw: &str) -> Result<Self, AppError> {
        let first_token = raw.split_whitespace().next().unwrap_or("");
        let count = first_token.chars().count();
        if count == 0 {
            return Err(AppError::Validation(String::from(
                "first name cannot be empty",
            )));
        }
        if count > 40 {
            return Err(AppError::Validation(String::from(
                "first name cannot exceed 40 characters",
            )));
        }
        Ok(Self(first_token.to_owned()))
    }

    /// Returns the validated first name slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A neutral name for accounts that offer none Sesh can use.
    #[must_use]
    pub fn fallback() -> Self {
        Self(String::from("Friend"))
    }
}

impl fmt::Display for FirstName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated sesh description (1 to 100 characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description(String);

impl Description {
    /// Validates and constructs a sesh description.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if empty or longer than 100 characters.
    pub fn try_new(raw: &str) -> Result<Self, AppError> {
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        if count == 0 {
            return Err(AppError::Validation(String::from(
                "description is required (up to 100 characters)",
            )));
        }
        if count > MAX_DESCRIPTION_CHARS {
            return Err(AppError::Validation(String::from(
                "description cannot exceed 100 characters",
            )));
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Returns the description string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Description {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_new(s)
    }
}

impl fmt::Display for Description {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated campus place description (1 to 80 characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place(String);

impl Place {
    /// Validates and constructs a campus place string.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if empty or longer than 80 characters.
    pub fn try_new(raw: &str) -> Result<Self, AppError> {
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        if count == 0 {
            return Err(AppError::Validation(String::from(
                "place is required (for example, AB 7/103 or Library, 2nd floor)",
            )));
        }
        if count > MAX_PLACE_CHARS {
            return Err(AppError::Validation(String::from(
                "place cannot exceed 80 characters",
            )));
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Returns the place string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Place {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_new(s)
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Optional "how to find you" note (1 to 60 characters), visible only to seat holders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinderNote(String);

impl FinderNote {
    /// Parses an optional finder note, returning `Ok(None)` if blank.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if the note exceeds 60 characters.
    pub fn parse_optional(raw: Option<&str>) -> Result<Option<Self>, AppError> {
        let Some(input) = raw else {
            return Ok(None);
        };
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        if trimmed.chars().count() > MAX_FINDER_NOTE_CHARS {
            return Err(AppError::Validation(String::from(
                "how to find you cannot exceed 60 characters",
            )));
        }
        Ok(Some(Self(trimmed.to_owned())))
    }

    /// Returns the finder note string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FinderNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How many people can hold a seat at once: a number from 1 to 20, or open to anyone.
/// Saved as the limit or `null`, and checked when read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Option<u8>", try_from = "Option<u8>")]
pub struct SeatCapacity {
    limit: Option<u8>,
}

impl SeatCapacity {
    /// Validates a seat limit between 1 and 20 inclusive.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if `count` is outside `1..=20`.
    pub fn try_new(count: u8) -> Result<Self, AppError> {
        if !(MIN_SEATS..=MAX_SEATS).contains(&count) {
            return Err(AppError::Validation(String::from(
                "seats must be between 1 and 20, or no limit",
            )));
        }
        Ok(Self { limit: Some(count) })
    }

    /// A sesh anyone can join, with no seat limit.
    #[must_use]
    pub const fn open() -> Self {
        Self { limit: None }
    }

    /// Returns the seat limit, or `None` for an open sesh.
    #[must_use]
    pub const fn limit(self) -> Option<u8> {
        self.limit
    }

    /// Returns how many seats can be held at once, using [`OPEN_SEAT_CAP`] for open seshes.
    #[must_use]
    pub const fn hard_cap(self) -> u8 {
        match self.limit {
            Some(limit) => limit,
            None => OPEN_SEAT_CAP,
        }
    }

    /// Returns a small allocation hint for the seat list.
    #[must_use]
    pub fn as_usize(self) -> usize {
        usize::from(self.limit.unwrap_or(4))
    }
}

impl From<SeatCapacity> for Option<u8> {
    fn from(capacity: SeatCapacity) -> Self {
        capacity.limit
    }
}

impl TryFrom<Option<u8>> for SeatCapacity {
    type Error = AppError;

    fn try_from(limit: Option<u8>) -> Result<Self, Self::Error> {
        limit.map_or_else(|| Ok(Self::open()), Self::try_new)
    }
}

impl FromStr for SeatCapacity {
    type Err = AppError;

    /// Parses `1`..`20`, or `open` for no limit.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("open") {
            return Ok(Self::open());
        }
        let count: u8 = trimmed.parse().map_err(|_parse_err| {
            AppError::Validation(String::from("seats must be between 1 and 20, or no limit"))
        })?;
        Self::try_new(count)
    }
}

impl fmt::Display for SeatCapacity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.limit {
            Some(limit) => write!(f, "{limit}"),
            None => f.write_str("open"),
        }
    }
}

/// Arrival time estimate selected when tapping "On my way" (5, 10, or 15 minutes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum EtaMinutes {
    /// Arriving in 5 minutes.
    Five,
    /// Arriving in 10 minutes.
    Ten,
    /// Arriving in 15 minutes.
    Fifteen,
}

impl EtaMinutes {
    /// Parses `5`, `10`, or `15` minutes.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] for any value other than 5, 10, or 15.
    pub fn try_from_u8(minutes: u8) -> Result<Self, AppError> {
        match minutes {
            5 => Ok(Self::Five),
            10 => Ok(Self::Ten),
            15 => Ok(Self::Fifteen),
            _ => Err(AppError::Validation(String::from(
                "arrival time must be 5, 10, or 15 minutes",
            ))),
        }
    }

    /// Returns the numeric minutes (`5`, `10`, or `15`).
    #[must_use]
    pub const fn as_minutes(self) -> u8 {
        match self {
            Self::Five => 5,
            Self::Ten => 10,
            Self::Fifteen => 15,
        }
    }
}

impl fmt::Display for EtaMinutes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} min", self.as_minutes())
    }
}

/// The campus map's coordinates run from 0 to this value across its width and down its height.
pub const MAP_SCALE: u16 = 1000;

/// A point on the campus map, in thousandths of its width and height from the top left.
///
/// Thousandths rather than drawing units keep pins in place if the map is redrawn at
/// another size, and are fine enough to tell neighbouring buildings apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapPin {
    x: u16,
    y: u16,
}

impl MapPin {
    /// Creates a pin, refusing a point past either edge of the map.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if `x` or `y` is above [`MAP_SCALE`].
    pub fn try_new(x: u16, y: u16) -> Result<Self, AppError> {
        if x > MAP_SCALE || y > MAP_SCALE {
            return Err(AppError::Validation(String::from(
                "that pin is not on the map",
            )));
        }
        Ok(Self { x, y })
    }

    /// Thousandths of the map's width from its left edge.
    #[must_use]
    pub const fn x(self) -> u16 {
        self.x
    }

    /// Thousandths of the map's height from its top edge.
    #[must_use]
    pub const fn y(self) -> u16 {
        self.y
    }

    /// Reads the two form fields a map picker fills in. Both empty means no pin.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if only one is given, either is not a number, or
    /// the point is off the map.
    pub fn parse_optional(x: &str, y: &str) -> Result<Option<Self>, AppError> {
        let (x, y) = (x.trim(), y.trim());
        if x.is_empty() && y.is_empty() {
            return Ok(None);
        }
        let invalid = || AppError::Validation(String::from("that pin is not on the map"));
        let x: u16 = x.parse().map_err(|_parse_err| invalid())?;
        let y: u16 = y.parse().map_err(|_parse_err| invalid())?;
        Self::try_new(x, y).map(Some)
    }
}

/// Unix timestamp in seconds with IST (`UTC+05:30`) calendar helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Timestamp(u64);

impl Timestamp {
    /// Wraps raw Unix epoch seconds.
    #[must_use]
    pub const fn from_secs(secs: u64) -> Self {
        Self(secs)
    }

    /// Returns the current system Unix timestamp in seconds.
    #[must_use]
    pub fn now() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |dur| dur.as_secs());
        Self(secs)
    }

    /// Returns the underlying Unix epoch seconds.
    #[must_use]
    pub const fn as_secs(self) -> u64 {
        self.0
    }

    /// Adds a duration in seconds using saturating arithmetic.
    #[must_use]
    pub const fn plus_secs(self, delta: u64) -> Self {
        Self(self.0.saturating_add(delta))
    }

    /// Adds a duration in minutes using saturating arithmetic.
    #[must_use]
    pub const fn plus_mins(self, mins: u64) -> Self {
        Self(self.0.saturating_add(mins.saturating_mul(60)))
    }

    /// Subtracts a duration in seconds, saturating at the Unix epoch.
    #[must_use]
    pub const fn minus_secs(self, delta: u64) -> Self {
        Self(self.0.saturating_sub(delta))
    }

    /// Returns the seconds elapsed since the start of the current minute (`0..60`).
    #[must_use]
    pub const fn secs_into_minute(self) -> u64 {
        self.0.wrapping_rem(60)
    }

    /// Returns the elapsed seconds from `earlier` to `self` (0 if `self <= earlier`).
    #[must_use]
    pub const fn secs_since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    /// Returns the 1-minute bucket index (`unix_secs / 60`).
    #[must_use]
    pub const fn minute_bucket(self) -> u64 {
        self.0.wrapping_div(60)
    }

    /// Returns the IST (`UTC+05:30`) date string formatted as `YYYY-MM-DD`.
    #[must_use]
    pub fn format_ist_date(self) -> String {
        let (year, month, day, _, _, _) = self.to_ist_civil();
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// Returns the IST clock time the way people say it: `6:30 PM`, `12:05 AM`.
    #[must_use]
    pub fn format_ist_time(self) -> String {
        let (_, _, _, hour, minute, _) = self.to_ist_civil();
        let suffix = if hour < 12 { "AM" } else { "PM" };
        let hour12 = match hour.wrapping_rem(12) {
            0 => 12,
            other => other,
        };
        format!("{hour12}:{minute:02} {suffix}")
    }

    /// Returns the IST clock time as `HH:MM` for HTML `time` inputs.
    #[must_use]
    pub fn format_ist_time_input(self) -> String {
        let (_, _, _, hour, minute, _) = self.to_ist_civil();
        format!("{hour:02}:{minute:02}")
    }

    /// Rounds to the nearest multiple of `step_mins` minutes, so times read naturally
    /// (`6:30 PM` rather than `6:34 PM`).
    #[must_use]
    pub const fn round_to_minutes(self, step_mins: u64) -> Self {
        let step = step_mins.saturating_mul(60);
        let Some(rem) = self.0.checked_rem(step) else {
            return self;
        };
        if rem.saturating_mul(2) >= step {
            Self(self.0.saturating_add(step.saturating_sub(rem)))
        } else {
            Self(self.0.saturating_sub(rem))
        }
    }

    /// Formats as UTC `YYYYMMDDTHHMMSSZ`, the timestamp form calendar files use.
    #[must_use]
    pub fn format_utc_ics(self) -> String {
        let local = Self(self.0.saturating_sub(IST_OFFSET_SECS));
        let (year, month, day, hour, minute, second) = local.to_ist_civil();
        format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
    }

    /// Returns the first moment at IST clock time `HH:MM` that falls after `self`, so an
    /// end time of `1:00` after a `23:00` start means 1 AM the next day.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if `clock` is not a valid `HH:MM` time.
    pub fn next_ist_clock_time(self, clock: &str) -> Result<Self, AppError> {
        let invalid = || AppError::Validation(String::from("pick a valid end time"));
        let (hour_str, minute_str) = clock.trim().split_once(':').ok_or_else(invalid)?;
        let hour: u64 = hour_str.parse().map_err(|_parse_err| invalid())?;
        let minute: u64 = minute_str.parse().map_err(|_parse_err| invalid())?;
        if hour > 23 || minute > 59 {
            return Err(invalid());
        }
        let local = self.0.saturating_add(IST_OFFSET_SECS);
        let day_start = local.saturating_sub(local.wrapping_rem(86_400));
        let mut candidate = day_start
            .saturating_add(hour.saturating_mul(3600))
            .saturating_add(minute.saturating_mul(60));
        if candidate <= local {
            candidate = candidate.saturating_add(86_400);
        }
        Ok(Self(candidate.saturating_sub(IST_OFFSET_SECS)))
    }

    /// Formats the timestamp as `YYYY-MM-DDTHH:MM` in IST for HTML `datetime-local` inputs.
    #[must_use]
    pub fn format_ist_datetime_local(self) -> String {
        let (year, month, day, hour, minute, _) = self.to_ist_civil();
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}")
    }

    /// Formats a short IST label relative to `reference_now`: `Today 6:30 PM`,
    /// `Tomorrow 9:00 AM`, a weekday within the coming week (`Wed 6:00 PM`), or a date
    /// (`5 Nov 6:00 PM`).
    #[must_use]
    pub fn format_ist_display(self, reference_now: Self) -> String {
        format!(
            "{} {}",
            self.format_ist_day(reference_now),
            self.format_ist_time()
        )
    }

    /// Names the IST day relative to `reference_now`: `Today`, `Tomorrow`, a weekday within
    /// the coming week, or a date such as `5 Nov`.
    #[must_use]
    pub fn format_ist_day(self, reference_now: Self) -> String {
        let (_, month, day, _, _, _) = self.to_ist_civil();
        let day_index = self.ist_day_index();
        match day_index.checked_sub(reference_now.ist_day_index()) {
            Some(0) => String::from("Today"),
            Some(1) => String::from("Tomorrow"),
            Some(2..=6) => String::from(weekday_name(day_index)),
            _ => format!("{day} {}", month_name(month)),
        }
    }

    /// Days since the Unix epoch on the IST calendar.
    const fn ist_day_index(self) -> u64 {
        self.0.saturating_add(IST_OFFSET_SECS).wrapping_div(86_400)
    }

    /// Returns `true` if the timestamp falls in late-night hours in IST (22:00 through 05:59).
    #[must_use]
    pub fn is_late_night_ist(self) -> bool {
        let (_, _, _, hour, _, _) = self.to_ist_civil();
        !(6..22).contains(&hour)
    }

    /// Returns the first IST 22:00 strictly after this timestamp, where late night begins.
    #[must_use]
    pub const fn next_ist_late_night_start(self) -> Self {
        let local = self.0.saturating_add(IST_OFFSET_SECS);
        let day_start = local.saturating_sub(local.wrapping_rem(86_400));
        let mut candidate = day_start.saturating_add(79_200);
        if candidate <= local {
            candidate = candidate.saturating_add(86_400);
        }
        Self(candidate.saturating_sub(IST_OFFSET_SECS))
    }

    /// Parses an HTML `datetime-local` string (`YYYY-MM-DDTHH:MM` in IST) into a [`Timestamp`].
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if the string is malformed.
    pub fn parse_ist_datetime_local(input: &str) -> Result<Self, AppError> {
        let trimmed = input.trim();
        let Some((date_part, time_part)) =
            trimmed.split_once('T').or_else(|| trimmed.split_once(' '))
        else {
            return Err(AppError::Validation(String::from(
                "time must be formatted as YYYY-MM-DDTHH:MM",
            )));
        };

        let mut date_iter = date_part.splitn(3, '-');
        let year = date_iter
            .next()
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(|| AppError::Validation(String::from("invalid year in time")))?;
        let month = date_iter
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| AppError::Validation(String::from("invalid month in time")))?;
        let day = date_iter
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| AppError::Validation(String::from("invalid day in time")))?;

        let mut time_iter = time_part.split(':');
        let hour = time_iter
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| AppError::Validation(String::from("invalid hour in time")))?;
        let minute = time_iter
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| AppError::Validation(String::from("invalid minute in time")))?;

        if !(1..=12).contains(&month)
            || day == 0
            || day > days_in_month(year, month)
            || hour > 23
            || minute > 59
        {
            return Err(AppError::Validation(String::from(
                "date or clock time is out of valid range",
            )));
        }

        let days = days_from_civil(year, month, day)
            .ok_or_else(|| AppError::Validation(String::from("date must be in 1970 or later")))?;
        let ist_secs = days
            .saturating_mul(86_400)
            .saturating_add(u64::from(hour).saturating_mul(3600))
            .saturating_add(u64::from(minute).saturating_mul(60));
        Ok(Self(ist_secs.saturating_sub(IST_OFFSET_SECS)))
    }

    fn to_ist_civil(self) -> (i64, u32, u32, u32, u32, u32) {
        let local_secs = self.0.saturating_add(IST_OFFSET_SECS);
        let days = local_secs.wrapping_div(86_400);
        let rem_secs = local_secs.wrapping_rem(86_400);
        let hour = u32::try_from(rem_secs.wrapping_div(3600)).unwrap_or(0);
        let rem_min = rem_secs.wrapping_rem(3600);
        let minute = u32::try_from(rem_min.wrapping_div(60)).unwrap_or(0);
        let second = u32::try_from(rem_min.wrapping_rem(60)).unwrap_or(0);
        let (year, month, day) = civil_from_days(days);
        (year, month, day, hour, minute, second)
    }
}

/// Anonymous daily aggregate counts kept to evaluate the campus pilot.
/// Never linked to people, descriptions, or places.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DailyTotals {
    /// Total seshes that went live on this day.
    pub seshes: u64,
    /// Total "On my way" seat holds created on this day.
    pub seats: u64,
    /// Total confirmed arrivals on this day.
    pub arrivals: u64,
}

/// One-time message for a participant about their own sesh, seat, or Notify me request.
///
/// Notices are deleted as soon as they are shown, expire after [`NOTICE_TTL_SECS`], never
/// name other people, and are purged when the sesh they link to ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Notice {
    /// Timestamp when the event occurred.
    pub created_at: Timestamp,
    /// What the notice is about, usually the sesh description.
    pub title: String,
    /// One sentence on what happened.
    pub body: String,
    /// Sesh the notice links to, while that sesh still exists.
    pub sesh_id: Option<SeshId>,
}

/// Lifetime of an unseen notice before it is deleted (1 hour).
pub const NOTICE_TTL_SECS: u64 = 3_600;

/// Validated feedback message submitted by an early campus user (1 to 500 characters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackMessage(String);

impl FeedbackMessage {
    /// Validates and constructs a feedback message.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if empty or longer than 500 characters.
    pub fn try_new(raw: &str) -> Result<Self, AppError> {
        let trimmed = raw.trim();
        let count = trimmed.chars().count();
        if count == 0 {
            return Err(AppError::Validation(String::from(
                "write a short note before sending feedback",
            )));
        }
        if count > MAX_FEEDBACK_CHARS {
            return Err(AppError::Validation(String::from(
                "feedback cannot exceed 500 characters",
            )));
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Returns the feedback message slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for FeedbackMessage {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_new(s)
    }
}

impl fmt::Display for FeedbackMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Computes RFC 2104 HMAC-SHA256 in pure safe Rust using `sha2::Sha256`.
#[must_use]
pub fn hmac_sha256(key: &[u8; 32], message: &[u8]) -> [u8; 32] {
    let mut ipad = [0x36_u8; 64];
    let mut opad = [0x5c_u8; 64];

    for (idx, &key_byte) in key.iter().enumerate() {
        if let Some(slot) = ipad.get_mut(idx) {
            *slot ^= key_byte;
        }
        if let Some(slot) = opad.get_mut(idx) {
            *slot ^= key_byte;
        }
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let outer_hash = outer.finalize();

    let mut out = [0_u8; 32];
    out.copy_from_slice(&outer_hash);
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for &byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    let bytes = hex.as_bytes();
    for (idx, slot) in out.iter_mut().enumerate() {
        let hi_idx = idx.saturating_mul(2);
        let lo_idx = hi_idx.saturating_add(1);
        let hi = decode_nibble(*bytes.get(hi_idx)?)?;
        let lo = decode_nibble(*bytes.get(lo_idx)?)?;
        *slot = (hi << 4_u32) | lo;
    }
    Some(out)
}

const fn decode_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
        b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
        b'A'..=b'F' => Some(byte.saturating_sub(b'A').saturating_add(10)),
        _ => None,
    }
}

/// Short weekday name for a day index counted from 1970-01-01, which was a Thursday.
const fn weekday_name(day_index: u64) -> &'static str {
    match day_index.wrapping_add(4).wrapping_rem(7) {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    }
}

/// Number of days in a civil month, accounting for leap years.
const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 => {
            let leap = (year.wrapping_rem(4) == 0 && year.wrapping_rem(100) != 0)
                || year.wrapping_rem(400) == 0;
            if leap { 29 } else { 28 }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Short month name for a civil month number (`1..=12`).
#[must_use]
pub const fn month_name(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

/// Howard Hinnant's civil-from-days algorithm for non-negative Unix days.
fn civil_from_days(days_since_epoch: u64) -> (i64, u32, u32) {
    let z = days_since_epoch.saturating_add(719_468);
    let era = z.wrapping_div(146_097);
    let doe = z.saturating_sub(era.saturating_mul(146_097));
    let yoe = doe
        .saturating_sub(doe.wrapping_div(1460))
        .saturating_add(doe.wrapping_div(36_524))
        .saturating_sub(doe.wrapping_div(146_096))
        .wrapping_div(365);
    let y = yoe.saturating_add(era.saturating_mul(400));
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe.wrapping_div(4))
            .saturating_sub(yoe.wrapping_div(100)),
    );
    let mp = doy.saturating_mul(5).saturating_add(2).wrapping_div(153);
    let d = doy
        .saturating_sub(mp.saturating_mul(153).saturating_add(2).wrapping_div(5))
        .saturating_add(1);
    let m = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = if m <= 2 { y.saturating_add(1) } else { y };
    (
        i64::try_from(year).unwrap_or(1970),
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

/// Howard Hinnant's days-from-civil algorithm for years >= 1970.
fn days_from_civil(year: i64, month: u32, day: u32) -> Option<u64> {
    if year < 1970 {
        return None;
    }
    let y = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = y.checked_div(400)?;
    let yoe = u64::try_from(y.checked_sub(era.checked_mul(400)?)?).ok()?;
    let m_adj = if month > 2 {
        u64::from(month.saturating_sub(3))
    } else {
        u64::from(month.saturating_add(9))
    };
    let doy = m_adj
        .saturating_mul(153)
        .saturating_add(2)
        .wrapping_div(5)
        .saturating_add(u64::from(day))
        .saturating_sub(1);
    let doe = yoe
        .saturating_mul(365)
        .saturating_add(yoe.wrapping_div(4))
        .saturating_sub(yoe.wrapping_div(100))
        .saturating_add(doy);
    let era_u64 = u64::try_from(era).ok()?;
    era_u64
        .saturating_mul(146_097)
        .saturating_add(doe)
        .checked_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_pin_outside_the_map_is_rejected() {
        // Arrange
        let edge = MAP_SCALE;
        let past_edge = MAP_SCALE.saturating_add(1);

        // Act
        let corners = [
            MapPin::try_new(0, 0),
            MapPin::try_new(edge, edge),
            MapPin::try_new(500, 250),
        ];
        let off_map = [
            MapPin::try_new(past_edge, 10),
            MapPin::try_new(10, past_edge),
        ];
        let unpinned = MapPin::parse_optional("", " ");
        let half = MapPin::parse_optional("120", "");
        let garbled = MapPin::parse_optional("left", "12");

        // Assert
        assert!(
            corners.iter().all(Result::is_ok),
            "every point from corner to corner is on the map"
        );
        assert!(
            off_map.iter().all(Result::is_err),
            "a point past either edge is off the map"
        );
        assert!(
            matches!(unpinned, Ok(None)),
            "two empty fields mean the sesh has no pin"
        );
        assert!(
            half.is_err() && garbled.is_err(),
            "a half-filled or garbled pin is refused, not dropped silently"
        );
    }
}
