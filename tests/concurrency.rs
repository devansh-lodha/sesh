//! Concurrency tests verifying that race conditions on the last seat or overlapping seshes are impossible.

use tokio::task::JoinSet;

use cs437_saab_hack::domain::{
    Description, EtaMinutes, FirstName, Place, PostSeshInput, SeatCapacity, Timestamp, UserId,
};
use cs437_saab_hack::{AppConfig, AppState};

#[tokio::test]
async fn two_people_can_never_both_get_the_last_seat() {
    // Arrange
    let config = AppConfig::for_testing();
    let secret = config.hmac_secret;
    let state = AppState::new(config);
    let now = Timestamp::now();

    let host_id = UserId::from_verified_subject("host@iitgn.ac.in", &secret);
    let host_name = FirstName::try_new("Host").expect("valid host name");
    let input = PostSeshInput::new(
        host_id,
        host_name,
        Description::try_new("Single seat sesh").expect("valid desc"),
        Place::try_new("AB 7/103").expect("valid place"),
        None,
        None,
        now.plus_mins(60),
        SeatCapacity::try_new(1).expect("single seat"),
    );

    let (sesh_id, _) = state
        .with_board_mut(|board| board.post_sesh(input, now))
        .expect("lock ok")
        .expect("post ok");

    // Act: 10 people simultaneously attempt to claim the 1 available seat
    let mut set = JoinSet::new();
    for idx in 0_u32..10_u32 {
        let state_clone = state.clone();
        set.spawn(async move {
            let uid = UserId::from_verified_subject(&format!("user{idx}@iitgn.ac.in"), &secret);
            let name = FirstName::try_new(&format!("User{idx}")).expect("valid name");
            state_clone
                .with_board_mut(|board| board.join_sesh(sesh_id, uid, name, EtaMinutes::Five, now))
                .expect("lock ok")
                .is_ok()
        });
    }

    let mut successes = 0_usize;
    while let Some(res) = set.join_next().await {
        if res.expect("task should not panic") {
            successes = successes.saturating_add(1);
        }
    }

    // Assert: exactly 1 joiner succeeded and seats_left is 0
    assert_eq!(
        successes, 1,
        "exactly one concurrent caller must win the final seat"
    );
    let seats_left = state
        .with_board(|board| {
            board
                .get_sesh(sesh_id)
                .and_then(cs437_saab_hack::domain::Sesh::seats_left)
        })
        .expect("lock ok");
    assert_eq!(
        seats_left,
        Some(0),
        "sesh must have 0 seats left after race"
    );
}
