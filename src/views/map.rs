//! The campus map: the board's map view, a close-up on a sesh page, and the pin picker.
//!
//! The drawing is built from OpenStreetMap data and compiled into the binary, then inlined
//! into the page, so the map loads nothing from another site and follows the light or dark
//! appearance through `app.css`. Pins are kept in thousandths of the map (see [`MapPin`]) and
//! converted to drawing units here.

use std::fmt::Write as _;

use crate::domain::{MAP_SCALE, MapPin, SeshId};
use crate::views::layout::escape_html;

/// Every layer of the campus drawing: land, green areas, water, paths, roads, buildings,
/// and place names.
const LAYERS: &str = include_str!("../../assets/campus-map.svg");

/// Width of the drawing in its own units.
const MAP_WIDTH: u32 = 1000;

/// Height of the drawing in its own units, from the campus's real proportions.
const MAP_HEIGHT: u32 = 1199;

/// Side of the square a sesh page shows around its pin, in drawing units: about 250 m, so
/// the pin's neighbours are named and readable on a phone.
const CLOSE_UP_SIDE: u32 = 400;

/// One sesh to mark on the board's map.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct MapMarker<'a> {
    /// The sesh the pin opens.
    pub sesh_id: SeshId,
    /// Where it is.
    pub pin: MapPin,
    /// What it is, read out for the pin.
    pub label: &'a str,
    /// Whether it is live now, rather than upcoming.
    pub live: bool,
}

/// The credit OpenStreetMap's licence asks for wherever the map is shown.
const CREDIT: &str = r#"<p class="map-credit">Map data &copy; <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">OpenStreetMap contributors</a></p>"#;

/// Converts a pin to drawing units. A pin is at most [`MAP_SCALE`] in each direction, so
/// the products stay far below `u32::MAX`.
fn to_drawing(pin: MapPin) -> (u32, u32) {
    let scale = u32::from(MAP_SCALE);
    let across = |thousandths: u16, size: u32| {
        u32::from(thousandths)
            .saturating_mul(size)
            .checked_div(scale)
            .unwrap_or(0)
    };
    (across(pin.x(), MAP_WIDTH), across(pin.y(), MAP_HEIGHT))
}

/// Renders the whole campus with a pin linking to each marked sesh. It sits in a box that
/// scrolls both ways on a phone, so place names stay large enough to read.
#[must_use]
pub fn render_board_map(markers: &[MapMarker<'_>]) -> String {
    let mut pins = String::new();
    for marker in markers {
        let (x, y) = to_drawing(marker.pin);
        let (tone, state) = if marker.live {
            ("map-pin-live", "live")
        } else {
            ("map-pin-upcoming", "upcoming")
        };
        let label = escape_html(marker.label);
        let _ = write!(
            pins,
            r#"<a class="map-pin" href="/sesh/{id}" aria-label="{label}, {state}"><g class="{tone}" transform="translate({x} {y})"><title>{label}</title><circle class="map-pin-hit" r="34"/><circle class="map-pin-dot" r="16"/></g></a>"#,
            id = marker.sesh_id,
        );
    }
    format!(
        r#"<section class="section map-section"><div class="map-scroll"><svg class="campus-map campus-map-board" viewBox="0 0 {MAP_WIDTH} {MAP_HEIGHT}" role="img" aria-label="IITGN campus map with a pin for each sesh">{LAYERS}{pins}</svg></div>{CREDIT}</section>"#
    )
}

/// Renders a close-up of the campus around `pin`, for a sesh page.
#[must_use]
pub fn render_close_up(pin: MapPin) -> String {
    let (x, y) = to_drawing(pin);
    let half = CLOSE_UP_SIDE.checked_div(2).unwrap_or(0);
    let left = x
        .saturating_sub(half)
        .min(MAP_WIDTH.saturating_sub(CLOSE_UP_SIDE));
    let top = y
        .saturating_sub(half)
        .min(MAP_HEIGHT.saturating_sub(CLOSE_UP_SIDE));
    format!(
        r#"<figure class="map-close-up"><svg class="campus-map" viewBox="{left} {top} {CLOSE_UP_SIDE} {CLOSE_UP_SIDE}" role="img" aria-label="Where this sesh is on the campus map">{LAYERS}<g class="map-pin-live" transform="translate({x} {y})"><circle class="map-pin-ring" r="22"/><circle class="map-pin-dot" r="11"/></g></svg>{CREDIT}</figure>"#
    )
}

/// Renders the pin picker for a form.
///
/// It holds the campus map, a marker where the pin is, and the `pin_x` and `pin_y` fields
/// the server reads. Tapping the map moves the pin; without the script the fields keep
/// whatever pin there was.
#[must_use]
pub fn render_picker(pin: Option<MapPin>, hint: &str) -> String {
    let (x_field, y_field, marker) = pin.map_or_else(
        || (String::new(), String::new(), String::from(" data-empty")),
        |pin| {
            let (x, y) = to_drawing(pin);
            (
                pin.x().to_string(),
                pin.y().to_string(),
                format!(r#" transform="translate({x} {y})""#),
            )
        },
    );
    format!(
        r#"<div class="field map-field" data-pin-picker data-map-width="{MAP_WIDTH}" data-map-height="{MAP_HEIGHT}" data-map-scale="{MAP_SCALE}"><div class="field-head"><span class="field-label" id="pin-label">Pin it on the map</span><span class="counter">Optional</span></div><p class="field-hint">{hint}</p><div class="map-scroll map-scroll-picker"><svg class="campus-map campus-map-board" viewBox="0 0 {MAP_WIDTH} {MAP_HEIGHT}" role="img" aria-labelledby="pin-label">{LAYERS}<g class="map-pin-live" data-pin-marker{marker}><circle class="map-pin-ring" r="30"/><circle class="map-pin-dot" r="16"/></g></svg></div><input type="hidden" name="pin_x" value="{x_field}" data-pin-x><input type="hidden" name="pin_y" value="{y_field}" data-pin-y><button class="button button-plain button-small" type="button" data-pin-clear>Clear pin</button>{CREDIT}</div>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_up_stays_inside_the_map_near_its_edges() {
        // Arrange
        let corner = MapPin::try_new(MAP_SCALE, MAP_SCALE).expect("the far corner is on the map");

        // Act
        let html = render_close_up(corner);

        // Assert
        let expected = format!(
            r#"viewBox="{} {} {CLOSE_UP_SIDE} {CLOSE_UP_SIDE}""#,
            MAP_WIDTH.saturating_sub(CLOSE_UP_SIDE),
            MAP_HEIGHT.saturating_sub(CLOSE_UP_SIDE)
        );
        assert!(
            html.contains(&expected),
            "a pin in the corner still shows a full close-up, not empty space past the edge"
        );
    }
}
