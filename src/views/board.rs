//! Screen 2: the board, the home screen, with the viewer's most urgent item, then live and
//! upcoming seshes.

use std::fmt::Write as _;

use crate::domain::{HostPrompt, Seat, SeatStatus, Sesh, Timestamp, UserId};
use crate::views::assets;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, escape_html, icon, render_page, seats_pill, time_tag,
};
use crate::views::map::{self, MapMarker};

/// Search appears once the board holds more seshes than fit on one screen.
const SEARCH_THRESHOLD: usize = 5;

/// How the board lays out its seshes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BoardLayout {
    /// Live, then upcoming, as rows. The default.
    #[default]
    List,
    /// Pins on the campus map, with seshes that have no pin listed below it.
    Map,
}

/// Everything the board shows to one person.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct BoardView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The viewer.
    pub user_id: UserId,
    /// Current search text.
    pub query: &'a str,
    /// Live seshes matching the search.
    pub live: &'a [&'a Sesh],
    /// Upcoming seshes matching the search.
    pub upcoming: &'a [&'a Sesh],
    /// Seshes the viewer hosts.
    pub hosted: &'a [&'a Sesh],
    /// The seat the viewer holds, if any.
    pub held: Option<(&'a Sesh, &'a Seat)>,
    /// Whether the You tab has a feedback box to link to.
    pub feedback: bool,
    /// List or map.
    pub layout: BoardLayout,
}

/// Renders the board.
#[must_use]
pub fn render_board_screen(view: &BoardView<'_>) -> String {
    let now = view.ctx.now;
    let version = assets::version();
    let you_button = render_you_button(view);
    let pilot = if view.feedback {
        r#"<a class="pilot-pill" href="/you#feedback"><span class="pilot-pill-lead">Early pilot &middot;&nbsp;</span>Feedback</a>"#
    } else {
        ""
    };
    let mut html = format!(
        r#"<div class="board-head"><img class="board-logo" src="/assets/icon.svg?v={version}" alt="" width="34" height="34"><h1 class="large-title">Sesh</h1>{pilot}{you_button}</div>"#
    );

    if let Some(activity) = render_activity(view, now) {
        html.push_str(&activity);
    }

    html.push_str(&render_layout_switch(view.layout));

    let searching = !view.query.trim().is_empty();
    let total = view.live.len().saturating_add(view.upcoming.len());
    if searching || total >= SEARCH_THRESHOLD {
        // Searching keeps the map open when that is where the person searched from.
        let keep_map = match view.layout {
            BoardLayout::Map => r#"<input type="hidden" name="view" value="map">"#,
            BoardLayout::List => "",
        };
        let _ = write!(
            html,
            r#"<form class="search" method="get" action="/" role="search">{keep_map}<label class="search-field">{}<input type="search" name="q" value="{}" aria-label="Search what people are doing" enterkeyhint="search" autocomplete="off"></label></form>"#,
            icon("search"),
            escape_html(view.query)
        );
    }

    if total == 0 {
        if searching {
            let _ = write!(
                html,
                r#"<section class="empty"><p class="empty-title">Nothing matches &ldquo;{}&rdquo;</p><a class="button button-glass" href="/">Clear search</a></section>"#,
                escape_html(view.query.trim())
            );
        } else {
            let _ = write!(
                html,
                r#"<section class="empty empty-hero"><span class="empty-icon">{}</span><p class="empty-title">Nothing on right now</p><p class="secondary">Post what you're up to and where. People nearby can walk over and join.</p><a class="button button-prominent" href="/post">Post a sesh</a></section>"#,
                icon("now")
            );
        }
    }

    match view.layout {
        BoardLayout::List => render_list(&mut html, view, now),
        BoardLayout::Map => render_map(&mut html, view, now),
    }

    render_page(&Page::new(
        "Sesh",
        Chrome::Home,
        Live::Board,
        view.ctx,
        &html,
    ))
}

