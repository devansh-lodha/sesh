//! Server-Sent Events endpoint that tells open pages which seshes changed.
//!
//! Each request is a long poll: it answers as soon as anything changes after the version
//! the page last saw, or with a keep-alive after 20 seconds. `EventSource` reconnects on
//! its own and sends back the last version it received, so no change is ever missed. A
//! page that has seen a later version than the server knows outlived a restart, and is
//! told to refresh right away.

use std::fmt::Write as _;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde::Deserialize;

use crate::domain::Timestamp;
use crate::http::auth::AuthSession;
use crate::state::AppState;

/// How long one long-poll request waits before answering with a keep-alive.
const LONG_POLL: Duration = Duration::from_secs(20);

/// Query parameters for `/events`.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[non_exhaustive]
pub struct EventsQuery {
    /// The change number the page was rendered at.
    #[serde(default)]
    pub since: u64,
}

/// Handles `/events`, replying with the scopes of every change the page has not seen.
///
/// A scope of `0` means "the whole board"; otherwise it is a sesh id. Signed-out requests
/// get `401`, which also tells `EventSource` to stop reconnecting.
pub async fn sse_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<EventsQuery>,
) -> Response {
    if AuthSession::from_headers(&headers, &state.config().hmac_secret, Timestamp::now()).is_none()
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut version_rx = state.subscribe_version();
    let mut shutdown = state.subscribe_shutdown();
    let last_event_id: Option<u64> = headers
        .get("last-event-id")
        .and_then(|val| val.to_str().ok())
        .and_then(|val| val.parse().ok());
    // The connection's own last event wins; the page's version only seeds the first request.
    let seen = last_event_id.unwrap_or(query.since);

    let current = *version_rx.borrow_and_update();
    if current < seen {
        // The page saw changes this server never made, so the server restarted: refresh it.
        return event_stream(format!(
            "retry: 1000\nid: {current}\nevent: change\ndata: 0\n\n"
        ));
    }
    if current == seen {
        tokio::select! {
            changed = version_rx.changed() => {
                if changed.is_err() {
                    return keep_alive(3000);
                }
            }
            () = tokio::time::sleep(LONG_POLL) => return keep_alive(1000),
            _ = shutdown.wait_for(|stopping| *stopping) => return keep_alive(3000),
        }
    }

    let latest = state.version();
    let scopes = state.changes_since(seen);
    let mut data = String::new();
    match scopes {
        Some(list) if !list.contains(&None) => {
            for (idx, scope) in list.iter().flatten().enumerate() {
                if idx > 0 {
                    data.push(',');
                }
                let _ = write!(data, "{}", scope.get());
            }
        }
        Some(_) | None => data.push('0'),
    }

    event_stream(format!(
        "retry: 1000\nid: {latest}\nevent: change\ndata: {data}\n\n"
    ))
}

/// Ends the long poll without news; the browser reconnects after `retry_ms`.
fn keep_alive(retry_ms: u32) -> Response {
    event_stream(format!("retry: {retry_ms}\n: keep-alive\n\n"))
}

fn event_stream(body: String) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}
