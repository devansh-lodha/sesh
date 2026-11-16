//! Screen 2: the board, the home screen, with the viewer's most urgent item, then live and
//! upcoming seshes.
//!
//! On a wide screen with scripts the same page becomes a window: one toolbar on top, the list
//! on the left, and a pane on the right where a picked sesh or ask opens, with Post and You as
//! sheets over it. The toolbar's search and Post, the pane, and the sheet are inert extras on
//! phones, hidden by the stylesheet, so phones show the board exactly as before.

use std::fmt::Write as _;

use crate::domain::{Ask, HostPrompt, Seat, SeatStatus, Sesh, Timestamp, UserId};
use crate::views::assets;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, encode_query_value, escape_html, icon, render_page,
    seats_pill, time_tag,
};

/// Which part of the board to show. The choices narrow by time, never by topic, so a host
/// never has to file a sesh under a category before posting it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BoardFilter {
    /// Live seshes, upcoming seshes, and asks.
    #[default]
    All,
    /// Live seshes only.
    Live,
    /// Live seshes and upcoming ones that start later today (IST).
    Today,
    /// Upcoming seshes that start after today.
    Later,
    /// Asks only.
    Asks,
}

impl BoardFilter {
    /// Every choice, in the order the board shows them.
    const ALL: [Self; 5] = [Self::All, Self::Live, Self::Today, Self::Later, Self::Asks];

    /// Reads the `show` query value. Anything unknown shows everything.
    #[must_use]
    pub fn from_query(raw: &str) -> Self {
        match raw.trim() {
            "live" => Self::Live,
            "today" => Self::Today,
            "later" => Self::Later,
            "asks" => Self::Asks,
            _ => Self::All,
        }
    }

    /// The `show` query value, or `None` for the default.
    const fn param(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Live => Some("live"),
            Self::Today => Some("today"),
            Self::Later => Some("later"),
            Self::Asks => Some("asks"),
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Live => "Live",
            Self::Today => "Today",
            Self::Later => "Later",
            Self::Asks => "Asked for",
        }
    }

    /// What an empty choice says while other choices still hold something.
    const fn empty_message(self) -> &'static str {
        match self {
            Self::All => "Nothing on right now",
            Self::Live => "Nothing live right now",
            Self::Today => "Nothing on today",
            Self::Later => "Nothing after today",
            Self::Asks => "No asks right now",
        }
    }

    /// The board's address for this choice, keeping the search.
    fn href(self, query: &str) -> String {
        let query = query.trim();
        match (self.param(), query.is_empty()) {
            (None, true) => String::from("/"),
            (None, false) => format!("/?q={}", encode_query_value(query)),
            (Some(show), true) => format!("/?show={show}"),
            (Some(show), false) => format!("/?show={show}&q={}", encode_query_value(query)),
        }
    }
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
    /// Open asks matching the search, newest first.
    pub asks: &'a [&'a Ask],
    /// Seshes the viewer hosts.
    pub hosted: &'a [&'a Sesh],
    /// The seat the viewer holds, if any.
    pub held: Option<(&'a Sesh, &'a Seat)>,
    /// Whether the You tab has a feedback box to link to.
    pub feedback: bool,
    /// Which part of the board to show.
    pub filter: BoardFilter,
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
    let searching = !view.query.trim().is_empty();
    let total = view
        .live
        .len()
        .saturating_add(view.upcoming.len())
        .saturating_add(view.asks.len());
    // Search and the Show menu appear as soon as the board holds anything: on a short board
    // they cost one line, and people look for search before they scroll. An empty board
    // offers only Post. The toolbar carries its own copy of search and Post: on phones search
    // sits below the activity and Post floats at the bottom, an order one element cannot
    // follow.
    let show_search = searching || total > 0;
    let (upcoming_today, upcoming_later) = split_upcoming(view.upcoming, now);
    let menu = render_filter_menu(view, &upcoming_today, &upcoming_later);
    let search_row = |row_class: &str, search_class: &str| {
        if show_search {
            format!(
                r#"<div class="{row_class}">{}{menu}</div>"#,
                render_search(view.query, view.filter, search_class)
            )
        } else {
            String::new()
        }
    };
    let toolbar_search = search_row("search-row toolbar-search-row", "search toolbar-search");
    let mut html = format!(
        r#"<div class="board-head"><img class="board-logo" src="/assets/icon.svg?v={version}" alt="" width="34" height="34"><h1 class="large-title">Sesh</h1>{pilot}{toolbar_search}<a class="button button-prominent toolbar-post" href="/post">{plus}Post</a>{you_button}</div><div class="board-list">"#,
        plus = icon("plus")
    );

    if let Some(activity) = render_activity(view, now) {
        html.push_str(&activity);
    }

    html.push_str(&search_row("search-row", "search"));

    let shown = Shown::pick(view, &upcoming_today, &upcoming_later);
    if total > 0 && shown.is_empty() {
        let _ = write!(
            html,
            r#"<section class="empty"><p class="empty-title">{}</p><a class="button button-glass" href="{}">Show everything</a></section>"#,
            view.filter.empty_message(),
            escape_html(&BoardFilter::All.href(view.query))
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
                r#"<section class="empty empty-hero"><span class="empty-icon">{}</span><p class="empty-title">Nothing on right now</p><p class="secondary">Post what you're up to and where, and people nearby can walk over and join. To see how joining works, ask a friend to post one.</p></section>"#,
                icon("now")
            );
        }
    }

    if !shown.live.is_empty() {
        html.push_str(r#"<section class="section"><h2 class="section-title"><span class="live-dot" aria-hidden="true"></span>Live</h2><ul class="list">"#);
        for &sesh in shown.live {
            render_live_row(&mut html, sesh, view.user_id);
        }
        html.push_str("</ul></section>");
    }

    if !shown.upcoming.is_empty() {
        let title = match view.filter {
            BoardFilter::Today => "Later today",
            BoardFilter::Later => "Later",
            BoardFilter::All | BoardFilter::Live | BoardFilter::Asks => "Upcoming",
        };
        let _ = write!(
            html,
            r#"<section class="section"><h2 class="section-title">{title}</h2><ul class="list">"#
        );
        for &sesh in &shown.upcoming {
            render_upcoming_row(&mut html, sesh, view.user_id, now);
        }
        html.push_str("</ul></section>");
    }

    if !shown.asks.is_empty() {
        html.push_str(
            r#"<section class="section"><h2 class="section-title">Asked for</h2><ul class="list">"#,
        );
        for &ask in shown.asks {
            render_ask_row(&mut html, ask, view.user_id, now);
        }
        html.push_str("</ul></section>");
    }
    html.push_str("</div>");
    render_pane(&mut html);

    render_page(&Page::new(
        "Sesh",
        Chrome::Home,
        Live::Board,
        view.ctx,
        &html,
    ))
}