/// The List and Map switch. Plain links, so it works without the script and the address
/// says which view is open.
fn render_layout_switch(layout: BoardLayout) -> String {
    let current = |on: bool| if on { r#" aria-current="page""# } else { "" };
    format!(
        r#"<nav class="view-switch" aria-label="Show seshes as"><a class="view-switch-item" href="/"{list}>List</a><a class="view-switch-item" href="/?view=map"{map}>Map</a></nav>"#,
        list = current(layout == BoardLayout::List),
        map = current(layout == BoardLayout::Map),
    )
}

/// Live seshes, then upcoming ones, as rows.
fn render_list(html: &mut String, view: &BoardView<'_>, now: Timestamp) {
    if !view.live.is_empty() {
        html.push_str(r#"<section class="section"><h2 class="section-title"><span class="live-dot" aria-hidden="true"></span>Live</h2><ul class="list">"#);
        for &sesh in view.live {
            render_live_row(html, sesh, view.user_id);
        }
        html.push_str("</ul></section>");
    }

    if !view.upcoming.is_empty() {
        html.push_str(
            r#"<section class="section"><h2 class="section-title">Upcoming</h2><ul class="list">"#,
        );
        for &sesh in view.upcoming {
            render_upcoming_row(html, sesh, view.user_id, now);
        }
        html.push_str("</ul></section>");
    }
}

/// The campus map with a pin per pinned sesh, then the seshes without a pin as rows, so
/// switching to the map never hides one.
fn render_map(html: &mut String, view: &BoardView<'_>, now: Timestamp) {
    let mut markers: Vec<MapMarker<'_>> = Vec::new();
    for (seshes, live) in [(view.live, true), (view.upcoming, false)] {
        for &sesh in seshes {
            if let Some(pin) = sesh.pin {
                markers.push(MapMarker {
                    sesh_id: sesh.id,
                    pin,
                    label: sesh.description.as_str(),
                    live,
                });
            }
        }
    }
    html.push_str(&map::render_board_map(&markers));

    let unpinned_live = view.live.iter().filter(|s| s.pin.is_none());
    let unpinned_upcoming = view.upcoming.iter().filter(|s| s.pin.is_none());
    let mut rows = String::new();
    for &sesh in unpinned_live {
        render_live_row(&mut rows, sesh, view.user_id);
    }
    for &sesh in unpinned_upcoming {
        render_upcoming_row(&mut rows, sesh, view.user_id, now);
    }
    if !rows.is_empty() {
        let _ = write!(
            html,
            r#"<section class="section"><h2 class="section-title">Not on the map</h2><ul class="list">{rows}</ul></section>"#
        );
    }
}

/// The way into You: the viewer's photo when Google gave one, with a dot while they host
/// or hold a seat, since You lists those.
fn render_you_button(view: &BoardView<'_>) -> String {
    let face = view.ctx.avatar_url.map_or_else(
        || icon("person"),
        |url| {
            format!(
                r#"<img class="you-avatar" src="{}" alt="" width="32" height="32" referrerpolicy="no-referrer">"#,
                escape_html(url)
            )
        },
    );
    let (dot, label) = if !view.hosted.is_empty() || view.held.is_some() {
        (
            r#"<span class="you-dot" aria-hidden="true"></span>"#,
            "You, something active",
        )
    } else {
        ("", "You")
    };
    format!(r#"<a class="you-button glass" href="/you" aria-label="{label}">{face}{dot}</a>"#)
}

/// The one thing that needs the viewer most right now, shaped like a Live Activity.
fn render_activity(view: &BoardView<'_>, now: Timestamp) -> Option<String> {
    let capsule = |tone: &str, href: String, symbol: &str, title: String, sub: String| {
        format!(
            r#"<a class="activity {tone}" href="{href}"><span class="activity-icon">{}</span><span class="activity-text"><span class="activity-title">{title}</span><span class="activity-sub">{sub}</span></span>{}</a>"#,
            icon(symbol),
            icon("chevron-right")
        )
    };

    for &sesh in view.hosted {
        if let Some(prompt) = sesh.pending_prompt {
            let title = match prompt {
                HostPrompt::StillHere { .. } => String::from("Still here?"),
                HostPrompt::CantFindHost { reported_by, .. } => {
                    sesh.seats.iter().find(|s| s.id == reported_by).map_or_else(
                        || String::from("Someone can't find you"),
                        |s| format!("{} can't find you", escape_html(s.first_name.as_str())),
                    )
                }
            };
            let sub = format!(
                r#"Confirm within <span data-until="{}" data-format="words">10 min</span>"#,
                prompt.deadline().as_secs()
            );
            return Some(capsule(
                "activity-alert",
                format!("/sesh/{}/host", sesh.id),
                "bell",
                title,
                sub,
            ));
        }
    }

    if let Some((sesh, seat)) = view.held {
        let desc = escape_html(sesh.description.as_str());
        return Some(match seat.status {
            SeatStatus::OnTheWay { .. } if sesh.is_scheduled() => capsule(
                "activity-live",
                format!("/sesh/{}/on-the-way", sesh.id),
                "clock",
                format!("Seat reserved for {desc}"),
                format!(
                    "{} at {}",
                    sesh.start_at.format_ist_day(now),
                    time_tag(sesh.start_at)
                ),
            ),
            SeatStatus::OnTheWay {
                hold_expires_at, ..
            } => capsule(
                "activity-live",
                format!("/sesh/{}/on-the-way", sesh.id),
                "walk",
                format!("On your way to {desc}"),
                format!(
                    r#"Seat held <span data-until="{}" data-format="words">15 min</span>"#,
                    hold_expires_at.as_secs()
                ),
            ),
            SeatStatus::Arrived { .. } => capsule(
                "activity-live",
                format!("/sesh/{}/in-sesh", sesh.id),
                "check",
                format!("In {desc}"),
                format!("Until {}", time_tag(sesh.end_at)),
            ),
        });
    }

    for &sesh in view.hosted {
        let desc = escape_html(sesh.description.as_str());
        if sesh.is_live() {
            let coming = sesh.seats.iter().filter(|s| s.is_on_the_way()).count();
            let sub = match coming {
                0 => format!("Until {}", time_tag(sesh.end_at)),
                1 => String::from("1 person on the way"),
                n => format!("{n} people on the way"),
            };
            return Some(capsule(
                "activity-live",
                format!("/sesh/{}/host", sesh.id),
                "now",
                format!("Hosting {desc}"),
                sub,
            ));
        }
        if sesh.can_check_in(now) {
            return Some(capsule(
                "activity-live",
                format!("/sesh/{}/checkin", sesh.id),
                "check",
                String::from("Time to check in"),
                desc,
            ));
        }
    }
    None
}

fn render_live_row(out: &mut String, sesh: &Sesh, user_id: UserId) {
    let trailing = if sesh.host_id == user_id {
        String::from(r#"<span class="pill pill-own">Yours</span>"#)
    } else if sesh.seats.iter().any(|s| s.user_id == user_id) {
        String::from(r#"<span class="pill pill-own">Your seat</span>"#)
    } else {
        seats_pill(sesh.seats_left())
    };
    let late = if sesh.is_late_night() {
        format!(
            r#"<span class="row-flag">{}Late night</span>"#,
            icon("moon")
        )
    } else {
        String::new()
    };
    let _ = write!(
        out,
        r#"<li><a class="row row-link" href="/sesh/{id}"><span class="row-text"><span class="row-title">{desc}</span><span class="row-sub">{place} &middot; until {end}</span>{late}</span>{trailing}{chevron}</a></li>"#,
        id = sesh.id,
        desc = escape_html(sesh.description.as_str()),
        place = escape_html(sesh.place.as_str()),
        end = time_tag(sesh.end_at),
        chevron = icon("chevron-right")
    );
}

fn render_upcoming_row(out: &mut String, sesh: &Sesh, user_id: UserId, now: Timestamp) {
    let trailing = if sesh.host_id == user_id {
        String::from(r#"<span class="pill pill-own">Yours</span>"#)
    } else if sesh.seats.iter().any(|s| s.user_id == user_id) {
        String::from(r#"<span class="pill pill-own">Your seat</span>"#)
    } else {
        seats_pill(sesh.seats_left())
    };
    let late = if sesh.is_late_night() {
        format!(
            r#"<span class="row-flag">{}Late night</span>"#,
            icon("moon")
        )
    } else {
        String::new()
    };
    let _ = write!(
        out,
        r#"<li><a class="row row-link" href="/sesh/{id}"><span class="row-text"><span class="row-title">{desc}</span><span class="row-sub">{day} {start} &middot; {place}</span>{late}</span>{trailing}{chevron}</a></li>"#,
        id = sesh.id,
        desc = escape_html(sesh.description.as_str()),
        day = sesh.start_at.format_ist_day(now),
        start = time_tag(sesh.start_at),
        place = escape_html(sesh.place.as_str()),
        chevron = icon("chevron-right")
    );
}
