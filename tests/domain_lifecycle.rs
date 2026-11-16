//! Deterministic domain tests covering sesh, seat, timer, code, and notice rules.

use sesh::domain::ask::ASK_TTL_SECS;
use sesh::domain::board::MAX_ASKS_PER_PERSON;
use sesh::domain::sesh::{CODE_GRACE_SECS, MAX_WRONG_CODES};
use sesh::domain::{
    BoardMutation, BoardState, Description, HostPrompt, Place, Sesh, SeshId, Timestamp,
};

const TEST_SECRET: [u8; 32] = [0x42_u8; 32];

/// A Unix time exactly on a minute boundary, so code tests control the seconds.
const MINUTE_START: u64 = 1_762_000_020;

/// Shared test helpers; inside a test-only module so they may use `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use sesh::AppError;
    use sesh::domain::{
        ArrivalCode, BoardState, Description, EtaMinutes, FinderNote, FirstName, Place,
        PostSeshInput, SeatCapacity, SeatId, SeshId, Timestamp, UserId,
    };

    use super::TEST_SECRET;

    pub(crate) struct Person {
        pub(crate) id: UserId,
        pub(crate) name: FirstName,
    }

    pub(crate) fn person(tag: &str) -> Person {
        Person {
            id: UserId::from_verified_subject(&format!("{tag}@iitgn.ac.in"), &TEST_SECRET),
            name: FirstName::try_new(tag).expect("test names are valid"),
        }
    }

    pub(crate) fn post(
        board: &mut BoardState,
        host: &Person,
        start_at: Option<Timestamp>,
        end_at: Timestamp,
        seats: u8,
        now: Timestamp,
    ) -> Result<SeshId, AppError> {
        let input = post_input(host, start_at, end_at, seats);
        board.post_sesh(input, now).map(|(id, _)| id)
    }

    /// The input [`post`] sends, for tests that adjust it before posting.
    pub(crate) fn post_input(
        host: &Person,
        start_at: Option<Timestamp>,
        end_at: Timestamp,
        seats: u8,
    ) -> PostSeshInput {
        PostSeshInput::new(
            host.id,
            host.name.clone(),
            Description::try_new("Working through problem set 3").expect("valid description"),
            Place::try_new("Library, 2nd floor").expect("valid place"),
            FinderNote::parse_optional(Some("window table")).expect("valid note"),
            start_at,
            end_at,
            SeatCapacity::try_new(seats).expect("valid seats"),
        )
    }

    pub(crate) fn join(
        board: &mut BoardState,
        who: &Person,
        sesh_id: SeshId,
        now: Timestamp,
    ) -> Result<SeatId, AppError> {
        board
            .join_sesh(sesh_id, who.id, who.name.clone(), EtaMinutes::Five, now)
            .map(|(id, _)| id)
    }

    pub(crate) fn wrong_code(right: ArrivalCode) -> ArrivalCode {
        let other = if right.get() == 100 { "101" } else { "100" };
        ArrivalCode::parse_input(other).expect("a valid 3-digit code")
    }
}

#[test]
fn scheduled_sesh_allows_reserving_a_seat_and_notifies_when_host_checks_in() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Devansh");
    let joiner = support::person("Aarav");
    let start_at = now.plus_mins(30);
    let sesh_id = support::post(&mut board, &host, Some(start_at), now.plus_mins(90), 3, now)
        .expect("scheduled post succeeds");

    // Act
    let reserved = support::join(&mut board, &joiner, sesh_id, now);
    let place = Place::try_new("AB 7/103").expect("valid place");
    board
        .check_in_sesh(sesh_id, host.id, place, start_at)
        .expect("check-in at the start time succeeds");

    // Assert
    assert!(
        reserved.is_ok(),
        "an upcoming sesh allows reserving a seat before check-in"
    );
    assert!(
        board
            .notices_for(joiner.id)
            .iter()
            .any(|n| n.body.contains("Now live at AB 7/103")),
        "reserved seat holders are notified when the host checks in"
    );
}

#[test]
fn scheduled_sesh_without_check_in_is_cancelled_after_15_minutes_and_the_host_is_told() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let start_at = now.plus_mins(20);
    let sesh_id = support::post(&mut board, &host, Some(start_at), now.plus_mins(80), 2, now)
        .expect("scheduled post succeeds");

    // Act
    let _ = board.tick(start_at.plus_mins(15).plus_secs(1));

    // Assert
    assert!(
        board.get_sesh(sesh_id).is_none(),
        "a sesh nobody checked in to is deleted 15 minutes after its start"
    );
    let notices = board.notices_for(host.id);
    assert_eq!(notices.len(), 1, "the host is told why their sesh is gone");
    assert!(
        notices
            .iter()
            .any(|n| n.body.contains("you didn't check in")),
        "the host's notice speaks to them, not about them"
    );
}

#[test]
fn host_ending_early_tells_guests_but_not_the_host() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let guest = support::person("Guest");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    support::join(&mut board, &guest, sesh_id, now).expect("join succeeds");

    // Act
    board
        .end_sesh_early(sesh_id, host.id, now.plus_mins(5))
        .expect("the host may end their own sesh");

    // Assert
    assert!(
        board.get_sesh(sesh_id).is_none(),
        "an ended sesh is deleted"
    );
    assert_eq!(
        board.notices_for(guest.id).len(),
        1,
        "people holding a seat learn the sesh ended"
    );
    assert!(
        board.notices_for(host.id).is_empty(),
        "the host just ended it, so a banner would only repeat what they did"
    );
}

#[test]
fn set_end_time_moves_the_end_for_the_host_only() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let guest = support::person("Guest");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    let later = now.plus_mins(150);

    // Act
    let by_guest = board.set_end_time(sesh_id, guest.id, later, now);
    let by_host = board.set_end_time(sesh_id, host.id, later, now);

    // Assert
    assert!(
        by_guest.is_err(),
        "only the host can change when a sesh ends"
    );
    assert!(by_host.is_ok(), "the host can pick any end time ahead");
    assert_eq!(
        board.get_sesh(sesh_id).map(|sesh| sesh.end_at),
        Some(later),
        "the sesh ends at the chosen time"
    );
}

#[test]
fn extend_sesh_accepts_any_amount_up_to_12_hours() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");

    // Act
    let quarter = board.extend_sesh(sesh_id, host.id, 15, now);
    let too_long = board.extend_sesh(sesh_id, host.id, 721, now);

    // Assert
    assert!(quarter.is_ok(), "a 15 minute extension is allowed");
    assert!(too_long.is_err(), "extensions past 12 hours are refused");
    assert_eq!(
        board.get_sesh(sesh_id).map(|sesh| sesh.end_at),
        Some(now.plus_mins(75)),
        "only the accepted extension moved the end"
    );
}

#[test]
fn unconfirmed_seat_is_released_after_15_minutes_and_the_sesh_reopens() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let first = support::person("First");
    let second = support::person("Second");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 1, now).expect("post succeeds");
    support::join(&mut board, &first, sesh_id, now).expect("first join succeeds");

    // Act
    let while_full = support::join(&mut board, &second, sesh_id, now);
    let _ = board.tick(now.plus_mins(15));
    let after_release = support::join(&mut board, &second, sesh_id, now.plus_mins(15));

    // Assert
    assert!(while_full.is_err(), "a full sesh accepts no one");
    assert!(
        after_release.is_ok(),
        "an unconfirmed hold is released after 15 minutes and the seat reopens"
    );
}

