//! Binary entry point for the Sesh HTTP server.

use std::collections::BTreeMap;
use std::process::ExitCode;

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use sesh::config::RunMode;
use sesh::domain::Timestamp;
use sesh::{AppConfig, AppState, server, state};

#[tokio::main]
async fn main() -> ExitCode {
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

    // An unreadable links file only turns calendar sync off; it never stops the server, and
    // it is never overwritten.
    let calendar_links = match config.calendar_links_path.as_deref() {
        Some(path) => state::load_calendar_links(path).await.map_err(|err| {
            tracing::error!(error = %err, path = %path.display(), "cannot read calendar links");
        }),
        None => Ok(Vec::new()),
    };

    let bind_addr = config.bind_addr;
    let seed_demo = config.seed_demo_seshes;
    let snapshot_path = config.board_snapshot_path.clone();
    let app_state = AppState::with_daily_totals(config, totals);
    match calendar_links {
        Ok(links) => app_state.restore_calendar_links(links),
        Err(()) => app_state.refuse_calendar_link_saves(),
    }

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
    if !restored {
        // Without a saved board, ids start from the clock so none from an earlier run is
        // ever given out again.
        if let Err(err) =
            app_state.with_board_mut(|board| board.start_ids_from_clock(Timestamp::now()))
        {
            tracing::error!(error = %err, "failed to set the starting ids");
        }
        if seed_demo
            && let Err(err) =
                app_state.with_board_mut(|board| board.seed_demo_seshes(Timestamp::now()))
        {
            tracing::error!(error = %err, "failed to seed demo seshes");
        }
    }

    tracing::info!(address = %bind_addr, "sesh server listening");
    if let Err(err) =
        server::serve(listener, app_state, shutdown_signal(), server::DRAIN_LIMIT).await
    {
        tracing::error!(error = %err, "server exited with error");
        return ExitCode::FAILURE;
    }
    tracing::info!("sesh server shut down cleanly");
    ExitCode::SUCCESS
}

fn init_tracing() {
    use std::io::IsTerminal as _;

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info"));
    // Colour codes only help a terminal; in `docker logs` and the journal they are noise.
    let colour = std::io::stdout().is_terminal();
    drop(
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(colour)
            .try_init(),
    );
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
