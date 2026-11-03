//! Page the service worker shows when the network is gone.

use crate::domain::Timestamp;
use crate::views::layout::{Chrome, Live, Page, PageContext, render_page};

/// Renders the offline page. It is cached by the service worker, so it must not depend on
/// who is signed in.
#[must_use]
pub fn render_offline_screen() -> String {
    let body = r#"<section class="empty empty-page">
<h1 class="title2">You're offline</h1>
<p class="secondary">Sesh needs a connection to show what's live. Your seat and sesh are still held.</p>
<a class="button button-prominent" href="/">Try again</a>
</section>"#;
    let ctx = PageContext::new(Timestamp::now(), 0, &[]);
    render_page(
        &Page::new("Offline", Chrome::Hidden, Live::Off, ctx, body)
            .with_main_class("main-narrow main-center"),
    )
}
