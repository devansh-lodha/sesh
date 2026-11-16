//! Page shell, shared components, and HTML escaping.

use std::fmt::Write as _;

use axum::http::StatusCode;

use crate::domain::{Notice, Sesh, SeshId, Timestamp};
use crate::views::assets;
use crate::views::calendar::CalendarSync;

/// The person's appearance choice, remembered in a cookie. Sesh starts dark and switches
/// only when the person chooses, so every page renders the same way on every device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Theme {
    /// Light surfaces.
    Light,
    /// Dark surfaces, the starting choice.
    #[default]
    Dark,
}

impl Theme {
    /// Reads a stored choice; anything else means the dark start.
    #[must_use]
    pub fn from_choice(value: &str) -> Self {
        if value.trim() == "light" {
            Self::Light
        } else {
            Self::Dark
        }
    }

    /// The value stored in the cookie and used in the page.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// Values every page needs: render time, live-update version, notices, and appearance.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct PageContext<'a> {
    /// Server time the page was rendered at; scripts use it to correct the device clock.
    pub now: Timestamp,
    /// Change number the page reflects; live updates resume from here.
    pub version: u64,
    /// One-time notices to show as banners.
    pub notices: &'a [Notice],
    /// Light or dark.
    pub theme: Theme,
    /// Optional Google profile photo URL for the signed-in person.
    pub avatar_url: Option<&'a str>,
    /// Whether Google Calendar sync is offered here and on for the person's account.
    pub calendar: CalendarSync,
}

impl<'a> PageContext<'a> {
    /// Creates a page context with the dark start.
    #[must_use]
    pub const fn new(now: Timestamp, version: u64, notices: &'a [Notice]) -> Self {
        Self {
            now,
            version,
            notices,
            theme: Theme::Dark,
            avatar_url: None,
            calendar: CalendarSync::Unavailable,
        }
    }

    /// Sets whether Google Calendar sync is offered and on.
    #[must_use]
    pub const fn with_calendar(self, calendar: CalendarSync) -> Self {
        Self { calendar, ..self }
    }

    /// Sets the appearance.
    #[must_use]
    pub const fn with_theme(self, theme: Theme) -> Self {
        Self { theme, ..self }
    }

    /// Sets the viewer's Google profile avatar URL, when available.
    #[must_use]
    pub const fn with_avatar(self, avatar_url: Option<&'a str>) -> Self {
        Self { avatar_url, ..self }
    }
}

/// How the page is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Chrome<'a> {
    /// The single top-level screen: large title in the page and a floating Post button.
    /// Everything else, You included, is reached from it and leads back to it.
    Home,
    /// A screen one level down: a floating glass back button, plus optional trailing
    /// controls (trusted HTML).
    Back {
        /// Where the back button goes.
        href: &'a str,
        /// Accessible name for the back button, usually the previous screen.
        label: &'a str,
        /// Trailing floating controls as trusted HTML, or an empty string.
        trailing: &'a str,
    },
    /// A sheet for a focused task, with a Cancel button and a title.
    Sheet {
        /// Where Cancel goes.
        cancel_href: &'a str,
    },
    /// No controls at all, for screens where the app steps back.
    Hidden,
}

/// Where a page opens on a wide screen, which keeps the board in view.
///
/// Phones always show each page on its own. On a wide screen with scripts, the board stays
/// in view and a page marked here opens inside it instead. Without scripts every page still
/// opens on its own, so the marker only ever adds to a working page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Wide {
    /// A page of its own, as on a phone.
    #[default]
    Alone,
    /// The detail pane beside the board's list: a sesh, an ask, or the way to a sesh.
    Pane,
    /// A sheet over the board: Post and You.
    Sheet,
}

impl Wide {
    /// The `data-wide` attribute scripts read, or nothing for a page of its own.
    const fn attribute(self) -> &'static str {
        match self {
            Self::Alone => "",
            Self::Pane => r#" data-wide="pane""#,
            Self::Sheet => r#" data-wide="sheet""#,
        }
    }
}

/// Which changes refresh the open page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Live {
    /// The page never refreshes on its own.
    Off,
    /// Any change on the board refreshes the page.
    Board,
    /// Only changes to this sesh (or board-wide changes) refresh the page.
    Sesh(SeshId),
}