#[test]
fn arrival_codes_are_unique_rotate_each_minute_and_expire_after_the_grace_window() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let early = support::person("Early");
    let late = support::person("Late");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    let early_seat = support::join(&mut board, &early, sesh_id, now).expect("join succeeds");
    let late_seat = support::join(&mut board, &late, sesh_id, now).expect("join succeeds");
    let sesh = board.get_sesh(sesh_id).expect("sesh exists");
    let early_code = sesh
        .arrival_code_for_seat(early_seat, &TEST_SECRET, now)
        .expect("code exists");
    let late_code = sesh
        .arrival_code_for_seat(late_seat, &TEST_SECRET, now)
        .expect("code exists");
    let next_minute = now.plus_mins(1);
    let rotated = sesh
        .arrival_code_for_seat(early_seat, &TEST_SECRET, next_minute)
        .expect("code exists");

    // Act
    let within_grace =
        board.confirm_arrival_by_code(sesh_id, early.id, early_code, next_minute.plus_secs(5));
    let after_grace = board.confirm_arrival_by_code(
        sesh_id,
        late.id,
        late_code,
        next_minute.plus_secs(CODE_GRACE_SECS),
    );

    // Assert
    assert_ne!(
        early_code, late_code,
        "each person on the way has their own code"
    );
    assert!(
        (100..=999).contains(&early_code.get()),
        "codes are always exactly 3 digits"
    );
    assert_ne!(early_code, rotated, "codes change every minute");
    assert!(
        within_grace.is_ok(),
        "the previous code still works for a few seconds after it changes"
    );
    assert!(
        after_grace.is_err(),
        "an expired code is rejected once the grace window has passed"
    );
}

#[test]
fn every_arrival_code_changes_at_every_minute_and_never_repeats_another_seat() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let guests = [
        support::person("Asha"),
        support::person("Bilal"),
        support::person("Chen"),
    ];
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 5, now).expect("post succeeds");
    let mut seats = Vec::new();
    for guest in &guests {
        seats.push(support::join(&mut board, guest, sesh_id, now).expect("join succeeds"));
    }
    let sesh = board.get_sesh(sesh_id).expect("sesh exists");

    // Act
    let mut repeats = 0_u32;
    let mut shared = 0_u32;
    let mut previous: Vec<u16> = Vec::new();
    for minute in 0..5_000 {
        let at = now.plus_mins(minute);
        let mut codes: Vec<u16> = Vec::new();
        for &seat in &seats {
            let code = sesh
                .arrival_code_for_seat(seat, &TEST_SECRET, at)
                .expect("an on-the-way seat has a code");
            codes.push(code.get());
        }
        for (index, code) in codes.iter().enumerate() {
            if previous.get(index) == Some(code) {
                repeats = repeats.saturating_add(1);
            }
            if codes.iter().filter(|other| *other == code).count() > 1 {
                shared = shared.saturating_add(1);
            }
        }
        previous = codes;
    }

    // Assert
    assert_eq!(
        repeats, 0,
        "a code always changes at the minute, so an old code never outlives its grace window"
    );
    assert_eq!(
        shared, 0,
        "two people on the way never see the same code in the same minute"
    );
}

#[test]
fn arrival_codes_never_shift_when_someone_else_arrives_or_leaves() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let arriving = support::person("Arjun");
    let leaving = support::person("Leela");
    let staying = support::person("Sam");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 5, now).expect("post succeeds");
    let arriving_seat = support::join(&mut board, &arriving, sesh_id, now).expect("join succeeds");
    support::join(&mut board, &leaving, sesh_id, now).expect("join succeeds");
    let staying_seat = support::join(&mut board, &staying, sesh_id, now).expect("join succeeds");
    let before = board.clone();

    // Act
    board
        .confirm_arrival_by_host(sesh_id, host.id, arriving_seat, now)
        .expect("the host can mark an arrival");
    board
        .leave_sesh(sesh_id, leaving.id, now)
        .expect("a seat holder can leave");
    let mut shifted = 0_u32;
    for minute in 0..900 {
        let at = now.plus_mins(minute);
        let was = before
            .get_sesh(sesh_id)
            .and_then(|sesh| sesh.arrival_code_for_seat(staying_seat, &TEST_SECRET, at));
        let is = board
            .get_sesh(sesh_id)
            .and_then(|sesh| sesh.arrival_code_for_seat(staying_seat, &TEST_SECRET, at));
        if was != is {
            shifted = shifted.saturating_add(1);
        }
    }

    // Assert
    assert_eq!(
        shifted, 0,
        "the code beside someone's name stays put when others arrive or leave, in every minute"
    );
}

#[test]
fn five_wrong_codes_lock_code_entry_but_the_host_can_still_confirm() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START + 30);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("post succeeds");
    let seat_id = support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    let right = board
        .get_sesh(sesh_id)
        .and_then(|s| s.arrival_code_for_seat(seat_id, &TEST_SECRET, now))
        .expect("code exists");

    // Act
    for _ in 0..MAX_WRONG_CODES {
        let attempt =
            board.confirm_arrival_by_code(sesh_id, joiner.id, support::wrong_code(right), now);
        assert!(attempt.is_err(), "a wrong code is always rejected");
    }
    let right_after_lock = board.confirm_arrival_by_code(sesh_id, joiner.id, right, now);
    let host_tap = board.confirm_arrival_by_host(sesh_id, host.id, seat_id, now);

    // Assert
    assert!(
        right_after_lock.is_err(),
        "after five wrong codes even the right code is refused, so guessing cannot win"
    );
    assert!(host_tap.is_ok(), "the host's Arrived tap still works");
    let seat = board
        .get_sesh(sesh_id)
        .and_then(|s| s.seats.iter().find(|seat| seat.id == seat_id).cloned())
        .expect("seat exists");
    assert!(seat.is_arrived(), "the seat is confirmed by the host");
}

#[test]
fn unanswered_still_here_ends_the_sesh_and_only_totals_remain() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(240), 2, now).expect("post succeeds");
    support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    board
        .report_cant_find_host(sesh_id, joiner.id, now.plus_mins(3))
        .expect("report succeeds");
    board
        .confirm_host_present(sesh_id, host.id, now.plus_mins(8))
        .expect("host confirms");

    // Act
    let two_hours_later = now.plus_mins(8 + 120);
    let _ = board.tick(two_hours_later);
    let prompted = board
        .get_sesh(sesh_id)
        .and_then(|s| s.pending_prompt)
        .is_some();
    let _ = board.tick(two_hours_later.plus_mins(10));

    // Assert
    assert!(
        prompted,
        "Still here? fires 2 hours after the last confirmation"
    );
    assert!(
        board.get_sesh(sesh_id).is_none(),
        "an unanswered Still here? ends the sesh after 10 minutes"
    );
    let totals = board
        .daily_totals()
        .get(&now.format_ist_date())
        .copied()
        .expect("daily totals exist");
    assert_eq!(totals.seshes, 1, "one sesh is counted");
    assert_eq!(totals.seats, 1, "one seat is counted");
}

#[test]
fn cant_find_host_keeps_an_earlier_still_here_deadline() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(300), 2, now).expect("post succeeds");
    let prompt_at = now.plus_mins(120);
    let _ = board.tick(prompt_at);
    support::join(&mut board, &joiner, sesh_id, prompt_at.plus_mins(8)).expect("join succeeds");

    // Act
    board
        .report_cant_find_host(sesh_id, joiner.id, prompt_at.plus_mins(8))
        .expect("report succeeds");

    // Assert
    let deadline = board
        .get_sesh(sesh_id)
        .and_then(|s| s.pending_prompt)
        .map(HostPrompt::deadline)
        .expect("a prompt is pending");
    assert_eq!(
        deadline,
        prompt_at.plus_mins(10),
        "a new report must not extend the host's existing deadline"
    );
}

