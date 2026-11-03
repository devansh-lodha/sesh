//! Page shell, shared components, and HTML escaping.

use std::fmt::Write as _;

use axum::http::StatusCode;

use crate::domain::{Notice, SeshId, Timestamp};
use crate::views::assets;

/// The person's appearance choice, remembered in a cookie.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Theme {
    /// Follow the phone's light or dark setting.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Theme {
    /// Reads a stored choice; anything unknown means "follow the system".
    #[must_use]
    pub fn from_choice(value: &str) -> Self {
        match value.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    /// The value stored in the cookie and used in the page.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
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
    /// Light, dark, or follow the system.
    pub theme: Theme,
    /// Optional Google profile photo URL for the signed-in person.
    pub avatar_url: Option<&'a str>,
}

impl<'a> PageContext<'a> {
    /// Creates a page context that follows the system appearance.
    #[must_use]
    pub const fn new(now: Timestamp, version: u64, notices: &'a [Notice]) -> Self {
        Self {
            now,
            version,
            notices,
            theme: Theme::System,
            avatar_url: None,
        }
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

/// The two top-level sections in the tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Tab {
    /// What is happening on campus.
    Now,
    /// The viewer's own seshes, seat, and settings.
    You,
}

/// How the page is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Chrome<'a> {
    /// A top-level section: large title in the page, floating tab bar and Post button.
    Tabs {
        /// Which tab is current.
        current: Tab,
        /// Whether the You tab shows a dot for something active.
        you_has_activity: bool,
    },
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
    /// Page content as trusted HTML.
    pub body: &'a str,
}

impl<'a> Page<'a> {
    /// Creates a page with no extra `<main>` classes.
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
            body,
        }
    }

    /// Adds class names to `<main>`.
    #[must_use]
    pub const fn with_main_class(self, main_class: &'a str) -> Self {
        Self { main_class, ..self }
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

/// Renders the seat count for a board row: how many are left, full, or nothing for an
/// open sesh. Text carries the meaning; the pill shape only groups it.
#[must_use]
pub fn seats_pill(free: Option<u8>) -> String {
    match free {
        None => String::new(),
        Some(0) => String::from(r#"<span class="pill pill-full">Full</span>"#),
        Some(1) => String::from(r#"<span class="pill">1 left</span>"#),
        Some(left) => format!(r#"<span class="pill">{left} left</span>"#),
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
    let theme_colors = match theme {
        Theme::System => String::from(
            r##"<meta name="theme-color" content="#f2f2f7" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#000000" media="(prefers-color-scheme: dark)">"##,
        ),
        Theme::Light => String::from(r##"<meta name="theme-color" content="#f2f2f7">"##),
        Theme::Dark => String::from(r##"<meta name="theme-color" content="#000000">"##),
    };
    let color_scheme = match theme {
        Theme::System => "light dark",
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    let chrome_class = match page.chrome {
        Chrome::Tabs { .. } => "chrome-tabs",
        Chrome::Back { .. } => "chrome-back",
        Chrome::Sheet { .. } => "chrome-sheet",
        Chrome::Hidden => "chrome-hidden",
    };
    let (top, bottom) = render_chrome(page.chrome, &title, page.ctx.avatar_url);
    let notices = render_notices(page.ctx.notices);

    format!(
        r#"<!DOCTYPE html>
<html lang="en" data-theme="{theme_name}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="{color_scheme}">
{theme_colors}
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<meta name="apple-mobile-web-app-title" content="Sesh">
<title>{title} - Sesh</title>
<link rel="manifest" href="/manifest.webmanifest">
<link rel="icon" href="/assets/icon.svg?v={version}" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="stylesheet" href="/assets/app.css?v={version}">
<script src="/assets/app.js?v={version}" defer></script>
</head>
<body class="{chrome_class}" data-now="{now}" data-version="{page_version}"{live}>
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
<p class="confirm-message">Pick your calendar app for a 10-minute reminder.</p>
<div class="calendar-choices">
<a id="calendar-google" class="button button-prominent button-large" href="/" target="_blank" rel="noopener noreferrer">Google Calendar</a>
<a id="calendar-outlook" class="button button-glass button-large" href="/" target="_blank" rel="noopener noreferrer">Outlook Calendar</a>
<a id="calendar-ics" class="button button-glass button-large" href="/">Apple / Device Calendar (.ics)</a>
</div>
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
        main_class = page.main_class,
        body = page.body,
    )
}

/// Returns the floating controls above and below the page content.
fn render_chrome(chrome: Chrome<'_>, title: &str, avatar_url: Option<&str>) -> (String, String) {
    match chrome {
        Chrome::Tabs {
            current,
            you_has_activity,
        } => {
            let now_current = if current == Tab::Now {
                r#" aria-current="page""#
            } else {
                ""
            };
            let you_current = if current == Tab::You {
                r#" aria-current="page""#
            } else {
                ""
            };
            let dot = if you_has_activity {
                r#"<span class="tab-dot" aria-label="Something active"></span>"#
            } else {
                ""
            };
            let you_icon = avatar_url.map_or_else(
                || icon("person"),
                |url| {
                    format!(
                        r#"<img class="tab-avatar" src="{}" alt="" width="26" height="26" referrerpolicy="no-referrer">"#,
                        escape_html(url)
                    )
                },
            );
            let version = assets::version();
            let bottom = format!(
                r#"<nav class="tabbar" aria-label="Sections"><a class="tabbar-brand" href="/"><img class="tabbar-logo" src="/assets/icon.svg?v={version}" alt="" width="30" height="30"><span>Sesh</span></a><div class="tabbar-tabs glass"><a class="tab" href="/"{now_current}>{now_icon}<span>Now</span></a><a class="tab" href="/you"{you_current}>{you_icon}<span>You</span>{dot}</a></div><a class="tabbar-action glass glass-tint" href="/post" aria-label="Post a sesh">{plus}<span class="tabbar-action-label">Post a sesh</span></a></nav>"#,
                now_icon = icon("now"),
                plus = icon("plus")
            );
            (edge_top(title), bottom)
        }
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

/// Renders a page for failures that have no better screen to land on. The status code is
/// for the browser; people see a plain heading and a way back.
#[must_use]
pub fn render_error_page(status: StatusCode, message: &str) -> String {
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
    let ctx = PageContext::new(Timestamp::now(), 0, &[]);
    render_page(
        &Page::new(heading, Chrome::Hidden, Live::Off, ctx, &body).with_main_class("main-narrow"),
    )
}
