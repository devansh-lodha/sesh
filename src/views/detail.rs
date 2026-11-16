//! Screen 6: sesh detail with one-tap "On my way" (5, 10, or 15 minutes).

use std::fmt::Write as _;

use crate::domain::{Sesh, Timestamp};
use crate::views::calendar::calendar_action_link;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, Wide, escape_html, icon, place_label, render_page,
    share_button, time_tag,
};

/// Seat dots are drawn up to this many seats; larger limits read better as a number.
const MAX_DOTS: u8 = 8;

/// What the viewer can do with this sesh right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum JoinState<'a> {
    /// They can tap On my way; `switching_from` is a seat they hold elsewhere.
    Open {
        /// A seat elsewhere that joining releases.
        switching_from: Option<&'a Sesh>,
    },
    /// Every seat is held.
    Full,
    /// The seats that can be saved before check-in are taken; the rest open at check-in.
    OpensAtCheckIn,
    /// The host removed the viewer from this sesh.
    Removed,
    /// The viewer is hosting a live sesh of their own.
    HostingLive {
        /// The sesh they are hosting.
        hosted: &'a Sesh,
    },
    /// The viewer hosts a sesh whose time overlaps this one, so they cannot hold a seat here.
    HostingThen {
        /// The sesh they host at that time.
        hosted: &'a Sesh,
    },
}

/// Where the viewer stands on saying maybe to this sesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MaybeState {
    /// The host did not allow maybes, or no seat could be taken right now.
    NotOffered,
    /// The viewer can tap Maybe.
    Available,
    /// The viewer said maybe; it runs out at `ends_at`.
    Said {
        /// When the maybe runs out on its own.
        ends_at: Timestamp,
    },
}

/// Everything the detail screen shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct DetailView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The sesh on screen.
    pub sesh: &'a Sesh,
    /// What the viewer can do.
    pub join: JoinState<'a>,
    /// Whether the viewer can say maybe, or already has.
    pub maybe: MaybeState,
}

/// Renders the sesh detail screen.
#[must_use]
pub fn render_detail_screen(view: &DetailView<'_>) -> String {
    let sesh = view.sesh;
    let now = view.ctx.now;
    let desc = escape_html(sesh.description.as_str());
    let place = escape_html(sesh.place.as_str());

    let (status, when, share_text) = if sesh.is_live() {
        let status = if sesh.is_full() {
            format!(
                r#"<p class="status status-full">{}Full</p>"#,
                icon("square")
            )
        } else {
            format!(
                r#"<p class="status status-live">{}Live until {}</p>"#,
                icon("dot"),
                time_tag(sesh.end_at)
            )
        };
        let when = format!(
            r#"Until {}<span class="row-value-sub"><span data-until="{}" data-format="words"></span> left</span>"#,
            time_tag(sesh.end_at),
            sesh.end_at.as_secs()
        );
        let share = format!(
            "{} at {}, until {}",
            sesh.description,
            sesh.place,
            sesh.end_at.format_ist_time()
        );
        (status, when, share)
    } else {
        let day = sesh.start_at.format_ist_day(now);
        let status = format!(
            r#"<p class="status status-upcoming">{}{day} at {}</p>"#,
            icon("clock"),
            time_tag(sesh.start_at)
        );
        let when = format!(
            "{day}, {} to {}",
            time_tag(sesh.start_at),
            time_tag(sesh.end_at)
        );
        let share = format!(
            "{} at {}, {}",
            sesh.description,
            sesh.place,
            sesh.start_at.format_ist_display(now)
        );
        (status, when, share)
    };

    let late = if sesh.is_late_night() {
        format!(
            r#"<p class="note">{}Late-night sesh: meet in well-lit, busy places.</p>"#,
            icon("moon")
        )
    } else {
        String::new()
    };

    let body = format!(
        r#"<header class="hero"><h1 class="title1">{desc}</h1>{status}</header>
{late}
<ul class="list">
<li class="row row-static"><span class="row-label">{where_label}</span><span class="row-value">{place}</span></li>
<li class="row row-static"><span class="row-label">When</span><span class="row-value">{when}</span></li>
<li class="row row-static"><span class="row-label">Seats</span><span class="row-value">{seats}</span></li>
</ul>
{action}{maybe}"#,
        where_label = place_label(sesh),
        seats = seat_summary(sesh),
        action = render_action(view),
        maybe = render_maybe(sesh, view.maybe),
    );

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
            &body,
        )
        .with_wide(Wide::Pane),
    )
}