#[test]
fn scheduling_beyond_7_days_or_overlapping_your_own_sesh_is_rejected() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let eight_days = now.plus_mins(8 * 24 * 60);
    support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("first post succeeds");

    // Act
    let too_far = support::post(
        &mut board,
        &host,
        Some(eight_days),
        eight_days.plus_mins(60),
        2,
        now,
    );
    let overlapping = support::post(&mut board, &host, None, now.plus_mins(30), 2, now);

    // Assert
    assert!(
        too_far.is_err(),
        "seshes cannot be scheduled more than 7 days ahead"
    );
    assert!(
        overlapping.is_err(),
        "nobody can host two overlapping seshes"
    );
}

#[test]
fn hosting_seshes_at_different_times_is_allowed() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("now post succeeds");

    // Act
    let tomorrow = now.plus_mins(24 * 60);
    let later = support::post(
        &mut board,
        &host,
        Some(tomorrow),
        tomorrow.plus_mins(60),
        2,
        now,
    );

    // Assert
    assert!(
        later.is_ok(),
        "the limit is one sesh at a time, so non-overlapping seshes are fine"
    );
    assert_eq!(
        board.seshes_hosted_by(host.id).len(),
        2,
        "both seshes are hosted"
    );
}

#[test]
fn extending_into_another_hosted_sesh_is_rejected() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let first =
        support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("post succeeds");
    support::post(
        &mut board,
        &host,
        Some(now.plus_mins(90)),
        now.plus_mins(150),
        2,
        now,
    )
    .expect("later post succeeds");

    // Act
    let extended = board.extend_sesh(first, host.id, 60, now);

    // Assert
    assert!(
        extended.is_err(),
        "an extension must not make two of your seshes overlap"
    );
}

#[test]
fn failed_join_keeps_the_seat_already_held() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let open_host = support::person("OpenHost");
    let full_host = support::person("FullHost");
    let filler = support::person("Filler");
    let joiner = support::person("Joiner");
    let open =
        support::post(&mut board, &open_host, None, now.plus_mins(60), 3, now).expect("post");
    let full =
        support::post(&mut board, &full_host, None, now.plus_mins(60), 1, now).expect("post");
    support::join(&mut board, &filler, full, now).expect("filler takes the only seat");
    support::join(&mut board, &joiner, open, now).expect("joiner holds a seat");

    // Act
    let attempt = support::join(&mut board, &joiner, full, now);

    // Assert
    assert!(attempt.is_err(), "a full sesh refuses the join");
    let held = board.seat_held_by(joiner.id).map(|(sesh, _)| sesh.id);
    assert_eq!(
        held,
        Some(open),
        "a failed join must never cost the seat the person already holds"
    );
}

#[test]
fn joining_another_sesh_moves_the_seat() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host_a = support::person("HostA");
    let host_b = support::person("HostB");
    let joiner = support::person("Joiner");
    let a = support::post(&mut board, &host_a, None, now.plus_mins(60), 2, now).expect("post");
    let b = support::post(&mut board, &host_b, None, now.plus_mins(60), 2, now).expect("post");
    support::join(&mut board, &joiner, a, now).expect("first join");

    // Act
    support::join(&mut board, &joiner, b, now).expect("switch succeeds");

    // Assert
    let in_a = board.get_sesh(a).map_or(0, |s| s.seats.len());
    assert_eq!(in_a, 0, "the old seat is released by the switch");
    assert_eq!(
        board.seat_held_by(joiner.id).map(|(sesh, _)| sesh.id),
        Some(b),
        "a person holds at most one seat"
    );
}

#[test]
fn check_in_before_the_window_opens_is_rejected() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let start_at = now.plus_mins(60);
    let sesh_id = support::post(
        &mut board,
        &host,
        Some(start_at),
        now.plus_mins(120),
        2,
        now,
    )
    .expect("post succeeds");
    let place = Place::try_new("AB 7/103").expect("valid place");

    // Act
    let too_early = board.check_in_sesh(sesh_id, host.id, place.clone(), now);
    let on_time = board.check_in_sesh(sesh_id, host.id, place, start_at.minus_secs(600));

    // Assert
    assert!(
        too_early.is_err(),
        "a host cannot go live an hour before the scheduled start"
    );
    assert!(
        on_time.is_ok(),
        "check-in opens 10 minutes before the start"
    );
}

#[test]
fn removed_person_cannot_rejoin_that_sesh_but_can_join_others() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let other_host = support::person("OtherHost");
    let joiner = support::person("Joiner");
    let sesh_id = support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post");
    let other =
        support::post(&mut board, &other_host, None, now.plus_mins(60), 3, now).expect("post");
    let seat_id = support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");

    // Act
    board
        .remove_seat_holder(sesh_id, host.id, seat_id, now)
        .expect("host removes the joiner");
    let rejoin = support::join(&mut board, &joiner, sesh_id, now);
    let elsewhere = support::join(&mut board, &joiner, other, now);

    // Assert
    assert!(
        rejoin.is_err(),
        "a removed person cannot tap straight back in"
    );
    assert!(elsewhere.is_ok(), "removal only applies to that one sesh");
}

#[test]
fn ending_a_sesh_deletes_its_linked_notices_and_names_nobody() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Kabir");
    let joiner = support::person("Meera");
    let sesh_id = support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("post");
    support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    board
        .update_sesh(
            sesh_id,
            host.id,
            Description::try_new("Moved to the canteen").expect("valid"),
            Place::try_new("Canteen").expect("valid"),
            None,
            now.plus_mins(60),
            now,
        )
        .expect("update succeeds");
    let before_end = board.notices_for(joiner.id).len();

    // Act
    board
        .end_sesh_early(sesh_id, host.id, now.plus_mins(5))
        .expect("host ends the sesh");

    // Assert
    assert_eq!(before_end, 1, "seat holders hear about the change");
    let joiner_notices = board.notices_for(joiner.id);
    assert_eq!(
        joiner_notices.len(),
        1,
        "the update notice is purged and replaced by the ending notice"
    );
    for notice in joiner_notices.iter().chain(board.notices_for(host.id)) {
        assert!(
            notice.sesh_id.is_none(),
            "a notice never links to a sesh that no longer exists"
        );
        let text = format!("{} {}", notice.title, notice.body);
        assert!(
            !text.contains("Kabir") && !text.contains("Meera"),
            "notices never carry first names past the sesh"
        );
    }
}

#[test]
fn notices_are_shown_once_and_expire_after_an_hour() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let reader = support::person("Reader");
    let ignorer = support::person("Ignorer");
    board.push_flash(reader.id, now, "Couldn't hold a seat", "This sesh is full.");
    board.push_flash(
        ignorer.id,
        now,
        "Couldn't hold a seat",
        "This sesh is full.",
    );

    // Act
    let shown = board.take_notices(reader.id);
    let _ = board.tick(now.plus_mins(61));

    // Assert
    assert_eq!(shown.len(), 1, "the notice is delivered");
    assert!(
        board.notices_for(reader.id).is_empty(),
        "a notice is deleted once shown"
    );
    assert!(
        board.notices_for(ignorer.id).is_empty(),
        "an unseen notice is deleted after an hour"
    );
}

#[test]
fn going_live_releases_the_hosts_seat_but_scheduling_ahead_keeps_it() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let planner = support::person("Planner");
    let walker = support::person("Walker");
    let sesh_id = support::post(&mut board, &host, None, now.plus_mins(90), 3, now).expect("post");
    support::join(&mut board, &planner, sesh_id, now).expect("planner joins");
    support::join(&mut board, &walker, sesh_id, now).expect("walker joins");

    // Act
    let tomorrow = now.plus_mins(24 * 60);
    support::post(
        &mut board,
        &planner,
        Some(tomorrow),
        tomorrow.plus_mins(60),
        2,
        now,
    )
    .expect("planner schedules ahead");
    support::post(&mut board, &walker, None, now.plus_mins(60), 2, now).expect("walker posts now");

    // Assert
    assert!(
        board.seat_held_by(planner.id).is_some(),
        "scheduling a sesh for later keeps today's seat"
    );
    assert!(
        board.seat_held_by(walker.id).is_none(),
        "going live means you are at your own table, so your seat elsewhere is released"
    );
}

