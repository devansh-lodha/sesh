//! Serving requests until a stop, then saving what must outlive the restart.
//!
//! A stop ends long polls, gives open requests a short time to finish, and then saves the
//! daily totals and the live board whether or not every request finished. A client that
//! stops sending halfway through a request can therefore never hold up the save, and a
//! deploy never loses the board.

use std::future::IntoFuture as _;
use std::io;
use std::path::Path;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::domain::Timestamp;
use crate::http::build_router;
use crate::state::{self, AppState};

/// How long open requests get to finish after a stop before the board is saved without
/// them. Well inside the time a service manager waits before killing the process.
pub const DRAIN_LIMIT: Duration = Duration::from_secs(5);

/// How long background work, such as a calendar sync, gets to finish once requests have
/// stopped.
const BACKGROUND_LIMIT: Duration = Duration::from_secs(5);

/// Serves Sesh on `listener` until `stop` resolves, then saves the daily totals and the
/// live board and returns.
///
/// Open requests get `drain_limit` to finish once `stop` resolves; any still open after
/// that are dropped, so a stalled upload never costs the board.
///
/// # Errors
///
/// Returns the server's I/O error if serving fails.
pub async fn serve(
    listener: TcpListener,
    app_state: AppState,
    stop: impl Future<Output = ()> + Send + 'static,
    drain_limit: Duration,
) -> io::Result<()> {
    use tracing::Instrument as _;

    let ticker =
        tokio::spawn(run_ticker(app_state.clone()).instrument(tracing::info_span!("ticker")));

    let stopping_state = app_state.clone();
    let graceful =
        axum::serve(listener, build_router(app_state.clone())).with_graceful_shutdown(async move {
            stop.await;
            // Ends open long polls and the ticker so the server can stop promptly.
            stopping_state.begin_shutdown();
        });
    let mut serving = tokio::spawn(graceful.into_future());

    let served = tokio::select! {
        joined = &mut serving => joined,
        () = stopped(app_state.subscribe_shutdown()) => {
            let drained = tokio::time::timeout(drain_limit, &mut serving).await;
            drained.unwrap_or_else(|_elapsed| {
                tracing::warn!("requests still open after the stop; saving the board without them");
                serving.abort();
                Ok(Ok(()))
            })
        }
    };

    app_state.begin_shutdown();
    if let Err(err) = ticker.await {
        tracing::error!(error = %err, "the ticker task failed");
    }
    // Calendar syncs already under way get a few seconds to land before the process exits.
    app_state.wait_for_background(BACKGROUND_LIMIT).await;
    app_state.persist_daily_totals().await;
    if let Some(path) = app_state.config().board_snapshot_path.as_deref() {
        save_board(&app_state, path).await;
    }

    served.unwrap_or_else(|join_err| Err(io::Error::other(join_err)))
}

/// Resolves once the server starts stopping.
async fn stopped(mut stopping: watch::Receiver<bool>) {
    drop(stopping.wait_for(|stop| *stop).await);
}

/// Advances every timer once a second until shutdown begins.
async fn run_ticker(app_state: AppState) {
    let mut shutdown = app_state.subscribe_shutdown();
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = interval.tick() => app_state.tick_at(Timestamp::now()).await,
            // The only change ever sent is the switch to "stopping".
            _ = shutdown.changed() => break,
        }
    }
}

/// Saves the live board for the next start, unless there is nothing on it.
async fn save_board(app_state: &AppState, path: &Path) {
    match app_state.snapshot(Timestamp::now()) {
        Ok(snapshot) if snapshot.is_empty() => {}
        Ok(snapshot) => match state::save_board_snapshot(path, &snapshot).await {
            Ok(()) => tracing::info!(
                seshes = snapshot.len(),
                "saved the live board for the next start"
            ),
            Err(err) => {
                tracing::error!(error = %err, path = %path.display(), "failed to save the live board");
            }
        },
        Err(err) => tracing::error!(error = %err, "failed to read the live board for saving"),
    }
}
