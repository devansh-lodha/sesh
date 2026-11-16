//! Ephemeral in-memory board state machine enforcing all sesh and seat invariants.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::domain::ask::Ask;
use crate::domain::code::ArrivalCode;
use crate::domain::sesh::{
    HOST_CHECKIN_GRACE_SECS, HOST_PROMPT_DEADLINE_SECS, HostPrompt, SEAT_HOLD_TIMEOUT_SECS,
    STILL_HERE_INTERVAL_SECS, Seat, SeatStatus, Sesh, SeshStatus,
};
use crate::domain::types::{
    AskId, DailyTotals, Description, EtaMinutes, FinderNote, FirstName, MAX_SCHEDULE_AHEAD_SECS,
    NOTICE_TTL_SECS, Notice, Place, SeatCapacity, SeatId, SeshId, Timestamp, UserId,
};
use crate::error::AppError;

/// Most unseen notices kept per person; the oldest is dropped first.
const MAX_NOTICES_PER_USER: usize = 10;

/// Longest duration a single sesh can be posted or rescheduled for (12 hours).
const MAX_SESH_DURATION_SECS: u64 = 43_200;

/// Clock-rounding grace for a scheduled start time (5 minutes).
const PAST_START_GRACE_SECS: u64 = 300;

/// Most seshes one person can have on the board at once, live and upcoming together: enough
/// to plan a few days ahead, too few for one person or club to fill the board.
const MAX_SESHES_PER_HOST: usize = 3;

/// Why a host cannot put a sesh on the time of the sesh they hold a seat in: nobody is booked
/// in two places at once.
const SEAT_CLASH: &str = "you have a seat in a sesh at that time";

/// Most seshes one person can say maybe to at once: room to weigh a few options, too few
/// to inflate every host's count.
pub const MAX_MAYBES_PER_PERSON: usize = 3;

/// Most asks one person can have open at once: room for a few wishes, too few to flood the
/// board.
pub const MAX_ASKS_PER_PERSON: usize = 3;

/// Feedback notes one person can send in an hour: enough for real notes, too few to flood
/// the team's sheet.
pub const MAX_FEEDBACK_PER_HOUR: usize = 5;

/// The window the feedback allowance counts over (1 hour).
const FEEDBACK_WINDOW_SECS: u64 = 3_600;

/// Start of the clock that seeds ids on a start with no saved board: 1 Nov 2026, 00:00 UTC.
const ID_CLOCK_EPOCH_SECS: u64 = 1_793_491_200;

/// The live board saved across a restart, so a deploy drops no one's sesh or seat. The
/// signing secret comes from configuration and daily totals have their own file, so
/// neither is included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BoardSnapshot {
    saved_at: Timestamp,
    version: u64,
    next_sesh_id: u64,
    next_seat_id: u64,
    seshes: Vec<Sesh>,
    notices: Vec<SavedNotices>,
    #[serde(default)]
    next_ask_id: u64,
    #[serde(default)]
    asks: Vec<Ask>,
}

impl BoardSnapshot {
    /// When it was saved; the loader discards old snapshots.
    #[must_use]
    pub const fn saved_at(&self) -> Timestamp {
        self.saved_at
    }

    /// Live-update version, so open pages keep counting from where they were.
    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }

    /// Returns `true` when there is nothing worth saving.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.seshes.is_empty() && self.notices.is_empty() && self.asks.is_empty()
    }

    /// Returns how many seshes the snapshot holds.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.seshes.len()
    }
}

/// One person's unseen notices. A list rather than a map, because JSON keys must be strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SavedNotices {
    user_id: UserId,
    notices: Vec<Notice>,
}

/// Validated input for posting a new sesh.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PostSeshInput {
    /// Host's opaque user identifier.
    pub host_id: UserId,
    /// Host's first name.
    pub host_first_name: FirstName,
    /// One-line description (up to 100 chars).
    pub description: Description,
    /// Campus spot description.
    pub place: Place,
    /// Optional note on how to find the host (up to 60 chars).
    pub finder_note: Option<FinderNote>,
    /// Start timestamp (`None` means start immediately at `now`).
    pub start_at: Option<Timestamp>,
    /// End timestamp.
    pub end_at: Timestamp,
    /// Seats offered to people other than the host, from 1 to 20.
    pub capacity: SeatCapacity,
    /// The ask this sesh answers, if it was posted from Host this.
    pub from_ask: Option<AskId>,
}

impl PostSeshInput {
    /// Marks the sesh as answering `ask`: once posted, everyone who wanted it is told and
    /// the ask leaves the board.
    #[must_use]
    pub fn answering(self, ask: AskId) -> Self {
        Self {
            from_ask: Some(ask),
            ..self
        }
    }

    /// Constructs a new `PostSeshInput`.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "groups all validated fields of the single-screen post form"
    )]
    pub const fn new(
        host_id: UserId,
        host_first_name: FirstName,
        description: Description,
        place: Place,
        finder_note: Option<FinderNote>,
        start_at: Option<Timestamp>,
        end_at: Timestamp,
        capacity: SeatCapacity,
    ) -> Self {
        Self {
            host_id,
            host_first_name,
            description,
            place,
            finder_note,
            start_at,
            end_at,
            capacity,
            from_ask: None,
        }
    }
}

/// Summary of state changes produced by a board mutation or timer tick.
///
/// `scope` tells live pages whether they need to refresh: a page about one sesh refreshes
/// only for changes to that sesh or for board-wide changes (`scope == None`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BoardMutation {
    /// Whether any sesh, seat, or notice changed.
    pub changed: bool,
    /// The single sesh that changed, or `None` when several did.
    pub scope: Option<SeshId>,
    /// Whether anonymous daily totals were updated and should be persisted.
    pub totals_updated: bool,
}

impl BoardMutation {
    /// A change confined to one sesh.
    #[must_use]
    pub const fn sesh(id: SeshId) -> Self {
        Self {
            changed: true,
            scope: Some(id),
            totals_updated: false,
        }
    }

    /// A change that may touch the whole board, such as an ask.
    #[must_use]
    pub const fn board() -> Self {
        Self {
            changed: true,
            scope: None,
            totals_updated: false,
        }
    }

    /// Marks that anonymous daily totals changed and need saving.
    #[must_use]
    pub const fn with_totals(self) -> Self {
        Self {
            totals_updated: true,
            ..self
        }
    }

    /// Combines two mutations; changes to different seshes widen the scope to the whole board.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        let scope = match (self.changed, other.changed) {
            (true, true) if self.scope == other.scope => self.scope,
            (true, false) => self.scope,
            (false, true) => other.scope,
            _ => None,
        };
        Self {
            changed: self.changed || other.changed,
            scope,
            totals_updated: self.totals_updated || other.totals_updated,
        }
    }
}

/// Ephemeral in-memory state holding active seshes, seats, notices, and anonymous daily totals.
#[derive(Debug, Clone)]
pub struct BoardState {
    hmac_secret: [u8; 32],
    next_sesh_id: u64,
    next_seat_id: u64,
    next_ask_id: u64,
    seshes: BTreeMap<SeshId, Sesh>,
    asks: BTreeMap<AskId, Ask>,
    notices: BTreeMap<UserId, Vec<Notice>>,
    daily_totals: BTreeMap<String, DailyTotals>,
    /// When each person sent feedback in the last hour, for the hourly allowance. Only the
    /// times, never the notes; not saved across a restart.
    feedback_sent: BTreeMap<UserId, Vec<Timestamp>>,
}

