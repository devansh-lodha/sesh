//! Daily totals persistence: saved atomically, and an unreadable file is kept, never overwritten.

use std::path::PathBuf;

use cs437_saab_hack::domain::{
    Description, FirstName, Place, PostSeshInput, SeatCapacity, Timestamp, UserId,
};
use cs437_saab_hack::{AppConfig, AppState, state};

/// Shared test helpers; inside a test-only module so they may use `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use std::path::{Path, PathBuf};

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
}

#[tokio::test]
async fn load_daily_totals_unreadable_file_is_moved_aside_and_starts_empty() {
    // Arrange
    let scratch = support::ScratchDir::new("totals-corrupt");
    let path = scratch.path().join("daily_totals.json");
    std::fs::write(&path, b"{ not json").expect("write corrupt file");

    // Act
    let totals = state::load_daily_totals(&path)
        .await
        .expect("an unreadable file is handled, not fatal");

    // Assert
    assert!(totals.is_empty(), "the server starts with empty totals");
    assert!(!path.exists(), "the corrupt file is moved out of the way");
    let kept: Vec<PathBuf> = std::fs::read_dir(scratch.path())
        .expect("scratch directory is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    let preserved = kept
        .iter()
        .any(|candidate| std::fs::read(candidate).is_ok_and(|bytes| bytes == b"{ not json"));
    assert!(
        preserved,
        "the original bytes are preserved so pilot data can be recovered"
    );
}

#[tokio::test]
async fn persisted_totals_round_trip_through_disk() {
    // Arrange
    let scratch = support::ScratchDir::new("totals-round-trip");
    let path = scratch.path().join("nested").join("daily_totals.json");
    let mut config = AppConfig::for_testing();
    config.daily_totals_path = Some(path.clone());
    let secret = config.hmac_secret;
    let app_state = AppState::new(config);
    let now = Timestamp::now();
    let input = PostSeshInput::new(
        UserId::from_verified_subject("host@iitgn.ac.in", &secret),
        FirstName::try_new("Host").expect("valid name"),
        Description::try_new("Counted sesh").expect("valid description"),
        Place::try_new("Library").expect("valid place"),
        None,
        None,
        now.plus_mins(60),
        SeatCapacity::try_new(2).expect("valid seats"),
    );
    app_state
        .with_board_mut(|board| board.post_sesh(input, now))
        .expect("lock ok")
        .expect("post succeeds");

    // Act
    app_state.persist_daily_totals().await;
    let reloaded = state::load_daily_totals(&path)
        .await
        .expect("saved totals load back");

    // Assert
    let today = reloaded
        .get(&now.format_ist_date())
        .copied()
        .expect("today's totals were saved");
    assert_eq!(today.seshes, 1, "the posted sesh is counted on disk");
    assert!(
        !path.with_extension("json.tmp").exists(),
        "the temporary file is renamed into place, never left behind"
    );
}
