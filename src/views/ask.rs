//! The ask screen: what someone would like a sesh on, how many would join, and the two
//! things anyone can do about it.

use std::fmt::Write as _;

use crate::domain::{Ask, UserId};
use crate::views::layout::Wide;
use crate::views::layout::{
    Chrome, Live, Page, PageContext, confirmed_action, escape_html, render_page,
};

/// Everything the ask screen shows.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct AskView<'a> {
    /// Shared per-page values.
    pub ctx: PageContext<'a>,
    /// The ask.
    pub ask: &'a Ask,
    /// The viewer, to tell their own ask and their I'd join apart.
    pub viewer: UserId,
}

/// Renders the ask screen. It never shows who asked or who would join, only how many.
#[must_use]
pub fn render_ask_screen(view: &AskView<'_>) -> String {
    let ask = view.ask;
    let id = ask.id;
    let would_join = match ask.would_join() {
        1 => String::from("1 person"),
        n => format!("{n} people"),
    };
    let mut html = format!(
        r#"<h1 class="large-title title-wrap">{text}</h1>
<ul class="list">
<li class="row row-static"><span class="row-label">Would join</span><span class="row-value">{would_join}</span></li>
<li class="row row-static"><span class="row-label">Asked</span><span class="row-value">{asked}</span></li>
</ul>"#,
        text = escape_html(ask.text.as_str()),
        asked = capitalized(&ask.asked_ago(view.ctx.now)),
    );

    let host_this = format!(
        r#"<a class="button button-prominent button-large" href="/post?ask={id}">Host this</a>"#
    );
    if ask.asker == view.viewer {
        let _ = write!(
            html,
            r#"<section class="section"><p class="callout">You asked for this. When someone hosts it, you'll see it here first.</p>{host_this}<p class="footnote">Know it yourself after all? You can host it too.</p><div class="actions">{}</div></section>"#,
            confirmed_action(
                &format!("/asks/{id}/remove"),
                "Remove ask",
                "Remove this ask? People who would join won't see it anymore.",
                "button button-plain destructive",
            )
        );
    } else {
        let join_label = if ask.wanted_by(view.viewer) {
            "Not anymore"
        } else {
            "I'd join"
        };
        let _ = write!(
            html,
            r#"<section class="section">{host_this}<p class="footnote">Know something about it? Host a sesh on it. Nobody needs to be an expert, and you choose the place and time.</p><form method="post" action="/asks/{id}/join"><button class="button button-glass button-large" type="submit">{join_label}</button></form><p class="footnote">If someone hosts it, everyone who would join is told. Names are never shown.</p></section>"#
        );
    }

    render_page(
        &Page::new(
            "Ask",
            Chrome::Back {
                href: "/",
                label: "Board",
                trailing: "",
            },
            Live::Board,
            view.ctx,
            &html,
        )
        .with_wide(Wide::Pane),
    )
}

/// Capitalizes the first letter, for a value that sits in a row rather than a sentence.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut out: String = first.to_uppercase().collect();
        out.push_str(chars.as_str());
        out
    })
}