#[test]
fn board_mutation_merge_widens_scope_only_for_different_seshes() {
    // Arrange
    let one = BoardMutation::sesh(SeshId::new(1));
    let two = BoardMutation::sesh(SeshId::new(2));

    // Act
    let same = one.merge(one);
    let different = one.merge(two);
    let with_nothing = BoardMutation::default().merge(two.with_totals());

    // Assert
    assert_eq!(same.scope, Some(SeshId::new(1)), "one sesh stays one sesh");
    assert_eq!(different.scope, None, "two seshes widen to the whole board");
    assert!(
        with_nothing.changed && with_nothing.totals_updated,
        "merging keeps every flag that was set"
    );
    assert_eq!(
        with_nothing.scope,
        Some(SeshId::new(2)),
        "an empty mutation never widens the scope"
    );
}

#[test]
fn late_night_detection_covers_seshes_that_span_the_night() {
    // Arrange: 20:00 IST start (14:30 UTC), lasting until 07:00 IST the next morning.
    let mut board = BoardState::new(TEST_SECRET);
    let evening = Timestamp::parse_ist_datetime_local("2026-11-02T20:00").expect("valid time");
    let morning = Timestamp::parse_ist_datetime_local("2026-11-03T07:00").expect("valid time");
    let host = support::person("Host");
    let sesh_id = support::post(&mut board, &host, None, morning, 2, evening)
        .expect("overnight post succeeds");

    // Act
    let late = board.get_sesh(sesh_id).map(Sesh::is_late_night);

    // Assert
    assert_eq!(
        late,
        Some(true),
        "a sesh that runs through the night shows the late-night reminder"
    );
}

#[test]
fn datetime_parsing_rejects_impossible_dates() {
    // Act
    let feb_30 = Timestamp::parse_ist_datetime_local("2026-02-30T10:00");
    let leap_day = Timestamp::parse_ist_datetime_local("2028-02-29T10:00");

    // Assert
    assert!(feb_30.is_err(), "30 February does not exist");
    assert!(leap_day.is_ok(), "29 February exists in leap years");
}

#[test]
fn relative_day_labels_read_naturally() {
    // Arrange
    let now = Timestamp::parse_ist_datetime_local("2026-11-02T18:00").expect("valid time");

    // Act
    let today = now.plus_mins(30).format_ist_display(now);
    let tomorrow = now.plus_mins(24 * 60).format_ist_display(now);
    let this_week = now.plus_mins(3 * 24 * 60).format_ist_display(now);
    let later = now.plus_mins(8 * 24 * 60).format_ist_display(now);

    // Assert
    assert_eq!(today, "Today 6:30 PM", "same-day times say Today");
    assert_eq!(tomorrow, "Tomorrow 6:00 PM", "next-day times say Tomorrow");
    assert_eq!(this_week, "Thu 6:00 PM", "times this week use the weekday");
    assert_eq!(later, "10 Nov 6:00 PM", "anything further uses the date");
}

#[test]
fn times_round_to_the_nearest_step_and_clock_times_mean_the_next_one() {
    // Arrange
    let evening = Timestamp::parse_ist_datetime_local("2026-11-02T18:07").expect("valid time");
    let late = Timestamp::parse_ist_datetime_local("2026-11-02T23:00").expect("valid time");

    // Act
    let rounded_down = evening.round_to_minutes(15);
    let rounded_up = evening.plus_mins(1).round_to_minutes(15);
    let after_midnight = late.next_ist_clock_time("01:00").expect("valid clock time");
    let same_evening = evening
        .next_ist_clock_time("21:30")
        .expect("valid clock time");
    let impossible = evening.next_ist_clock_time("25:00");

    // Assert
    assert_eq!(
        rounded_down.format_ist_time(),
        "6:00 PM",
        "6:07 rounds down to the nearest quarter hour"
    );
    assert_eq!(
        rounded_up.format_ist_time(),
        "6:15 PM",
        "6:08 rounds up to the nearest quarter hour"
    );
    assert_eq!(
        after_midnight,
        late.plus_mins(120),
        "1:00 after an 11 PM start means 1 AM the next day"
    );
    assert_eq!(
        same_evening.format_ist_time(),
        "9:30 PM",
        "a later time today stays today"
    );
    assert!(impossible.is_err(), "25:00 is not a time of day");
}

#[test]
fn calendar_times_are_written_in_utc() {
    // Arrange
    let start = Timestamp::parse_ist_datetime_local("2026-11-02T18:30").expect("valid time");

    // Act
    let written = start.format_utc_ics();

    // Assert
    assert_eq!(
        written, "20261102T130000Z",
        "6:30 PM in India is 13:00 UTC, which every calendar app reads the same way"
    );
}

#[test]
fn scheduling_in_the_past_is_rejected_and_rescheduling_updates_times() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::parse_ist_datetime_local("2026-11-03T13:30").expect("valid time");
    let host = support::person("Host");
    let guest = support::person("Guest");

    // Act
    let past_attempt = support::post(
        &mut board,
        &host,
        Some(now.minus_secs(600)),
        now.plus_mins(60),
        3,
        now,
    );
    let sesh_id = support::post(
        &mut board,
        &host,
        Some(now.plus_mins(60)),
        now.plus_mins(120),
        3,
        now,
    )
    .expect("valid scheduled post");
    support::join(&mut board, &guest, sesh_id, now).expect("seat reservation succeeds");
    let new_start = now.plus_mins(90);
    let new_end = now.plus_mins(150);
    board
        .reschedule_sesh(sesh_id, host.id, new_start, new_end, now)
        .expect("rescheduling succeeds");

    // Assert
    assert!(
        past_attempt.is_err(),
        "scheduling a sesh in the past must be rejected"
    );
    let sesh = board.get_sesh(sesh_id).expect("sesh exists");
    assert_eq!(
        sesh.start_at, new_start,
        "scheduled start time updates when rescheduled"
    );
    assert_eq!(
        sesh.end_at, new_end,
        "scheduled end time updates when rescheduled"
    );
    assert!(
        !sesh.is_late_night(),
        "an afternoon sesh ending at 4:00 PM is never flagged as late night"
    );
    assert!(
        board
            .notices_for(guest.id)
            .iter()
            .any(|n| n.body.starts_with("Updated")),
        "a person holding a seat hears that the time moved"
    );
    assert!(
        board.notices_for(host.id).is_empty(),
        "the host changed the time, so a banner would only repeat what they did"
    );
}

#[test]
fn removal_applies_to_that_sesh_only_not_the_hosts_other_seshes() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let guest = support::person("Guest");
    let first_sesh =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    let second_sesh = support::post(
        &mut board,
        &host,
        Some(now.plus_mins(120)),
        now.plus_mins(180),
        3,
        now,
    )
    .expect("second post succeeds");
    let seat_id = support::join(&mut board, &guest, first_sesh, now).expect("join succeeds");

    // Act
    board
        .remove_seat_holder(first_sesh, host.id, seat_id, now)
        .expect("the host removes the guest");
    let rejoin_same = support::join(&mut board, &guest, first_sesh, now);
    let join_other = support::join(&mut board, &guest, second_sesh, now);

    // Assert
    assert!(
        rejoin_same.is_err(),
        "a removed person cannot rejoin the sesh they were removed from"
    );
    assert!(
        join_other.is_ok(),
        "removal is about one sesh; the same host's other seshes stay open to them"
    );
}