/// Splits upcoming seshes into those starting later today (IST) and those after today.
fn split_upcoming<'a>(upcoming: &[&'a Sesh], now: Timestamp) -> (Vec<&'a Sesh>, Vec<&'a Sesh>) {
    let today = now.format_ist_date();
    let mut later_today: Vec<&'a Sesh> = Vec::new();
    let mut after_today: Vec<&'a Sesh> = Vec::new();
    for &sesh in upcoming {
        if sesh.start_at.format_ist_date() == today {
            later_today.push(sesh);
        } else {
            after_today.push(sesh);
        }
    }
    (later_today, after_today)
}

/// What the chosen filter leaves on the board.
struct Shown<'a> {
    live: &'a [&'a Sesh],
    upcoming: Vec<&'a Sesh>,
    asks: &'a [&'a Ask],
}

impl<'a> Shown<'a> {
    fn pick(
        view: &BoardView<'a>,
        upcoming_today: &[&'a Sesh],
        upcoming_later: &[&'a Sesh],
    ) -> Self {
        let none_live: &'a [&'a Sesh] = &[];
        let no_asks: &'a [&'a Ask] = &[];
        let (live, upcoming, asks) = match view.filter {
            BoardFilter::All => (view.live, view.upcoming.to_vec(), view.asks),
            BoardFilter::Live => (view.live, Vec::new(), no_asks),
            BoardFilter::Today => (view.live, upcoming_today.to_vec(), no_asks),
            BoardFilter::Later => (none_live, upcoming_later.to_vec(), no_asks),
            BoardFilter::Asks => (none_live, Vec::new(), view.asks),
        };
        Self {
            live,
            upcoming,
            asks,
        }
    }

    const fn is_empty(&self) -> bool {
        self.live.is_empty() && self.upcoming.is_empty() && self.asks.is_empty()
    }
}

/// The Show menu beside search: a button naming the current choice, opening a list of every
/// choice with how many it holds. It is a `details` element of plain links, so it opens and
/// works without scripts, and the address says which choice is open.
fn render_filter_menu(
    view: &BoardView<'_>,
    upcoming_today: &[&Sesh],
    upcoming_later: &[&Sesh],
) -> String {
    let mut options = String::new();
    let mut current_count = 0;
    for filter in BoardFilter::ALL {
        let count = match filter {
            BoardFilter::All => view
                .live
                .len()
                .saturating_add(view.upcoming.len())
                .saturating_add(view.asks.len()),
            BoardFilter::Live => view.live.len(),
            BoardFilter::Today => view.live.len().saturating_add(upcoming_today.len()),
            BoardFilter::Later => upcoming_later.len(),
            BoardFilter::Asks => view.asks.len(),
        };
        let current = if filter == view.filter {
            current_count = count;
            r#" aria-current="page""#
        } else {
            ""
        };
        let _ = write!(
            options,
            r#"<a class="filter-option" href="{href}"{current}><span class="filter-check">{check}</span>{label} <span class="filter-count">{count}</span></a>"#,
            href = escape_html(&filter.href(view.query)),
            label = filter.label(),
            check = icon("check"),
        );
    }
    let narrowed = if view.filter == BoardFilter::All {
        ""
    } else {
        " filter-button-on"
    };
    format!(
        r#"<details class="filter-menu"><summary class="filter-button{narrowed}" aria-label="Show: {label}"><span class="filter-button-label">{label}</span><span class="filter-count">{current_count}</span><span class="filter-chevron">{chevron}</span></summary><div class="filter-list">{options}</div></details>"#,
        label = view.filter.label(),
        chevron = icon("chevron-right"),
    )
}

