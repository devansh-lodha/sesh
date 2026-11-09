//! Binary entry point for the Sesh HTTP server.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;
use tracing_subscriber::EnvFilter;

use cs437_saab_hack::config::RunMode;
use cs437_saab_hack::domain::Timestamp;
use cs437_saab_hack::state;
use cs437_saab_hack::{AppConfig, AppState, build_router};

#[tokio::main]
async fn main() -> ExitCode {
    use tracing::Instrument as _;

    init_tracing();

    let config = match AppConfig::from_env() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(error = %err, "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    if matches!(config.mode, RunMode::Development) {
        tracing::warn!("development mode: email sign-in is on and cookies are not HTTPS-only");
    }

    let totals = match config.daily_totals_path.as_deref() {
        Some(path) => match state::load_daily_totals(path).await {
            Ok(totals) => totals,
            Err(err) => {
                tracing::error!(error = %err, path = %path.display(), "cannot read daily totals");
                return ExitCode::FAILURE;
            }
        },
        None => BTreeMap::new(),
    };

    let bind_addr = config.bind_addr;
    let seed_demo = config.seed_demo_seshes;
    let snapshot_path = config.board_snapshot_path.clone();
    let app_state = AppState::with_daily_totals(config, totals);

    // Listen before touching the saved board: reading it deletes it, so a start that
    // cannot listen must leave it for the next one.
    let listener = match TcpListener::bind(bind_addr).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(error = %err, address = %bind_addr, "failed to bind tcp listener");
            return ExitCode::FAILURE;
        }
    };

    // A deploy restarts the server; the board saved on the way down picks up where it was.
    let mut restored = false;
    if let Some(path) = snapshot_path.as_deref()
        && let Some(snapshot) = state::take_board_snapshot(path, Timestamp::now()).await
    {
        let seshes = snapshot.len();
        match app_state.restore(snapshot) {
            Ok(()) => {
                restored = true;
                tracing::info!(seshes, "restored the live board from before the restart");
            }
            Err(err) => tracing::error!(error = %err, "failed to restore the saved board"),
        }
    }
    if seed_demo
        && !restored
        && let Err(err) = app_state.with_board_mut(|board| board.seed_demo_seshes(Timestamp::now()))
    {
        tracing::error!(error = %err, "failed to seed demo seshes");
    }

    let mut tasks = JoinSet::new();
    tasks.spawn(run_ticker(app_state.clone()).instrument(tracing::info_span!("ticker")));
    tracing::info!(address = %bind_addr, "sesh server listening");

    let shutdown_state = app_state.clone();
    let served = axum::serve(listener, build_router(app_state.clone()))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            // Ends open long polls and the ticker so the server can stop promptly.
            shutdown_state.begin_shutdown();
        })
        .await;

    app_state.begin_shutdown();
    while let Some(joined) = tasks.join_next().await {
        if let Err(err) = joined {
            tracing::error!(error = %err, "background task failed");
        }
    }
    app_state.persist_daily_totals().await;
    if let Some(path) = snapshot_path.as_deref() {
        save_board(&app_state, path).await;
    }

    if let Err(err) = served {
        tracing::error!(error = %err, "server exited with error");
        return ExitCode::FAILURE;
    }
    tracing::info!("sesh server shut down cleanly");
    ExitCode::SUCCESS
}

/// Saves the live board for the next start, unless there is nothing on it.
async fn save_board(app_state: &AppState, path: &std::path::Path) {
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

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info"));
    drop(tracing_subscriber::fmt().with_env_filter(filter).try_init());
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

/// Resolves on Ctrl-C, or on SIGTERM where the platform has it (how containers and process
/// managers ask a server to stop).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "cannot listen for ctrl-c");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::SignalKind;

        match tokio::signal::unix::signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "cannot listen for sigterm");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