#[test]
fn arrival_and_cant_find_host_wait_for_the_host_to_check_in() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let start_at = now.plus_mins(30);
    let sesh_id = support::post(&mut board, &host, Some(start_at), now.plus_mins(90), 3, now)
        .expect("scheduled post succeeds");
    let seat_id = support::join(&mut board, &joiner, sesh_id, now).expect("reserving succeeds");
    let code_before = board
        .get_sesh(sesh_id)
        .and_then(|s| s.arrival_code_for_seat(seat_id, &TEST_SECRET, now))
        .expect("a code can be worked out");

    // Act
    let code_entry = board.confirm_arrival_by_code(sesh_id, joiner.id, code_before, now);
    let host_tap = board.confirm_arrival_by_host(sesh_id, host.id, seat_id, now);
    let report = board.report_cant_find_host(sesh_id, joiner.id, now);
    let checked_in_at = start_at.minus_secs(300);
    let place = Place::try_new("AB 7/103").expect("valid place");
    board
        .check_in_sesh(sesh_id, host.id, place, checked_in_at)
        .expect("check-in in the window succeeds");
    let code_after = board
        .get_sesh(sesh_id)
        .and_then(|s| s.arrival_code_for_seat(seat_id, &TEST_SECRET, checked_in_at))
        .expect("the seat has a code once live");
    let live_entry = board.confirm_arrival_by_code(sesh_id, joiner.id, code_after, checked_in_at);

    // Assert
    assert!(
        code_entry.is_err(),
        "nobody can be marked arrived at a spot the host has not confirmed"
    );
    assert!(
        host_tap.is_err(),
        "the host checks in before marking anyone arrived"
    );
    assert!(
        report.is_err(),
        "Can't find host before check-in would end the sesh the moment it goes live"
    );
    assert!(
        board
            .get_sesh(sesh_id)
            .is_some_and(|s| s.pending_prompt.is_none()),
        "no prompt is waiting for the host when they check in"
    );
    assert!(
        live_entry.is_ok(),
        "once the host checks in, the code confirms arrival"
    );
}

#[test]
fn leaving_and_rejoining_does_not_reset_the_code_tries() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START + 30);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("post succeeds");
    let first_seat = support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    let first_code = board
        .get_sesh(sesh_id)
        .and_then(|s| s.arrival_code_for_seat(first_seat, &TEST_SECRET, now))
        .expect("code exists");
    for _ in 0..MAX_WRONG_CODES {
        let attempt =
            board.confirm_arrival_by_code(sesh_id, joiner.id, support::wrong_code(first_code), now);
        assert!(attempt.is_err(), "a wrong code is always rejected");
    }

    // Act
    board
        .leave_sesh(sesh_id, joiner.id, now)
        .expect("leaving frees the seat");
    let second_seat = support::join(&mut board, &joiner, sesh_id, now).expect("rejoin succeeds");
    let second_code = board
        .get_sesh(sesh_id)
        .and_then(|s| s.arrival_code_for_seat(second_seat, &TEST_SECRET, now))
        .expect("code exists");
    let right_after_rejoin = board.confirm_arrival_by_code(sesh_id, joiner.id, second_code, now);
    let host_tap = board.confirm_arrival_by_host(sesh_id, host.id, second_seat, now);

    // Assert
    assert!(
        right_after_rejoin.is_err(),
        "a fresh seat must not bring five fresh guesses, or guessing could win"
    );
    assert!(host_tap.is_ok(), "the host's Arrived tap still works");
}

#[test]
fn checking_in_early_never_overlaps_a_sesh_still_running() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let first =
        support::post(&mut board, &host, None, now.plus_mins(60), 2, now).expect("post succeeds");
    let second = support::post(
        &mut board,
        &host,
        Some(now.plus_mins(60)),
        now.plus_mins(120),
        2,
        now,
    )
    .expect("back-to-back seshes do not overlap");
    let place = Place::try_new("AB 7/103").expect("valid place");
    let early = now.plus_mins(50);

    // Act
    let while_first_runs = board.check_in_sesh(second, host.id, place.clone(), early);
    let live_at_once = board
        .seshes_hosted_by(host.id)
        .iter()
        .filter(|s| s.is_live())
        .count();
    board
        .end_sesh_early(first, host.id, early)
        .expect("the host ends the first sesh");
    let after_first_ends = board.check_in_sesh(second, host.id, place, early);
    let overlapping_post = support::post(&mut board, &host, None, early.plus_mins(5), 2, early);

    // Assert
    assert!(
        while_first_runs.is_err(),
        "checking in early must not make two of your seshes live at once"
    );
    assert_eq!(live_at_once, 1, "only one of the host's seshes is live");
    assert!(
        after_first_ends.is_ok(),
        "once the first sesh ends, the early check-in works"
    );
    assert_eq!(
        board.get_sesh(second).map(|s| s.start_at),
        Some(early),
        "a sesh that goes live early starts when it went live"
    );
    assert!(
        overlapping_post.is_err(),
        "a new sesh cannot overlap one that went live early"
    );
}

#[test]
fn only_half_the_seats_can_be_saved_before_the_host_checks_in() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let start_at = now.plus_mins(60);
    let host = support::person("Host");
    let sesh_id = support::post(
        &mut board,
        &host,
        Some(start_at),
        start_at.plus_mins(60),
        5,
        now,
    )
    .expect("post succeeds");
    let solo_id = support::post(
        &mut board,
        &support::person("Solo"),
        Some(start_at),
        start_at.plus_mins(60),
        1,
        now,
    )
    .expect("post succeeds");
    let ahead = ["Asha", "Bilal", "Chen"].map(support::person);
    let walk_ins = ["Dev", "Esha"].map(support::person);

    // Act
    let mut saved = Vec::new();
    for person in &ahead {
        saved.push(support::join(&mut board, person, sesh_id, now).is_ok());
    }
    let fourth_ahead = support::join(&mut board, &walk_ins[0], sesh_id, now);
    let solo = support::join(&mut board, &support::person("Fatima"), solo_id, now);
    let place = Place::try_new("AB 7/103").expect("valid place");
    board
        .check_in_sesh(sesh_id, host.id, place, start_at)
        .expect("the host checks in");
    let mut after_check_in = Vec::new();
    for person in &walk_ins {
        after_check_in.push(support::join(&mut board, person, sesh_id, start_at).is_ok());
    }

    // Assert
    assert_eq!(
        saved,
        vec![true; 3],
        "half the seats, rounded up, can be saved before the host checks in"
    );
    assert!(
        fourth_ahead.is_err(),
        "the rest stay free until check-in, for whoever is there"
    );
    assert!(
        solo.is_ok(),
        "a one-seat sesh can still have its seat saved, since half rounds up"
    );
    assert_eq!(
        after_check_in,
        vec![true; 2],
        "once the host checks in, the remaining seats open to anyone"
    );
}

#[test]
fn a_fourth_sesh_on_the_board_is_refused() {
    // Arrange
    const CAP: u64 = 3;
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let mut first = None;
    for slot in 0..CAP {
        let start = now.plus_mins(slot * 60);
        let start_at = (slot > 0).then_some(start);
        let id = support::post(&mut board, &host, start_at, start.plus_mins(30), 2, now)
            .expect("three seshes at different times are allowed");
        first.get_or_insert(id);
    }
    let fourth_start = now.plus_mins(CAP * 60);

    // Act
    let fourth = support::post(
        &mut board,
        &host,
        Some(fourth_start),
        fourth_start.plus_mins(30),
        2,
        now,
    );
    board
        .end_sesh_early(first.expect("the first sesh was posted"), host.id, now)
        .expect("the host ends one");
    let after_ending_one = support::post(
        &mut board,
        &host,
        Some(fourth_start),
        fourth_start.plus_mins(30),
        2,
        now,
    );

    // Assert
    assert!(
        fourth.is_err(),
        "one person can have at most 3 seshes on the board at once"
    );
    assert!(
        after_ending_one.is_ok(),
        "ending a sesh makes room for another"
    );
}

