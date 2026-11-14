//! Sesh and seat lifecycle state structures.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::domain::code::ArrivalCode;
use crate::domain::types::{
    Description, EtaMinutes, FinderNote, FirstName, Place, SeatCapacity, SeatId, SeshId, Timestamp,
    UserId,
};

/// Grace period after scheduled start time for the host to check in (15 minutes).
pub const HOST_CHECKIN_GRACE_SECS: u64 = 900;

/// How long before the scheduled start check-in opens (10 minutes).
pub const HOST_CHECKIN_REMINDER_LEAD_SECS: u64 = 600;

/// Interval between "Still here?" checks on a live sesh (2 hours).
pub const STILL_HERE_INTERVAL_SECS: u64 = 7_200;

/// Response window for "Still here?" and "Can't find host" prompts (10 minutes).
pub const HOST_PROMPT_DEADLINE_SECS: u64 = 600;

/// Duration a seat is held while a joiner is on the way before arrival confirmation (15 minutes).
pub const SEAT_HOLD_TIMEOUT_SECS: u64 = 900;

/// Seconds after a code rotates during which the previous code is still accepted, covering the
/// time it takes to read the host's screen and type.
pub const CODE_GRACE_SECS: u64 = 10;

/// Wrong code entries allowed per person in a sesh before only the host can confirm.
///
/// Five tries against 900 possible codes keeps a guesser's odds under 1%, and leaving and
/// rejoining never brings fresh tries.
pub const MAX_WRONG_CODES: u8 = 5;

/// How long a maybe counts (30 minutes).
///
/// It runs from when the maybe is said or, for an upcoming sesh, from the start. Long
/// enough to decide and walk over; short enough that the host's count stays about people
/// still deciding.
pub const MAYBE_TTL_SECS: u64 = 1_800;

/// Current lifecycle status of a sesh on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SeshStatus {
    /// Scheduled for the future (or awaiting host check-in within the 15-minute grace window).
    Scheduled {
        /// Timestamp when the scheduled sesh was created.
        created_at: Timestamp,
        /// Whether the opening of the check-in window has been announced to the host.
        reminder_sent: bool,
    },
    /// Host has checked in (or posted for now); people can join while seats are free.
    Live {
        /// Timestamp when the sesh went live.
        live_since: Timestamp,
        /// Timestamp of the last host presence confirmation (for the 2-hour "Still here?" cycle).
        last_still_here_ack: Timestamp,
    },
}

/// Active presence check prompt requiring a host response within 10 minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum HostPrompt {
    /// Periodic 2-hour check asking the host "Still here?".
    StillHere {
        /// Timestamp when the prompt expires and ends the sesh if unanswered.
        deadline: Timestamp,
    },
    /// Triggered when a joiner on the way taps "Can't find host".
    CantFindHost {
        /// Timestamp when the prompt expires and ends the sesh if unanswered.
        deadline: Timestamp,
        /// Seat that reported not finding the host.
        reported_by: SeatId,
    },
}

impl HostPrompt {
    /// Returns the expiration deadline for the prompt.
    #[must_use]
    pub const fn deadline(self) -> Timestamp {
        match self {
            Self::StillHere { deadline } | Self::CantFindHost { deadline, .. } => deadline,
        }
    }
}

/// Lifecycle state of an occupied seat in a live sesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SeatStatus {
    /// Joiner tapped "On my way"; seat is held for 15 minutes until code entry or host tap.
    OnTheWay {
        /// Selected arrival estimate (5, 10, or 15 minutes).
        eta: EtaMinutes,
        /// Timestamp when the 15-minute hold expires if unconfirmed.
        hold_expires_at: Timestamp,
    },
    /// Arrival confirmed via rotating code or host tap; seat is held until the sesh ends.
    Arrived {
        /// Timestamp when arrival was confirmed.
        arrived_at: Timestamp,
    },
}

/// An active seat held by a joiner in a live sesh.
/// Deleted immediately when released, removed, or when the sesh ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Seat {
    /// Unique identifier for this seat hold.
    pub id: SeatId,
    /// Opaque identifier of the participant holding the seat.
    pub user_id: UserId,
    /// Participant's first name (visible only to the host of this sesh).
    pub first_name: FirstName,
    /// Timestamp when the participant tapped "On my way".
    pub joined_at: Timestamp,
    /// Current status of the seat (`OnTheWay` or `Arrived`).
    pub status: SeatStatus,
    /// This seat's place among the seats of its sesh, fixed when the seat is taken. Its
    /// arrival code depends only on this slot and the minute, so other people arriving or
    /// leaving never change it. Distinct within a sesh.
    #[serde(default)]
    pub code_slot: u16,
}

impl Seat {
    /// Returns `true` if the participant is currently on the way (not yet arrived).
    #[must_use]
    pub const fn is_on_the_way(&self) -> bool {
        matches!(self.status, SeatStatus::OnTheWay { .. })
    }

