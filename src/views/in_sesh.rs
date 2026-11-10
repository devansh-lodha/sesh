//! Screen 8: in sesh. Only the time left, a reminder to put the phone away, and Leave.

use crate::domain::Sesh;
use crate::views::layout::{
    Chrome, HistoryRole, Live, Page, PageContext, confirmed_action, escape_html, history_marker,
    render_page, time_tag,
};

/// Renders the timer screen shown once people have met.
#[must_use]
pub fn render_in_sesh_screen(ctx: PageContext<'_>, sesh: &Sesh) -> String {
    let id = sesh.id;
    let left = sesh.end_at.secs_since(ctx.now);
    let hours = left.wrapping_div(3600);
    let mins = left.wrapping_rem(3600).wrapping_div(60);
    let secs = left.wrapping_rem(60);
    // Matches the client's clock format, so the first paint never jumps.
    let initial = if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    };
    let leave = confirmed_action(
        &format!("/sesh/{id}/leave"),
        "Leave",
        "Leave this sesh and free your seat?",
        "button button-plain",
    );

    let body = format!(
        r#"<section class="timer-screen">
<p class="timer-caption">{desc}</p>
<p class="timer" role="timer" data-until="{end}">{initial}</p>
<p class="timer-label">left, until {until}</p>
<p class="timer-reminder">Put your phone away.</p>
{leave}
</section>{marker}"#,
        desc = escape_html(sesh.description.as_str()),
        end = sesh.end_at.as_secs(),
        until = time_tag(sesh.end_at),
        marker = history_marker(sesh, HistoryRole::Attended),
    );

    render_page(
        &Page::new("In sesh", Chrome::Hidden, Live::Sesh(id), ctx, &body)
            .with_main_class("main-timer"),
    )
}
