//! Shared application state, live-update broadcast, and the two files that outlive a
//! restart: anonymous daily totals, and the live board saved for the next start.

use std::collections::{BTreeMap, VecDeque};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinSet;

use crate::config::AppConfig;
use crate::domain::{
    BoardMutation, BoardSnapshot, BoardState, DailyTotals, SeshId, Timestamp, UserId,
};
use crate::error::AppError;

/// How many recent changes are remembered for pages that reconnect after missing some.
const RECENT_CHANGES: usize = 256;

/// A saved board older than this is discarded: its seshes have mostly ended, and restoring
/// them would only bring back stale notices.
const MAX_SNAPSHOT_AGE_SECS: u64 = 900;

/// How long a calendar link Google stopped accepting is remembered while Sesh waits for the
/// device holding it to come back (1 day).
const REJECTED_LINK_SECS: u64 = 86_400;

/// A change pages may need to show, numbered so a reconnecting page can tell it missed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LiveEvent {
    /// Monotonic change counter; pages remember the last one they saw.
    pub version: u64,
    /// The sesh that changed, or `None` when the change may touch the whole board.
    pub scope: Option<SeshId>,
}

/// Shared state cloned cheaply across Axum handlers and background tasks.
#[derive(Debug, Clone)]
pub struct AppState {
    inner: Arc<AppStateInner>,
}

#[derive(Debug)]
struct AppStateInner {
    config: AppConfig,
    board: RwLock<BoardState>,
    // Latest change number; open pages wait on it.
    version: watch::Sender<u64>,
    // Recent changes, oldest first, so a page can catch up on exactly what it missed.
    recent: std::sync::Mutex<VecDeque<LiveEvent>>,
    shutdown: watch::Sender<bool>,
    // Serializes writes of the totals file so two saves never interleave.
    persist_lock: Mutex<()>,
    // Short background jobs, such as calendar syncs, tracked so shutdown can wait for them.
    background: std::sync::Mutex<JoinSet<()>>,
    // Fingerprints of calendar links Google stopped accepting, kept until the device holding
    // one comes back and the link is cleared from it. Nothing here names a person.
    rejected_calendar_links: std::sync::Mutex<BTreeMap<[u8; 32], Timestamp>>,
}

impl AppState {
    /// Creates application state with empty daily totals.
    #[must_use]
    pub fn new(config: AppConfig) -> Self {
        Self::with_daily_totals(config, BTreeMap::new())
    }

    /// Creates application state seeded with previously saved anonymous daily totals.
    #[must_use]
    pub fn with_daily_totals(config: AppConfig, totals: BTreeMap<String, DailyTotals>) -> Self {
        let board = BoardState::with_daily_totals(config.hmac_secret, totals);
        let (version, _) = watch::channel(0);
        let (shutdown, _) = watch::channel(false);

        Self {
            inner: Arc::new(AppStateInner {
                config,
                board: RwLock::new(board),
                version,
                recent: std::sync::Mutex::new(VecDeque::with_capacity(RECENT_CHANGES)),
                shutdown,
                persist_lock: Mutex::new(()),
                background: std::sync::Mutex::new(JoinSet::new()),
                rejected_calendar_links: std::sync::Mutex::new(BTreeMap::new()),
            }),
        }
    }

    /// Returns a reference to the application configuration.
    #[must_use]
    pub fn config(&self) -> &AppConfig {
        &self.inner.config
    }

    /// Returns the number of the latest published change.
    #[must_use]
    pub fn version(&self) -> u64 {
        *self.inner.version.borrow()
    }

    /// Subscribes to change numbers so a long-poll request can wait for the next change.
    #[must_use]
    pub fn subscribe_version(&self) -> watch::Receiver<u64> {
        self.inner.version.subscribe()
    }

    /// Returns the scopes of every change after `seen`, or `None` when some of them are no
    /// longer remembered and the page should assume everything changed.
    #[must_use]
    pub fn changes_since(&self, seen: u64) -> Option<Vec<Option<SeshId>>> {
        let recent = self.inner.recent.lock().ok()?;
        let oldest = recent.front()?.version;
        if oldest > seen.saturating_add(1) {
            return None;
        }
        let mut scopes: Vec<Option<SeshId>> = Vec::new();
        for event in recent.iter() {
            if event.version > seen {
                scopes.push(event.scope);
            }
        }
        drop(recent);
        Some(scopes)
    }