    /// Returns `true` if the participant's arrival has been confirmed.
    #[must_use]
    pub const fn is_arrived(&self) -> bool {
        matches!(self.status, SeatStatus::Arrived { .. })
    }
}

/// An active sesh on the IITGN board.
/// Exists only until it ends or is cancelled; deleted immediately thereafter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Sesh {
    /// Unique identifier for this sesh.
    pub id: SeshId,
    /// Opaque identifier of the host.
    pub host_id: UserId,
    /// Host's first name (never shown on public cards; visible only to seat holders).
    pub host_first_name: FirstName,
    /// One-line description of what the host is doing (up to 100 chars).
    pub description: Description,
    /// Campus spot description (confirmed or updated at check-in).
    pub place: Place,
    /// Optional note on how to spot the host (visible only to seat holders).
    pub finder_note: Option<FinderNote>,
    /// Scheduled or actual start time.
    pub start_at: Timestamp,
    /// Planned end time.
    pub end_at: Timestamp,
    /// Seats offered to people other than the host, from 1 to 20.
    pub capacity: SeatCapacity,
    /// Current lifecycle status (`Scheduled` or `Live`).
    pub status: SeshStatus,
    /// Active seats currently held (`OnTheWay` or `Arrived`), up to `capacity`.
    pub seats: Vec<Seat>,
    /// People the host removed. They cannot rejoin this sesh; the set is deleted with it.
    pub removed: BTreeSet<UserId>,
    /// Wrong arrival codes entered so far by each person. Kept here rather than on the seat,
    /// so leaving and rejoining never resets the tries; deleted with the sesh.
    #[serde(default)]
    pub wrong_codes: BTreeMap<UserId, u8>,
    /// Optional active host presence prompt ("Still here?" or "Can't find host").
    pub pending_prompt: Option<HostPrompt>,
    /// When each person said maybe. A maybe holds no seat and carries no name; the host only
    /// ever sees how many there are. Deleted when it runs out, turns into a seat, is
    /// withdrawn, or the sesh ends.
    #[serde(default)]
    pub maybes: BTreeMap<UserId, Timestamp>,
}

impl Sesh {
    /// Returns `true` if the sesh is currently live.
    #[must_use]
    pub const fn is_live(&self) -> bool {
        matches!(self.status, SeshStatus::Live { .. })
    }

    /// Returns `true` if the sesh is scheduled (upcoming, awaiting host check-in).
    #[must_use]
    pub const fn is_scheduled(&self) -> bool {
        matches!(self.status, SeshStatus::Scheduled { .. })
    }

    /// Returns how many seats are still free.
    #[must_use]
    pub fn seats_left(&self) -> u8 {
        let taken = u8::try_from(self.seats.len()).unwrap_or(u8::MAX);
        self.capacity.get().saturating_sub(taken)
    }

