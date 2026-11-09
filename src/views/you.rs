//! Screen 9: You, opened from the board, with the viewer's seshes and seat, appearance,
//! and account.

use std::fmt::Write as _;

use crate::domain::{BlockedPerson, FirstName, Seat, SeatStatus, Sesh};
use crate::views::layout::{
    Chrome, Live, Page, PageContext, Theme, confirmed_action, escape_html, icon, render_page,
    time_tag,
};

/// Everything the You tab shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct YouView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The viewer's first name.
    pub first_name: &'a FirstName,
    /// Seshes the viewer hosts.
    pub hosted: &'a [&'a Sesh],
    /// The seat the viewer holds, if any.
    pub held: Option<(&'a Sesh, &'a Seat)>,
    /// People the viewer has blocked from joining their seshes.
    pub blocked: &'a [BlockedPerson],
}

/// Renders the You tab.
#[must_use]
pub fn render_you_screen(view: &YouView<'_>) -> String {
    let name_escaped = escape_html(view.first_name.as_str());
    let avatar = render_avatar(view.ctx.avatar_url, view.first_name);
    let mut html = format!(
        r#"<div class="profile-head">{avatar}<div><h1 class="large-title">You</h1><p class="lead lead-tight">Signed in as {name_escaped}</p></div></div>"#
    );

    let _ = write!(
        html,
        r#"<section class="section"><h2 class="section-title">Display name</h2><form class="list" method="post" action="/you/name"><div class="row"><div class="row-text"><label class="field-label" for="display-name">Single-word name shown to hosts and guests</label><input id="display-name" class="name-input" name="first_name" type="text" required maxlength="40" pattern="\S+" title="Use a single word without spaces" value="{name_escaped}" autocomplete="given-name"></div><button class="button button-prominent button-small" type="submit">Save</button></div></form></section>"#
    );

    render_your_seshes(&mut html, view);

    let checked = |theme: Theme| {
        if view.ctx.theme == theme {
            " checked"
        } else {
            ""
        }
    };
    let _ = write!(
        html,
        r#"<section class="section"><h2 class="section-title">Appearance</h2><form method="post" action="/you/theme" data-autosave><div class="segmented" role="radiogroup" aria-label="Appearance"><input class="segment-input" type="radio" id="theme-system" name="theme" value="system"{s}><label class="segment" for="theme-system">Automatic</label><input class="segment-input" type="radio" id="theme-light" name="theme" value="light"{l}><label class="segment" for="theme-light">Light</label><input class="segment-input" type="radio" id="theme-dark" name="theme" value="dark"{d}><label class="segment" for="theme-dark">Dark</label></div><noscript><button class="button button-glass button-small" type="submit">Save</button></noscript></form></section>"#,
        s = checked(Theme::System),
        l = checked(Theme::Light),
        d = checked(Theme::Dark),
    );

    render_blocked(&mut html, view.blocked);

    let _ = write!(
        html,
        r#"<section class="section" id="feedback"><h2 class="section-title">Early pilot feedback</h2><form class="stack" method="post" action="/you/feedback"><div class="list"><div class="field"><div class="field-head"><label class="field-label" for="feedback-message">Spot a bug or have an idea? Tell us</label><span class="counter" id="feedback-count"></span></div><input id="feedback-message" name="message" type="text" required maxlength="500" data-counter="feedback-count" aria-describedby="feedback-count" autocomplete="off"></div></div><button class="button button-glass" type="submit">Send feedback</button></form></section>"#
    );

    let end_all = confirmed_action(
        "/you/end-all",
        "End all my activity",
        "End everything? This ends seshes you host, frees your seat, and signs you out.",
        "row-button destructive",
    );
    let _ = write!(
        html,
        r#"<section class="section"><ul class="list"><li><a class="row row-button" href="/welcome?next=/you">How Sesh works</a></li><li><form method="post" action="/signout"><button class="row-button" type="submit">Sign out</button></form></li><li>{end_all}</li></ul><p class="footnote">Seshes, seats, and first names delete themselves when a sesh ends. Nothing about you is kept.</p></section>"#
    );

    render_page(&Page::new(
        "You",
        Chrome::Back {
            href: "/",
            label: "Sesh",
            trailing: "",
        },
        Live::Off,
        view.ctx,
        &html,
    ))
}