#[test]
fn sesh_reaching_its_end_time_leaves_the_board_at_once() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    let _ = board.tick(now.plus_mins(59));
    let listed_before_end = board.list_board("").0.len();

    // Act
    let _ = board.tick(now.plus_mins(60));

    // Assert
    assert_eq!(
        listed_before_end, 1,
        "a sesh is still on the board one minute before it ends"
    );
    assert!(
        board.get_sesh(sesh_id).is_none(),
        "a sesh whose time is up is deleted"
    );
    let (live, upcoming) = board.list_board("");
    assert!(
        live.is_empty() && upcoming.is_empty(),
        "an ended sesh is listed nowhere on the board"
    );
}

#[test]
fn unanswered_cant_find_host_ends_the_sesh_after_10_minutes() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let joiner = support::person("Joiner");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(240), 2, now).expect("post succeeds");
    support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    let reported_at = now.plus_mins(3);
    board
        .report_cant_find_host(sesh_id, joiner.id, reported_at)
        .expect("report succeeds");

    // Act
    let _ = board.tick(reported_at.plus_mins(9));
    let alive_after_nine = board.get_sesh(sesh_id).is_some();
    let _ = board.tick(reported_at.plus_mins(10));

    // Assert
    assert!(
        alive_after_nine,
        "the host still has time to answer 9 minutes after the report"
    );
    assert!(
        board.get_sesh(sesh_id).is_none(),
        "a host who does not answer Can't find host within 10 minutes loses the sesh"
    );
    assert_eq!(
        board.notices_for(joiner.id).len(),
        1,
        "the person who could not find the host is told the sesh ended"
    );
}

#[test]
fn changing_the_end_time_notifies_everyone_holding_a_seat() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Host");
    let first = support::person("First");
    let second = support::person("Second");
    let bystander = support::person("Bystander");
    let sesh_id =
        support::post(&mut board, &host, None, now.plus_mins(60), 3, now).expect("post succeeds");
    support::join(&mut board, &first, sesh_id, now).expect("first join succeeds");
    support::join(&mut board, &second, sesh_id, now).expect("second join succeeds");

    // Act
    board
        .extend_sesh(sesh_id, host.id, 30, now)
        .expect("the host extends by 30 minutes");

    // Assert
    for holder in [&first, &second] {
        let notices = board.notices_for(holder.id);
        assert_eq!(
            notices.len(),
            1,
            "every seat holder hears that the end time moved"
        );
        assert!(
            notices.iter().any(|n| n.body.contains("until")),
            "the notice says the new end time"
        );
    }
    assert!(
        board.notices_for(bystander.id).is_empty(),
        "people without a seat are not notified"
    );
}

#[test]
fn a_maybe_holds_no_seat_and_is_counted_for_the_host() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Devansh");
    let sesh_id = support::post(&mut board, &host, None, now.plus_mins(120), 2, now)
        .expect("live post succeeds");
    for tag in ["Asha", "Bina", "Chetan"] {
        board
            .say_maybe(sesh_id, support::person(tag).id, now)
            .expect("saying maybe to a sesh that allows it succeeds");
    }

    // Act
    let seats_left_after_maybes = board.get_sesh(sesh_id).map(Sesh::seats_left);
    let first = support::join(&mut board, &support::person("Dev"), sesh_id, now);
    let second = support::join(&mut board, &support::person("Esha"), sesh_id, now);

    // Assert
    assert_eq!(
        seats_left_after_maybes,
        Some(2),
        "three maybes leave both seats free"
    );
    assert!(
        first.is_ok() && second.is_ok(),
        "people taking seats are never blocked by maybes"
    );
    assert_eq!(
        board.get_sesh(sesh_id).map(|s| s.maybe_count(now)),
        Some(3),
        "the count includes every current maybe"
    );
}

#[test]
fn taking_a_seat_or_withdrawing_clears_the_maybe() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let host = support::person("Devansh");
    let joiner = support::person("Asha");
    let undecided = support::person("Bina");
    let sesh_id = support::post(&mut board, &host, None, now.plus_mins(120), 3, now)
        .expect("live post succeeds");
    board
        .say_maybe(sesh_id, joiner.id, now)
        .expect("first maybe succeeds");
    board
        .say_maybe(sesh_id, undecided.id, now)
        .expect("second maybe succeeds");

    // Act
    support::join(&mut board, &joiner, sesh_id, now).expect("join succeeds");
    let withdrawn = board.withdraw_maybe(sesh_id, undecided.id, now);

    // Assert
    assert!(withdrawn.is_ok(), "Not anymore withdraws a maybe");
    let sesh = board.get_sesh(sesh_id).expect("sesh is still on the board");
    assert!(
        sesh.maybe_of(joiner.id, now).is_none() && sesh.maybe_of(undecided.id, now).is_none(),
        "neither person still has a maybe"
    );
    assert!(sesh.maybes.is_empty(), "no record of either maybe is kept");
}

#[test]
fn a_maybe_runs_out_30_minutes_after_it_is_said_or_after_the_start() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let live_host = support::person("Devansh");
    let later_host = support::person("Kabir");
    let person = support::person("Asha");
    let other = support::person("Bina");
    let live = support::post(&mut board, &live_host, None, now.plus_mins(240), 3, now)
        .expect("live post succeeds");
    let start = now.plus_mins(60);
    let upcoming = support::post(
        &mut board,
        &later_host,
        Some(start),
        start.plus_mins(120),
        3,
        now,
    )
    .expect("scheduled post succeeds");
    board
        .say_maybe(live, person.id, now)
        .expect("maybe on a live sesh");
    board
        .say_maybe(upcoming, other.id, now)
        .expect("maybe on an upcoming sesh");
    let place = Place::try_new("Sports complex, court 2").expect("valid place");

    // Act
    let live_before = board
        .get_sesh(live)
        .map(|s| s.maybe_count(now.plus_mins(29)));
    let _ = board.tick(now.plus_mins(30));
    let live_after = board
        .get_sesh(live)
        .map(|s| s.maybe_count(now.plus_mins(30)));
    let live_record_kept = board.get_sesh(live).map(|s| s.maybes.len());
    board
        .check_in_sesh(upcoming, later_host.id, place, start)
        .expect("check-in at the start succeeds");
    let upcoming_before = board
        .get_sesh(upcoming)
        .map(|s| s.maybe_count(start.plus_mins(29)));
    let _ = board.tick(start.plus_mins(30));
    let upcoming_after = board
        .get_sesh(upcoming)
        .map(|s| s.maybe_count(start.plus_mins(30)));

    // Assert
    assert_eq!(live_before, Some(1), "a maybe counts for 29 minutes");
    assert_eq!(
        live_after,
        Some(0),
        "a maybe ends 30 minutes after it is said"
    );
    assert_eq!(
        live_record_kept,
        Some(0),
        "an expired maybe leaves no record"
    );
    assert_eq!(
        upcoming_before,
        Some(1),
        "a maybe on an upcoming sesh still counts 29 minutes after the start"
    );
    assert_eq!(
        upcoming_after,
        Some(0),
        "a maybe on an upcoming sesh ends 30 minutes after the start"
    );
}