/// A complete page ready to render.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Page<'a> {
    /// Document title, before the app name.
    pub title: &'a str,
    /// Framing variant.
    pub chrome: Chrome<'a>,
    /// Live-update scope.
    pub live: Live,
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// Extra class names for `<main>` (trusted), or an empty string.
    pub main_class: &'a str,
    /// Where the page opens on a wide screen.
    pub wide: Wide,
    /// Page content as trusted HTML.
    pub body: &'a str,
    /// The public address, when the page carries the tags chat apps read to preview a link.
    pub link_preview: Option<&'a str>,
}

impl<'a> Page<'a> {
    /// Creates a page of its own with no extra `<main>` classes.
    #[must_use]
    pub const fn new(
        title: &'a str,
        chrome: Chrome<'a>,
        live: Live,
        ctx: PageContext<'a>,
        body: &'a str,
    ) -> Self {
        Self {
            title,
            chrome,
            live,
            ctx,
            main_class: "",
            wide: Wide::Alone,
            body,
            link_preview: None,
        }
    }

    /// Adds the tags chat apps read to preview a shared link, with the icon under
    /// `public_url`, since previews need a full address.
    #[must_use]
    pub const fn with_link_preview(self, public_url: &'a str) -> Self {
        Self {
            link_preview: Some(public_url),
            ..self
        }
    }

    /// Adds class names to `<main>`.
    #[must_use]
    pub const fn with_main_class(self, main_class: &'a str) -> Self {
        Self { main_class, ..self }
    }

    /// Sets where the page opens on a wide screen.
    #[must_use]
    pub const fn with_wide(self, wide: Wide) -> Self {
        Self { wide, ..self }
    }
}

/// Escapes untrusted user text for safe insertion into HTML text or attribute contexts.
#[must_use]
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// The label for a sesh's place, which is only a plan until the host checks in.
#[must_use]
pub const fn place_label(sesh: &Sesh) -> &'static str {
    if sesh.is_scheduled() {
        "Planned spot"
    } else {
        "Where"
    }
}

/// Percent-encodes a value for use in a URL query string.
#[must_use]
pub fn encode_query_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Turns a lowercase error message into display copy: first letter capitalised, with a
/// closing full stop.
#[must_use]
pub fn sentence_case(message: &str) -> String {
    let mut chars = message.trim().chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().collect();
    out.push_str(chars.as_str());
    if !out.ends_with(['.', '?', '!']) {
        out.push('.');
    }
    out
}

/// Renders an icon from the shared sprite. Icons are decorative; pair them with text or an
/// `aria-label` on the control.
#[must_use]
pub fn icon(name: &str) -> String {
    format!(
        r#"<svg class="icon" aria-hidden="true" focusable="false"><use href="/assets/icons.svg?v={}#{name}"></use></svg>"#,
        assets::version()
    )
}

/// Renders a clock time that the client reformats to the device's 12- or 24-hour style.
#[must_use]
pub fn time_tag(at: Timestamp) -> String {
    format!(
        r#"<time datetime="{}" data-clock="{}">{}</time>"#,
        at.format_ist_datetime_local(),
        at.as_secs(),
        at.format_ist_time()
    )
}

/// Reads a sesh's day mid-sentence: "today", "tomorrow", or "on Wed".
#[must_use]
pub fn day_phrase(at: Timestamp, now: Timestamp) -> String {
    let label = at.format_ist_day(now);
    match label.as_str() {
        "Today" | "Tomorrow" => label.to_lowercase(),
        _ => format!("on {label}"),
    }
}