impl BoardState {
    /// Creates an empty board state with the given server HMAC secret.
    #[must_use]
    pub const fn new(hmac_secret: [u8; 32]) -> Self {
        Self::with_daily_totals(hmac_secret, BTreeMap::new())
    }

    /// Creates a board state pre-populated with previously saved anonymous daily totals.
    #[must_use]
    pub const fn with_daily_totals(
        hmac_secret: [u8; 32],
        daily_totals: BTreeMap<String, DailyTotals>,
    ) -> Self {
        Self {
            hmac_secret,
            next_sesh_id: 1,
            next_seat_id: 1,
            next_ask_id: 1,
            seshes: BTreeMap::new(),
            asks: BTreeMap::new(),
            notices: BTreeMap::new(),
            daily_totals,
            feedback_sent: BTreeMap::new(),
        }
    }

    /// Moves the next ids past every id an earlier run could have given out, for a start
    /// with no saved board. Ids then follow the clock in seconds, which no run outpaces, so
    /// an old link, such as one in a calendar entry, never opens someone else's sesh.
    pub fn start_ids_from_clock(&mut self, now: Timestamp) {
        let floor = now.as_secs().saturating_sub(ID_CLOCK_EPOCH_SECS).max(1);
        self.next_sesh_id = self.next_sesh_id.max(floor);
        self.next_seat_id = self.next_seat_id.max(floor);
        self.next_ask_id = self.next_ask_id.max(floor);
    }

    /// Refuses a note beyond the hourly feedback allowance.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Conflict`] once `user_id` has sent
    /// [`MAX_FEEDBACK_PER_HOUR`] notes in the last hour.
    pub fn check_feedback_allowance(
        &self,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let cutoff = now.minus_secs(FEEDBACK_WINDOW_SECS);
        let recent = self
            .feedback_sent
            .get(&user_id)
            .map_or(0, |sent| sent.iter().filter(|at| **at > cutoff).count());
        if recent >= MAX_FEEDBACK_PER_HOUR {
            return Err(AppError::Conflict(format!(
                "you can send {MAX_FEEDBACK_PER_HOUR} notes an hour, so try again a little later"
            )));
        }
        Ok(())
    }

    /// Counts a sent note toward `user_id`'s hourly allowance.
    pub fn record_feedback(&mut self, user_id: UserId, now: Timestamp) {
        self.feedback_sent.entry(user_id).or_default().push(now);
    }

    /// Returns the server HMAC secret used for arrival codes and opaque IDs.
    #[must_use]
    pub const fn hmac_secret(&self) -> &[u8; 32] {
        &self.hmac_secret
    }

    /// Returns an immutable reference to the anonymous daily totals map (`YYYY-MM-DD` -> totals).
    #[must_use]
    pub const fn daily_totals(&self) -> &BTreeMap<String, DailyTotals> {
        &self.daily_totals
    }

    /// Captures the live board, tagged with the live-update `version`, for a restart.
    #[must_use]
    pub fn to_snapshot(&self, version: u64, now: Timestamp) -> BoardSnapshot {
        let mut notices = Vec::with_capacity(self.notices.len());
        for (&user_id, list) in &self.notices {
            notices.push(SavedNotices {
                user_id,
                notices: list.clone(),
            });
        }
        BoardSnapshot {
            saved_at: now,
            version,
            next_sesh_id: self.next_sesh_id,
            next_seat_id: self.next_seat_id,
            seshes: self.seshes.values().cloned().collect(),
            notices,
            next_ask_id: self.next_ask_id,
            asks: self.asks.values().cloned().collect(),
        }
    }

    /// Replaces the live board with a saved one, keeping this board's secret and totals.
    /// Ids keep counting past every saved id, so nothing is ever reused. Whatever ended
    /// while the server was down ends on the next tick, with the usual notices.
    pub fn restore(&mut self, snapshot: BoardSnapshot) {
        let mut next_sesh_id = snapshot.next_sesh_id.max(1);
        let mut next_seat_id = snapshot.next_seat_id.max(1);
        let mut seshes = BTreeMap::new();
        for mut sesh in snapshot.seshes {
            next_sesh_id = next_sesh_id.max(sesh.id.get().saturating_add(1));
            for seat in &sesh.seats {
                next_seat_id = next_seat_id.max(seat.id.get().saturating_add(1));
            }
            sesh.repair_code_slots();
            seshes.insert(sesh.id, sesh);
        }
        let mut next_ask_id = snapshot.next_ask_id.max(1);
        let mut asks = BTreeMap::new();
        for ask in snapshot.asks {
            next_ask_id = next_ask_id.max(ask.id.get().saturating_add(1));
            asks.insert(ask.id, ask);
        }
        let mut notices = BTreeMap::new();
        for saved in snapshot.notices {
            if !saved.notices.is_empty() {
                notices.insert(saved.user_id, saved.notices);
            }
        }
        self.next_sesh_id = next_sesh_id;
        self.next_seat_id = next_seat_id;
        self.next_ask_id = next_ask_id;
        self.seshes = seshes;
        self.asks = asks;
        self.notices = notices;
    }

    /// Returns a specific active sesh by ID, if it exists.
    #[must_use]
    pub fn get_sesh(&self, id: SeshId) -> Option<&Sesh> {
        self.seshes.get(&id)
    }

    /// Returns every sesh `user_id` hosts (live or scheduled), earliest start first.
    #[must_use]
    pub fn seshes_hosted_by(&self, user_id: UserId) -> Vec<&Sesh> {
        let mut hosted: Vec<&Sesh> = Vec::new();
        for sesh in self.seshes.values() {
            if sesh.host_id == user_id {
                hosted.push(sesh);
            }
        }
        hosted.sort_by_key(|s| (s.start_at, s.id));
        hosted
    }

    /// Returns the live sesh `user_id` is hosting right now, if any.
    #[must_use]
    pub fn live_sesh_hosted_by(&self, user_id: UserId) -> Option<&Sesh> {
        self.seshes
            .values()
            .find(|s| s.host_id == user_id && s.is_live())
    }

    /// Whether `user_id` holds a seat in an upcoming sesh that overlaps `[start_at, end_at)`, so
    /// a sesh they host at that time would book them in two places at once. A seat in a live
    /// sesh never counts: its holder is there now, and going live with their own sesh gives it
    /// up.
    fn seat_overlaps(&self, user_id: UserId, start_at: Timestamp, end_at: Timestamp) -> bool {
        self.seat_held_by(user_id)
            .is_some_and(|(sesh, _seat)| sesh.is_scheduled() && sesh.overlaps(start_at, end_at))
    }

    /// Whether `user_id` hosts a sesh that overlaps `[start_at, end_at)`.
    fn hosts_during(&self, user_id: UserId, start_at: Timestamp, end_at: Timestamp) -> bool {
        self.seshes
            .values()
            .any(|s| s.host_id == user_id && s.overlaps(start_at, end_at))
    }

    /// Gives up the seats in upcoming `sesh_id` whose holders host another sesh at its new
    /// time, after its host moved or stretched it, and tells each holder why.
    ///
    /// The host's change always stands: a guest never blocks it. A live sesh frees nobody,
    /// since a seat there is for now and its holder leaves in time for their own.
    fn release_seats_clashing_with_hosting(
        &mut self,
        sesh_id: SeshId,
        now: Timestamp,
    ) -> BoardMutation {
        let Some(sesh) = self.seshes.get(&sesh_id) else {
            return BoardMutation::default();
        };
        if !sesh.is_scheduled() {
            return BoardMutation::default();
        }
        let (start_at, end_at) = (sesh.start_at, sesh.end_at);
        let mut clashing: Vec<UserId> = Vec::new();
        for seat in &sesh.seats {
            if self.hosts_during(seat.user_id, start_at, end_at) {
                clashing.push(seat.user_id);
            }
        }
        if clashing.is_empty() {
            return BoardMutation::default();
        }
        let title = sesh.description.to_string();
        if let Some(target) = self.seshes.get_mut(&sesh_id) {
            target
                .seats
                .retain(|seat| !clashing.contains(&seat.user_id));
        }
        for holder in clashing {
            self.push_notice(
                holder,
                now,
                title.clone(),
                String::from(
                    "Its new time overlaps a sesh you host, so your seat there was freed.",
                ),
                Some(sesh_id),
            );
        }
        BoardMutation::sesh(sesh_id)
    }