#[test]
fn maybes_are_limited_to_three_and_refused_where_a_seat_could_not_be_taken() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let end = now.plus_mins(120);
    let person = support::person("Meera");
    let mut open: Vec<SeshId> = Vec::new();
    for tag in ["Asha", "Bina", "Chetan", "Dev"] {
        let open_host = support::person(tag);
        open.push(
            support::post(&mut board, &open_host, None, end, 3, now).expect("live post succeeds"),
        );
    }
    let host = support::person("Kabir");
    let own = support::post(&mut board, &host, None, end, 1, now).expect("live post succeeds");
    let removed = support::person("Zoya");
    let seat = support::join(&mut board, &removed, own, now).expect("join succeeds");
    board
        .remove_seat_holder(own, host.id, seat, now)
        .expect("host removes the seat holder");
    support::join(&mut board, &support::person("Neel"), own, now).expect("last seat taken");

    // Act
    let mut first_three: Vec<bool> = Vec::new();
    for &sesh_id in open.iter().take(3) {
        first_three.push(board.say_maybe(sesh_id, person.id, now).is_ok());
    }
    let fourth = open.get(3).map(|&id| board.say_maybe(id, person.id, now));
    let by_host = board.say_maybe(own, host.id, now);
    let on_full = board.say_maybe(own, support::person("Tara").id, now);
    let by_removed = board.say_maybe(own, removed.id, now);

    // Assert
    assert_eq!(first_three, vec![true; 3], "up to three maybes are allowed");
    assert!(
        fourth.is_some_and(|result| result.is_err()),
        "a fourth maybe at once is refused"
    );
    assert!(
        by_host.is_err(),
        "a host cannot say maybe to their own sesh"
    );
    assert!(on_full.is_err(), "a full sesh takes no maybes");
    assert!(by_removed.is_err(), "a removed person cannot say maybe");
}

#[test]
fn maybes_hear_only_about_cancelling_or_ending_early() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let live_host = support::person("Devansh");
    let later_host = support::person("Kabir");
    let short_host = support::person("Tara");
    let on_live = support::person("Asha");
    let on_upcoming = support::person("Bina");
    let on_short = support::person("Chetan");
    let live = support::post(&mut board, &live_host, None, now.plus_mins(120), 3, now)
        .expect("live post succeeds");
    let upcoming = support::post(
        &mut board,
        &later_host,
        Some(now.plus_mins(60)),
        now.plus_mins(120),
        3,
        now,
    )
    .expect("scheduled post succeeds");
    let short = support::post(&mut board, &short_host, None, now.plus_mins(20), 3, now)
        .expect("short post succeeds");
    board
        .say_maybe(live, on_live.id, now)
        .expect("maybe on live");
    board
        .say_maybe(upcoming, on_upcoming.id, now)
        .expect("maybe on upcoming");
    board
        .say_maybe(short, on_short.id, now)
        .expect("maybe on short");

    // Act
    let place = Place::try_new("Sports complex, court 3").expect("valid place");
    let description = Description::try_new("Badminton singles").expect("valid description");
    board
        .update_sesh(
            live,
            live_host.id,
            description,
            place,
            None,
            now.plus_mins(150),
            now,
        )
        .expect("host edits the sesh");
    let after_edit = board.notices_for(on_live.id).len();
    board
        .end_sesh_early(live, live_host.id, now.plus_mins(5))
        .expect("host ends early");
    board
        .end_sesh_early(upcoming, later_host.id, now.plus_mins(5))
        .expect("host cancels");
    let _ = board.tick(now.plus_mins(20));

    // Assert
    assert_eq!(after_edit, 0, "a maybe is not told about edits");
    assert!(
        board
            .notices_for(on_live.id)
            .iter()
            .any(|n| n.body.contains("ended this sesh early")),
        "a maybe is told when the host ends early"
    );
    assert!(
        board
            .notices_for(on_upcoming.id)
            .iter()
            .any(|n| n.body.contains("cancelled")),
        "a maybe is told when the host cancels"
    );
    assert!(
        board.notices_for(on_short.id).is_empty(),
        "a sesh ending on time sends maybes nothing"
    );
}

#[test]
fn an_ask_shows_how_many_would_join_and_never_who() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let asker = support::person("Riya");
    let keen = support::person("Arjun");
    let undecided = support::person("Leela");
    let text = Description::try_new("Laser cutter basics").expect("valid line");
    let (ask_id, _) = board.post_ask(asker.id, text, now).expect("ask succeeds");

    // Act
    board
        .toggle_would_join(ask_id, keen.id, now)
        .expect("joining an open ask works");
    board
        .toggle_would_join(ask_id, undecided.id, now)
        .expect("joining an open ask works");
    board
        .toggle_would_join(ask_id, undecided.id, now)
        .expect("taking it back works");
    let asker_tap = board.toggle_would_join(ask_id, asker.id, now);
    let ask = board.get_ask(ask_id).expect("the ask is open");

    // Assert
    assert_eq!(
        ask.would_join(),
        2,
        "the asker counts, plus everyone who tapped I'd join and did not take it back"
    );
    assert!(
        asker_tap.is_ok_and(|mutation| mutation == BoardMutation::default()),
        "the asker always counts, so their tap changes nothing"
    );
    let saved = serde_json::to_string(ask).expect("asks serialize");
    assert!(
        !saved.contains("Riya") && !saved.contains("Arjun"),
        "an ask holds no names, only opaque ids"
    );
}

#[test]
fn hosting_an_ask_tells_everyone_who_wanted_it_and_takes_it_off_the_board() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let asker = support::person("Riya");
    let joiner = support::person("Arjun");
    let host = support::person("Meera");
    let text = Description::try_new("Laser cutter basics").expect("valid line");
    let (ask_id, _) = board.post_ask(asker.id, text, now).expect("ask succeeds");
    board
        .toggle_would_join(ask_id, joiner.id, now)
        .expect("joining works");
    board
        .toggle_would_join(ask_id, host.id, now)
        .expect("joining works");
    let start_at = now.plus_mins(3 * 24 * 60);
    let input =
        support::post_input(&host, Some(start_at), start_at.plus_mins(60), 4).answering(ask_id);

    // Act
    let (sesh_id, _) = board
        .post_sesh(input, now)
        .expect("hosting the ask succeeds");
    let after_two_hours = now.plus_mins(120);
    let _ = board.tick(after_two_hours);
    let asker_notices = board.notices_for(asker.id).to_vec();
    let joiner_notices = board.notices_for(joiner.id).to_vec();
    let host_notices = board.notices_for(host.id).to_vec();
    let _ = board.tick(start_at.plus_mins(61));

    // Assert
    assert!(
        board.get_ask(ask_id).is_none(),
        "a hosted ask leaves the board"
    );
    assert!(
        asker_notices.iter().any(|n| n.sesh_id == Some(sesh_id))
            && joiner_notices.iter().any(|n| n.sesh_id == Some(sesh_id)),
        "the asker and everyone who would join are told, with a link to the sesh"
    );
    assert!(
        host_notices.is_empty(),
        "the new host is not told about their own sesh"
    );
    assert!(
        asker_notices
            .iter()
            .all(|n| !n.body.contains("Meera") && !n.title.contains("Meera")),
        "the notice never names the host"
    );
    assert!(
        board.notices_for(asker.id).is_empty(),
        "the notice outlasts the usual hour for a sesh days away, then goes when the sesh ends"
    );
    let totals = board
        .daily_totals()
        .get(&now.format_ist_date())
        .copied()
        .unwrap_or_default();
    assert_eq!(
        (totals.asks_posted, totals.asks_hosted),
        (1, 1),
        "daily totals count asks posted and hosted, with nothing about who"
    );
}

#[test]
fn asks_are_limited_per_person_and_leave_the_board_after_a_week() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let asker = support::person("Riya");
    let other = support::person("Arjun");
    let lines = ["Laser cutter", "Soldering", "Sourdough", "Chess openings"];
    let mut results = Vec::new();

    // Act
    for line in lines {
        let text = Description::try_new(line).expect("valid line");
        results.push(board.post_ask(asker.id, text, now).is_ok());
    }
    let other_text = Description::try_new("Juggling").expect("valid line");
    let (other_id, _) = board
        .post_ask(other.id, other_text, now)
        .expect("someone else can still ask");
    let just_before = board.list_asks("").len();
    let _ = board.tick(now.plus_secs(ASK_TTL_SECS));
    let after_a_week = board.list_asks("").len();
    let gone = board.get_ask(other_id).is_none();

    // Assert
    let mut expected = vec![true; MAX_ASKS_PER_PERSON];
    expected.push(false);
    assert_eq!(
        results, expected,
        "a person can have up to three asks open at once"
    );
    assert_eq!(just_before, 4, "every open ask is on the board");
    assert!(
        after_a_week == 0 && gone,
        "asks leave the board 7 days after they were posted"
    );
}