/// The search form, as a GET to the board so it works without scripts. It carries the
/// chosen filter, so searching keeps the view the person picked.
fn render_search(query: &str, filter: BoardFilter, class: &str) -> String {
    let keep = filter.param().map_or_else(String::new, |show| {
        format!(r#"<input type="hidden" name="show" value="{show}">"#)
    });
    format!(
        r#"<form class="{class}" method="get" action="/" role="search">{keep}<label class="search-field">{}<input type="search" name="q" value="{}" aria-label="Search what people are doing" enterkeyhint="search" autocomplete="off"></label></form>"#,
        icon("search"),
        escape_html(query)
    )
}

/// The pane beside the list and the sheet over the board, both for wide screens.
///
/// Scripts fill the pane with the sesh or ask picked on the left, and the sheet with Post or
/// You. Their close buttons need those scripts, so they stay hidden until scripts show them;
/// without scripts the stylesheet never shows the pane, and every link opens its own page.
fn render_pane(html: &mut String) {
    let close = icon("xmark");
    let _ = write!(
        html,
        r#"<div class="split-handle" role="separator" aria-orientation="vertical" aria-label="Resize the list" tabindex="0"></div><section id="pane" class="pane" aria-label="Details"><div class="pane-bar" hidden><button type="button" class="float-button glass" data-pane-close aria-label="Close">{close}</button><span class="pane-trailing"></span></div><div class="pane-content" hidden></div><div class="pane-empty">{empty}<p>Pick a sesh or an ask to see it here.</p></div></section><dialog id="desk-sheet" class="desk-sheet glass"><div class="desk-sheet-bar"><button type="button" class="float-button" data-sheet-close aria-label="Close">{close}</button><p class="desk-sheet-title"></p><span aria-hidden="true"></span></div><div class="desk-sheet-body"></div></dialog>"#,
        empty = icon("now")
    );
}

/// The way into You: the viewer's photo when Google gave one. It carries no dot or badge:
/// a dot reads as something waiting for attention, and the activity at the top of the board
/// already shows what the person hosts or holds.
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
    format!(r#"<a class="you-button glass" href="/you" aria-label="You">{face}</a>"#)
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

    // Checking in is the most urgent thing a host can do, so it comes before a seat they hold
    // somewhere else.
    for &sesh in view.hosted {
        if sesh.can_check_in(now) {
            return Some(capsule(
                "activity-live",
                format!("/sesh/{}/checkin", sesh.id),
                "check",
                String::from("Time to check in"),
                escape_html(sesh.description.as_str()),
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
                format!("Seat saved for {desc}"),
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
    }
    None
}

fn render_live_row(out: &mut String, sesh: &Sesh, user_id: UserId) {
    let trailing = if sesh.host_id == user_id {
        String::from(r#"<span class="pill pill-own">Yours</span>"#)
    } else if sesh.seats.iter().any(|s| s.user_id == user_id) {
        String::from(r#"<span class="pill pill-own">Your seat</span>"#)
    } else {
        seats_pill(sesh)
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

/// One ask on the board: its line, how many would join, and when it was asked. No names.
fn render_ask_row(out: &mut String, ask: &Ask, user_id: UserId, now: Timestamp) {
    let trailing = if ask.asker == user_id {
        r#"<span class="pill pill-own">Yours</span>"#
    } else if ask.wanted_by(user_id) {
        r#"<span class="pill pill-own">You'd join</span>"#
    } else {
        ""
    };
    let _ = write!(
        out,
        r#"<li><a class="row row-link" href="/asks/{id}"><span class="row-text"><span class="row-title">{text}</span><span class="row-sub">{count} would join &middot; asked {ago}</span></span>{trailing}{chevron}</a></li>"#,
        id = ask.id,
        text = escape_html(ask.text.as_str()),
        count = ask.would_join(),
        ago = ask.asked_ago(now),
        chevron = icon("chevron-right"),
    );
}

fn render_upcoming_row(out: &mut String, sesh: &Sesh, user_id: UserId, now: Timestamp) {
    let trailing = if sesh.host_id == user_id {
        String::from(r#"<span class="pill pill-own">Yours</span>"#)
    } else if sesh.seats.iter().any(|s| s.user_id == user_id) {
        String::from(r#"<span class="pill pill-own">Your seat</span>"#)
    } else {
        seats_pill(sesh)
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