    /// Subscribes to the shutdown signal so long-lived requests can finish early.
    #[must_use]
    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.inner.shutdown.subscribe()
    }

    /// Tells long-lived requests and background tasks that the server is stopping.
    pub fn begin_shutdown(&self) {
        self.inner.shutdown.send_modify(|stopping| *stopping = true);
    }

    /// Runs a short task in the background, tracked so shutdown can wait for it.
    pub fn spawn_background(&self, task: impl Future<Output = ()> + Send + 'static) {
        let Ok(mut tasks) = self.inner.background.lock() else {
            tracing::error!("background task list lock poisoned");
            return;
        };
        // Collecting finished tasks here keeps the list down to work still running.
        while let Some(finished) = tasks.try_join_next() {
            if let Err(err) = finished {
                tracing::error!(error = %err, "background task failed");
            }
        }
        drop(tasks.spawn(task));
        drop(tasks);
    }

    /// Waits up to `limit` for every background task started so far, then stops any that
    /// are still running. Tasks started afterwards are tracked afresh.
    pub async fn wait_for_background(&self, limit: Duration) {
        let taken: Option<JoinSet<()>> = self
            .inner
            .background
            .lock()
            .ok()
            .map(|mut tasks| std::mem::take(&mut *tasks));
        let Some(mut tasks) = taken else {
            tracing::error!("background task list lock poisoned");
            return;
        };
        let drained = tokio::time::timeout(limit, async {
            while let Some(joined) = tasks.join_next().await {
                if let Err(err) = joined {
                    tracing::error!(error = %err, "background task failed");
                }
            }
        })
        .await;
        if drained.is_err() {
            tracing::warn!(
                left = tasks.len(),
                "stopping background tasks that did not finish in time"
            );
            tasks.abort_all();
        }
    }

    /// Remembers that Google stopped accepting the calendar link with this fingerprint, so
    /// the next response to the device holding it can clear it.
    pub fn reject_calendar_link(&self, fingerprint: [u8; 32], now: Timestamp) {
        let Ok(mut rejected) = self.inner.rejected_calendar_links.lock() else {
            tracing::error!("rejected calendar links lock poisoned");
            return;
        };
        rejected.retain(|_, at| now.secs_since(*at) <= REJECTED_LINK_SECS);
        rejected.insert(fingerprint, now);
        drop(rejected);
    }

    /// Whether the calendar link with this fingerprint was rejected. Asking forgets it, since
    /// the caller is about to clear the link.
    #[must_use]
    pub fn take_rejected_calendar_link(&self, fingerprint: [u8; 32]) -> bool {
        self.inner
            .rejected_calendar_links
            .lock()
            .is_ok_and(|mut rejected| rejected.remove(&fingerprint).is_some())
    }

    /// Executes a read-only closure against the in-memory [`BoardState`].
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Internal`] if the state lock is poisoned.
    pub fn with_board<R>(&self, f: impl FnOnce(&BoardState) -> R) -> Result<R, AppError> {
        let guard = self
            .inner
            .board
            .read()
            .map_err(|_poison| AppError::Internal(String::from("board state lock poisoned")))?;
        Ok(f(&guard))
    }

    /// Executes a mutating closure against the in-memory [`BoardState`].
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Internal`] if the state lock is poisoned.
    pub fn with_board_mut<R>(&self, f: impl FnOnce(&mut BoardState) -> R) -> Result<R, AppError> {
        let mut guard = self
            .inner
            .board
            .write()
            .map_err(|_poison| AppError::Internal(String::from("board state lock poisoned")))?;
        Ok(f(&mut guard))
    }

    /// Advances timers, runs one domain action under the same lock, and publishes what
    /// changed, so timer effects are never lost even when the action fails.
    ///
    /// # Errors
    ///
    /// Returns the action's [`AppError`], or [`AppError::Internal`] if the lock is poisoned.
    pub async fn act<T>(
        &self,
        now: Timestamp,
        action: impl FnOnce(&mut BoardState) -> Result<(T, BoardMutation), AppError>,
    ) -> Result<T, AppError> {
        let (ticked, outcome) = self.with_board_mut(|board| {
            let ticked = board.tick(now);
            (ticked, action(board))
        })?;
        match outcome {
            Ok((value, mutation)) => {
                self.publish(ticked.merge(mutation)).await;
                Ok(value)
            }
            Err(err) => {
                self.publish(ticked).await;
                Err(err)
            }
        }
    }

    /// Advances timers and renders a view under the same lock. The view receives mutable
    /// access so it can consume the viewer's one-time notices.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Internal`] if the state lock is poisoned.
    pub async fn render<R>(
        &self,
        now: Timestamp,
        view: impl FnOnce(&mut BoardState) -> R,
    ) -> Result<R, AppError> {
        let (ticked, out) = self.with_board_mut(|board| {
            let ticked = board.tick(now);
            (ticked, view(board))
        })?;
        self.publish(ticked).await;
        Ok(out)
    }

    /// Queues a one-time notice explaining why an action did not complete.
    pub fn flash(&self, user_id: UserId, now: Timestamp, title: &str, body: &str) {
        if let Err(err) = self.with_board_mut(|board| board.push_flash(user_id, now, title, body)) {
            tracing::error!(error = %err, "failed to queue notice");
        }
    }

    /// Advances the board timers as of `now` and publishes any resulting changes.
    pub async fn tick_at(&self, now: Timestamp) {
        match self.with_board_mut(|board| board.tick(now)) {
            Ok(mutation) => self.publish(mutation).await,
            Err(err) => tracing::error!(error = %err, "board tick failed"),
        }
    }

    /// Records a change for open pages and saves the daily totals when they changed.
    pub async fn publish(&self, mutation: BoardMutation) {
        if mutation.changed {
            self.record_change(mutation.scope);
        }
        if mutation.totals_updated {
            self.persist_daily_totals().await;
        }
    }

    fn record_change(&self, scope: Option<SeshId>) {
        let Ok(mut recent) = self.inner.recent.lock() else {
            tracing::error!("live update buffer lock poisoned");
            return;
        };
        // The buffer lock orders concurrent publishers, so versions match buffer order.
        let version = self.version().wrapping_add(1);
        recent.push_back(LiveEvent { version, scope });
        if recent.len() > RECENT_CHANGES {
            recent.pop_front();
        }
        self.inner.version.send_replace(version);
        drop(recent);
    }

    /// Captures the live board and the live-update version for the next start.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Internal`] if the board lock is poisoned.
    pub fn snapshot(&self, now: Timestamp) -> Result<BoardSnapshot, AppError> {
        let version = self.version();
        self.with_board(|board| board.to_snapshot(version, now))
    }

    /// Restores a board saved before a restart and continues its live-update numbering,
    /// so pages left open across the restart keep updating.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Internal`] if the board lock is poisoned.
    pub fn restore(&self, snapshot: BoardSnapshot) -> Result<(), AppError> {
        let version = snapshot.version();
        self.with_board_mut(|board| board.restore(snapshot))?;
        self.inner.version.send_replace(version);
        Ok(())
    }

    /// Saves the anonymous daily totals with an atomic write-and-rename.
    pub async fn persist_daily_totals(&self) {
        let Some(path) = self.inner.config.daily_totals_path.as_deref() else {
            return;
        };
        // An async mutex is the intended tool for serializing async file writes.
        let _writing = self.inner.persist_lock.lock().await;
        let snapshot = match self.with_board(|board| board.daily_totals().clone()) {
            Ok(snapshot) => snapshot,
            Err(err) => {
                tracing::error!(error = %err, "failed to read daily totals for saving");
                return;
            }
        };
        if let Err(err) = write_json_atomically(path, &snapshot).await {
            tracing::error!(error = %err, path = %path.display(), "failed to save daily totals");
        }
    }
}