#[test]
fn an_ask_stays_on_the_board_for_exactly_seven_days() {
    // Arrange
    const SEVEN_DAYS_SECS: u64 = 7 * 24 * 60 * 60;
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let asker = support::person("Riya");
    let text = Description::try_new("Laser cutter").expect("valid line");
    let (ask_id, _) = board
        .post_ask(asker.id, text, now)
        .expect("a first ask is accepted");

    // Act
    let _ = board.tick(now.plus_secs(SEVEN_DAYS_SECS - 1));
    let listed_a_second_before = board.get_ask(ask_id).is_some();
    let _ = board.tick(now.plus_secs(SEVEN_DAYS_SECS));
    let listed_at_seven_days = board.get_ask(ask_id).is_some();

    // Assert
    assert!(
        listed_a_second_before,
        "an ask stays on the board for the whole 7 days"
    );
    assert!(
        !listed_at_seven_days,
        "an ask leaves the board exactly 7 days after it was posted"
    );
}

#[test]
fn saving_a_seat_that_overlaps_a_sesh_you_host_is_refused() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let me = support::person("Riya");
    let other = support::person("Kabir");
    let third = support::person("Meera");
    let mine = now.plus_mins(60);
    support::post(&mut board, &me, Some(mine), mine.plus_mins(60), 3, now)
        .expect("my upcoming sesh posts");
    let clashing = support::post(
        &mut board,
        &other,
        Some(mine.plus_mins(30)),
        mine.plus_mins(90),
        3,
        now,
    )
    .expect("someone else's sesh at the same time posts");
    let later = support::post(
        &mut board,
        &third,
        Some(mine.plus_mins(120)),
        mine.plus_mins(180),
        3,
        now,
    )
    .expect("a later sesh posts");

    // Act
    let into_clash = support::join(&mut board, &me, clashing, now);
    let into_later = support::join(&mut board, &me, later, now);

    // Assert
    assert!(
        matches!(&into_clash, Err(err) if err.to_string().contains("you host a sesh at that time")),
        "a host cannot also hold a seat at the time of their own sesh, got {into_clash:?}"
    );
    assert!(
        into_later.is_ok(),
        "a seat at a time the host is free stays allowed"
    );
}

#[test]
fn scheduling_or_moving_a_sesh_onto_your_seat_is_refused() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let me = support::person("Riya");
    let other = support::person("Kabir");
    let theirs_start = now.plus_mins(120);
    let early = support::post(
        &mut board,
        &me,
        Some(now.plus_mins(30)),
        now.plus_mins(90),
        3,
        now,
    )
    .expect("my early sesh posts");
    let theirs = support::post(
        &mut board,
        &other,
        Some(theirs_start),
        theirs_start.plus_mins(60),
        3,
        now,
    )
    .expect("their sesh posts");
    support::join(&mut board, &me, theirs, now).expect("a seat at another time is allowed");

    // Act
    let clashing_post = support::post(
        &mut board,
        &me,
        Some(theirs_start.plus_mins(30)),
        theirs_start.plus_mins(90),
        3,
        now,
    );
    let longer = board.set_end_time(early, me.id, theirs_start.plus_mins(10), now);
    let moved = board.reschedule_sesh(early, me.id, theirs_start, theirs_start.plus_mins(60), now);
    let after_theirs = support::post(
        &mut board,
        &me,
        Some(theirs_start.plus_mins(60)),
        theirs_start.plus_mins(120),
        3,
        now,
    );

    // Assert
    let refused_for_the_seat = |result: Result<String, String>| matches!(result, Err(message) if message.contains("seat in a sesh at that time"));
    assert!(
        refused_for_the_seat(
            clashing_post
                .map(|id| id.to_string())
                .map_err(|err| err.to_string())
        ),
        "a sesh posted over the seat's time is refused"
    );
    assert!(
        refused_for_the_seat(longer.map(|_| String::new()).map_err(|err| err.to_string())),
        "extending a hosted sesh into the seat's time is refused"
    );
    assert!(
        refused_for_the_seat(moved.map(|_| String::new()).map_err(|err| err.to_string())),
        "moving a hosted sesh onto the seat's time is refused"
    );
    assert!(
        after_theirs.is_ok(),
        "a sesh that starts when the seat's sesh ends stays allowed"
    );
}

#[test]
fn saying_maybe_follows_the_one_place_rule_but_a_live_sesh_can_be_joined() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let me = support::person("Riya");
    let other = support::person("Kabir");
    let third = support::person("Meera");
    let mine = now.plus_mins(60);
    support::post(&mut board, &me, Some(mine), mine.plus_mins(60), 3, now)
        .expect("my upcoming sesh posts");
    let clashing = support::post(
        &mut board,
        &other,
        Some(mine.plus_mins(30)),
        mine.plus_mins(90),
        3,
        now,
    )
    .expect("an upcoming sesh at the same time posts");
    let live_all_evening = support::post(&mut board, &third, None, now.plus_mins(180), 3, now)
        .expect("a live sesh that runs past my start posts");

    // Act
    let maybe = board.say_maybe(clashing, me.id, now);
    let joined_live = support::join(&mut board, &me, live_all_evening, now);

    // Assert
    assert!(
        matches!(&maybe, Err(err) if err.to_string().contains("you host a sesh at that time")),
        "a maybe says the person might come, so it follows the same rule as a seat"
    );
    assert!(
        joined_live.is_ok(),
        "a live sesh is for now, so its seat never clashes with a sesh the person hosts later"
    );
}

#[test]
fn another_hosts_new_time_frees_a_seat_that_clashes_with_your_own_sesh() {
    // Arrange
    let mut board = BoardState::new(TEST_SECRET);
    let now = Timestamp::from_secs(MINUTE_START);
    let asha = support::person("Asha");
    let kabir = support::person("Kabir");
    let zoya = support::person("Zoya");
    let hers = now.plus_mins(120);
    support::post(&mut board, &asha, Some(hers), hers.plus_mins(60), 3, now)
        .expect("Asha's upcoming sesh posts");
    let his = support::post(
        &mut board,
        &kabir,
        Some(now.plus_mins(30)),
        now.plus_mins(90),
        3,
        now,
    )
    .expect("Kabir's earlier sesh posts");
    support::join(&mut board, &asha, his, now).expect("a seat before her own sesh is allowed");

    // Act
    let stretched = board.set_end_time(his, kabir.id, now.plus_mins(150), now);
    let seat_after_stretch = board.seat_held_by(asha.id).map(|(sesh, _)| sesh.id);
    let told = board
        .notices_for(asha.id)
        .iter()
        .any(|notice| notice.body.contains("overlaps a sesh you host"));
    let live = support::post(&mut board, &zoya, None, now.plus_mins(200), 3, now)
        .expect("a live sesh posts");
    support::join(&mut board, &asha, live, now).expect("a live seat never clashes");
    board
        .extend_sesh(live, zoya.id, 30, now)
        .expect("the live host extends");
    let seat_after_live_extend = board.seat_held_by(asha.id).map(|(sesh, _)| sesh.id);

    // Assert
    assert!(
        stretched.is_ok(),
        "a guest never blocks the host from changing their own sesh"
    );
    assert_eq!(
        seat_after_stretch, None,
        "the seat whose new time overlaps Asha's own sesh is freed"
    );
    assert!(told, "and Asha is told why her seat went");
    assert_eq!(
        seat_after_live_extend,
        Some(live),
        "stretching a live sesh frees nobody, since its seats are for now"
    );
}
