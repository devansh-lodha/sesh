//! Screen 1: sign in with an IITGN Google account, then one screen on how Sesh works.

use crate::domain::Timestamp;
use crate::views::assets;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, TAGLINE, Theme, encode_query_value, escape_html, icon,
    render_page, sentence_case,
};

/// Google's standard multicolour "G", used as Google's sign-in branding asks.
const GOOGLE_MARK: &str = r##"<svg class="google-mark" viewBox="0 0 48 48" aria-hidden="true" focusable="false"><path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"/><path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"/><path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"/><path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"/></svg>"##;

/// Which ways to sign in this server offers, and where it is published.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SignInOptions<'a> {
    /// Google sign-in is configured.
    pub google: bool,
    /// The development email form is on.
    pub development: bool,
    /// The public address, for the icon in a shared link's preview.
    pub public_url: &'a str,
}

impl<'a> SignInOptions<'a> {
    /// Creates sign-in options.
    #[must_use]
    pub const fn new(google: bool, development: bool, public_url: &'a str) -> Self {
        Self {
            google,
            development,
            public_url,
        }
    }
}

/// Renders the sign-in screen. `next` is where to go afterwards (already validated). A shared
/// link opened without signing in lands here, so this page carries the link preview.
#[must_use]
pub fn render_signin_screen(
    options: SignInOptions<'_>,
    next: &str,
    error: Option<&str>,
    theme: Theme,
) -> String {
    let error_html = error.map_or_else(String::new, |msg| {
        format!(
            r#"<p class="form-error" role="alert">{}</p>"#,
            escape_html(&sentence_case(msg))
        )
    });
    // Google refuses sign-in inside other apps' built-in browsers; the script reveals the
    // hint there, with the link to open in a real browser.
    let google = if options.google {
        format!(
            r#"<div class="embedded-hint" data-embedded-hint hidden><p class="callout">Google doesn't allow signing in from inside other apps. Open this page in your browser, such as Chrome or Safari.</p><button type="button" class="button button-glass button-large" data-copy-link="{next_attr}">Copy link</button></div><a class="button button-google button-large" href="/auth/google?next={next_query}">{GOOGLE_MARK}Continue with Google</a>"#,
            next_attr = escape_html(next),
            next_query = encode_query_value(next)
        )
    } else {
        String::new()
    };
    let dev_form = format!(
        r#"<form class="stack" method="post" action="/auth/dev">
<input type="hidden" name="next" value="{next}">
<div class="list">
<div class="field"><label class="field-label" for="email">IITGN email</label><input id="email" name="email" type="email" required autocomplete="email" autocapitalize="off" spellcheck="false"></div>
<div class="field"><label class="field-label" for="first_name">First name</label><input id="first_name" name="first_name" type="text" required maxlength="40" autocomplete="given-name"></div>
</div>
<button class="button button-glass button-large" type="submit">Sign in</button>
</form>"#,
        next = escape_html(next)
    );
    let development = match (options.development, options.google) {
        (false, _) => String::new(),
        (true, false) => format!(
            r#"<p class="footnote centered">Development sign-in. The live pilot used IITGN Google.</p>{dev_form}"#
        ),
        (true, true) => format!(
            r#"<details class="dev-signin"><summary>Development sign-in</summary>{dev_form}</details>"#
        ),
    };
    let unavailable = if options.google || options.development {
        ""
    } else {
        r#"<p class="callout">Sign-in isn't set up yet. Please check back soon.</p>"#
    };

    let body = format!(
        r#"<section class="signin">
<img class="app-icon" src="/assets/icon.svg?v={version}" alt="" width="96" height="96">
<h1 class="large-title">Sesh</h1>
<p class="lead">{TAGLINE}</p>
{error_html}{google}{development}{unavailable}
<p class="footnote centered">Only @iitgn.ac.in accounts. Your email is checked once and never stored.</p>
</section>"#,
        version = assets::version()
    );

    let ctx = PageContext::new(Timestamp::now(), 0, &[]).with_theme(theme);
    render_page(
        &Page::new("Sign in", Chrome::Hidden, Live::Off, ctx, &body)
            .with_main_class("main-narrow main-center")
            .with_link_preview(options.public_url),
    )
}

/// Renders the one-time explanation shown after the first sign-in on a device.
///
/// `next` is already validated. With `link_preview`, the page also carries Sesh's own card
/// for chat apps, as the sign-in page does, since a public preview shows it in place of
/// sign-in.
#[must_use]
pub fn render_welcome_screen(next: &str, theme: Theme, link_preview: Option<&str>) -> String {
    // One line per feature people miss when nobody tells them it exists. Kept short: this
    // is a map of the app, and each screen explains the rest when it is used.
    let row = |symbol: &str, title: &str, sub: &str| {
        format!(
            r#"<li class="row row-static"><span class="row-icon">{}</span><span class="row-text"><span class="row-title">{title}</span><span class="row-sub">{sub}</span></span></li>"#,
            icon(symbol)
        )
    };
    let join = [
        row(
            "walk",
            "Live now? Tap On my way",
            "Pick how soon you'll arrive. Your seat is held for 15 minutes, and you see where to go and who is hosting.",
        ),
        row(
            "clock",
            "Later on? Save me a seat",
            "You're told when the host checks in, and then you have 15 minutes to get there.",
        ),
        row(
            "person",
            "Not sure yet? Tap Maybe",
            "The host sees how many might come. A maybe holds no seat.",
        ),
        row(
            "check",
            "Show you came",
            "When you arrive, type the 3-digit code beside your name on the host's phone. Then Sesh shows only a timer, so you can put the phone away.",
        ),
    ]
    .concat();
    let host = [
        row(
            "plus",
            "Post what you're up to",
            "Tap Post, write one line and where, now or up to 7 days ahead. You can host up to 3 seshes at once, so the board stays open to everyone.",
        ),
        row(
            "search",
            "Ask for what you want to learn",
            "In Post, switch to Ask and write one line. Others tap I'd join, and anyone who knows it can tap Host this.",
        ),
    ]
    .concat();
    let track = [
        row(
            "calendar",
            "Keep your seshes in Google Calendar",
            "Turn it on in You, and every sesh you host or join shows up in a Sesh calendar with a reminder. Add to calendar on a sesh does it for just that one.",
        ),
        row(
            "share",
            "Share a sesh",
            "Send it to your own groups. The link opens it right after sign-in.",
        ),
    ]
    .concat();
    let body = format!(
        r#"<section class="welcome">
<h1 class="large-title">How Sesh works</h1>
<p class="lead">People on campus post what they're doing or want to learn, and others walk over to join.</p>
<h2 class="section-title">Join a sesh</h2>
<ul class="list">{join}</ul>
<h2 class="section-title">Host or ask</h2>
<ul class="list">{host}</ul>
<h2 class="section-title">Stay on track</h2>
<ul class="list">{track}</ul>
<p class="footnote">Names are shown only to people in the same sesh, and Sesh keeps nothing about you after a sesh ends, beyond a calendar link if you ask for one. You can open this again from You.</p>
<a class="button button-prominent button-large" href="{next}">Continue</a>
</section>"#,
        next = escape_html(next)
    );

    let ctx = PageContext::new(Timestamp::now(), 0, &[]).with_theme(theme);
    let mut page = Page::new("How Sesh works", Chrome::Hidden, Live::Off, ctx, &body)
        .with_main_class("main-narrow main-center");
    if let Some(public_url) = link_preview {
        page = page.with_link_preview(public_url);
    }
    render_page(&page)
}
