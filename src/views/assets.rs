//! Static assets compiled into the binary: stylesheet, script, icons, and their version.

use std::fmt::Write as _;
use std::sync::LazyLock;

use sha2::{Digest as _, Sha256};

/// The application stylesheet.
pub const APP_CSS: &str = include_str!("../../assets/app.css");

/// The first-party client script.
pub const APP_JS: &str = include_str!("../../assets/app.js");

/// SVG sprite of interface icons, referenced as `/assets/icons.svg#name`.
pub const ICON_SPRITE: &str = include_str!("../../assets/icons.svg");

/// Scalable app icon used as the favicon and in the web manifest.
pub const APP_ICON_SVG: &str = include_str!("../../assets/icon.svg");

/// 192 px app icon for the web manifest.
pub const ICON_192_PNG: &[u8] = include_bytes!("../../assets/icon-192.png");

/// 512 px app icon for the web manifest.
pub const ICON_512_PNG: &[u8] = include_bytes!("../../assets/icon-512.png");

/// 512 px maskable app icon with its mark inside the safe zone.
pub const ICON_MASKABLE_PNG: &[u8] = include_bytes!("../../assets/icon-maskable-512.png");

/// 180 px icon iOS uses when someone adds Sesh to the home screen.
pub const APPLE_TOUCH_ICON_PNG: &[u8] = include_bytes!("../../assets/apple-touch-icon.png");

static VERSION: LazyLock<String> = LazyLock::new(|| {
    let mut hasher = Sha256::new();
    hasher.update(APP_CSS);
    hasher.update(APP_JS);
    hasher.update(ICON_SPRITE);
    hasher.update(APP_ICON_SVG);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        let _ = write!(out, "{byte:02x}");
    }
    out
});

/// Short content hash of the text assets. Asset URLs carry it, so browsers can cache them
/// forever and still pick up every new deploy.
#[must_use]
pub fn version() -> &'static str {
    VERSION.as_str()
}