    /// Returns the active sesh and seat currently held by `user_id`, if any.
    #[must_use]
    pub fn seat_held_by(&self, user_id: UserId) -> Option<(&Sesh, &Seat)> {
        for sesh in self.seshes.values() {
            if let Some(seat) = sesh.seats.iter().find(|seat| seat.user_id == user_id) {
                return Some((sesh, seat));
            }
        }
        None
    }

    /// Returns live seshes (oldest start first) and upcoming seshes (soonest start first),
    /// optionally filtered by whitespace-separated search words in the description.
    #[must_use]
    pub fn list_board<'a>(&'a self, search_query: &str) -> (Vec<&'a Sesh>, Vec<&'a Sesh>) {
        let mut live: Vec<&'a Sesh> = Vec::new();
        let mut upcoming: Vec<&'a Sesh> = Vec::new();

        for sesh in self.seshes.values() {
            if !sesh.matches_search(search_query) {
                continue;
            }
            match sesh.status {
                SeshStatus::Live { .. } => live.push(sesh),
                SeshStatus::Scheduled { .. } => upcoming.push(sesh),
            }
        }

        live.sort_by_key(|s| (s.start_at, s.id));
        upcoming.sort_by_key(|s| (s.start_at, s.id));
        (live, upcoming)
    }

    /// Returns an open ask by ID, if it exists.
    #[must_use]
    pub fn get_ask(&self, id: AskId) -> Option<&Ask> {
        self.asks.get(&id)
    }

    /// Returns open asks, newest first, optionally filtered by words in their line.
    #[must_use]
    pub fn list_asks(&self, search_query: &str) -> Vec<&Ask> {
        let mut asks: Vec<&Ask> = self
            .asks
            .values()
            .filter(|ask| ask.matches_search(search_query))
            .collect();
        asks.sort_by_key(|ask| std::cmp::Reverse((ask.asked_at, ask.id)));
        asks
    }

    /// Asks for a sesh on `text`. The ask carries no time, place, or name.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Conflict`] if `asker` already has [`MAX_ASKS_PER_PERSON`] open
    /// asks.
    pub fn post_ask(
        &mut self,
        asker: UserId,
        text: Description,
        now: Timestamp,
    ) -> Result<(AskId, BoardMutation), AppError> {
        let _ = self.tick(now);

        let open = self.asks.values().filter(|ask| ask.asker == asker);
        if open.count() >= MAX_ASKS_PER_PERSON {
            return Err(AppError::Conflict(format!(
                "you can have up to {MAX_ASKS_PER_PERSON} asks open at once"
            )));
        }
        let id = AskId::new(self.next_ask_id);
        self.next_ask_id = self.next_ask_id.saturating_add(1);
        let ask = Ask {
            id,
            asker,
            text,
            asked_at: now,
            joiners: BTreeSet::new(),
        };
        drop(self.asks.insert(id, ask));
        let entry = self.daily_totals.entry(now.format_ist_date()).or_default();
        entry.asks_posted = entry.asks_posted.saturating_add(1);

        Ok((id, BoardMutation::board().with_totals()))
    }

    /// Adds `user_id` to the people who would join an ask, or takes them back off. The
    /// asker always counts, so their tap changes nothing.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the ask was hosted, removed, or has expired.
    pub fn toggle_would_join(
        &mut self,
        ask_id: AskId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let ask = self.asks.get_mut(&ask_id).ok_or_else(ask_not_found)?;
        if ask.asker == user_id {
            return Ok(BoardMutation::default());
        }
        if !ask.joiners.remove(&user_id) {
            ask.joiners.insert(user_id);
        }
        Ok(BoardMutation::board())
    }

    /// Removes an ask; only the person who asked can.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the ask is gone or the caller did not ask it.
    pub fn remove_ask(
        &mut self,
        ask_id: AskId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let ask = self.asks.get(&ask_id).ok_or_else(ask_not_found)?;
        if ask.asker != user_id {
            return Err(AppError::Forbidden);
        }
        drop(self.asks.remove(&ask_id));
        Ok(BoardMutation::board())
    }

    /// Returns the unseen notices for `user_id`, oldest first, without consuming them.
    #[must_use]
    pub fn notices_for(&self, user_id: UserId) -> &[Notice] {
        self.notices.get(&user_id).map_or(&[], Vec::as_slice)
    }

    /// Removes and returns the unseen notices for `user_id`, so each notice is shown once.
    pub fn take_notices(&mut self, user_id: UserId) -> Vec<Notice> {
        self.notices.remove(&user_id).unwrap_or_default()
    }

    /// Queues a one-time notice for `user_id`, such as the reason an action could not finish.
    pub fn push_flash(&mut self, user_id: UserId, now: Timestamp, title: &str, body: &str) {
        self.push_notice(user_id, now, title.to_owned(), body.to_owned(), None);
    }

    /// Seeds temporary IITGN demo seshes (2 live, 1 upcoming) for local interactive testing.
    pub fn seed_demo_seshes(&mut self, now: Timestamp) {
        struct DemoSeed<'a> {
            email: &'a str,
            name: &'a str,
            desc: &'a str,
            place: &'a str,
            finder: Option<&'a str>,
            start_at: Option<Timestamp>,
            end_at: Timestamp,
            cap: u8,
        }

        let demos = [
            DemoSeed {
                email: "demo.aarav@iitgn.ac.in",
                name: "Aarav",
                desc: "Reading CS437 distributed systems paper",
                place: "Library, 2nd floor",
                finder: Some("window table, grey hoodie"),
                start_at: None,
                end_at: now.plus_mins(90),
                cap: 3,
            },
            DemoSeed {
                email: "demo.priya@iitgn.ac.in",
                name: "Priya",
                desc: "Filter coffee and problem solving",
                place: "Jal Mandap steps",
                finder: Some("left steps with laptop"),
                start_at: None,
                end_at: now.plus_mins(75),
                cap: 4,
            },
            DemoSeed {
                email: "demo.rohan@iitgn.ac.in",
                name: "Rohan",
                desc: "Linear algebra practice set",
                place: "AB 7/103",
                finder: Some("second row"),
                start_at: Some(now.plus_mins(25)),
                end_at: now.plus_mins(110),
                cap: 5,
            },
        ];

        for item in demos {
            let host_id = UserId::from_verified_subject(item.email, &self.hmac_secret);
            let Ok(first_name) = FirstName::try_new(item.name) else {
                continue;
            };
            let Ok(description) = Description::try_new(item.desc) else {
                continue;
            };
            let Ok(place_val) = Place::try_new(item.place) else {
                continue;
            };
            let Ok(finder_note) = FinderNote::parse_optional(item.finder) else {
                continue;
            };
            let Ok(capacity) = SeatCapacity::try_new(item.cap) else {
                continue;
            };
            let input = PostSeshInput::new(
                host_id,
                first_name,
                description,
                place_val,
                finder_note,
                item.start_at,
                item.end_at,
                capacity,
            );
            drop(self.post_sesh(input, now));
        }
    }

    /// Posts a new sesh, live now or scheduled up to 7 days ahead.
    ///
    /// A host may have up to 3 seshes on the board as long as their times never overlap.
    /// Going live now releases any seat the host holds elsewhere, since they are at their
    /// own table.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if the times are invalid, or [`AppError::Conflict`]
    /// if the host already has 3 seshes on the board or the new one overlaps another.
    pub fn post_sesh(
        &mut self,
        input: PostSeshInput,
        now: Timestamp,
    ) -> Result<(SeshId, BoardMutation), AppError> {
        let _ = self.tick(now);

        let (start_at, status) = start_and_status(input.start_at, now)?;

        if input.end_at <= start_at {
            return Err(AppError::Validation(String::from(
                "end time must be after the start time",
            )));
        }
        if input.end_at.secs_since(start_at) > MAX_SESH_DURATION_SECS {
            return Err(AppError::Validation(String::from(
                "a sesh can last up to 12 hours (make sure end time is after start time)",
            )));
        }
        let host_id = input.host_id;
        let hosted = self.seshes.values().filter(|s| s.host_id == host_id);
        if hosted.count() >= MAX_SESHES_PER_HOST {
            return Err(AppError::Conflict(format!(
                "you already have {MAX_SESHES_PER_HOST} seshes on the board, which is the most one person can host at once, so end or cancel one before posting another"
            )));
        }
        if self
            .seshes
            .values()
            .any(|s| s.host_id == host_id && s.overlaps(start_at, input.end_at))
        {
            return Err(AppError::Conflict(String::from(
                "you already host a sesh at that time",
            )));
        }

        let goes_live = matches!(status, SeshStatus::Live { .. });
        if !goes_live && self.seat_overlaps(host_id, start_at, input.end_at) {
            return Err(AppError::Conflict(String::from(SEAT_CLASH)));
        }
        let mutation = if goes_live {
            self.release_seat_of(host_id)
        } else {
            BoardMutation::default()
        };

        let id = SeshId::new(self.next_sesh_id);
        self.next_sesh_id = self.next_sesh_id.saturating_add(1);
        let sesh = Sesh {
            id,
            host_id,
            host_first_name: input.host_first_name,
            description: input.description,
            place: input.place,
            finder_note: input.finder_note,
            start_at,
            end_at: input.end_at,
            capacity: input.capacity,
            status,
            seats: Vec::with_capacity(input.capacity.as_usize()),
            removed: BTreeSet::new(),
            wrong_codes: BTreeMap::new(),
            pending_prompt: None,
            maybes: BTreeMap::new(),
        };
        drop(self.seshes.insert(id, sesh));

        let mut posted = BoardMutation::sesh(id);
        if goes_live {
            self.increment_sesh_total(now);
            posted = posted.with_totals();
        }
        if let Some(ask_id) = input.from_ask
            && self.answer_ask(ask_id, id, host_id, now)
        {
            posted = posted.merge(BoardMutation::board()).with_totals();
        }
        Ok((id, mutation.merge(posted)))
    }

    /// Host checks in ("I'm here") for a scheduled sesh, confirming or updating the place
    /// and making the sesh live. Any seat the host holds is released.
    ///
    /// Checking in early starts the sesh at check-in, so it must not overlap another sesh
    /// the host runs from that moment, such as one that has not ended yet.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist, the caller is not the host, the
    /// check-in window (10 minutes before the start) has not opened yet, or going live now
    /// would overlap another sesh the host runs.
    pub fn check_in_sesh(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        updated_place: Place,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        if sesh.is_live() {
            return Ok(BoardMutation::default());
        }
        if !sesh.can_check_in(now) {
            return Err(AppError::Conflict(format!(
                "check-in opens at {}",
                sesh.check_in_opens_at().format_ist_time()
            )));
        }
        let start_at = sesh.start_at.min(now);
        let end_at = if sesh.end_at <= now {
            now.plus_mins(60)
        } else {
            sesh.end_at
        };
        if let Some(other) = self
            .seshes
            .values()
            .find(|s| s.id != sesh_id && s.host_id == host_id && s.overlaps(start_at, end_at))
        {
            return Err(AppError::Conflict(format!(
                "you host another sesh until {}, so check in after it ends or end it first",
                other.end_at.format_ist_time()
            )));
        }

        let released = self.release_seat_of(host_id);
        let going_live = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        going_live.place = updated_place;
        going_live.status = SeshStatus::Live {
            live_since: now,
            last_still_here_ack: now,
        };
        going_live.start_at = start_at;
        going_live.end_at = end_at;
        let fresh_hold = now.plus_secs(SEAT_HOLD_TIMEOUT_SECS);
        let mut saved_seats: Vec<UserId> = Vec::new();
        for seat in &mut going_live.seats {
            if let SeatStatus::OnTheWay { eta, .. } = seat.status {
                seat.status = SeatStatus::OnTheWay {
                    eta,
                    hold_expires_at: fresh_hold,
                };
                saved_seats.push(seat.user_id);
            }
        }
        let title = going_live.description.to_string();
        let body = format!(
            "Now live at {}. Head over within 15 minutes.",
            going_live.place
        );
        for guest_id in saved_seats {
            self.push_notice(guest_id, now, title.clone(), body.clone(), Some(sesh_id));
        }
        self.increment_sesh_total(now);

        Ok(released.merge(BoardMutation::sesh(sesh_id).with_totals()))
    }

    /// Joins a live or scheduled sesh, holding a seat (for 15 minutes on a live sesh, or
    /// until 15 minutes after the start time on a scheduled sesh).
    ///
    /// Joining is an atomic switch: a seat held in another sesh is released only once every
    /// check for the new sesh has passed, so a failed join never costs the old seat.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh is missing, full, the user's own, the user was
    /// removed from it, or the user is hosting a live sesh.
    pub fn join_sesh(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        first_name: FirstName,
        eta: EtaMinutes,
        now: Timestamp,
    ) -> Result<(SeatId, BoardMutation), AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if let Some(seat) = sesh.seats.iter().find(|s| s.user_id == user_id) {
            return Ok((seat.id, BoardMutation::default()));
        }
        if sesh.host_id == user_id {
            return Err(AppError::Conflict(String::from("this is your own sesh")));
        }
        if sesh.removed.contains(&user_id) {
            return Err(AppError::Conflict(String::from(
                "the host removed you from this sesh",
            )));
        }
        if sesh.is_full() {
            return Err(AppError::Conflict(String::from("this sesh is full")));
        }
        if sesh.seats_free_now() == 0 {
            return Err(AppError::Conflict(String::from(
                "the rest of the seats open when the host checks in",
            )));
        }
        if self.live_sesh_hosted_by(user_id).is_some() {
            return Err(AppError::Conflict(String::from(
                "you cannot join a sesh while your own sesh is live",
            )));
        }
        // A seat in an upcoming sesh is a promise to be there; a live one is for now, and its
        // holder leaves in time for their own.
        if sesh.is_scheduled() && self.hosts_during(user_id, sesh.start_at, sesh.end_at) {
            return Err(AppError::Conflict(String::from(
                "you host a sesh at that time",
            )));
        }

        let hold_expires_at = if sesh.is_live() {
            now.plus_secs(SEAT_HOLD_TIMEOUT_SECS)
        } else {
            sesh.start_at.plus_secs(SEAT_HOLD_TIMEOUT_SECS)
        };

        let released = self.release_seat_of(user_id);
        let seat_id = SeatId::new(self.next_seat_id);
        self.next_seat_id = self.next_seat_id.saturating_add(1);
        let target = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        let seat = Seat {
            id: seat_id,
            user_id,
            first_name,
            joined_at: now,
            status: SeatStatus::OnTheWay {
                eta,
                hold_expires_at,
            },
            code_slot: target.free_code_slot(),
        };
        target.seats.push(seat);
        // The seat replaces the maybe; counting both would tell the host one person twice.
        let _ = target.maybes.remove(&user_id);
        self.increment_seat_total(now);

        Ok((
            seat_id,
            released.merge(BoardMutation::sesh(sesh_id).with_totals()),
        ))
    }

    /// Says maybe to a sesh. A maybe holds no seat; it only adds one to
    /// the count the host sees, and runs out on its own (see [`Sesh::maybe_ends_at`]).
    ///
    /// Maybes are refused wherever a seat could not be taken (the person's own sesh, a full
    /// one, or one they were removed from), so the count only holds people who could come.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh is missing, is the person's own,
    /// is full, they were removed from it, they already hold a seat in it, or they already
    /// have [`MAX_MAYBES_PER_PERSON`] maybes elsewhere.
    pub fn say_maybe(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.maybe_of(user_id, now).is_some() {
            return Ok(BoardMutation::default());
        }
        if sesh.host_id == user_id {
            return Err(AppError::Conflict(String::from("this is your own sesh")));
        }
        if sesh.removed.contains(&user_id) {
            return Err(AppError::Conflict(String::from(
                "the host removed you from this sesh",
            )));
        }
        if sesh.seats.iter().any(|s| s.user_id == user_id) {
            return Err(AppError::Conflict(String::from(
                "you already hold a seat in this sesh",
            )));
        }
        if sesh.is_full() {
            return Err(AppError::Conflict(String::from("this sesh is full")));
        }
        if sesh.is_scheduled() && self.hosts_during(user_id, sesh.start_at, sesh.end_at) {
            return Err(AppError::Conflict(String::from(
                "you host a sesh at that time",
            )));
        }
        let elsewhere = self
            .seshes
            .values()
            .filter(|s| s.maybe_of(user_id, now).is_some());
        if elsewhere.count() >= MAX_MAYBES_PER_PERSON {
            return Err(AppError::Conflict(format!(
                "you can say maybe to up to {MAX_MAYBES_PER_PERSON} seshes at once"
            )));
        }

        let target = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        let _ = target.maybes.insert(user_id, now);
        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Withdraws `user_id`'s maybe on a sesh ("Not anymore"). Withdrawing a maybe that has
    /// already run out, or was never said, changes nothing.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NotFound`] if the sesh has ended.
    pub fn withdraw_maybe(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.maybes.remove(&user_id).is_some() {
            Ok(BoardMutation::sesh(sesh_id))
        } else {
            Ok(BoardMutation::default())
        }
    }

    /// Confirms arrival when a joiner enters their rotating 3-digit code.
    ///
    /// The previous minute's code is accepted for a few seconds after a rotation. Each seat
    /// gets five wrong entries; after that, only the host's Arrived tap can confirm it.
    /// Arrival only counts once the host has checked in, since until then nobody knows
    /// where the sesh really is.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh is not live yet, the seat is not found, code entry
    /// is locked, or the code is wrong or expired.
    pub fn confirm_arrival_by_code(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        entered_code: ArrivalCode,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let secret = self.hmac_secret;
        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if !sesh.is_live() {
            return Err(AppError::Conflict(String::from(
                "you can enter your code once the host checks in",
            )));
        }
        let seat = sesh
            .seats
            .iter()
            .find(|s| s.user_id == user_id)
            .ok_or_else(|| {
                AppError::NotFound(String::from("your seat hold has expired or was released"))
            })?;
        if seat.is_arrived() {
            return Ok(BoardMutation::default());
        }
        let seat_id = seat.id;
        if sesh.code_tries_left(user_id) == 0 {
            return Err(code_locked());
        }

        if !sesh.accepts_code(seat_id, entered_code, &secret, now) {
            let used = sesh.wrong_codes.entry(user_id).or_default();
            *used = used.saturating_add(1);
            return Err(match sesh.code_tries_left(user_id) {
                0 => code_locked(),
                1 => AppError::Validation(String::from("that code did not match, 1 try left")),
                left => AppError::Validation(format!("that code did not match, {left} tries left")),
            });
        }
        let seat_mut = sesh
            .seats
            .iter_mut()
            .find(|s| s.id == seat_id)
            .ok_or_else(seat_not_found)?;
        seat_mut.status = SeatStatus::Arrived { arrived_at: now };
        self.increment_arrival_total(now);

        Ok(BoardMutation::sesh(sesh_id).with_totals())
    }

    /// Host taps "Arrived" next to a joiner on the way, once checked in.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the caller is not the host, the sesh is not live yet, or the
    /// seat does not exist.
    pub fn confirm_arrival_by_host(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        seat_id: SeatId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        if !sesh.is_live() {
            return Err(AppError::Conflict(String::from(
                "check in first, then mark people arrived",
            )));
        }
        let seat = sesh
            .seats
            .iter_mut()
            .find(|s| s.id == seat_id)
            .ok_or_else(seat_not_found)?;
        if seat.is_arrived() {
            return Ok(BoardMutation::default());
        }
        seat.status = SeatStatus::Arrived { arrived_at: now };
        self.increment_arrival_total(now);

        Ok(BoardMutation::sesh(sesh_id).with_totals())
    }

    /// Joiner on the way taps "Can't find host", giving the host 10 minutes to confirm.
    /// Before check-in there is no host at the spot to find, and a prompt left waiting
    /// would end the sesh the moment it went live.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh is not live yet or the caller does not hold an
    /// on-the-way seat in this sesh.
    pub fn report_cant_find_host(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if !sesh.is_live() {
            return Err(AppError::Conflict(String::from(
                "the host hasn't checked in yet",
            )));
        }
        let seat_id = sesh
            .seats
            .iter()
            .find(|s| s.user_id == user_id && s.is_on_the_way())
            .map(|s| s.id)
            .ok_or_else(|| {
                AppError::Conflict(String::from(
                    "only someone on the way can report not finding the host",
                ))
            })?;

        if matches!(sesh.pending_prompt, Some(HostPrompt::CantFindHost { .. })) {
            return Ok(BoardMutation::default());
        }
        // An earlier Still here? deadline keeps priority over the new 10-minute window.
        let fresh = now.plus_secs(HOST_PROMPT_DEADLINE_SECS);
        let deadline = sesh
            .pending_prompt
            .map_or(fresh, |prompt| prompt.deadline().min(fresh));
        sesh.pending_prompt = Some(HostPrompt::CantFindHost {
            deadline,
            reported_by: seat_id,
        });

        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Host answers "Still here?" or confirms presence after "Can't find host".
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist or the caller is not the host.
    pub fn confirm_host_present(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        let prev_prompt = sesh.pending_prompt.take();
        if let SeshStatus::Live { live_since, .. } = sesh.status {
            sesh.status = SeshStatus::Live {
                live_since,
                last_still_here_ack: now,
            };
        }

        let reporter = match prev_prompt {
            Some(HostPrompt::CantFindHost { reported_by, .. }) => sesh
                .seats
                .iter()
                .find(|s| s.id == reported_by)
                .map(|s| s.user_id),
            Some(HostPrompt::StillHere { .. }) | None => None,
        };
        if let Some(reporter_id) = reporter {
            let title = sesh.description.to_string();
            let body = sesh.finder_note.as_ref().map_or_else(
                || format!("The host confirmed they are at {}.", sesh.place),
                |note| format!("The host confirmed they are at {} ({note}).", sesh.place),
            );
            self.push_notice(reporter_id, now, title, body, Some(sesh_id));
        }

        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Host updates the sesh description, place, finder note, or end time.
    /// Everyone holding a seat is told when the description, place, or end time changes.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the caller is not the host, the new end time is not in the
    /// future, or it would overlap another sesh the host runs.
    #[expect(
        clippy::too_many_arguments,
        reason = "updates all editable sesh fields atomically in one call"
    )]
    pub fn update_sesh(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        description: Description,
        place: Place,
        finder_note: Option<FinderNote>,
        end_at: Timestamp,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        if end_at <= now || end_at <= sesh.start_at {
            return Err(AppError::Validation(String::from(
                "end time must be in the future and after the start time",
            )));
        }
        let start_at = sesh.start_at;
        if self
            .seshes
            .values()
            .any(|s| s.id != sesh_id && s.host_id == host_id && s.overlaps(start_at, end_at))
        {
            return Err(AppError::Conflict(String::from(
                "that end time overlaps another sesh you host",
            )));
        }
        if end_at != sesh.end_at && self.seat_overlaps(host_id, start_at, end_at) {
            return Err(AppError::Conflict(String::from(SEAT_CLASH)));
        }

        let edited = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        let worth_telling =
            edited.place != place || edited.end_at != end_at || edited.description != description;
        edited.description = description;
        edited.place = place;
        edited.finder_note = finder_note;
        edited.end_at = end_at;

        // Holders the new time books in two places lose the seat first, so they hear about that
        // alone rather than also hearing about the update.
        let freed = self.release_seats_clashing_with_hosting(sesh_id, now);
        if worth_telling {
            let update = self.seshes.get(&sesh_id).map(|updated| {
                let recipients: Vec<UserId> = updated.seats.iter().map(|s| s.user_id).collect();
                let title = updated.description.to_string();
                let body = format!(
                    "Updated: now at {} until {}.",
                    updated.place,
                    updated.end_at.format_ist_time()
                );
                (recipients, title, body)
            });
            if let Some((recipients, title, body)) = update {
                for user in recipients {
                    self.push_notice(user, now, title.clone(), body.clone(), Some(sesh_id));
                }
            }
        }

        Ok(BoardMutation::sesh(sesh_id).merge(freed))
    }

    /// Host extends a sesh's end time by `extra_mins` minutes (up to 12 hours at a time).
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist, the caller is not the host, the
    /// extension is outside 1 to 720 minutes, or it would overlap another sesh they host.
    pub fn extend_sesh(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        extra_mins: u64,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        if extra_mins == 0 || extra_mins > 720 {
            return Err(AppError::Validation(String::from(
                "extend by up to 12 hours at a time",
            )));
        }
        let new_end = sesh.end_at.plus_mins(extra_mins);
        self.set_end_time(sesh_id, host_id, new_end, now)
    }

    /// Host moves the end time to `end_at`, earlier or later. Seat holders are told.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist, the caller is not the host, the time
    /// is not in the future and after the start, or it would overlap another sesh they host.
    pub fn set_end_time(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        end_at: Timestamp,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        let desc = sesh.description.clone();
        let place = sesh.place.clone();
        let finder = sesh.finder_note.clone();
        self.update_sesh(sesh_id, host_id, desc, place, finder, end_at, now)
    }

    /// Host updates the scheduled start and end times of an upcoming sesh.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist, the caller is not the host, the sesh
    /// is already live, the new times are invalid, or they overlap another hosted sesh.
    pub fn reschedule_sesh(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        start_at: Timestamp,
        end_at: Timestamp,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        if sesh.is_live() {
            return Err(AppError::Conflict(String::from(
                "this sesh is already live; change the end time instead",
            )));
        }
        if start_at.plus_secs(PAST_START_GRACE_SECS) < now {
            return Err(AppError::Validation(String::from(
                "start time cannot be in the past",
            )));
        }
        if start_at > now.plus_secs(MAX_SCHEDULE_AHEAD_SECS) {
            return Err(AppError::Validation(String::from(
                "start time must be within the next 7 days",
            )));
        }
        if end_at <= start_at {
            return Err(AppError::Validation(String::from(
                "end time must be after the start time",
            )));
        }
        if end_at.secs_since(start_at) > MAX_SESH_DURATION_SECS {
            return Err(AppError::Validation(String::from(
                "a sesh can last up to 12 hours (make sure end time is after start time)",
            )));
        }
        if self
            .seshes
            .values()
            .any(|s| s.id != sesh_id && s.host_id == host_id && s.overlaps(start_at, end_at))
        {
            return Err(AppError::Conflict(String::from(
                "that time overlaps another sesh you host",
            )));
        }
        if self.seat_overlaps(host_id, start_at, end_at) {
            return Err(AppError::Conflict(String::from(SEAT_CLASH)));
        }

        let edited = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        let changed = edited.start_at != start_at || edited.end_at != end_at;
        edited.start_at = start_at;
        edited.end_at = end_at;
        let hold_until = start_at.plus_secs(SEAT_HOLD_TIMEOUT_SECS);
        for seat in &mut edited.seats {
            if let SeatStatus::OnTheWay { eta, .. } = seat.status {
                seat.status = SeatStatus::OnTheWay {
                    eta,
                    hold_expires_at: hold_until,
                };
            }
        }
        let freed = self.release_seats_clashing_with_hosting(sesh_id, now);
        if changed {
            let update = self.seshes.get(&sesh_id).map(|updated| {
                let recipients: Vec<UserId> = updated.seats.iter().map(|s| s.user_id).collect();
                (recipients, updated.description.to_string())
            });
            if let Some((recipients, title)) = update {
                let body = format!(
                    "Updated: now {} to {}.",
                    start_at.format_ist_display(now),
                    end_at.format_ist_time()
                );
                for user in recipients {
                    self.push_notice(user, now, title.clone(), body.clone(), Some(sesh_id));
                }
            }
        }

        Ok(BoardMutation::sesh(sesh_id).merge(freed))
    }

    /// Updates `user_id`'s display name across all active seshes they host and any seat
    /// they currently hold.
    pub fn rename_user(&mut self, user_id: UserId, first_name: &FirstName) -> BoardMutation {
        let mut mutation = BoardMutation::default();
        for (&sesh_id, sesh) in &mut self.seshes {
            let mut touched = if sesh.host_id == user_id && &sesh.host_first_name != first_name {
                sesh.host_first_name = first_name.clone();
                true
            } else {
                false
            };
            for seat in &mut sesh.seats {
                if seat.user_id == user_id && &seat.first_name != first_name {
                    seat.first_name = first_name.clone();
                    touched = true;
                }
            }
            if touched {
                mutation = mutation.merge(BoardMutation::sesh(sesh_id));
            }
        }
        mutation
    }

    /// Host removes a seat holder without giving a reason. The removed person cannot rejoin
    /// this sesh, but still sees it on the board like everyone else.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh or seat does not exist or the caller is not the host.
    pub fn remove_seat_holder(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        seat_id: SeatId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        let idx = sesh
            .seats
            .iter()
            .position(|s| s.id == seat_id)
            .ok_or_else(seat_not_found)?;
        let removed = sesh.seats.remove(idx);
        sesh.removed.insert(removed.user_id);
        let title = sesh.description.to_string();

        self.push_notice(
            removed.user_id,
            now,
            title,
            String::from("Your seat was released."),
            None,
        );

        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Participant leaves a sesh (or cancels "On my way"), freeing and deleting their seat.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the participant does not hold a seat in this sesh.
    pub fn leave_sesh(
        &mut self,
        sesh_id: SeshId,
        user_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get_mut(&sesh_id).ok_or_else(sesh_not_found)?;
        let idx = sesh
            .seats
            .iter()
            .position(|s| s.user_id == user_id)
            .ok_or_else(|| {
                AppError::NotFound(String::from("you do not hold a seat in this sesh"))
            })?;
        drop(sesh.seats.remove(idx));

        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Host ends a live sesh early or cancels a scheduled one, telling everyone holding a
    /// seat, and deleting the sesh.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the sesh does not exist or the caller is not the host.
    pub fn end_sesh_early(
        &mut self,
        sesh_id: SeshId,
        host_id: UserId,
        now: Timestamp,
    ) -> Result<BoardMutation, AppError> {
        let _ = self.tick(now);

        let sesh = self.seshes.get(&sesh_id).ok_or_else(sesh_not_found)?;
        if sesh.host_id != host_id {
            return Err(AppError::Forbidden);
        }
        let notice = if sesh.is_live() {
            HOST_ENDED
        } else {
            HOST_CANCELLED
        };
        self.remove_sesh(sesh_id, now, notice);

        Ok(BoardMutation::sesh(sesh_id))
    }

    /// Ends all activity for `user_id`: hosted seshes, the held seat, and unseen notices.
    pub fn end_all_user_activity(&mut self, user_id: UserId, now: Timestamp) -> BoardMutation {
        let mut mutation = self.tick(now);

        let hosted: Vec<SeshId> = self
            .seshes
            .values()
            .filter(|s| s.host_id == user_id)
            .map(|s| s.id)
            .collect();
        for sesh_id in hosted {
            if let Ok(ended) = self.end_sesh_early(sesh_id, user_id, now) {
                mutation = mutation.merge(ended);
            }
        }
        mutation = mutation.merge(self.release_seat_of(user_id));
        let asks_before = self.asks.len();
        self.asks.retain(|_, ask| ask.asker != user_id);
        let mut joins_dropped = false;
        for ask in self.asks.values_mut() {
            joins_dropped |= ask.joiners.remove(&user_id);
        }
        if joins_dropped || self.asks.len() != asks_before {
            mutation = mutation.merge(BoardMutation::board());
        }
        for sesh in self.seshes.values_mut() {
            if sesh.maybes.remove(&user_id).is_some() {
                mutation = mutation.merge(BoardMutation::sesh(sesh.id));
            }
        }
        drop(self.notices.remove(&user_id));
        mutation
    }

    /// Advances all time-based lifecycle rules as of `now`.
    pub fn tick(&mut self, now: Timestamp) -> BoardMutation {
        let mut mutation = BoardMutation::default();
        let mut to_end: Vec<(SeshId, EndNotice)> = Vec::new();
        let mut pending: Vec<PendingNotice> = Vec::new();

        for (&sesh_id, sesh) in &mut self.seshes {
            if expire_maybes(sesh, now) {
                mutation = mutation.merge(BoardMutation::sesh(sesh_id));
            }
            match sesh.status {
                SeshStatus::Scheduled {
                    created_at,
                    reminder_sent,
                } => {
                    // A short sesh can end before the check-in window closes; it must not
                    // linger as "upcoming" past its own end.
                    if now > sesh.start_at.plus_secs(HOST_CHECKIN_GRACE_SECS) || now >= sesh.end_at
                    {
                        to_end.push((sesh_id, HOST_MISSED_CHECK_IN));
                    } else if !reminder_sent && now >= sesh.check_in_opens_at() {
                        // Opening check-in changes what the host's screens show.
                        sesh.status = SeshStatus::Scheduled {
                            created_at,
                            reminder_sent: true,
                        };
                        mutation = mutation.merge(BoardMutation::sesh(sesh_id));
                    }
                }
                SeshStatus::Live {
                    last_still_here_ack,
                    ..
                } => {
                    let live =
                        tick_live_sesh(sesh, last_still_here_ack, now, &mut to_end, &mut pending);
                    mutation = mutation.merge(live);
                }
            }
        }

        for (sesh_id, notice) in to_end {
            self.remove_sesh(sesh_id, now, notice);
            mutation = mutation.merge(BoardMutation::sesh(sesh_id));
        }
        for notice in pending {
            self.push_notice(
                notice.user_id,
                now,
                notice.title,
                notice.body,
                notice.sesh_id,
            );
        }

        let asks_before = self.asks.len();
        self.asks.retain(|_, ask| now < ask.expires_at());
        if self.asks.len() != asks_before {
            mutation = mutation.merge(BoardMutation::board());
        }

        let cutoff = now.minus_secs(NOTICE_TTL_SECS);
        self.notices.retain(|_, list| {
            list.retain(|n| n.until.map_or(n.created_at > cutoff, |until| now < until));
            !list.is_empty()
        });
        let feedback_cutoff = now.minus_secs(FEEDBACK_WINDOW_SECS);
        self.feedback_sent.retain(|_, sent| {
            sent.retain(|at| *at > feedback_cutoff);
            !sent.is_empty()
        });

        mutation
    }

    /// Deletes a sesh and everything linked to it, then tells its host and seat holders why
    /// with a notice that carries no link.
    fn remove_sesh(&mut self, sesh_id: SeshId, now: Timestamp, notice: EndNotice) {
        let Some(removed) = self.seshes.remove(&sesh_id) else {
            return;
        };
        for list in self.notices.values_mut() {
            list.retain(|n| n.sesh_id != Some(sesh_id));
        }
        self.notices.retain(|_, list| !list.is_empty());

        let title = removed.description.to_string();
        let mut guests: BTreeSet<UserId> = BTreeSet::new();
        for seat in &removed.seats {
            guests.insert(seat.user_id);
        }
        for user_id in guests {
            self.push_notice(user_id, now, title.clone(), notice.guests.to_owned(), None);
        }
        if let Some(body) = notice.maybes {
            for (&user_id, &said_at) in &removed.maybes {
                if now < removed.maybe_ends_at(said_at) {
                    self.push_notice(user_id, now, title.clone(), body.to_owned(), None);
                }
            }
        }
        if let Some(body) = notice.host {
            self.push_notice(removed.host_id, now, title, body.to_owned(), None);
        }
    }

    /// Releases the seat `user_id` holds anywhere, if any.
    fn release_seat_of(&mut self, user_id: UserId) -> BoardMutation {
        for sesh in self.seshes.values_mut() {
            if let Some(idx) = sesh.seats.iter().position(|s| s.user_id == user_id) {
                drop(sesh.seats.remove(idx));
                return BoardMutation::sesh(sesh.id);
            }
        }
        BoardMutation::default()
    }

    fn push_notice(
        &mut self,
        user_id: UserId,
        now: Timestamp,
        title: String,
        body: String,
        sesh_id: Option<SeshId>,
    ) {
        self.push_notice_until(user_id, now, title, body, sesh_id, None);
    }

    /// Queues a notice that lasts until `until` instead of the usual hour.
    fn push_notice_until(
        &mut self,
        user_id: UserId,
        now: Timestamp,
        title: String,
        body: String,
        sesh_id: Option<SeshId>,
        until: Option<Timestamp>,
    ) {
        // A link to a sesh that no longer exists would be a dead end.
        let sesh_id = sesh_id.filter(|id| self.seshes.contains_key(id));
        let list = self.notices.entry(user_id).or_default();
        if list.len() >= MAX_NOTICES_PER_USER {
            drop(list.remove(0));
        }
        list.push(Notice {
            created_at: now,
            title,
            body,
            sesh_id,
            until,
        });
    }

    /// Takes an ask off the board because `sesh_id` answers it, and tells everyone who
    /// wanted it except the new host. The notice lasts until the sesh ends, since it may not
    /// start for days. Returns `false` if the ask was already gone.
    fn answer_ask(
        &mut self,
        ask_id: AskId,
        sesh_id: SeshId,
        host_id: UserId,
        now: Timestamp,
    ) -> bool {
        let Some(ask) = self.asks.remove(&ask_id) else {
            return false;
        };
        let Some(sesh) = self.seshes.get(&sesh_id) else {
            return true;
        };
        let title = sesh.description.to_string();
        let body = if sesh.is_live() {
            format!("A sesh you asked for is on now at {}.", sesh.place)
        } else {
            format!(
                "A sesh you asked for is on {} at {}.",
                sesh.start_at.format_ist_display(now),
                sesh.place
            )
        };
        let until = Some(sesh.end_at);
        let mut wanted: Vec<UserId> = Vec::with_capacity(ask.would_join());
        wanted.push(ask.asker);
        wanted.extend(ask.joiners.iter().copied());
        for user_id in wanted {
            if user_id != host_id {
                self.push_notice_until(
                    user_id,
                    now,
                    title.clone(),
                    body.clone(),
                    Some(sesh_id),
                    until,
                );
            }
        }
        let entry = self.daily_totals.entry(now.format_ist_date()).or_default();
        entry.asks_hosted = entry.asks_hosted.saturating_add(1);
        true
    }

    fn increment_sesh_total(&mut self, now: Timestamp) {
        let entry = self.daily_totals.entry(now.format_ist_date()).or_default();
        entry.seshes = entry.seshes.saturating_add(1);
    }

    fn increment_seat_total(&mut self, now: Timestamp) {
        let entry = self.daily_totals.entry(now.format_ist_date()).or_default();
        entry.seats = entry.seats.saturating_add(1);
    }

    fn increment_arrival_total(&mut self, now: Timestamp) {
        let entry = self.daily_totals.entry(now.format_ist_date()).or_default();
        entry.arrivals = entry.arrivals.saturating_add(1);
    }
}

/// What everyone is told when a sesh ends, worded for guests and for the host.
#[derive(Debug, Clone, Copy)]
struct EndNotice {
    /// For everyone who held a seat.
    guests: &'static str,
    /// For the host, or `None` when the host ended it and needs no telling.
    host: Option<&'static str>,
    /// For everyone who said maybe, or `None` when the end was on schedule and expected.
    maybes: Option<&'static str>,
}

const ENDED_ON_TIME: EndNotice = EndNotice {
    guests: "This sesh has ended.",
    host: Some("This sesh has ended."),
    maybes: None,
};

const HOST_MISSED_CHECK_IN: EndNotice = EndNotice {
    guests: "Cancelled because the host did not check in.",
    host: Some("Cancelled because you didn't check in within 15 minutes of the start."),
    maybes: Some("Cancelled because the host did not check in."),
};

const HOST_MISSED_PROMPT: EndNotice = EndNotice {
    guests: "Ended because the host did not confirm they were there.",
    host: Some("Ended because you didn't confirm you were still there."),
    maybes: Some("Ended early because the host did not confirm they were there."),
};

const HOST_ENDED: EndNotice = EndNotice {
    guests: "The host ended this sesh early.",
    host: None,
    maybes: Some("The host ended this sesh early."),
};

const HOST_CANCELLED: EndNotice = EndNotice {
    guests: "The host cancelled this sesh.",
    host: None,
    maybes: Some("The host cancelled this sesh."),
};

/// A notice computed during a tick, delivered once the sesh map is no longer borrowed.
struct PendingNotice {
    user_id: UserId,
    title: String,
    body: String,
    sesh_id: Option<SeshId>,
}

fn tick_live_sesh(
    sesh: &mut Sesh,
    last_still_here_ack: Timestamp,
    now: Timestamp,
    to_end: &mut Vec<(SeshId, EndNotice)>,
    pending: &mut Vec<PendingNotice>,
) -> BoardMutation {
    if now >= sesh.end_at {
        to_end.push((sesh.id, ENDED_ON_TIME));
        return BoardMutation::default();
    }

    let mut mutation = BoardMutation::default();
    if let Some(prompt) = sesh.pending_prompt {
        if now >= prompt.deadline() {
            to_end.push((sesh.id, HOST_MISSED_PROMPT));
            return mutation;
        }
    } else if now >= last_still_here_ack.plus_secs(STILL_HERE_INTERVAL_SECS) {
        sesh.pending_prompt = Some(HostPrompt::StillHere {
            deadline: now.plus_secs(HOST_PROMPT_DEADLINE_SECS),
        });
        mutation = BoardMutation::sesh(sesh.id);
    }

    let mut expired: Vec<UserId> = Vec::new();
    sesh.seats.retain(|seat| {
        if let SeatStatus::OnTheWay {
            hold_expires_at, ..
        } = seat.status
            && now >= hold_expires_at
        {
            expired.push(seat.user_id);
            return false;
        }
        true
    });
    for joiner_id in expired {
        mutation = BoardMutation::sesh(sesh.id);
        pending.push(PendingNotice {
            user_id: joiner_id,
            title: sesh.description.to_string(),
            body: String::from("Your 15-minute seat hold ran out."),
            sesh_id: Some(sesh.id),
        });
    }
    mutation
}

/// Deletes the maybes on `sesh` that have run out, returning `true` if any were.
fn expire_maybes(sesh: &mut Sesh, now: Timestamp) -> bool {
    let mut expired: Vec<UserId> = Vec::new();
    for (&user_id, &said_at) in &sesh.maybes {
        if now >= sesh.maybe_ends_at(said_at) {
            expired.push(user_id);
        }
    }
    for user_id in &expired {
        let _ = sesh.maybes.remove(user_id);
    }
    !expired.is_empty()
}

/// Works out when a new sesh starts and whether it is live or upcoming. A start within the
/// rounding grace, or none at all, means now.
fn start_and_status(
    requested: Option<Timestamp>,
    now: Timestamp,
) -> Result<(Timestamp, SeshStatus), AppError> {
    let live = (
        now,
        SeshStatus::Live {
            live_since: now,
            last_still_here_ack: now,
        },
    );
    let Some(scheduled) = requested else {
        return Ok(live);
    };
    if scheduled.plus_secs(PAST_START_GRACE_SECS) < now {
        return Err(AppError::Validation(String::from(
            "start time cannot be in the past",
        )));
    }
    if scheduled > now.plus_secs(MAX_SCHEDULE_AHEAD_SECS) {
        return Err(AppError::Validation(String::from(
            "start time must be within the next 7 days",
        )));
    }
    if scheduled > now {
        Ok((
            scheduled,
            SeshStatus::Scheduled {
                created_at: now,
                reminder_sent: false,
            },
        ))
    } else {
        Ok(live)
    }
}

fn ask_not_found() -> AppError {
    AppError::NotFound(String::from("this ask is no longer open"))
}

fn sesh_not_found() -> AppError {
    AppError::NotFound(String::from("this sesh has ended"))
}

fn seat_not_found() -> AppError {
    AppError::NotFound(String::from("that seat is no longer held"))
}

fn code_locked() -> AppError {
    AppError::Conflict(String::from(
        "too many wrong codes, so ask the host to tap arrived",
    ))
}