    /// Returns `true` if no more seats can be held.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.seats.len() >= self.capacity.as_usize()
    }

    /// Returns how many seats can be saved before the host checks in: half, rounded up.
    ///
    /// The rest open at check-in for whoever is there, so a link shared in a group chat
    /// cannot fill a sesh before anyone walking past has seen it.
    #[must_use]
    pub const fn seats_saved_ahead_limit(&self) -> u8 {
        self.capacity.get().div_ceil(2)
    }

    /// Returns how many seats someone could take right now. Before check-in that is only
    /// the seats still open to saving ahead.
    #[must_use]
    pub fn seats_free_now(&self) -> u8 {
        let left = self.seats_left();
        if self.is_scheduled() {
            let taken = u8::try_from(self.seats.len()).unwrap_or(u8::MAX);
            left.min(self.seats_saved_ahead_limit().saturating_sub(taken))
        } else {
            left
        }
    }

    /// Returns how many code entries `user_id` has left in this sesh before code entry locks.
    #[must_use]
    pub fn code_tries_left(&self, user_id: UserId) -> u8 {
        let used = self.wrong_codes.get(&user_id).copied().unwrap_or(0);
        MAX_WRONG_CODES.saturating_sub(used)
    }

    /// Returns when a maybe said at `said_at` runs out: [`MAYBE_TTL_SECS`] after it was said,
    /// or after the start if that is later. Following the current start means a rescheduled
    /// or early check-in moves the maybe with it.
    #[must_use]
    pub fn maybe_ends_at(&self, said_at: Timestamp) -> Timestamp {
        said_at.max(self.start_at).plus_secs(MAYBE_TTL_SECS)
    }

    /// Returns how many maybes are still current at `now`.
    #[must_use]
    pub fn maybe_count(&self, now: Timestamp) -> usize {
        let current = self
            .maybes
            .values()
            .filter(|&&said_at| now < self.maybe_ends_at(said_at));
        current.count()
    }

    /// Returns when `user_id`'s maybe on this sesh runs out, or `None` if they have none.
    #[must_use]
    pub fn maybe_of(&self, user_id: UserId, now: Timestamp) -> Option<Timestamp> {
        let said_at = *self.maybes.get(&user_id)?;
        let ends_at = self.maybe_ends_at(said_at);
        (now < ends_at).then_some(ends_at)
    }

    /// Returns `true` if any part of the sesh falls in late-night hours in IST (22:00 to 06:00).
    #[must_use]
    pub fn is_late_night(&self) -> bool {
        let last_active = self.end_at.minus_secs(1).max(self.start_at);
        self.start_at.is_late_night_ist()
            || last_active.is_late_night_ist()
            || self.start_at.next_ist_late_night_start().as_secs() < self.end_at.as_secs()
    }

    /// Returns `true` if this sesh's time range overlaps `[start, end)`.
    #[must_use]
    pub const fn overlaps(&self, start: Timestamp, end: Timestamp) -> bool {
        self.start_at.as_secs() < end.as_secs() && start.as_secs() < self.end_at.as_secs()
    }

    /// Returns when the host can first check in (10 minutes before the start).
    #[must_use]
    pub const fn check_in_opens_at(&self) -> Timestamp {
        self.start_at.minus_secs(HOST_CHECKIN_REMINDER_LEAD_SECS)
    }

    /// Returns `true` if the scheduled sesh is within the check-in window
    /// (from 10 minutes before `start_at` up to 15 minutes after `start_at`).
    #[must_use]
    pub const fn can_check_in(&self, now: Timestamp) -> bool {
        if !self.is_scheduled() {
            return false;
        }
        let latest = self
            .start_at
            .as_secs()
            .saturating_add(HOST_CHECKIN_GRACE_SECS);
        now.as_secs() >= self.check_in_opens_at().as_secs() && now.as_secs() <= latest
    }

    /// Checks whether all whitespace-separated query words appear in the description (case-insensitive).
    #[must_use]
    pub fn matches_search(&self, query: &str) -> bool {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return true;
        }
        let desc_lower = self.description.as_str().to_lowercase();
        for token in trimmed.split_whitespace() {
            let needle = token.to_lowercase();
            if !desc_lower.contains(&needle) {
                return false;
            }
        }
        true
    }

    /// Computes the current minute's 3-digit [`ArrivalCode`] for each `OnTheWay` seat. No two
    /// seats share a code, since their slots differ.
    #[must_use]
    pub fn current_arrival_codes(
        &self,
        secret: &[u8; 32],
        now: Timestamp,
    ) -> Vec<(SeatId, ArrivalCode)> {
        let mut out: Vec<(SeatId, ArrivalCode)> = Vec::with_capacity(self.seats.len());
        for seat in &self.seats {
            if seat.is_on_the_way() {
                let code = ArrivalCode::for_slot(secret, self.id, seat.code_slot, now);
                out.push((seat.id, code));
            }
        }
        out
    }

    /// Looks up the current minute's [`ArrivalCode`] for a specific `OnTheWay` seat.
    #[must_use]
    pub fn arrival_code_for_seat(
        &self,
        seat_id: SeatId,
        secret: &[u8; 32],
        now: Timestamp,
    ) -> Option<ArrivalCode> {
        self.seats
            .iter()
            .find(|seat| seat.id == seat_id && seat.is_on_the_way())
            .map(|seat| ArrivalCode::for_slot(secret, self.id, seat.code_slot, now))
    }

    /// Returns the smallest code slot no current seat holds, for a seat about to be taken.
    #[must_use]
    pub fn free_code_slot(&self) -> u16 {
        let taken: BTreeSet<u16> = self.seats.iter().map(|seat| seat.code_slot).collect();
        let mut slot: u16 = 0;
        while taken.contains(&slot) {
            slot = slot.saturating_add(1);
        }
        slot
    }

    /// Gives every seat a distinct code slot, keeping each seat's slot unless an earlier
    /// seat already holds it. A board saved before slots existed reads them all as 0.
    pub fn repair_code_slots(&mut self) {
        let mut taken: BTreeSet<u16> = BTreeSet::new();
        let mut clashing: Vec<usize> = Vec::new();
        for (index, seat) in self.seats.iter().enumerate() {
            if !taken.insert(seat.code_slot) {
                clashing.push(index);
            }
        }
        for index in clashing {
            let mut slot: u16 = 0;
            while taken.contains(&slot) {
                slot = slot.saturating_add(1);
            }
            taken.insert(slot);
            if let Some(seat) = self.seats.get_mut(index) {
                seat.code_slot = slot;
            }
        }
    }

    /// Returns `true` if `code` is the seat's current code, or its previous code within
    /// [`CODE_GRACE_SECS`] of a rotation.
    #[must_use]
    pub fn accepts_code(
        &self,
        seat_id: SeatId,
        code: ArrivalCode,
        secret: &[u8; 32],
        now: Timestamp,
    ) -> bool {
        if self.arrival_code_for_seat(seat_id, secret, now) == Some(code) {
            return true;
        }
        now.secs_into_minute() < CODE_GRACE_SECS
            && self.arrival_code_for_seat(seat_id, secret, now.minus_secs(60)) == Some(code)
    }
}
