//! Screen 7: on the way, with where to go, the host's first name, code entry, and help.

use crate::domain::sesh::MAX_WRONG_CODES;
use crate::domain::{HostPrompt, Seat, SeatStatus, Sesh, Timestamp};
use crate::views::calendar::{CalendarSync, calendar_action_link, calendar_offer, calendar_synced};
use crate::views::layout::{
    Chrome, Live, Page, PageContext, Wide, confirmed_action, day_phrase, escape_html, icon,
    place_label, render_page, time_tag,
};

/// Everything the on-the-way screen shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct OnTheWayView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The sesh the viewer is heading to.
    pub sesh: &'a Sesh,
    /// The viewer's seat.
    pub seat: &'a Seat,
}

/// Renders the on-the-way screen.
#[must_use]
pub fn render_on_the_way_screen(view: &OnTheWayView<'_>) -> String {
    let sesh = view.sesh;
    let seat = view.seat;
    let id = sesh.id;
    let host = escape_html(sesh.host_first_name.as_str());
    let finder = sesh.finder_note.as_ref().map_or_else(
        || String::from("Look for the Sesh screen on their table"),
        |note| escape_html(note.as_str()),
    );
    let hold_expires = match seat.status {
        SeatStatus::OnTheWay {
            hold_expires_at, ..
        } => hold_expires_at,
        SeatStatus::Arrived { arrived_at } => arrived_at,
    };

    let tries_left = sesh.code_tries_left(seat.user_id);
    let code_section = if sesh.is_scheduled() {
        format!(
            r#"<p class="callout">Your seat is saved. Once {host} checks in at the spot, your arrival code box appears here.</p><div class="section">{}</div>"#,
            render_calendar(sesh, view.ctx.calendar)
        )
    } else if tries_left == 0 {
        format!(
            r#"<p class="callout">Too many wrong codes. Ask {host} to tap Arrived on their screen.</p>"#
        )
    } else {
        let hint = if tries_left < MAX_WRONG_CODES {
            format!("{tries_left} of {MAX_WRONG_CODES} tries left. Codes change every minute.")
        } else {
            String::from("Codes change every minute, so type it as soon as you see it.")
        };
        format!(
            r#"<form class="code-form" method="post" action="/sesh/{id}/arrive"><label class="field-label" for="code">The code beside your name on {host}'s screen</label><input id="code" class="code-input" name="code" inputmode="numeric" pattern="[0-9]{{3}}" minlength="3" maxlength="3" required autocomplete="one-time-code" aria-describedby="code-help" data-autosubmit><button class="button button-prominent button-large" type="submit">I'm here</button></form><p class="footnote" id="code-help">{hint}</p>"#
        )
    };

    let reported = matches!(
        sesh.pending_prompt,
        Some(HostPrompt::CantFindHost { reported_by, .. }) if reported_by == seat.id
    );
    let help = if sesh.is_scheduled() {
        String::new()
    } else if reported {
        let deadline = sesh
            .pending_prompt
            .map_or(0, |prompt| prompt.deadline().as_secs());
        format!(
            r#"<p class="callout">We asked {host} to confirm they're there. If they don't within <span data-until="{deadline}" data-format="words">10 min</span>, this sesh ends.</p>"#
        )
    } else {
        format!(
            r#"<form method="post" action="/sesh/{id}/cant-find-host"><button class="button button-glass" type="submit">Can't find {host}?</button></form>"#
        )
    };
    let cancel = confirmed_action(
        &format!("/sesh/{id}/leave"),
        "Can't make it",
        "Give up your seat? Someone else can take it.",
        "button button-plain destructive",
    );

    let hold_banner = render_hold(sesh, hold_expires, view.ctx.now);

    let body = format!(
        r#"{hold_banner}
<header class="hero"><h1 class="title1">{desc}</h1></header>
<ul class="list">
<li class="row row-static"><span class="row-label">{where_label}</span><span class="row-value">{place}</span></li>
<li class="row row-static"><span class="row-label">Host</span><span class="row-value">{host}</span></li>
<li class="row row-static"><span class="row-label">How to find them</span><span class="row-value">{finder}</span></li>
</ul>
<section class="section"><h2 class="section-title">When you get there</h2>{code_section}</section>
<div class="actions">{help}{cancel}</div>"#,
        desc = escape_html(sesh.description.as_str()),
        where_label = place_label(sesh),
        place = escape_html(sesh.place.as_str()),
    );

    render_page(
        &Page::new(
            sesh.description.as_str(),
            Chrome::Back {
                href: "/",
                label: "Now",
                trailing: "",
            },
            Live::Sesh(id),
            view.ctx,
            &body,
        )
        .with_wide(Wide::Pane),
    )
}

/// The banner on top: a saved seat says when the sesh starts, and a held seat counts down to
/// the time it is released.
fn render_hold(sesh: &Sesh, hold_expires: Timestamp, now: Timestamp) -> String {
    if sesh.is_scheduled() {
        format!(
            r#"<div class="hold"><span class="hold-label">{clock}Seat saved</span><span class="hold-time">Starts {day} at {start}</span></div>"#,
            clock = icon("clock"),
            day = day_phrase(sesh.start_at, now),
            start = time_tag(sesh.start_at),
        )
    } else {
        format!(
            r#"<div class="hold"><span class="hold-label">{walk}Seat held</span><span class="hold-time">Arrive by {by} &middot; <strong data-until="{until}">15:00</strong></span></div>"#,
            walk = icon("walk"),
            by = time_tag(hold_expires),
            until = hold_expires.as_secs(),
        )
    }
}

/// How a reserved seat reaches the person's calendar: already there when Google Calendar sync
/// is on, otherwise Add to calendar, with a quiet offer of sync when the server has it.
fn render_calendar(sesh: &Sesh, calendar: CalendarSync) -> String {
    let add = calendar_action_link(sesh, "button button-glass button-large");
    match calendar {
        CalendarSync::On => calendar_synced("secondary"),
        CalendarSync::Off => {
            let back = format!("/sesh/{}/on-the-way", sesh.id);
            format!(
                "{add}{}",
                calendar_offer(&back, "button button-plain button-large calendar-offer")
            )
        }
        CalendarSync::Unavailable => add,
    }
}
