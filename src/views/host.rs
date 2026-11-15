//! Screen 5: the host's table badge with live arrival codes, the people coming, and controls.
//!
//! The badge is the screen a host leaves on the table: a full-bleed color with the sesh in
//! large type, so people walking over can spot it, and each joiner's code shown large
//! enough to read from a step away. The page asks the phone to keep the screen on.

use std::fmt::Write as _;

use crate::domain::{ArrivalCode, HostPrompt, SeatId, SeatStatus, Sesh, Timestamp};
use crate::views::calendar::{CalendarSync, calendar_action_link, calendar_offer, calendar_synced};
use crate::views::layout::{
    Chrome, Live, Page, PageContext, confirmed_action, escape_html, icon, render_page,
    share_button, time_tag,
};

/// Ways to move the end time later, as `(minutes, label)`.
const EXTENSIONS: [(u16, &str); 4] = [
    (15, "15 min"),
    (30, "30 min"),
    (60, "1 hour"),
    (120, "2 hours"),
];

/// Everything the host screen shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct HostView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The hosted sesh.
    pub sesh: &'a Sesh,
    /// This minute's code for each person on the way.
    pub codes: &'a [(SeatId, ArrivalCode)],
}

/// Renders the host screen.
#[must_use]
pub fn render_host_screen(view: &HostView<'_>) -> String {
    let sesh = view.sesh;
    let now = view.ctx.now;
    let mut html = String::new();

    render_prompt(&mut html, sesh);
    render_badge(&mut html, view);
    if sesh.is_scheduled() {
        render_check_in(&mut html, sesh, now);
    }
    render_people(&mut html, sesh, now);
    render_manage(&mut html, sesh, now, view.ctx.calendar);

    let share_text = if sesh.is_live() {
        format!(
            "{} at {}, until {}",
            sesh.description,
            sesh.place,
            sesh.end_at.format_ist_time()
        )
    } else {
        format!(
            "{} at {}, {}",
            sesh.description,
            sesh.place,
            sesh.start_at.format_ist_display(now)
        )
    };
    let share = share_button(sesh.id, &share_text);

    render_page(
        &Page::new(
            sesh.description.as_str(),
            Chrome::Back {
                href: "/",
                label: "Now",
                trailing: &share,
            },
            Live::Sesh(sesh.id),
            view.ctx,
            &html,
        )
        .with_main_class("main-host"),
    )
}

fn render_prompt(html: &mut String, sesh: &Sesh) {
    let Some(prompt) = sesh.pending_prompt else {
        return;
    };
    let title = match prompt {
        HostPrompt::StillHere { .. } => String::from("Still here?"),
        HostPrompt::CantFindHost { reported_by, .. } => {
            sesh.seats.iter().find(|s| s.id == reported_by).map_or_else(
                || String::from("Someone can't find you"),
                |s| format!("{} can't find you", escape_html(s.first_name.as_str())),
            )
        }
    };
    let _ = write!(
        html,
        r#"<section class="alert" role="alert"><div class="alert-text"><strong>{title}</strong><span>Confirm within <span data-until="{deadline}">10:00</span>, or this sesh ends.</span></div><form method="post" action="/sesh/{id}/confirm-present"><button class="button button-prominent" type="submit">I'm here</button></form></section>"#,
        deadline = prompt.deadline().as_secs(),
        id = sesh.id
    );
}

