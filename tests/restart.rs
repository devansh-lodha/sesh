//! Restarts: the live board saved on shutdown comes back on start, and the saved file
//! never outlives the restart.

use std::time::Duration;

use cs437_saab_hack::domain::{
    Description, EtaMinutes, FirstName, Place, PostSeshInput, SeatCapacity, SeshId, Timestamp,
    UserId,
};
use cs437_saab_hack::{AppConfig, AppState, server, state};

/// Shared test helpers; inside a test-only module so they may use `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use std::path::{Path, PathBuf};

    use cs437_saab_hack::domain::{
        Description, FirstName, Place, PostSeshInput, SeatCapacity, SeshId, Timestamp, UserId,
    };
    use cs437_saab_hack::{AppConfig, AppState};

    /// A scratch directory under `target/` that is removed when the test ends, pass or fail.
    pub(crate) struct ScratchDir(PathBuf);

    impl ScratchDir {
        pub(crate) fn new(name: &str) -> Self {
            let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
            drop(std::fs::remove_dir_all(&dir));
            std::fs::create_dir_all(&dir).expect("scratch directory can be created");
            Self(dir)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            drop(std::fs::remove_dir_all(&self.0));
        }
    }

    pub(crate) fn user(tag: &str) -> UserId {
        UserId::from_verified_subject(&format!("{tag}@iitgn.ac.in"), &[0x5a_u8; 32])
    }

    /// Posts a live sesh hosted by `host` and returns its id.
    pub(crate) async fn post(state: &AppState, host: &str, now: Timestamp) -> SeshId {
        let input = PostSeshInput::new(
            user(host),
            FirstName::try_new(host).expect("valid name"),
            Description::try_new("Reading group").expect("valid description"),
            Place::try_new("Library, 2nd floor").expect("valid place"),
            None,
            None,
            now.plus_mins(90),
            SeatCapacity::try_new(3).expect("valid seats"),
        );
        state
            .act(now, |board| board.post_sesh(input, now))
            .await
            .expect("post succeeds")
    }

    pub(crate) fn fresh_state() -> AppState {
        AppState::new(AppConfig::for_testing())
    }

    /// Runs the real server binary with only `vars` set and waits up to 20 seconds for it
    /// to exit, returning whether it exited successfully. A server that keeps running is
    /// killed and counts as a failure of this check.
    pub(crate) fn run_server_until_exit(vars: &[(&str, &str)]) -> Option<bool> {
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        let mut command = Command::new(env!("CARGO_BIN_EXE_cs437-saab-hack"));
        command
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for &(name, value) in vars {
            command.env(name, value);
        }
        let mut child = command.spawn().expect("the server binary starts");
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(20) {
            if let Some(status) = child.try_wait().expect("the server can be polled") {
                return Some(status.success());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(child.kill());
        drop(child.wait());
        None
    }
}

#[tokio::test]
async fn saved_board_comes_back_after_a_restart_and_ids_keep_counting() {
    // Arrange
    let scratch = support::ScratchDir::new("restart-round-trip");
    let path = scratch.path().join("board.json");
    let now = Timestamp::now();
    let before = support::fresh_state();
    let sesh_id = support::post(&before, "Kabir", now).await;
    let guest = support::user("Meera");
    before
        .act(now, |board| {
            board.join_sesh(
                sesh_id,
                guest,
                FirstName::try_new("Meera").expect("valid name"),
                EtaMinutes::Ten,
                now,
            )
        })
        .await
        .expect("join succeeds");
    let version = before.version();
    let saved = before.snapshot(now).expect("the board can be read");
    state::save_board_snapshot(&path, &saved)
        .await
        .expect("the board saves");

    // Act
    let after = support::fresh_state();
    let loaded = state::take_board_snapshot(&path, now.plus_secs(5)).await;
    after
        .restore(loaded.expect("a fresh save loads"))
        .expect("the board restores");
    let next_id = support::post(&after, "Zoya", now.plus_secs(5)).await;

    // Assert
    assert!(
        !path.exists(),
        "the saved board is deleted as soon as it is read"
    );
    let held = after
        .with_board(|board| board.seat_held_by(guest).map(|(sesh, _)| sesh.id))
        .expect("lock ok");
    assert_eq!(held, Some(sesh_id), "seats survive the restart");
    assert!(
        next_id > sesh_id,
        "new seshes never reuse an id from before the restart"
    );
    assert!(
        after.version() > version,
        "live-update numbering continues, so open pages keep updating"
    );
}

#[tokio::test]
async fn failed_start_keeps_the_saved_board_for_the_next_start() {
    // Arrange: the last run saved a board, and the port the next run needs is taken.
    let scratch = support::ScratchDir::new("restart-failed-start");
    let path = scratch.path().join("board.json");
    let totals = scratch.path().join("totals.json");
    let now = Timestamp::now();
    let before = support::fresh_state();
    let sesh_id = support::post(&before, "Kabir", now).await;
    let saved = before.snapshot(now).expect("the board can be read");
    state::save_board_snapshot(&path, &saved)
        .await
        .expect("the board saves");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a local port is free");
    let port = taken
        .local_addr()
        .expect("the listener has an address")
        .port()
        .to_string();

    // Act
    let snapshot_path = path.to_string_lossy().into_owned();
    let totals_path = totals.to_string_lossy().into_owned();
    let exit = tokio::task::spawn_blocking(move || {
        support::run_server_until_exit(&[
            ("SESH_DEV", "1"),
            ("HOST", "127.0.0.1"),
            ("PORT", &port),
            ("SESH_SNAPSHOT_PATH", &snapshot_path),
            ("SESH_DAILY_TOTALS_PATH", &totals_path),
        ])
    })
    .await
    .expect("the server run finishes");
    drop(taken);
    let next_start = state::take_board_snapshot(&path, now.plus_secs(5)).await;

    // Assert
    assert_eq!(
        exit,
        Some(false),
        "a server that cannot listen stops with an error"
    );
    assert_eq!(
        next_start.and_then(|waiting| {
            let after = support::fresh_state();
            after.restore(waiting).ok()?;
            after
                .with_board(|board| board.get_sesh(sesh_id).map(|sesh| sesh.id))
                .ok()
                .flatten()
        }),
        Some(sesh_id),
        "the saved board waits for the next start instead of being lost"
    );
}

#[tokio::test]
async fn stale_or_unreadable_saves_are_discarded_and_deleted() {
    // Arrange
    let scratch = support::ScratchDir::new("restart-discard");
    let old_path = scratch.path().join("old.json");
    let broken_path = scratch.path().join("broken.json");
    let now = Timestamp::now();
    let before = support::fresh_state();
    let _posted = support::post(&before, "Kabir", now).await;
    let saved = before.snapshot(now).expect("the board can be read");
    state::save_board_snapshot(&old_path, &saved)
        .await
        .expect("the board saves");
    std::fs::write(&broken_path, b"{ not json").expect("write broken file");

    // Act
    let old = state::take_board_snapshot(&old_path, now.plus_mins(16)).await;
    let broken = state::take_board_snapshot(&broken_path, now).await;
    let missing = state::take_board_snapshot(&scratch.path().join("none.json"), now).await;

    // Assert
    assert!(
        old.is_none(),
        "a board saved more than 15 minutes ago is not brought back"
    );
    assert!(broken.is_none(), "an unreadable save starts an empty board");
    assert!(missing.is_none(), "no save means an empty board");
    assert!(
        !old_path.exists() && !broken_path.exists(),
        "discarded saves are deleted, so names never linger on disk"
    );
}

#[test]
fn snapshot_reads_back_exactly_what_was_saved() {
    // Arrange
    let config = AppConfig::for_testing();
    let state = AppState::new(config);
    let now = Timestamp::from_secs(1_800_000_000);
    let input = PostSeshInput::new(
        UserId::from_verified_subject("host@iitgn.ac.in", &[0x5a_u8; 32]),
        FirstName::try_new("Kabir").expect("valid name"),
        Description::try_new("Jam session, all welcome").expect("valid description"),
        Place::try_new("Amphitheatre").expect("valid place"),
        None,
        None,
        now.plus_mins(60),
        SeatCapacity::try_new(20).expect("20 seats are valid"),
    );
    let posted = state
        .with_board_mut(|board| board.post_sesh(input, now))
        .expect("lock ok")
        .expect("post succeeds");
    let asked = Description::try_new("Laser cutter basics").expect("valid line");
    state
        .with_board_mut(|board| {
            board.post_ask(
                UserId::from_verified_subject("asker@iitgn.ac.in", &[0x5a_u8; 32]),
                asked,
                now,
            )
        })
        .expect("lock ok")
        .expect("ask succeeds");
    let snapshot = state.snapshot(now).expect("the board can be read");

    // Act
    let json = serde_json::to_string(&snapshot).expect("snapshots serialize");
    let parsed: cs437_saab_hack::domain::BoardSnapshot =
        serde_json::from_str(&json).expect("snapshots parse");
    let from_older_server = json.replace(r#""capacity":20"#, r#""capacity":null"#);
    let older: cs437_saab_hack::domain::BoardSnapshot =
        serde_json::from_str(&from_older_server).expect("an older save still parses");

    // Assert
    assert_eq!(
        parsed, snapshot,
        "nothing changes on the way to disk and back"
    );
    assert_eq!(posted.0, SeshId::new(1), "the first sesh gets id 1");
    assert!(
        json.contains(r#""capacity":20"#),
        "a sesh's seats are saved as a number"
    );
    assert!(
        json.contains("Laser cutter basics"),
        "open asks are saved with the board, so a deploy never drops them"
    );
    assert_eq!(
        older, snapshot,
        "a sesh saved as open to anyone by an older server comes back with the most seats"
    );
}

#[tokio::test]
async fn stalled_upload_never_holds_up_saving_the_board() {
    // Arrange
    let scratch = support::ScratchDir::new("restart-stalled-upload");
    let path = scratch.path().join("board.json");
    let mut config = AppConfig::for_testing();
    config.board_snapshot_path = Some(path.clone());
    let app_state = AppState::new(config);
    support::post(&app_state, "Kabir", Timestamp::now()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port is free");
    let address = listener.local_addr().expect("the listener has an address");
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let stop = async move {
        drop(stop_rx.await);
    };
    let serving = tokio::spawn(server::serve(
        listener,
        app_state,
        stop,
        Duration::from_millis(300),
    ));
    let stalled = tokio::net::TcpStream::connect(address)
        .await
        .expect("the server accepts connections");
    stalled
        .writable()
        .await
        .expect("the connection is writable");
    let partial = b"POST /auth/dev HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 100\r\n\r\nemail=a";
    stalled
        .try_write(partial)
        .expect("the start of the upload is sent");
    // Let the server read the headers and start waiting for the rest of the body.
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Act
    stop_tx.send(()).expect("the server is still running");
    let finished = tokio::time::timeout(Duration::from_secs(5), serving).await;

    // Assert
    assert!(
        finished.is_ok(),
        "an upload that never finishes cannot keep the server from stopping"
    );
    assert!(
        path.exists(),
        "the live board is saved even while an upload is stalled"
    );
    drop(stalled);
}

#[tokio::test]
async fn start_without_a_saved_board_never_reuses_an_earlier_sesh_id() {
    // Arrange
    let first_start = Timestamp::from_secs(1_800_000_000);
    let first_run = support::fresh_state();
    first_run
        .with_board_mut(|board| board.start_ids_from_clock(first_start))
        .expect("lock ok");
    let mut earlier = Vec::new();
    for host in ["Kabir", "Meera", "Zoya"] {
        earlier.push(support::post(&first_run, host, first_start).await);
    }

    // Act
    let restart = first_start.plus_secs(30);
    let second_run = support::fresh_state();
    second_run
        .with_board_mut(|board| board.start_ids_from_clock(restart))
        .expect("lock ok");
    let later = support::post(&second_run, "Kabir", restart).await;

    // Assert
    assert!(
        earlier.iter().all(|id| later > *id),
        "a sesh posted after a restart with no saved board never takes an earlier sesh's id, so an old link never opens someone else's sesh"
    );
}
