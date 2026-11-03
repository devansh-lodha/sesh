//! Screen 9: the You tab, with the viewer's seshes and seat, appearance, and account.

use std::fmt::Write as _;

use crate::domain::{FirstName, Seat, SeatStatus, Sesh};
use crate::views::layout::{
    Chrome, Live, Page, PageContext, Tab, Theme, confirmed_action, escape_html, icon, render_page,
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
}

/// Renders the You tab.
#[must_use]
pub fn render_you_screen(view: &YouView<'_>) -> String {
    let now = view.ctx.now;
    let mut html = format!(
        r#"<h1 class="large-title">You</h1><p class="lead lead-tight">Signed in as {}</p>"#,
        escape_html(view.first_name.as_str())
    );

    html.push_str(r#"<section class="section"><h2 class="section-title">Your seshes</h2>"#);
    if view.hosted.is_empty() && view.held.is_none() {
        html.push_str(
            r#"<div class="empty empty-compact"><p class="secondary">Nothing yet. Post what you're up to, or join someone nearby.</p><a class="button button-prominent" href="/post">Post a sesh</a></div>"#,
        );
    } else {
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
        html.push_str("</ul>");
    }
    html.push_str("</section>");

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
        Chrome::Tabs {
            current: Tab::You,
            you_has_activity: false,
        },
        Live::Off,
        view.ctx,
        &html,
    ))
}
