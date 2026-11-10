//! Screen 4: host check-in ("I'm here"), confirming or updating the planned place.

use crate::domain::Sesh;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, confirmed_action, escape_html, render_page, time_tag,
};
use crate::views::map;

/// Renders the check-in screen for a scheduled sesh.
#[must_use]
pub fn render_checkin_screen(ctx: PageContext<'_>, sesh: &Sesh) -> String {
    let id = sesh.id;
    let open = sesh.can_check_in(ctx.now);
    let opens = sesh.check_in_opens_at();
    let action = if open {
        String::from(
            r#"<button class="button button-prominent button-large" type="submit">I'm here</button>"#,
        )
    } else {
        format!(
            r#"<button class="button button-prominent button-large" type="submit" disabled>I'm here</button><p class="footnote centered">Check-in opens at {}.<span data-until="{}" data-format="silent"></span></p>"#,
            time_tag(opens),
            opens.as_secs()
        )
    };
    let cancel = confirmed_action(
        &format!("/sesh/{id}/end"),
        "Cancel sesh",
        "Cancel this sesh? It comes off the board right away.",
        "button button-plain destructive",
    );

    let body = format!(
        r#"<header class="hero"><h1 class="title1">Check in</h1><p class="lead">{desc} starts {day} at {start}.</p></header>
<form class="form" method="post" action="/sesh/{id}/checkin">
<div class="list"><div class="field"><label class="field-label" for="place">Where are you?</label><input id="place" name="place" required maxlength="80" value="{place}" autocomplete="off"></div></div>
<p class="footnote">If the planned spot is taken, type where you are instead.</p>
<div class="list">{picker}</div>
{action}
</form>
<div class="actions">{cancel}</div>"#,
        desc = escape_html(sesh.description.as_str()),
        day = day_phrase(&sesh.start_at.format_ist_day(ctx.now)),
        start = time_tag(sesh.start_at),
        place = escape_html(sesh.place.as_str()),
        picker = map::render_picker(
            sesh.pin,
            "Move the pin if you are somewhere else, or clear it."
        ),
    );

    let back = format!("/sesh/{id}/host");
    render_page(&Page::new(
        "Check in",
        Chrome::Back {
            href: &back,
            label: "your sesh",
            trailing: "",
        },
        Live::Sesh(id),
        ctx,
        &body,
    ))
}

/// Reads a day label mid-sentence: "today", "tomorrow", or "on Wed".
fn day_phrase(label: &str) -> String {
    match label {
        "Today" | "Tomorrow" => label.to_lowercase(),
        other => format!("on {other}"),
    }
}
