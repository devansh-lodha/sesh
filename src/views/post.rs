//! Screen 3: the post sheet, built to finish in seconds, with the two reminders.

use std::fmt::Write as _;

use crate::domain::types::MAX_SEATS;
use crate::domain::{MapPin, Timestamp};
use crate::views::layout::{
    Chrome, Live, Page, PageContext, escape_html, render_page, sentence_case,
};
use crate::views::map;

/// Quick end-time choices, in minutes after the start; each is rounded to the nearest
/// quarter hour so it reads like a time people would say.
pub const UNTIL_OPTIONS: [u64; 3] = [60, 120, 180];

/// Minutes end times are rounded to.
pub const ROUND_TO_MINS: u64 = 15;

/// When a new sesh starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum StartChoice {
    /// Live as soon as it is posted.
    #[default]
    Now,
    /// Scheduled for a time in the next 7 days.
    Later,
}

/// What the person entered, kept so a validation error never costs them their input.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PostFormValues {
    /// What they are doing.
    pub description: String,
    /// Where they are.
    pub place: String,
    /// Optional note on how to find them.
    pub finder_note: String,
    /// Now or later.
    pub start: StartChoice,
    /// Scheduled start as `YYYY-MM-DDTHH:MM` in IST.
    pub start_at: String,
    /// Minutes after the start (one of [`UNTIL_OPTIONS`]), or `other`.
    pub until: String,
    /// Custom end as `HH:MM` in IST, used when `until` is `other`.
    pub end_time: String,
    /// `1` to `20`, or `open`.
    pub seats: String,
    /// The pin's `x` in thousandths of the map, or empty for no pin.
    pub pin_x: String,
    /// The pin's `y` in thousandths of the map, or empty for no pin.
    pub pin_y: String,
}

impl PostFormValues {
    /// The defaults: start now, end about an hour later, three seats.
    #[must_use]
    pub fn defaults(now: Timestamp) -> Self {
        Self {
            description: String::new(),
            place: String::new(),
            finder_note: String::new(),
            start: StartChoice::Now,
            start_at: now
                .plus_mins(60)
                .round_to_minutes(ROUND_TO_MINS)
                .format_ist_datetime_local(),
            until: String::from("60"),
            end_time: now
                .plus_mins(90)
                .round_to_minutes(ROUND_TO_MINS)
                .format_ist_time_input(),
            seats: String::from("3"),
            pin_x: String::new(),
            pin_y: String::new(),
        }
    }
}

/// The end time a quick choice gives for a sesh starting at `start`.
#[must_use]
pub const fn quick_end(start: Timestamp, minutes: u64) -> Timestamp {
    start.plus_mins(minutes).round_to_minutes(ROUND_TO_MINS)
}

