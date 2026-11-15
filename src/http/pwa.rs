//! Installable PWA files: web manifest, service worker, offline page, and static assets.

use axum::body::Body;
use axum::extract::{Path, RawQuery};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse as _, Response};

use crate::views::assets;
use crate::views::offline;

const WEB_MANIFEST_JSON: &str = r##"{
  "id": "/",
  "name": "Sesh",
  "short_name": "Sesh",
  "description": "See what people at IITGN are doing right now, and walk over to join.",
  "start_url": "/",
  "scope": "/",
  "display": "standalone",
  "background_color": "#000000",
  "theme_color": "#000000",
  "icons": [
    { "src": "/assets/icon-192.png", "sizes": "192x192", "type": "image/png" },
    { "src": "/assets/icon-512.png", "sizes": "512x512", "type": "image/png" },
    { "src": "/assets/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
    { "src": "/assets/icon.svg", "sizes": "any", "type": "image/svg+xml" }
  ]
}"##;

const SERVICE_WORKER_JS: &str = include_str!("../../assets/sw.js");

/// Serves the installable PWA Web App Manifest at `/manifest.webmanifest`.
pub async fn serve_manifest() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        WEB_MANIFEST_JSON,
    )
        .into_response()
}

/// Serves the service worker at `/sw.js`, stamped with the asset version so each deploy
/// installs a fresh worker.
pub async fn serve_service_worker() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        SERVICE_WORKER_JS.replace("__VERSION__", assets::version()),
    )
        .into_response()
}

/// Serves the page shown when the network is unavailable.
pub async fn serve_offline() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        offline::render_offline_screen(),
    )
        .into_response()
}

/// Serves the icon iOS looks for when someone adds Sesh to the home screen.
pub async fn serve_apple_touch_icon() -> Response {
    asset_response("image/png", Body::from(assets::APPLE_TOUCH_ICON_PNG), false)
}

/// Serves `/assets/{file}`. Requests carrying the current `?v=` version are cached forever.
pub async fn serve_asset(Path(file): Path<String>, RawQuery(query): RawQuery) -> Response {
    let current = query
        .as_deref()
        .and_then(|q| q.strip_prefix("v="))
        .is_some_and(|v| v == assets::version());
    let (content_type, body) = match file.as_str() {
        "app.css" => ("text/css; charset=utf-8", Body::from(assets::APP_CSS)),
        "app.js" => ("text/javascript; charset=utf-8", Body::from(assets::APP_JS)),
        "icons.svg" => ("image/svg+xml", Body::from(assets::ICON_SPRITE)),
        "icon.svg" => ("image/svg+xml", Body::from(assets::APP_ICON_SVG)),
        "icon-192.png" => ("image/png", Body::from(assets::ICON_192_PNG)),
        "icon-512.png" => ("image/png", Body::from(assets::ICON_512_PNG)),
        "icon-maskable-512.png" => ("image/png", Body::from(assets::ICON_MASKABLE_PNG)),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    asset_response(content_type, body, current)
}

fn asset_response(content_type: &'static str, body: Body, versioned: bool) -> Response {
    let cache = if versioned {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache),
        ],
        body,
    )
        .into_response()
}