/// Renders the seat count for a board row.
///
/// It says how many more can join right now, that the sesh is full, or, for an upcoming
/// sesh whose seats saved ahead are taken, that the rest open at check-in. Text carries the
/// meaning; the pill shape only groups it.
#[must_use]
pub fn seats_pill(sesh: &Sesh) -> String {
    if sesh.is_full() {
        return String::from(r#"<span class="pill pill-full">Full</span>"#);
    }
    match sesh.seats_free_now() {
        0 => String::from(r#"<span class="pill">At check-in</span>"#),
        free => format!(r#"<span class="pill">Room for {free}</span>"#),
    }
}

/// A floating glass button that opens the share sheet for a sesh.
#[must_use]
pub fn share_button(sesh_id: SeshId, text: &str) -> String {
    format!(
        r#"<button type="button" class="float-button glass" data-share-path="/sesh/{sesh_id}" data-share-text="{}" aria-label="Share">{}</button>"#,
        escape_html(text),
        icon("share")
    )
}

/// A form with one button that asks for confirmation in a sheet before submitting.
/// Without the sheet (old browsers, scripts off) the form simply submits.
#[must_use]
pub fn confirmed_action(action: &str, label: &str, question: &str, button_class: &str) -> String {
    format!(
        r#"<form method="post" action="{}"><button type="submit" class="{button_class}" data-confirm="{}" data-confirm-action="{}">{}</button></form>"#,
        escape_html(action),
        escape_html(question),
        escape_html(label),
        escape_html(label)
    )
}

/// What Sesh is, in one line: the lead on sign-in and the text of a shared link's preview.
pub const TAGLINE: &str = "See what people at IITGN are up to right now, and walk over to join.";

/// The tags chat apps read to preview a shared link. They fetch the page without signing in,
/// so the card holds only Sesh's own name, line, and icon, never anything from a sesh.
fn render_link_preview(public_url: &str) -> String {
    let image = escape_html(&format!("{public_url}/assets/icon-maskable-512.png"));
    format!(
        r#"<meta name="description" content="{TAGLINE}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Sesh">
<meta property="og:title" content="Sesh">
<meta property="og:description" content="{TAGLINE}">
<meta property="og:image" content="{image}">
<meta property="og:image:width" content="512">
<meta property="og:image:height" content="512">
<meta name="twitter:card" content="summary">
"#
    )
}

/// Renders a complete HTML5 document.
#[must_use]
pub fn render_page(page: &Page<'_>) -> String {
    let title = escape_html(page.title);
    let version = assets::version();
    let theme = page.ctx.theme;
    let live = match page.live {
        Live::Off => String::new(),
        Live::Board => String::from(r#" data-live="board""#),
        Live::Sesh(id) => format!(r#" data-live="sesh:{id}""#),
    };
    let (theme_color, color_scheme) = match theme {
        Theme::Light => ("#f2f2f7", "light"),
        Theme::Dark => ("#000000", "dark"),
    };
    let chrome_class = match page.chrome {
        Chrome::Home => "chrome-home",
        Chrome::Back { .. } => "chrome-back",
        Chrome::Sheet { .. } => "chrome-sheet",
        Chrome::Hidden => "chrome-hidden",
    };
    let (top, bottom) = render_chrome(page.chrome, &title);
    let notices = render_notices(page.ctx.notices);
    // The home screen is named after the app, so it would otherwise read "Sesh - Sesh".
    let document_title = if page.title == "Sesh" {
        title
    } else {
        format!("{title} - Sesh")
    };
    let preview = page
        .link_preview
        .map_or_else(String::new, render_link_preview);

    format!(
        r#"<!DOCTYPE html>
<html lang="en" data-theme="{theme_name}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="{color_scheme}">
<meta name="theme-color" content="{theme_color}">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<meta name="apple-mobile-web-app-title" content="Sesh">
<title>{document_title}</title>
{preview}<link rel="manifest" href="/manifest.webmanifest">
<link rel="icon" href="/assets/icon.svg?v={version}" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="stylesheet" href="/assets/app.css?v={version}">
<script src="/assets/app.js?v={version}" defer></script>
</head>
<body class="{chrome_class}" data-now="{now}" data-version="{page_version}"{live}{wide}>
{top}
<main id="main" class="main {main_class}">
{body}
</main>
<div id="notices" class="notices" role="status" aria-live="polite">{notices}</div>
{bottom}
<dialog id="confirm-sheet" class="confirm glass" aria-labelledby="confirm-title" aria-describedby="confirm-message">
<form method="dialog" class="confirm-body">
<p id="confirm-title" class="confirm-title"></p>
<p id="confirm-message" class="confirm-message"></p>
<div class="confirm-actions">
<button class="button button-glass" value="cancel" autofocus>Cancel</button>
<button class="button button-destructive" value="confirm" id="confirm-yes">Confirm</button>
</div>
</form>
</dialog>
<dialog id="calendar-sheet" class="confirm glass" aria-labelledby="calendar-title">
<div class="confirm-body">
<p id="calendar-title" class="confirm-title">Add to calendar</p>
<p class="confirm-message">Pick your calendar.</p>
<div class="calendar-choices">
<a id="calendar-google" class="button button-prominent button-large" href="/" target="_blank" rel="noopener noreferrer">Google Calendar</a>
<a id="calendar-outlook" class="button button-glass button-large" href="/" target="_blank" rel="noopener noreferrer">Outlook</a>
<a id="calendar-ics" class="button button-glass button-large" href="/">Calendar file</a>
</div>
<p class="calendar-note">Google and Outlook use your usual reminder. The file sets one 10 minutes before.</p>
<form method="dialog" class="calendar-close">
<button class="button button-plain button-large" value="cancel">Cancel</button>
</form>
</div>
</dialog>
</body>
</html>"#,
        theme_name = theme.as_str(),
        now = page.ctx.now.as_secs(),
        page_version = page.ctx.version,
        wide = page.wide.attribute(),
        main_class = page.main_class,
        body = page.body,
    )
}

/// Returns the floating controls above and below the page content.
fn render_chrome(chrome: Chrome<'_>, title: &str) -> (String, String) {
    match chrome {
        Chrome::Home => (
            edge_top(title),
            format!(
                r#"<a class="post-button glass glass-tint" href="/post" aria-label="Post a sesh">{}<span class="post-button-label">Post a sesh</span></a>"#,
                icon("plus")
            ),
        ),
        Chrome::Back {
            href,
            label,
            trailing,
        } => (
            format!(
                r#"{}<header class="float-bar"><a class="float-button glass" href="{}" aria-label="Back to {}">{}</a><span class="float-trailing">{trailing}</span></header>"#,
                edge_top(title),
                escape_html(href),
                escape_html(label),
                icon("chevron-left")
            ),
            String::new(),
        ),
        Chrome::Sheet { cancel_href } => (
            format!(
                r#"<header class="sheet-bar"><a class="float-button glass" href="{}" aria-label="Cancel">{}</a><span class="sheet-bar-title">{title}</span><span class="sheet-bar-spacer" aria-hidden="true"></span></header>"#,
                escape_html(cancel_href),
                icon("xmark")
            ),
            String::new(),
        ),
        Chrome::Hidden => (String::new(), String::new()),
    }
}

/// The strip that fades in behind the status bar once content scrolls under it, carrying
/// the page name after the large title scrolls away. Screen readers already have the title.
fn edge_top(title: &str) -> String {
    format!(
        r#"<div class="edge-top" aria-hidden="true"><span class="edge-title">{title}</span></div>"#
    )
}

fn render_notices(notices: &[Notice]) -> String {
    let mut html = String::new();
    for notice in notices {
        let title = escape_html(&notice.title);
        let body = escape_html(&notice.body);
        let link = notice.sesh_id.map_or_else(String::new, |id| {
            format!(r#"<a class="notice-link" href="/sesh/{id}">Open</a>"#)
        });
        let _ = write!(
            html,
            r#"<div class="notice glass" data-notice data-title="{title}" data-body="{body}"><div class="notice-text"><strong>{title}</strong><span>{body}</span></div>{link}<button type="button" class="notice-close" data-dismiss aria-label="Dismiss">{}</button></div>"#,
            icon("xmark")
        );
    }
    html
}

/// Renders a page for failures that have no better screen to land on, in the appearance the
/// browser chose. The status code is for the browser; people see a plain heading and a way back.
#[must_use]
pub fn render_error_page(status: StatusCode, message: &str, theme: Theme) -> String {
    let heading = match status.as_u16() {
        404 => "Page not found",
        403 => "You can't do that",
        _ => "Something went wrong",
    };
    let body = format!(
        r#"<section class="empty empty-page">
<h1 class="title2">{heading}</h1>
<p class="secondary">{}</p>
<a class="button button-prominent" href="/">Back to Sesh</a>
</section>"#,
        escape_html(&sentence_case(message))
    );
    let ctx = PageContext::new(Timestamp::now(), 0, &[]).with_theme(theme);
    render_page(
        &Page::new(heading, Chrome::Hidden, Live::Off, ctx, &body).with_main_class("main-narrow"),
    )
}