fn render_badge(html: &mut String, view: &HostView<'_>) {
    let sesh = view.sesh;
    let now = view.ctx.now;

    let (tone, status) = if sesh.is_scheduled() {
        (
            "badge-upcoming",
            format!(
                "{}{} at {}",
                icon("clock"),
                sesh.start_at.format_ist_day(now),
                time_tag(sesh.start_at)
            ),
        )
    } else if sesh.is_full() {
        ("badge-full", format!("{}Full", icon("square")))
    } else {
        let seats = format!("room for {} more", sesh.seats_left());
        (
            "badge-live",
            format!("{}Live &middot; {seats}", icon("dot")),
        )
    };

    let mut codes_html = String::new();
    if sesh.is_scheduled() {
        let _ = write!(
            codes_html,
            r#"<p class="badge-hint">Check in from {} when you get to the spot.</p>"#,
            time_tag(sesh.check_in_opens_at())
        );
    } else if view.codes.is_empty() {
        codes_html.push_str(
            r#"<p class="badge-hint">Leave this on your table. When someone is on the way, their arrival code shows up here.</p>"#,
        );
    } else {
        codes_html.push_str(r#"<ul class="codes" aria-label="Arrival codes">"#);
        for (seat_id, code) in view.codes {
            let Some(seat) = sesh.seats.iter().find(|s| s.id == *seat_id) else {
                continue;
            };
            let name = escape_html(seat.first_name.as_str());
            let eta = match seat.status {
                SeatStatus::OnTheWay { eta, .. } => format!("{eta} away"),
                SeatStatus::Arrived { .. } => String::new(),
            };
            let _ = write!(
                codes_html,
                r#"<li class="code-row"><span class="code-name">{name}<span class="code-eta">{eta}</span></span><span class="code" aria-label="Code for {name}: {code}">{code}</span></li>"#
            );
        }
        let next_change = now.minus_secs(now.secs_into_minute()).plus_secs(60);
        let _ = write!(
            codes_html,
            r#"</ul><div class="code-meter" aria-hidden="true"><span class="code-meter-fill" data-code-bar></span></div><p class="badge-hint">Codes change every minute.<span data-until="{}" data-format="silent"></span></p>"#,
            next_change.as_secs()
        );
    }

    let _ = write!(
        html,
        r#"<section class="badge {tone}" aria-label="Your sesh" data-keep-awake><h1 class="badge-title">{desc}</h1><p class="badge-place">{place}</p><p class="badge-status">{status}</p>{codes_html}</section>"#,
        desc = escape_html(sesh.description.as_str()),
        place = escape_html(sesh.place.as_str())
    );
}

fn render_check_in(html: &mut String, sesh: &Sesh, now: Timestamp) {
    let id = sesh.id;
    if sesh.can_check_in(now) {
        let _ = write!(
            html,
            r#"<a class="button button-prominent button-large" href="/sesh/{id}/checkin">I'm here</a>"#
        );
    } else {
        // The badge already says when check-in opens. This timer only refreshes the page at
        // that moment, so I'm here appears without a reload.
        let _ = write!(
            html,
            r#"<span hidden data-until="{}" data-format="silent"></span>"#,
            sesh.check_in_opens_at().as_secs()
        );
    }
}

fn render_people(html: &mut String, sesh: &Sesh, now: Timestamp) {
    html.push_str(r#"<section class="section"><h2 class="section-title">People</h2>"#);
    if sesh.seats.is_empty() {
        html.push_str(
            r#"<p class="secondary section-note">No one yet. Share your sesh so people can find it.</p>"#,
        );
    } else {
        render_seat_list(html, sesh);
    }
    let maybes = sesh.maybe_count(now);
    if maybes > 0 {
        // A count only: who said maybe stays private until they take a seat.
        let _ = write!(
            html,
            r#"<p class="secondary section-note">{maybes} said maybe. Maybes don't hold seats.</p>"#
        );
    }
    html.push_str("</section>");
}

fn render_seat_list(html: &mut String, sesh: &Sesh) {
    let id = sesh.id;

    html.push_str(r#"<ul class="list">"#);
    let on_the_way = sesh.seats.iter().filter(|s| s.is_on_the_way());
    let arrived = sesh.seats.iter().filter(|s| s.is_arrived());
    for seat in on_the_way.chain(arrived) {
        let name = escape_html(seat.first_name.as_str());
        let seat_id = seat.id;
        let (sub, arrive_button) = match seat.status {
            SeatStatus::OnTheWay { eta, .. } if sesh.is_scheduled() => (
                format!("Saved a seat &middot; {eta} after start"),
                String::new(),
            ),
            SeatStatus::OnTheWay {
                eta,
                hold_expires_at,
                ..
            } => (
                format!(
                    r#"{eta} away &middot; seat held <span data-until="{}" data-format="words"></span>"#,
                    hold_expires_at.as_secs()
                ),
                format!(
                    r#"<form method="post" action="/sesh/{id}/seats/{seat_id}/arrived"><button class="button button-prominent button-small" type="submit">Arrived</button></form>"#
                ),
            ),
            SeatStatus::Arrived { .. } => (format!("{}Here", icon("check")), String::new()),
        };
        let remove = confirmed_action(
            &format!("/sesh/{id}/seats/{seat_id}/remove"),
            "Remove",
            &format!(
                "Remove {}? They won't be able to rejoin this sesh.",
                seat.first_name.as_str()
            ),
            "button button-plain button-small destructive",
        );
        let _ = write!(
            html,
            r#"<li class="row"><span class="row-text"><span class="row-title">{name}</span><span class="row-sub">{sub}</span></span><span class="row-actions">{arrive_button}{remove}</span></li>"#
        );
    }
    html.push_str("</ul>");
}

fn render_manage(html: &mut String, sesh: &Sesh, now: Timestamp, calendar: CalendarSync) {
    let id = sesh.id;
    html.push_str(
        r#"<section class="section"><h2 class="section-title">Manage</h2><ul class="list">"#,
    );

    let mut later = String::new();
    for (minutes, label) in EXTENSIONS {
        let _ = write!(
            later,
            r#"<form method="post" action="/sesh/{id}/extend"><input type="hidden" name="extra_mins" value="{minutes}"><button class="chip" type="submit">+{label}</button></form>"#
        );
    }
    if sesh.is_live() {
        let _ = write!(
            html,
            r#"<li><details class="disclosure"><summary class="row row-button row-summary"><span class="row-label">Ends</span><span class="row-value">{end}</span></summary><div class="disclosure-body"><div class="chips">{later}</div><form class="inline-form" method="post" action="/sesh/{id}/end-time"><label class="field-label" for="end-time">Or end at</label><input id="end-time" type="time" name="end" required value="{end_input}"><button class="button button-glass button-small" type="submit">Set</button></form><p class="footnote">People holding a seat see the new time.</p></div></details></li>"#,
            end = time_tag(sesh.end_at),
            end_input = sesh.end_at.format_ist_time_input()
        );
    } else {
        let day = sesh.start_at.format_ist_day(now);
        let min = now.format_ist_datetime_local();
        let max = now.plus_mins(7 * 24 * 60).format_ist_datetime_local();
        let cal = match calendar {
            CalendarSync::On => format!("<li>{}</li>", calendar_synced("row")),
            CalendarSync::Off => format!(
                "<li>{}</li><li>{}</li>",
                calendar_action_link(sesh, "row row-button"),
                calendar_offer(&format!("/sesh/{id}/host"), "row row-button row-quiet")
            ),
            CalendarSync::Unavailable => {
                format!("<li>{}</li>", calendar_action_link(sesh, "row row-button"))
            }
        };
        let _ = write!(
            html,
            r#"<li><details class="disclosure"><summary class="row row-button row-summary"><span class="row-label">When</span><span class="row-value">{day} {start} to {end}</span></summary><div class="disclosure-body"><form class="stack" method="post" action="/sesh/{id}/schedule"><div class="field"><div class="field-head"><label class="field-label" for="schedule-start">Start time</label><span class="counter">Next 7 days, not in the past</span></div><input id="schedule-start" type="datetime-local" name="start_at" required value="{start_input}" data-min="{min}" data-max="{max}" data-start-input></div><div class="field"><label class="field-label" for="schedule-end">End time</label><input id="schedule-end" type="time" name="end_time" required value="{end_input}"></div><button class="button button-prominent" type="submit">Save time</button></form><div class="chips">{later}</div><p class="footnote">People holding a seat see the new time.</p></div></details></li>{cal}"#,
            start = time_tag(sesh.start_at),
            end = time_tag(sesh.end_at),
            start_input = sesh.start_at.format_ist_datetime_local(),
            end_input = sesh.end_at.format_ist_time_input(),
        );
    }

    let finder = sesh.finder_note.as_ref().map_or("", |note| note.as_str());
    let _ = write!(
        html,
        r#"<li><details class="disclosure"><summary class="row row-button row-summary"><span class="row-label">Edit details</span></summary><form class="disclosure-body" method="post" action="/sesh/{id}/edit">
<div class="field"><label class="field-label" for="edit-description">What you're up to</label><input id="edit-description" name="description" required maxlength="100" value="{desc}" autocomplete="off"></div>
<div class="field"><label class="field-label" for="edit-place">Where</label><input id="edit-place" name="place" required maxlength="80" value="{place}" autocomplete="off"></div>
<div class="field"><label class="field-label" for="edit-finder">How to find you</label><input id="edit-finder" name="finder_note" maxlength="60" value="{finder}" autocomplete="off"></div>
<button class="button button-prominent" type="submit">Save changes</button>
<p class="footnote">People holding a seat see what changed.</p>
</form></details></li>"#,
        desc = escape_html(sesh.description.as_str()),
        place = escape_html(sesh.place.as_str()),
        finder = escape_html(finder),
    );

    let end = if sesh.is_live() {
        confirmed_action(
            &format!("/sesh/{id}/end"),
            "End sesh",
            "End this sesh now? Everyone holding a seat is told.",
            "row-button destructive",
        )
    } else {
        confirmed_action(
            &format!("/sesh/{id}/end"),
            "Cancel sesh",
            "Cancel this sesh? It comes off the board right away.",
            "row-button destructive",
        )
    };
    let _ = write!(html, "<li>{end}</li></ul></section>");
}