fn render_avatar(avatar_url: Option<&str>, first_name: &FirstName) -> String {
    avatar_url.map_or_else(
        || {
            let initial: String = first_name.as_str().chars().take(1).collect();
            format!(
                r#"<span class="profile-avatar profile-initial" aria-hidden="true">{}</span>"#,
                escape_html(&initial)
            )
        },
        |url| {
            format!(
                r#"<img class="profile-avatar" src="{}" alt="" width="48" height="48" referrerpolicy="no-referrer">"#,
                escape_html(url)
            )
        },
    )
}

fn render_your_seshes(html: &mut String, view: &YouView<'_>) {
    let now = view.ctx.now;
    html.push_str(r#"<section class="section"><h2 class="section-title">Your seshes</h2>"#);
    if view.hosted.is_empty() && view.held.is_none() {
        html.push_str(
            r#"<div class="empty empty-compact"><p class="secondary">Nothing yet. Post what you're up to, or join someone nearby.</p><a class="button button-prominent" href="/post">Post a sesh</a></div></section>"#,
        );
        return;
    }

    html.push_str(r#"<ul class="list">"#);
    for &sesh in view.hosted {
        let (href, sub) = if sesh.is_live() {
            (
                format!("/sesh/{}/host", sesh.id),
                format!("Hosting now, until {}", time_tag(sesh.end_at)),
            )
        } else {
            (
                format!("/sesh/{}/host", sesh.id),
                format!(
                    "Hosting {} at {}",
                    sesh.start_at.format_ist_day(now),
                    time_tag(sesh.start_at)
                ),
            )
        };
        let _ = write!(
            html,
            r#"<li><a class="row row-link" href="{href}"><span class="row-text"><span class="row-title">{}</span><span class="row-sub">{sub}</span></span>{}</a></li>"#,
            escape_html(sesh.description.as_str()),
            icon("chevron-right")
        );
    }
    if let Some((sesh, seat)) = view.held {
        let (href, sub) = match seat.status {
            // The 15-minute hold starts at check-in, so before that only the start matters.
            SeatStatus::OnTheWay { .. } if sesh.is_scheduled() => (
                format!("/sesh/{}/on-the-way", sesh.id),
                format!(
                    "Seat reserved, starts {} at {}",
                    sesh.start_at.format_ist_day(now),
                    time_tag(sesh.start_at)
                ),
            ),
            SeatStatus::OnTheWay {
                hold_expires_at, ..
            } => (
                format!("/sesh/{}/on-the-way", sesh.id),
                format!("On your way, arrive by {}", time_tag(hold_expires_at)),
            ),
            SeatStatus::Arrived { .. } => (
                format!("/sesh/{}/in-sesh", sesh.id),
                format!("You're in, until {}", time_tag(sesh.end_at)),
            ),
        };
        let _ = write!(
            html,
            r#"<li><a class="row row-link" href="{href}"><span class="row-text"><span class="row-title">{}</span><span class="row-sub">{sub}</span></span>{}</a></li>"#,
            escape_html(sesh.description.as_str()),
            icon("chevron-right")
        );
    }
    html.push_str("</ul></section>");
}

fn render_blocked(html: &mut String, blocked: &[BlockedPerson]) {
    if blocked.is_empty() {
        return;
    }
    html.push_str(
        r#"<section class="section"><h2 class="section-title">Blocked people</h2><ul class="list">"#,
    );
    for person in blocked {
        let _ = write!(
            html,
            r#"<li class="row"><span class="row-text"><span class="row-title">{}</span><span class="row-sub">Cannot join seshes you host</span></span><form method="post" action="/you/unblock"><input type="hidden" name="user_id" value="{}"><button class="button button-glass button-small" type="submit">Unblock</button></form></li>"#,
            escape_html(person.first_name.as_str()),
            person.user_id.to_hex()
        );
    }
    html.push_str("</ul></section>");
}