/// Renders the post sheet with `values` filled in and an optional error above it.
#[must_use]
pub fn render_post_screen(
    ctx: PageContext<'_>,
    values: &PostFormValues,
    error: Option<&str>,
) -> String {
    let error_html = error.map_or_else(String::new, |msg| {
        format!(
            r#"<p class="form-error" role="alert">{}</p>"#,
            escape_html(&sentence_case(msg))
        )
    });
    let checked = |on: bool| if on { " checked" } else { "" };

    let mut until = String::new();
    for minutes in UNTIL_OPTIONS {
        let value = minutes.to_string();
        let end = quick_end(ctx.now, minutes);
        let _ = write!(
            until,
            r#"<input class="segment-input" type="radio" id="until-{value}" name="until" value="{value}"{}><label class="segment" for="until-{value}" data-minutes="{value}">{}</label>"#,
            checked(values.until == value),
            end.format_ist_time()
        );
    }
    let _ = write!(
        until,
        r#"<input class="segment-input" type="radio" id="until-other" name="until" value="other"{}><label class="segment" for="until-other">Other</label>"#,
        checked(values.until == "other")
    );

    let mut seats = String::new();
    for count in 1..=MAX_SEATS {
        let value = count.to_string();
        let selected = if values.seats == value {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            seats,
            r#"<option value="{value}"{selected}>{value}</option>"#
        );
    }
    let open_selected = if values.seats == "open" {
        " selected"
    } else {
        ""
    };
    let _ = write!(
        seats,
        r#"<option value="open"{open_selected}>No limit</option>"#
    );

    let body = format!(
        r#"<form class="form" method="post" action="/post" id="post-form">
{error_html}
<div class="list">
<div class="field"><div class="field-head"><label class="field-label" for="description">What are you up to?</label><span class="counter" id="description-count"></span></div><input id="description" name="description" required maxlength="100" value="{description}" data-counter="description-count" aria-describedby="description-count" autocomplete="off" enterkeyhint="next"></div>
<div class="field"><label class="field-label" for="place">Where?</label><input id="place" name="place" required maxlength="80" value="{place}" autocomplete="off" enterkeyhint="next"></div>
<div class="field"><div class="field-head"><label class="field-label" for="finder_note">How to find you</label><span class="counter">Optional</span></div><input id="finder_note" name="finder_note" maxlength="60" value="{finder}" autocomplete="off" enterkeyhint="done"></div>
</div>
<div class="list">{picker}</div>
<div class="list">
<div class="field"><span class="field-label" id="start-label">Starts</span><div class="segmented" role="radiogroup" aria-labelledby="start-label"><input class="segment-input" type="radio" id="start-now" name="start_mode" value="now"{now_checked}><label class="segment" for="start-now">Now</label><input class="segment-input" type="radio" id="start-later" name="start_mode" value="later"{later_checked}><label class="segment" for="start-later">Later</label></div></div>
<div class="field field-later"><div class="field-head"><label class="field-label" for="start_at">Start time</label><span class="counter">Next 7 days, not in the past</span></div><input id="start_at" type="datetime-local" name="start_at" value="{start_at}" data-min="{min}" data-max="{max}" data-start-input></div>
<div class="field"><span class="field-label" id="until-label">Until</span><div class="segmented" role="radiogroup" aria-labelledby="until-label" data-until-options>{until}</div></div>
<div class="field field-custom-end"><label class="field-label" for="end_time">End time</label><input id="end_time" type="time" name="end_time" value="{end_time}"{end_edited}></div>
<div class="field field-row"><label class="field-label" for="seats">Seats</label><select id="seats" name="seats" class="select">{seats}</select></div>
</div>
<p class="footnote">Use a public spot, not a hostel room. Academic Block rooms follow the <a href="https://ims.iitgn.ac.in/" target="_blank" rel="noopener noreferrer">Room Booking System</a>.</p>
<p class="footnote">Follow your course's collaboration rules and any lab rules.</p>
<div class="sheet-actions"><button class="button button-prominent button-large" type="submit">Post</button></div>
</form>"#,
        description = escape_html(&values.description),
        // A pin that failed to parse is dropped from the picker; the error above says why.
        picker = map::render_picker(
            MapPin::parse_optional(&values.pin_x, &values.pin_y)
                .ok()
                .flatten(),
            "Tap the spot so people can see where it is. Your typed place still says the floor and table.",
        ),
        place = escape_html(&values.place),
        finder = escape_html(&values.finder_note),
        now_checked = checked(values.start == StartChoice::Now),
        later_checked = checked(values.start == StartChoice::Later),
        start_at = escape_html(&values.start_at),
        // No `step`: Android pickers offer every minute, and a step check would refuse
        // them. The server rounds to 5 minutes instead.
        min = ctx.now.format_ist_datetime_local(),
        max = ctx.now.plus_mins(7 * 24 * 60).format_ist_datetime_local(),
        end_time = escape_html(&values.end_time),
        // A custom end the person chose must survive the form coming back with an error;
        // the script only fills in a default end while this marker is absent.
        end_edited = if values.until == "other" {
            r#" data-user-edited="1""#
        } else {
            ""
        },
    );

    render_page(
        &Page::new(
            "New sesh",
            Chrome::Sheet { cancel_href: "/" },
            Live::Off,
            ctx,
            &body,
        )
        .with_main_class("main-sheet"),
    )
}
