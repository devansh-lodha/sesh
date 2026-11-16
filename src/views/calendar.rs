//! Calendar files and controls, so people can put a sesh in their own calendar.
//!
//! The person's own calendar gives a reliable reminder without Sesh storing anything or
//! sending notifications. The file carries only what the board already shows.

use crate::domain::{Sesh, Timestamp};
use crate::views::layout::{encode_query_value, escape_html, icon};

/// Longest content line before folding, in bytes (RFC 5545 section 3.1).
const MAX_LINE_BYTES: usize = 75;

/// Whether Google Calendar sync is offered on this server and on for the person's account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarSync {
    /// The server has no Google client, so sync is not offered.
    #[default]
    Unavailable,
    /// Offered, but not turned on.
    Off,
    /// On for the person's account: their seshes appear in their Sesh calendar, whichever
    /// device they use.
    On,
}

/// Renders the quiet offer to keep every sesh in Google Calendar, returning to `back`.
#[must_use]
pub fn calendar_offer(back: &str, class: &str) -> String {
    format!(
        r#"<a class="{class}" href="{}">Keep every sesh in Google Calendar</a>"#,
        calendar_connect_href(back)
    )
}

/// The address that starts connecting Google Calendar and comes back to `back`.
#[must_use]
pub fn calendar_connect_href(back: &str) -> String {
    format!("/auth/google/calendar?next={}", encode_query_value(back))
}

/// Renders the note that a sesh is already in the person's Google Calendar.
#[must_use]
pub fn calendar_synced(class: &str) -> String {
    format!(
        r#"<p class="{class} calendar-synced">{}In your Google Calendar</p>"#,
        icon("check")
    )
}

/// Whose calendar the event is for, which changes the reminder wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarAudience {
    /// The host, reminded to check in.
    Host,
    /// Someone planning to go.
    Guest,
}

/// Renders an iCalendar file for one sesh, with a reminder 10 minutes before it starts.
#[must_use]
pub fn render_calendar(
    sesh: &Sesh,
    public_url: &str,
    now: Timestamp,
    audience: CalendarAudience,
) -> String {
    let url = format!("{public_url}/sesh/{}", sesh.id);
    let (alarm, note) = match audience {
        CalendarAudience::Host => (
            "Time to check in on Sesh",
            format!("Check in on Sesh when you get to the spot: {url}"),
        ),
        CalendarAudience::Guest => (
            "Starting soon on Sesh",
            format!("Join from Sesh once the host checks in: {url}"),
        ),
    };
    let lines = [
        String::from("BEGIN:VCALENDAR"),
        String::from("VERSION:2.0"),
        String::from("PRODID:-//Sesh//IITGN//EN"),
        String::from("CALSCALE:GREGORIAN"),
        String::from("METHOD:PUBLISH"),
        String::from("BEGIN:VEVENT"),
        format!("UID:sesh-{}-{}@sesh", sesh.id, sesh.start_at.as_secs()),
        format!("DTSTAMP:{}", now.format_utc_ics()),
        format!("DTSTART:{}", sesh.start_at.format_utc_ics()),
        format!("DTEND:{}", sesh.end_at.format_utc_ics()),
        format!("SUMMARY:{}", escape_text(sesh.description.as_str())),
        format!("LOCATION:{}", escape_text(sesh.place.as_str())),
        format!("DESCRIPTION:{}", escape_text(&note)),
        format!("URL:{url}"),
        String::from("BEGIN:VALARM"),
        String::from("ACTION:DISPLAY"),
        format!("DESCRIPTION:{}", escape_text(alarm)),
        String::from("TRIGGER:-PT10M"),
        String::from("END:VALARM"),
        String::from("END:VEVENT"),
        String::from("END:VCALENDAR"),
    ];
    let mut out = String::new();
    for line in &lines {
        fold_line(line, &mut out);
    }
    out
}

/// Renders an "Add to calendar" control that takes each device the shortest way in.
///
/// Scripts pick the path: iPhone, iPad, and Mac open the `.ics` file with its 10-minute
/// alarm, Android opens Google Calendar with the event filled in, and other devices choose
/// Google, Outlook, or the file. Without scripts the link opens the `.ics` file.
#[must_use]
pub fn calendar_action_link(sesh: &Sesh, class: &str) -> String {
    let id = sesh.id;
    let start_utc = sesh.start_at.format_utc_ics();
    let end_utc = sesh.end_at.format_utc_ics();
    let title_q = encode_query_value(sesh.description.as_str());
    let place_q = encode_query_value(sesh.place.as_str());
    let google = format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&text={title_q}&dates={start_utc}%2F{end_utc}&location={place_q}"
    );
    let outlook = format!(
        "https://outlook.office.com/calendar/0/deeplink/compose?path=%2Fcalendar%2Faction%2Fcompose&rru=addevent&subject={title_q}&startdt={start_utc}&enddt={end_utc}&location={place_q}"
    );
    format!(
        r#"<a class="{class}" href="/sesh/{id}/calendar.ics" data-calendar-ics="/sesh/{id}/calendar.ics" data-calendar-google="{}" data-calendar-outlook="{}">{}Add to calendar</a>"#,
        escape_html(&google),
        escape_html(&outlook),
        icon("calendar")
    )
}

/// Escapes text values: backslash, semicolon, comma, and newlines.
fn escape_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Writes one content line, folding it so no physical line exceeds 75 bytes and no
/// character is split, ending with CRLF.
fn fold_line(line: &str, out: &mut String) {
    let mut used = 0_usize;
    for ch in line.chars() {
        let len = ch.len_utf8();
        if used.saturating_add(len) > MAX_LINE_BYTES {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used = used.saturating_add(len);
    }
    out.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_line_long_text_stays_within_75_bytes_and_unfolds_exactly() {
        // Arrange
        // Devanagari takes three bytes a character, so folds must land between characters.
        let line = format!(
            "DESCRIPTION:{}",
            "\u{91a}\u{93e}\u{92f} \u{92a}\u{947} \u{91a}\u{930}\u{94d}\u{91a}\u{93e} ".repeat(12)
        );
        let mut out = String::new();

        // Act
        fold_line(&line, &mut out);

        // Assert
        for physical in out.split("\r\n").filter(|part| !part.is_empty()) {
            assert!(
                physical.len() <= MAX_LINE_BYTES,
                "calendar apps may reject lines longer than 75 bytes"
            );
        }
        let unfolded = out.replace("\r\n ", "");
        assert_eq!(
            unfolded.strip_suffix("\r\n"),
            Some(line.as_str()),
            "folding only inserts line breaks, so unfolding restores the text"
        );
    }

    #[test]
    fn escape_text_protects_icalendar_separators() {
        // Act
        let escaped = escape_text("Tea, chai; and \\ more\nnext line");

        // Assert
        assert_eq!(
            escaped, "Tea\\, chai\\; and \\\\ more\\nnext line",
            "commas, semicolons, backslashes, and newlines are escaped"
        );
    }
}