/// Seats in words, with a dot per seat for small limits so fullness is visible at a glance.
fn seat_summary(sesh: &Sesh) -> String {
    let held = u8::try_from(sesh.seats.len()).unwrap_or(u8::MAX);
    let limit = sesh.capacity.get();
    let free = limit.saturating_sub(held);
    let mut dots = String::new();
    if limit <= MAX_DOTS {
        dots.push_str(r#"<span class="dots" aria-hidden="true">"#);
        for idx in 0..limit {
            let class = if idx < held { "dot dot-taken" } else { "dot" };
            let _ = write!(dots, r#"<span class="{class}"></span>"#);
        }
        dots.push_str("</span>");
    }
    // Before check-in, only some seats can be saved; saying both numbers keeps the page in
    // step with the board, which counts the seats that can be saved now.
    let now_free = sesh.seats_free_now();
    let words = if free == 0 {
        String::from("Full")
    } else if now_free == 0 {
        format!("Room for {free} at check-in")
    } else if now_free < free {
        format!(
            "Room for {now_free} now, {} at check-in",
            free.saturating_sub(now_free)
        )
    } else {
        format!("Room for {free} more")
    };
    format!(r#"<span class="seat-meter">{dots}<span>{words}</span></span>"#)
}

/// The Maybe button, or the viewer's maybe with Not anymore. A maybe holds no seat, and the
/// copy says so, so nobody mistakes it for a reservation.
fn render_maybe(sesh: &Sesh, maybe: MaybeState) -> String {
    let id = sesh.id;
    match maybe {
        MaybeState::NotOffered => String::new(),
        MaybeState::Available => format!(
            r#"<section class="section"><form method="post" action="/sesh/{id}/maybe"><button class="button button-glass button-large" type="submit">Maybe</button></form><p class="footnote">Not sure yet? Let the host know you might come. A maybe doesn't hold a seat.</p></section>"#
        ),
        MaybeState::Said { ends_at } => format!(
            r#"<section class="section"><p class="callout">You said maybe. It doesn't hold a seat, and it ends at {}.</p><form method="post" action="/sesh/{id}/maybe/withdraw"><button class="button button-glass button-large" type="submit">Not anymore</button></form></section>"#,
            time_tag(ends_at)
        ),
    }
}

fn render_action(view: &DetailView<'_>) -> String {
    let sesh = view.sesh;
    let id = sesh.id;
    let calendar = if sesh.is_scheduled() {
        format!(
            r#"<div class="section">{}{}</div>"#,
            calendar_action_link(sesh, "button button-glass button-large"),
            r#"<p class="footnote">Your calendar reminds you 10 minutes before the start.</p>"#
        )
    } else {
        String::new()
    };
    match view.join {
        JoinState::Open { switching_from } => {
            let switch_note = switching_from.map_or_else(String::new, |other| {
                format!(
                    " Joining releases your seat in {}.",
                    escape_html(other.description.as_str())
                )
            });
            let mut buttons = String::new();
            for minutes in [5_u8, 10, 15] {
                let _ = write!(
                    buttons,
                    r#"<form method="post" action="/sesh/{id}/join"><input type="hidden" name="eta" value="{minutes}"><button class="button button-prominent" type="submit" aria-label="{minutes} minutes"><span class="eta-number">{minutes}</span><span class="eta-unit">min</span></button></form>"#
                );
            }
            let (heading, note) = if sesh.is_scheduled() {
                (
                    "Save me a seat",
                    format!(
                        "Pick how soon after the start you'll get there. Saving a seat shows you the host's first name, and once they check in you have 15 minutes to arrive.{switch_note}"
                    ),
                )
            } else {
                (
                    "How soon can you get there?",
                    format!(
                        "Tapping holds your seat for 15 minutes and shows you the host's first name and how to find them.{switch_note}"
                    ),
                )
            };
            format!(
                r#"<section class="section"><h2 class="section-title">{heading}</h2><div class="eta-buttons">{buttons}</div><p class="footnote">{note}</p></section>{calendar}"#
            )
        }
        JoinState::Full => format!(
            r#"<p class="callout">Every seat is taken. If someone leaves, a seat opens up here.</p>{calendar}"#
        ),
        JoinState::OpensAtCheckIn => format!(
            r#"<p class="callout">The seats saved ahead are taken. The rest open when the host checks in, for whoever is there.</p>{calendar}"#
        ),
        JoinState::Removed => String::from(
            r#"<p class="callout">The host removed you from this sesh, so you can't rejoin it.</p>"#,
        ),
        JoinState::HostingLive { hosted } => format!(
            r#"<p class="callout">You're hosting <a href="/sesh/{}/host">{}</a> right now. End it to join another sesh.</p>{calendar}"#,
            hosted.id,
            escape_html(hosted.description.as_str())
        ),
        JoinState::HostingThen { hosted } => format!(
            r#"<p class="callout">You host <a href="/sesh/{}/host">{}</a> at that time, so you can't save a seat here.</p>{calendar}"#,
            hosted.id,
            escape_html(hosted.description.as_str())
        ),
    }
}
