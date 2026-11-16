//! Randomized checks: thousands of random actions by several people, with the board's
//! promises checked after every step and a save-and-restore round trip at the end.
//!
//! The generator is seeded, so a failure names its seed and replays exactly.

use sesh::domain::{BoardSnapshot, BoardState, Timestamp};

/// The generator, the cast, and the checks; inside a test-only module so they may use
/// `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use std::collections::BTreeSet;

    use sesh::domain::sesh::MAX_WRONG_CODES;
    use sesh::domain::{
        ArrivalCode, BoardState, Description, EtaMinutes, FinderNote, FirstName, Place,
        PostSeshInput, SeatCapacity, SeshId, Timestamp, UserId,
    };

    pub(crate) const SECRET: [u8; 32] = [0x2a_u8; 32];
    const PEOPLE: [&str; 6] = ["Asha", "Kabir", "Meera", "Rohan", "Zoya", "Dev"];
    /// Unseen notices kept per person, as the board promises.
    const MAX_NOTICES: usize = 10;
    /// Seshes one person can have on the board at once, as the board promises (S38).
    const MAX_HOSTED: usize = 3;

    /// xorshift64*: tiny, deterministic, and good enough to explore the state space.
    pub(crate) struct Rng(pub(crate) u64);

    impl Rng {
        const fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12_u32;
            x ^= x << 25_u32;
            x ^= x >> 27_u32;
            self.0 = x;
            x.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        pub(crate) fn below(&mut self, bound: u64) -> u64 {
            self.next().checked_rem(bound).unwrap_or(0)
        }

        fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
            let len = u64::try_from(items.len()).unwrap_or(u64::MAX);
            let idx = usize::try_from(self.below(len)).ok()?;
            items.get(idx)
        }
    }

    pub(crate) struct Person {
        id: UserId,
        name: FirstName,
    }

    pub(crate) fn people() -> Vec<Person> {
        let mut out = Vec::new();
        for tag in PEOPLE {
            out.push(Person {
                id: UserId::from_verified_subject(&format!("{tag}@iitgn.ac.in"), &SECRET),
                name: FirstName::try_new(tag).expect("test names are valid"),
            });
        }
        out
    }

    fn post_input(rng: &mut Rng, host: &Person, now: Timestamp) -> PostSeshInput {
        let start_at =
            (rng.below(3) == 0).then(|| now.plus_mins(rng.below(240).saturating_add(20)));
        let start = start_at.unwrap_or(now);
        let capacity = match rng.below(5) {
            0 => SeatCapacity::try_new(20).expect("20 seats are valid"),
            n => {
                SeatCapacity::try_new(u8::try_from(n).unwrap_or(1)).expect("1 to 4 seats are valid")
            }
        };
        PostSeshInput::new(
            host.id,
            host.name.clone(),
            Description::try_new("Problem set grind").expect("valid description"),
            Place::try_new("Library, 2nd floor").expect("valid place"),
            FinderNote::parse_optional(Some("window table")).expect("valid note"),
            start_at,
            start.plus_mins(rng.below(240).saturating_add(15)),
            capacity,
        )
    }

    /// One random action. Failures are expected and ignored: the board must refuse bad
    /// actions without breaking any promise.
    pub(crate) fn act(board: &mut BoardState, rng: &mut Rng, cast: &[Person], now: Timestamp) {
        let Some(who) = rng.pick(cast) else {
            return;
        };
        let ids: Vec<SeshId> = {
            let (live, upcoming) = board.list_board("");
            live.iter()
                .chain(upcoming.iter())
                .map(|sesh| sesh.id)
                .collect()
        };
        let target = rng.pick(&ids).copied();
        let eta = match rng.below(3) {
            0 => EtaMinutes::Five,
            1 => EtaMinutes::Ten,
            _ => EtaMinutes::Fifteen,
        };
        match (rng.below(15), target) {
            (0 | 1, _) => {
                let input = post_input(rng, who, now);
                drop(board.post_sesh(input, now));
            }
            (2 | 3, Some(id)) => drop(board.join_sesh(id, who.id, who.name.clone(), eta, now)),
            (4, Some(id)) => drop(board.leave_sesh(id, who.id, now)),
            (5, Some(id)) => {
                let code = board.get_sesh(id).and_then(|sesh| {
                    let seat = sesh.seats.iter().find(|s| s.user_id == who.id)?;
                    let codes = sesh.current_arrival_codes(board.hmac_secret(), now);
                    codes
                        .iter()
                        .find(|(seat_id, _)| *seat_id == seat.id)
                        .map(|(_, code)| *code)
                });
                // Sometimes the right code, sometimes a guess.
                let guess = ArrivalCode::parse_input("123").expect("valid code");
                let typed = if rng.below(2) == 0 {
                    code.unwrap_or(guess)
                } else {
                    guess
                };
                drop(board.confirm_arrival_by_code(id, who.id, typed, now));
            }
            (6, Some(id)) => {
                let seat = board
                    .get_sesh(id)
                    .and_then(|sesh| sesh.seats.first().map(|seat| seat.id));
                if let Some(seat_id) = seat {
                    if rng.below(2) == 0 {
                        drop(board.confirm_arrival_by_host(id, who.id, seat_id, now));
                    } else {
                        drop(board.remove_seat_holder(id, who.id, seat_id, now));
                    }
                }
            }
            (7, Some(id)) => {
                let place = Place::try_new("AB 7/103").expect("valid place");
                drop(board.check_in_sesh(id, who.id, place, now));
            }
            (8, Some(id)) => drop(board.extend_sesh(id, who.id, rng.below(800), now)),
            (9, Some(id)) => {
                let end = now.plus_mins(rng.below(600));
                drop(board.set_end_time(id, who.id, end, now));
            }
            (10, Some(id)) => {
                if rng.below(2) == 0 {
                    drop(board.report_cant_find_host(id, who.id, now));
                } else {
                    drop(board.confirm_host_present(id, who.id, now));
                }
            }
            (11, Some(id)) => drop(board.end_sesh_early(id, who.id, now)),
            (13, Some(id)) => {
                let start = now.plus_mins(rng.below(600));
                let end = start.plus_mins(rng.below(240).saturating_add(30));
                drop(board.reschedule_sesh(id, who.id, start, end, now));
            }
            (14, Some(id)) => drop(board.say_maybe(id, who.id, now)),
            (12, _) => {
                if rng.below(4) == 0 {
                    let _ = board.end_all_user_activity(who.id, now);
                } else {
                    drop(board.take_notices(who.id));
                }
            }
            _ => {}
        }
    }

    /// Every promise the board makes, checked against its current state.
    pub(crate) fn check(
        board: &BoardState,
        cast: &[Person],
        now: Timestamp,
        seed: u64,
        step: usize,
    ) {
        let at = format!("seed {seed}, step {step}");
        let (live, upcoming) = board.list_board("");
        let all: Vec<_> = live.iter().chain(upcoming.iter()).collect();

        let mut seat_ids = BTreeSet::new();
        let mut seat_holders = BTreeSet::new();
        for sesh in &all {
            assert!(
                sesh.start_at < sesh.end_at,
                "{at}: a sesh starts before it ends"
            );
            assert!(
                sesh.end_at > now,
                "{at}: a sesh past its end is gone after a tick"
            );
            assert!(
                sesh.seats.len() <= sesh.capacity.as_usize(),
                "{at}: a sesh never holds more people than its seats"
            );
            for seat in &sesh.seats {
                assert!(seat_ids.insert(seat.id), "{at}: seat ids are never reused");
                assert!(
                    seat_holders.insert(seat.user_id),
                    "{at}: nobody holds two seats at once"
                );
                assert_ne!(
                    seat.user_id, sesh.host_id,
                    "{at}: hosts never sit in their own sesh"
                );
                assert!(
                    !sesh.removed.contains(&seat.user_id),
                    "{at}: someone the host removed cannot be back in"
                );
            }
            if sesh.is_live() {
                assert!(
                    board.seat_held_by(sesh.host_id).is_none(),
                    "{at}: hosting a live sesh means holding no seat elsewhere"
                );
            }
            let booked_twice = board.seat_held_by(sesh.host_id).is_some_and(|(held, _)| {
                held.is_scheduled() && held.overlaps(sesh.start_at, sesh.end_at)
            });
            assert!(
                !booked_twice,
                "{at}: nobody hosts a sesh and holds a seat in an upcoming one at the same time"
            );
            for &used in sesh.wrong_codes.values() {
                assert!(
                    used <= MAX_WRONG_CODES,
                    "{at}: nobody gets more than five code tries in a sesh"
                );
            }
        }

        for person in cast {
            let hosted = board.seshes_hosted_by(person.id);
            assert!(
                hosted.len() <= MAX_HOSTED,
                "{at}: nobody has more than three seshes on the board"
            );
            let live_hosted = hosted.iter().filter(|sesh| sesh.is_live()).count();
            assert!(
                live_hosted <= 1,
                "{at}: nobody hosts two live seshes at once, even after an early check-in"
            );
            for (idx, first) in hosted.iter().enumerate() {
                for second in hosted.iter().skip(idx.saturating_add(1)) {
                    assert!(
                        first.end_at <= second.start_at || second.end_at <= first.start_at,
                        "{at}: one person's seshes never overlap in time"
                    );
                }
            }
            let notices = board.notices_for(person.id);
            assert!(
                notices.len() <= MAX_NOTICES,
                "{at}: unseen notices are capped"
            );
            for notice in notices {
                if let Some(id) = notice.sesh_id {
                    assert!(
                        board.get_sesh(id).is_some(),
                        "{at}: a notice never links to a sesh that has ended"
                    );
                }
            }
        }
    }

    pub(crate) fn snapshot_json(board: &BoardState, now: Timestamp) -> String {
        serde_json::to_string(&board.to_snapshot(7, now)).expect("snapshots serialize")
    }
}

const RUNS: u64 = 64;
const STEPS: usize = 400;

#[test]
fn random_actions_never_break_the_boards_promises() {
    let cast = support::people();
    for seed in 1..=RUNS {
        // Arrange
        let mut rng = support::Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut board = BoardState::new(support::SECRET);
        let mut now = Timestamp::from_secs(1_800_000_000);

        for step in 0..STEPS {
            // Act
            support::act(&mut board, &mut rng, &cast, now);
            if rng.below(4) == 0 {
                now = now.plus_secs(rng.below(1_200));
            }
            let _ = board.tick(now);

            // Assert
            support::check(&board, &cast, now, seed, step);
        }

        // A save and restore changes nothing.
        let saved = support::snapshot_json(&board, now);
        let parsed: BoardSnapshot = serde_json::from_str(&saved).expect("snapshots parse");
        let mut restored = BoardState::new(support::SECRET);
        restored.restore(parsed);
        assert_eq!(
            support::snapshot_json(&restored, now),
            saved,
            "seed {seed}: a restored board is the board that was saved"
        );
    }
}