/// Loads saved daily totals. A file that cannot be parsed is moved aside rather than
/// overwritten, so pilot data is never silently lost.
///
/// # Errors
///
/// Returns the I/O error if the file exists but cannot be read or moved aside.
pub async fn load_daily_totals(
    path: &Path,
) -> Result<BTreeMap<String, DailyTotals>, std::io::Error> {
    let bytes = match tokio::fs::read(path).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(err) => return Err(err),
    };
    match serde_json::from_slice(&bytes) {
        Ok(totals) => Ok(totals),
        Err(err) => {
            let aside = path.with_extension(format!("corrupt-{}.json", Timestamp::now().as_secs()));
            tokio::fs::rename(path, &aside).await?;
            tracing::warn!(
                error = %err,
                path = %path.display(),
                moved_to = %aside.display(),
                "daily totals file was unreadable and has been moved aside"
            );
            Ok(BTreeMap::new())
        }
    }
}

/// Saves the live board for the next start, replacing any older save atomically.
///
/// # Errors
///
/// Returns the I/O error if the file cannot be written.
pub async fn save_board_snapshot(
    path: &Path,
    snapshot: &BoardSnapshot,
) -> Result<(), std::io::Error> {
    write_json_atomically(path, snapshot).await
}

/// Reads the board the previous run saved, deleting the file first so names and places
/// never linger on disk. Returns `None` when there is no save, or it is unreadable or
/// more than 15 minutes old.
pub async fn take_board_snapshot(path: &Path, now: Timestamp) -> Option<BoardSnapshot> {
    let bytes = match tokio::fs::read(path).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return None,
        Err(err) => {
            tracing::warn!(error = %err, path = %path.display(), "cannot read the saved board");
            return None;
        }
    };
    if let Err(err) = tokio::fs::remove_file(path).await {
        tracing::warn!(error = %err, path = %path.display(), "cannot delete the saved board");
    }
    let snapshot: BoardSnapshot = match serde_json::from_slice(&bytes) {
        Ok(snapshot) => snapshot,
        Err(err) => {
            tracing::warn!(error = %err, "the saved board is unreadable, so the board starts empty");
            return None;
        }
    };
    let age = now.secs_since(snapshot.saved_at());
    if age > MAX_SNAPSHOT_AGE_SECS {
        tracing::info!(
            age_secs = age,
            "the saved board is too old, so the board starts empty"
        );
        return None;
    }
    Some(snapshot)
}

async fn write_json_atomically<T: Serialize + Sync>(
    path: &Path,
    value: &T,
) -> Result<(), std::io::Error> {
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp_path = path.with_extension("json.tmp");
    tokio::fs::write(&tmp_path, bytes).await?;
    tokio::fs::rename(&tmp_path, path).await
}
