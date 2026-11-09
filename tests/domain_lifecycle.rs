//! Deterministic domain tests covering sesh, seat, timer, code, and notice rules.

use cs437_saab_hack::domain::sesh::{CODE_GRACE_SECS, MAX_WRONG_CODES};
use cs437_saab_hack::domain::{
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
    use cs437_saab_hack::AppError;
    use cs437_saab_hack::domain::{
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
        let input = PostSeshInput::new(
            host.id,
            host.name.clone(),
            Description::try_new("Working through CS437 problem set 3")?,
            Place::try_new("Library, 2nd floor")?,
            FinderNote::parse_optional(Some("window table"))?,
            start_at,
            end_at,
            SeatCapacity::try_new(seats)?,
        );
        board.post_sesh(input, now).map(|(id, _)| id)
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
}

#[test]
fn blocking_and_unblocking_a_person_controls_all_seshes_by_that_host() {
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
        .block_seat_holder(first_sesh, host.id, seat_id, now)
        .expect("host blocks seat holder");
    let join_second_while_blocked = support::join(&mut board, &guest, second_sesh, now);
    let _ = board.unblock_user(host.id, guest.id);
    let join_second_after_unblock = support::join(&mut board, &guest, second_sesh, now);

    // Assert
    assert!(
        join_second_while_blocked.is_err(),
        "a blocked person cannot join any other sesh by the same host"
    );
    assert!(
        join_second_after_unblock.is_ok(),
        "unblocking lets them join the host's seshes again"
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
