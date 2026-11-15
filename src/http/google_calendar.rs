//! Keeps a person's seshes in their own Google Calendar, once they turn it on.
//!
//! Google grants Sesh access only to calendars Sesh creates. Sesh makes one called "Sesh" and
//! keeps every sesh the person hosts or holds a seat in there, each with a reminder 10 minutes
//! before. Entries name no one, so the calendar records what someone did and when, never whom
//! they met.
//!
//! Sync belongs to the person's account, not to one device. Turned on from any device, the
//! link (the calendar's ID and a refresh token that reaches only that calendar, useless without
//! the server's OAuth client secret) is kept on the server under the person's opaque account
//! ID, in a file only the server can read. It stays until the person turns sync off, ends all
//! their activity, or Google stops accepting it. It is the one thing Sesh keeps about a person
//! beyond a sesh, and only because they asked for it. Google's narrow permission does not let
//! Sesh look a calendar up by name, so a link kept on one device could never find the calendar
//! another device made.
//!
//! Syncing runs after the person's own actions on any device and, at most every two minutes
//! per device, when they open a page. Changes other people make, such as a cancelled sesh or a
//! new time, therefore reach the calendar the next time the person opens Sesh. Entries whose
//! sesh has started are never removed or marked cancelled, so past seshes stay as the person's
//! own record.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{Redirect, Response};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::{GoogleConfig, RunMode};
use crate::domain::types;
use crate::domain::{BoardState, Sesh, SeshId, Timestamp, UserId};
use crate::http::auth::{self, AuthSession, SignInFlow};
use crate::http::google::IITGN_DOMAIN;
use crate::state::AppState;
use crate::views::calendar::CalendarSync;
use crate::views::layout::encode_query_value;

/// Cookie in which a device kept the link before sync belonged to the account. It is read once,
/// to move the link to the account, and then cleared.
pub const LINK_COOKIE: &str = "sesh_gcal";

/// Cookie holding when this device last synced, so page loads sync at most every two minutes.
const SYNCED_COOKIE: &str = "sesh_gcal_sync";

/// The one permission Sesh asks for: calendars Sesh creates, and nothing else.
const SCOPE: &str = "https://www.googleapis.com/auth/calendar.app.created";

/// Name of the calendar Sesh creates.
const CALENDAR_NAME: &str = "Sesh";

/// Description of that calendar; matching it is how Sesh finds the calendar again when the
/// person connects from another device.
const CALENDAR_DESCRIPTION: &str =
    "Seshes you host or join. Sesh keeps nothing once a sesh ends, so these entries are yours.";

/// Time zone of the calendar and its entries.
const TIME_ZONE: &str = "Asia/Kolkata";

/// Shortest gap between syncs started by opening pages (2 minutes).
const PAGE_SYNC_SECS: u64 = 120;

/// Minutes before a sesh that its reminder pops up.
const REMINDER_MINUTES: u8 = 10;

/// Longest wait for any one call to Google.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Title prefix for seshes the person hosts.
const HOSTING_PREFIX: &str = "Hosting: ";

/// Title prefix for seshes cancelled before they started.
const CANCELLED_PREFIX: &str = "Cancelled: ";

/// Most entries read back in one sync; nobody has this many upcoming seshes.
const LIST_LIMIT: &str = "250";

/// Why a call to Google about the calendar did not succeed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CalendarError {
    /// Google could not be reached in time.
    #[error("google calendar could not be reached")]
    Unreachable(#[source] Box<ureq::Error>),
    /// Google answered with a status Sesh does not expect.
    #[error("google calendar answered with status {status}")]
    Rejected {
        /// HTTP status of the reply.
        status: u32,
    },
    /// Google's reply could not be read.
    #[error("google calendar's reply could not be read")]
    Malformed,
    /// The person withdrew Sesh's access, or the grant lapsed.
    #[error("google no longer accepts this calendar link")]
    Revoked,
    /// The Sesh calendar was deleted in Google Calendar.
    #[error("the sesh calendar no longer exists")]
    CalendarGone,
    /// The person did not allow calendar access on Google's consent screen.
    #[error("google calendar access was not allowed")]
    ScopeDenied,
}

/// A person's link to their Sesh calendar: the calendar's ID and the refresh token that lets
/// Sesh keep it up to date. Kept on the server while the person keeps sync on.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarLink {
    user_id: UserId,
    calendar_id: String,
    refresh_token: String,
}

impl fmt::Debug for CalendarLink {
    // The refresh token never reaches a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CalendarLink")
            .field("calendar_id", &self.calendar_id)
            .finish_non_exhaustive()
    }
}

impl CalendarLink {
    /// Creates a link for `user_id` to `calendar_id`, authorized by `refresh_token`.
    #[must_use]
    pub const fn new(user_id: UserId, calendar_id: String, refresh_token: String) -> Self {
        Self {
            user_id,
            calendar_id,
            refresh_token,
        }
    }

    /// The account this link belongs to.
    #[must_use]
    pub const fn user_id(&self) -> UserId {
        self.user_id
    }

    /// Reads the link a device kept from before, if the cookie is present, signed by this
    /// server, and made for `user_id`.
    fn from_headers(headers: &HeaderMap, user_id: UserId, secret: &[u8; 32]) -> Option<Self> {
        let value = auth::cookie_value(headers, LINK_COOKIE)?;
        let mut parts = value.split('.');
        let (Some(uid_hex), Some(calendar_hex), Some(token_hex), Some(sig_hex), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return None;
        };
        let payload = format!("{uid_hex}.{calendar_hex}.{token_hex}");
        if !auth::signed_by_server(secret, &payload, sig_hex)
            || UserId::from_hex(uid_hex)? != user_id
        {
            return None;
        }
        let calendar_id = String::from_utf8(auth::decode_hex(calendar_hex)?).ok()?;
        let refresh_token = String::from_utf8(auth::decode_hex(token_hex)?).ok()?;
        Some(Self::new(user_id, calendar_id, refresh_token))
    }

    /// Returns a `Set-Cookie` header value that clears the link.
    fn clear_cookie_header(mode: RunMode) -> String {
        format!(
            "{LINK_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
            auth::secure_attribute(mode)
        )
    }
}

/// Whose entry this is: the host's own sesh, or a seat in someone else's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Host,
    Guest,
}

impl Role {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Guest => "guest",
        }
    }
}

/// One entry the Sesh calendar should hold.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// Google event ID, derived from the sesh and the person so syncing never duplicates.
    id: String,
    sesh_id: SeshId,
    role: Role,
    title: String,
    place: String,
    start: Timestamp,
    end: Timestamp,
    url: String,
}

impl Entry {
    fn new(sesh: &Sesh, role: Role, user_id: UserId, secret: &[u8; 32], public_url: &str) -> Self {
        let line = sesh.description.as_str();
        let title = match role {
            Role::Host => format!("{HOSTING_PREFIX}{line}"),
            Role::Guest => line.to_owned(),
        };
        Self {
            id: entry_id(secret, sesh.id, user_id),
            sesh_id: sesh.id,
            role,
            title,
            place: sesh.place.as_str().to_owned(),
            start: sesh.start_at,
            end: sesh.end_at,
            url: format!("{public_url}/sesh/{}", sesh.id),
        }
    }

    /// The event as Google Calendar takes it. It carries the person's role and a link back,
    /// and never a name or how to find anyone.
    fn body(&self) -> String {
        let note = match self.role {
            Role::Host => "You're hosting this sesh.",
            Role::Guest => "You have a seat in this sesh.",
        };
        serde_json::json!({
            "id": self.id,
            "summary": self.title,
            "location": self.place,
            "description": format!(
                "{note}\nOpen it on Sesh: {}\n\nSesh keeps nothing once a sesh ends. This entry is yours to keep or delete.",
                self.url
            ),
            "start": { "dateTime": self.start.format_utc_rfc3339(), "timeZone": TIME_ZONE },
            "end": { "dateTime": self.end.format_utc_rfc3339(), "timeZone": TIME_ZONE },
            "reminders": {
                "useDefault": false,
                "overrides": [{ "method": "popup", "minutes": REMINDER_MINUTES }],
            },
            "extendedProperties": {
                "private": {
                    "seshId": self.sesh_id.to_string(),
                    "role": self.role.as_str(),
                    "start": self.start.as_secs().to_string(),
                    "end": self.end.as_secs().to_string(),
                },
            },
            "status": "confirmed",
            "transparency": "opaque",
        })
        .to_string()
    }

    /// Whether the calendar already shows this entry as it should be.
    fn shown_by(&self, event: &ListedEvent) -> bool {
        let marks = &event.extended.private;
        event.summary == self.title
            && event.location == self.place
            && marks.start == self.start.as_secs().to_string()
            && marks.end == self.end.as_secs().to_string()
    }
}

/// Google's event ID for one person's entry for one sesh: hex, which Google accepts.
fn entry_id(secret: &[u8; 32], sesh_id: SeshId, user_id: UserId) -> String {
    let message = format!("calendar-entry|{sesh_id}|{}", user_id.to_hex());
    auth::encode_hex(&types::hmac_sha256(secret, message.as_bytes()))
}

/// What one person's Sesh calendar should hold right now. It is worked out under the board
/// lock, so the calls to Google can run without holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPlan {
    entries: Vec<Entry>,
    on_board: BTreeSet<SeshId>,
}

impl SyncPlan {
    /// Lists an entry for every sesh `user_id` hosts or holds a seat in, and notes which seshes
    /// are still on the board.
    #[must_use]
    pub fn for_person(
        board: &BoardState,
        user_id: UserId,
        secret: &[u8; 32],
        public_url: &str,
    ) -> Self {
        let mut entries: Vec<Entry> = Vec::new();
        for sesh in board.seshes_hosted_by(user_id) {
            entries.push(Entry::new(sesh, Role::Host, user_id, secret, public_url));
        }
        if let Some((sesh, _seat)) = board.seat_held_by(user_id) {
            entries.push(Entry::new(sesh, Role::Guest, user_id, secret, public_url));
        }
        let (live, upcoming) = board.list_board("");
        let mut on_board: BTreeSet<SeshId> = BTreeSet::new();
        let every_sesh = live.iter().chain(upcoming.iter());
        for sesh in every_sesh {
            on_board.insert(sesh.id);
        }
        Self { entries, on_board }
    }
}

/// Works out the plan for `user_id` from the live board, logging if the board cannot be read.
fn plan_for(state: &AppState, user_id: UserId) -> Option<SyncPlan> {
    let config = state.config();
    let plan = state.with_board(|board| {
        SyncPlan::for_person(board, user_id, &config.hmac_secret, &config.public_url)
    });
    match plan {
        Ok(plan) => Some(plan),
        Err(err) => {
            tracing::error!(error = %err, "cannot read the board for a calendar sync");
            None
        }
    }
}

/// Whether calendar sync is offered on this server and on for the person's account, for
/// rendering. Every device the person uses gives the same answer.
#[must_use]
pub fn sync_state(state: &AppState, user_id: UserId) -> CalendarSync {
    if state.config().google.is_none() {
        return CalendarSync::Unavailable;
    }
    if state.calendar_link(user_id).is_some() {
        CalendarSync::On
    } else {
        CalendarSync::Off
    }
}

/// Sends the person to Google to allow calendar access, carrying a signed flow cookie that the
/// shared sign-in callback reads. Without a Google client it explains and goes back.
#[must_use]
pub fn start_connect(state: &AppState, session: &AuthSession, back: &str) -> Response {
    let config = state.config();
    let now = Timestamp::now();
    let Some(google) = config.google.as_ref() else {
        state.flash(
            session.user_id,
            now,
            "Google Calendar isn't set up",
            "This server can't connect calendars yet.",
        );
        return redirect_with(back, &[]);
    };
    let flow = SignInFlow::start_calendar(&config.hmac_secret, back);
    let cookie = flow.to_set_cookie_header(&config.hmac_secret, now, config.mode);
    redirect_with(&authorize_url(google, &flow.state), &[cookie])
}

/// Builds the address of Google's consent screen for the calendar scope alone.
///
/// Offline access and `prompt=consent` make Google return a refresh token every time. Asking
/// without `include_granted_scopes` keeps that token to calendars Sesh creates: it never also
/// carries the sign-in scopes that could read the person's name, email, or photo.
fn authorize_url(google: &GoogleConfig, state: &str) -> String {
    format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&hd={IITGN_DOMAIN}",
        google.authorize_url,
        encode_query_value(&google.client_id),
        encode_query_value(&google.redirect_uri),
        encode_query_value(SCOPE),
        encode_query_value(state)
    )
}

/// Finishes connecting when Google returns to the shared callback with a calendar flow.
///
/// Trades the code for a grant, reuses the person's Sesh calendar or creates one, keeps the
/// link on the server under the person's account, and starts the first sync.
pub async fn finish_connect(
    state: &AppState,
    headers: &HeaderMap,
    flow: &SignInFlow,
    code: &str,
    returned_state: &str,
    error: &str,
) -> Response {
    let config = state.config();
    let now = Timestamp::now();
    let back = flow.next.as_str();
    let clear_flow = SignInFlow::clear_cookie_header(config.mode);
    let Some(session) = AuthSession::from_headers(headers, &config.hmac_secret, now) else {
        let signin = format!("/signin?next={}", encode_query_value(back));
        return redirect_with(&signin, &[clear_flow]);
    };
    let Some(google) = config.google.clone() else {
        return redirect_with(back, &[clear_flow]);
    };
    if !error.is_empty() {
        state.flash(
            session.user_id,
            now,
            "Google Calendar stayed off",
            "Nothing changed. You can turn it on from You at any time.",
        );
        return redirect_with(back, &[clear_flow]);
    }
    if returned_state.is_empty() || returned_state != flow.state {
        state.flash(
            session.user_id,
            now,
            "Couldn't connect Google Calendar",
            "That took too long or was interrupted, so try again.",
        );
        return redirect_with(back, &[clear_flow]);
    }

    let code = code.to_owned();
    let worker_google = google.clone();
    // A person reconnecting while sync is on keeps their calendar rather than getting another.
    let known_calendar = state
        .calendar_link(session.user_id)
        .map(|link| link.calendar_id);
    let connected =
        tokio::task::spawn_blocking(move || -> Result<(Grant, String), CalendarError> {
            let client = Client::new(&worker_google);
            let grant = client.exchange_code(&code)?;
            let calendar_id = match known_calendar {
                Some(calendar_id) => calendar_id,
                None => client.find_or_create_calendar(&grant.access_token)?,
            };
            Ok((grant, calendar_id))
        })
        .await;
    let (grant, calendar_id) = match connected {
        Ok(Ok(connected)) => connected,
        Ok(Err(CalendarError::ScopeDenied)) => {
            state.flash(
                session.user_id,
                now,
                "Google Calendar stayed off",
                "Google didn't allow calendar access. Turn it on again and allow it to keep your seshes there.",
            );
            return redirect_with(back, &[clear_flow]);
        }
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "google calendar could not be connected");
            state.flash(
                session.user_id,
                now,
                "Couldn't connect Google Calendar",
                "Google couldn't be reached, so try again.",
            );
            return redirect_with(back, &[clear_flow]);
        }
        Err(err) => {
            tracing::error!(error = %err, "google calendar connect task failed");
            state.flash(
                session.user_id,
                now,
                "Couldn't connect Google Calendar",
                "Something went wrong on our side, so try again.",
            );
            return redirect_with(back, &[clear_flow]);
        }
    };

    let link = CalendarLink::new(session.user_id, calendar_id, grant.refresh_token);
    keep_link(state, google, link, grant.access_token, now).await;
    let cookies = [
        clear_flow,
        CalendarLink::clear_cookie_header(config.mode),
        synced_cookie_header(now, config.mode),
    ];
    redirect_with(back, &cookies)
}

/// Keeps a new link under its person's account, saves it, and starts the first sync with the
/// access token Google just gave.
async fn keep_link(
    state: &AppState,
    google: GoogleConfig,
    link: CalendarLink,
    access: String,
    now: Timestamp,
) {
    let user_id = link.user_id;
    state.set_calendar_link(link.clone());
    state.persist_calendar_links().await;
    spawn_sync(
        state,
        google,
        link,
        Reconcile::FromBoard,
        Some(access),
        AfterSync::Keep,
    );
    state.flash(
        user_id,
        now,
        "Google Calendar is on",
        "Seshes you host or join, from any device, now appear in a calendar called Sesh.",
    );
}

/// Turns sync off for the person on every device, from You. The Sesh calendar stays in their
/// Google account.
pub async fn disconnect(state: &AppState, session: &AuthSession, back: &str) -> Response {
    let cookies = turn_off(state, session.user_id, LastSync::Skip).await;
    state.flash(
        session.user_id,
        Timestamp::now(),
        "Google Calendar is off",
        "It's off on all your devices. Your Sesh calendar stays in your Google account and just stops updating.",
    );
    redirect_with(back, &cookies)
}

/// Whether one last sync runs before Sesh's access is withdrawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LastSync {
    /// Withdraw at once.
    Skip,
    /// Bring the calendar up to date first, such as marking just-ended seshes.
    Run,
}

/// Turns sync off for the person on every device.
///
/// The link is deleted from the server, and Google's grant is withdrawn in the background,
/// after a last sync when `last_sync` asks for one. Returns the cookies that clear what this
/// device keeps.
pub async fn turn_off(state: &AppState, user_id: UserId, last_sync: LastSync) -> [String; 2] {
    let config = state.config();
    if let Some(link) = state.remove_calendar_link(user_id) {
        state.persist_calendar_links().await;
        if let Some(google) = config.google.clone() {
            let reconcile = match last_sync {
                LastSync::Run => Reconcile::FromBoard,
                LastSync::Skip => Reconcile::Skip,
            };
            spawn_sync(state, google, link, reconcile, None, AfterSync::Revoke);
        }
    }
    forget_on_this_device(config.mode)
}

/// The cookie that clears a link this device kept from before sync belonged to the account.
#[must_use]
pub fn forget_device_link(mode: RunMode) -> String {
    CalendarLink::clear_cookie_header(mode)
}

/// The cookies that clear what this device keeps for calendar sync.
///
/// They clear a link from before sync belonged to the account, and when the device last
/// synced. Signing out sends these and leaves sync on for the person's other devices.
#[must_use]
pub fn forget_on_this_device(mode: RunMode) -> [String; 2] {
    [
        CalendarLink::clear_cookie_header(mode),
        clear_synced_cookie_header(mode),
    ]
}

/// Moves a link this device kept from before onto the person's account.
///
/// Before sync belonged to the account, each device kept its own link in a cookie. Moving it
/// means turning sync on once still counts on every device. Returns whether the device held
/// such a cookie, which the response then clears.
pub async fn adopt_device_link(state: &AppState, headers: &HeaderMap) -> bool {
    if auth::cookie_value(headers, LINK_COOKIE).is_none_or(str::is_empty) {
        return false;
    }
    let config = state.config();
    // Without a session the link cannot be tied to anyone yet; it waits for a signed-in visit.
    let Some(session) = AuthSession::from_headers(headers, &config.hmac_secret, Timestamp::now())
    else {
        return false;
    };
    if let Some(link) = CalendarLink::from_headers(headers, session.user_id, &config.hmac_secret)
        && state.calendar_link(link.user_id).is_none()
    {
        state.set_calendar_link(link);
        state.persist_calendar_links().await;
    }
    true
}

/// Starts a sync once a response is ready, if the person has sync on and the request calls for
/// one.
///
/// A sync follows the person's own action on their seshes or seats at once, from any device,
/// and a page load at most every two minutes per device.
pub fn after_response(
    state: &AppState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    board_changed: bool,
    response: &mut Response,
) {
    let config = state.config();
    let Some(google) = config.google.as_ref() else {
        return;
    };
    let now = Timestamp::now();
    let Some(session) = AuthSession::from_headers(headers, &config.hmac_secret, now) else {
        return;
    };
    let Some(link) = state.calendar_link(session.user_id) else {
        return;
    };
    // A refused or empty action changes nothing, so it starts no call to Google.
    let own_action = method == Method::POST
        && board_changed
        && changes_entries(path)
        && response.status().is_redirection();
    let page_load = method == Method::GET
        && response.status() == StatusCode::OK
        && is_page(response)
        && page_sync_due(headers, now);
    if !own_action && !page_load {
        return;
    }
    append_cookie(response, &synced_cookie_header(now, config.mode));
    spawn_sync(
        state,
        google.clone(),
        link,
        Reconcile::FromBoard,
        None,
        AfterSync::Keep,
    );
}

/// Whether a form post at `path` can change which seshes the person hosts or holds a seat in,
/// or their times and places.
fn changes_entries(path: &str) -> bool {
    if path == "/post" {
        return true;
    }
    let Some(rest) = path.strip_prefix("/sesh/") else {
        return false;
    };
    let action = rest.split_once('/').map_or("", |(_, action)| action);
    matches!(
        action,
        "join" | "leave" | "checkin" | "schedule" | "extend" | "end-time" | "edit" | "end"
    )
}

/// Whether the response is a page someone is looking at.
fn is_page(response: &Response) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes().starts_with(b"text/html"))
}

/// Whether two minutes have passed since this device's last sync.
fn page_sync_due(headers: &HeaderMap, now: Timestamp) -> bool {
    let last: Option<u64> =
        auth::cookie_value(headers, SYNCED_COOKIE).and_then(|value| value.parse().ok());
    last.is_none_or(|secs| now.as_secs().saturating_sub(secs) >= PAGE_SYNC_SECS)
}

/// Notes when this device synced. The cookie lapses on its own after two minutes.
fn synced_cookie_header(now: Timestamp, mode: RunMode) -> String {
    format!(
        "{SYNCED_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={PAGE_SYNC_SECS}{}",
        now.as_secs(),
        auth::secure_attribute(mode)
    )
}

fn clear_synced_cookie_header(mode: RunMode) -> String {
    format!(
        "{SYNCED_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
        auth::secure_attribute(mode)
    )
}

fn append_cookie(response: &mut Response, cookie: &str) {
    match HeaderValue::from_str(cookie) {
        Ok(value) => {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
        Err(err) => tracing::error!(error = %err, "a calendar cookie is not a valid header"),
    }
}

fn redirect_with(to: &str, cookies: &[String]) -> Response {
    use axum::response::IntoResponse as _;

    let mut response = Redirect::to(to).into_response();
    for cookie in cookies {
        append_cookie(&mut response, cookie);
    }
    response
}

/// Whether a background job brings the calendar in line with the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reconcile {
    /// Plans from the board as it is when the job's turn comes, then syncs.
    FromBoard,
    /// Writes nothing, as when someone turns sync off and only Google's grant is withdrawn.
    Skip,
}

/// What happens to the link once a background sync finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterSync {
    /// The person keeps sync on.
    Keep,
    /// Google's grant is withdrawn: the person turned sync off or ended all their activity.
    Revoke,
}

/// Runs a sync, a revocation, or both, in the background. Google calls run on the blocking
/// pool, so no response waits for them. Jobs take turns, and each plans from the board only
/// once its turn comes, so an older plan never meets a calendar that a newer one changed.
fn spawn_sync(
    state: &AppState,
    google: GoogleConfig,
    link: CalendarLink,
    sync: Reconcile,
    access: Option<String>,
    after: AfterSync,
) {
    use tracing::Instrument as _;

    let task_state = state.clone();
    let span = tracing::info_span!("calendar_sync");
    state.spawn_background(
        async move {
            let user_id = link.user_id;
            // An async mutex is the intended tool for running async jobs one at a time.
            let turn = task_state.calendar_sync_turn().await;
            // A sync for a link the person has since turned off or replaced has nothing to keep.
            if after == AfterSync::Keep && task_state.calendar_link(user_id).as_ref() != Some(&link)
            {
                return;
            }
            let plan = match sync {
                Reconcile::FromBoard => plan_for(&task_state, user_id),
                Reconcile::Skip => None,
            };
            let sent = link.clone();
            let joined = tokio::task::spawn_blocking(move || {
                let client = Client::new(&google);
                let synced = plan.map_or(Ok(()), |plan| {
                    reconcile(&client, &link, &plan, Timestamp::now(), access)
                });
                // A calendar deleted in Google leaves a grant nobody holds; withdraw it too.
                if after == AfterSync::Revoke || matches!(synced, Err(CalendarError::CalendarGone))
                {
                    client.revoke(&link.refresh_token);
                }
                synced
            })
            .await;
            drop(turn);
            let now = Timestamp::now();
            let notice = match joined {
                Ok(Ok(())) => None,
                Ok(Err(CalendarError::Revoked)) => Some((
                    "Google Calendar stopped syncing",
                    "Google no longer accepts Sesh's access. Turn it on again from You to keep your seshes there.",
                )),
                Ok(Err(CalendarError::CalendarGone)) => Some((
                    "Your Sesh calendar is gone",
                    "It was deleted in Google Calendar, so syncing stopped. Turn it on again from You to start a new one.",
                )),
                Ok(Err(err)) => {
                    tracing::warn!(error = %err, "calendar sync failed");
                    None
                }
                Err(err) => {
                    tracing::error!(error = %err, "calendar sync task failed");
                    None
                }
            };
            // A link Google refused is deleted and the person told, unless they have connected
            // again or turned sync off since, in which case the failure no longer matters.
            if let Some((title, body)) = notice
                && after == AfterSync::Keep
                && task_state.remove_calendar_link_if_current(&sent)
            {
                task_state.persist_calendar_links().await;
                task_state.flash(user_id, now, title, body);
            }
        }
        .instrument(span),
    );
}

/// Brings the calendar in line with the plan. Entries that are new or changed are written;
/// future entries the person gave up are removed; future entries of seshes that vanished are
/// marked cancelled. Entries that have started are left alone.
fn reconcile(
    client: &Client<'_>,
    link: &CalendarLink,
    plan: &SyncPlan,
    now: Timestamp,
    access: Option<String>,
) -> Result<(), CalendarError> {
    let access = match access {
        Some(token) => token,
        None => client.access_token(&link.refresh_token)?,
    };
    let calendar_id = link.calendar_id.as_str();
    let listed = client.upcoming(&access, calendar_id, now)?;

    for entry in &plan.entries {
        match listed.iter().find(|event| event.id == entry.id) {
            Some(event) if entry.shown_by(event) => {}
            Some(_) => client.update_entry(&access, calendar_id, entry)?,
            None => client.insert_entry(&access, calendar_id, entry)?,
        }
    }

    for event in &listed {
        if plan.entries.iter().any(|entry| entry.id == event.id) {
            continue;
        }
        let marks = &event.extended.private;
        let sesh: Result<u64, _> = marks.sesh_id.parse();
        let start: Result<u64, _> = marks.start.parse();
        // Entries Sesh did not write carry no marks and are never touched.
        let (Ok(sesh), Ok(start)) = (sesh, start) else {
            continue;
        };
        if start <= now.as_secs() {
            continue;
        }
        if plan.on_board.contains(&SeshId::new(sesh)) {
            client.delete_entry(&access, calendar_id, &event.id)?;
        } else if !event.summary.starts_with(CANCELLED_PREFIX) {
            client.mark_cancelled(&access, calendar_id, event)?;
        }
    }
    Ok(())
}

/// What Google returns when the person allows access.
#[derive(Deserialize)]
struct Grant {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    scope: String,
}

/// What Google returns for a fresh access token.
#[derive(Deserialize)]
struct Refreshed {
    access_token: String,
}

/// Google's reply when it refuses a token request.
#[derive(Debug, Default, Deserialize)]
struct OAuthRefusal {
    #[serde(default)]
    error: String,
}

#[derive(Debug, Default, Deserialize)]
struct CalendarPage {
    #[serde(default)]
    items: Vec<CalendarItem>,
}

#[derive(Debug, Default, Deserialize)]
struct CalendarItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, Default, Deserialize)]
struct EventPage {
    #[serde(default)]
    items: Vec<ListedEvent>,
}

/// An entry as Google lists it, with the marks Sesh left on it.
#[derive(Debug, Default, Deserialize)]
struct ListedEvent {
    #[serde(default)]
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    location: String,
    #[serde(default, rename = "extendedProperties")]
    extended: Extended,
}

#[derive(Debug, Default, Deserialize)]
struct Extended {
    #[serde(default)]
    private: Marks,
}

/// Private properties only Sesh sees: which sesh an entry is for, and its times.
#[derive(Debug, Default, Deserialize)]
struct Marks {
    #[serde(default, rename = "seshId")]
    sesh_id: String,
    #[serde(default)]
    start: String,
    #[serde(default)]
    end: String,
}

#[derive(Debug, Default, Deserialize)]
struct EventStatus {
    #[serde(default)]
    status: String,
}

/// One reply from Google.
#[derive(Debug)]
struct Reply {
    status: u32,
    body: String,
}

/// Reads a reply. Statuses are examined by the caller, since several are expected.
fn read_reply(
    result: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Reply, CalendarError> {
    let mut response = result.map_err(|err| CalendarError::Unreachable(Box::new(err)))?;
    let status = u32::from(response.status().as_u16());
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|err| CalendarError::Unreachable(Box::new(err)))?;
    Ok(Reply { status, body })
}

/// Maps a write's status to success, a lapsed grant, or an unexpected answer.
const fn written(status: u32) -> Result<(), CalendarError> {
    match status {
        200..=299 => Ok(()),
        401 => Err(CalendarError::Revoked),
        _ => Err(CalendarError::Rejected { status }),
    }
}

fn bearer(access: &str) -> String {
    format!("Bearer {access}")
}

/// Blocking calls to Google's token and Calendar endpoints, made only on tokio's blocking pool.
struct Client<'a> {
    agent: ureq::Agent,
    google: &'a GoogleConfig,
}

impl<'a> Client<'a> {
    fn new(google: &'a GoogleConfig) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self { agent, google }
    }

    fn calendar_url(&self, calendar_id: &str, rest: &str) -> String {
        format!(
            "{}/calendars/{}{rest}",
            self.google.calendar_api_url,
            encode_query_value(calendar_id)
        )
    }

    fn event_url(&self, calendar_id: &str, event_id: &str) -> String {
        self.calendar_url(calendar_id, &format!("/events/{event_id}"))
    }

    /// Trades the one-time code for a grant that includes calendar access and a refresh token.
    fn exchange_code(&self, code: &str) -> Result<Grant, CalendarError> {
        let reply = read_reply(self.agent.post(&self.google.token_url).send_form([
            ("code", code),
            ("client_id", self.google.client_id.as_str()),
            ("client_secret", self.google.client_secret.as_str()),
            ("redirect_uri", self.google.redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ]))?;
        if reply.status != 200 {
            return Err(CalendarError::Rejected {
                status: reply.status,
            });
        }
        let grant: Grant =
            serde_json::from_str(&reply.body).map_err(|_parse_err| CalendarError::Malformed)?;
        // Google lets people untick a permission, so the grant must name the calendar scope.
        if !grant
            .scope
            .split_whitespace()
            .any(|granted| granted == SCOPE)
        {
            return Err(CalendarError::ScopeDenied);
        }
        if grant.refresh_token.is_empty() {
            return Err(CalendarError::Malformed);
        }
        Ok(grant)
    }

    /// Gets a fresh access token. Google says `invalid_grant` once access is withdrawn.
    fn access_token(&self, refresh_token: &str) -> Result<String, CalendarError> {
        let reply = read_reply(self.agent.post(&self.google.token_url).send_form([
            ("client_id", self.google.client_id.as_str()),
            ("client_secret", self.google.client_secret.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ]))?;
        if reply.status == 200 {
            let fresh: Refreshed =
                serde_json::from_str(&reply.body).map_err(|_parse_err| CalendarError::Malformed)?;
            return Ok(fresh.access_token);
        }
        let refusal: OAuthRefusal = serde_json::from_str(&reply.body).unwrap_or_default();
        if refusal.error == "invalid_grant" {
            Err(CalendarError::Revoked)
        } else {
            Err(CalendarError::Rejected {
                status: reply.status,
            })
        }
    }

    /// Finds the Sesh calendar from an earlier connection, or creates it. Google may not let an
    /// app with this scope list calendars; then a new one is made.
    fn find_or_create_calendar(&self, access: &str) -> Result<String, CalendarError> {
        let listed = read_reply(
            self.agent
                .get(&format!(
                    "{}/users/me/calendarList",
                    self.google.calendar_api_url
                ))
                .query("minAccessRole", "owner")
                .header("authorization", bearer(access))
                .call(),
        )?;
        if listed.status == 200 {
            let page: CalendarPage = serde_json::from_str(&listed.body).unwrap_or_default();
            for item in page.items {
                if item.summary == CALENDAR_NAME
                    && item.description == CALENDAR_DESCRIPTION
                    && !item.id.is_empty()
                {
                    return Ok(item.id);
                }
            }
        }
        let body = serde_json::json!({
            "summary": CALENDAR_NAME,
            "description": CALENDAR_DESCRIPTION,
            "timeZone": TIME_ZONE,
        })
        .to_string();
        let created = read_reply(
            self.agent
                .post(&format!("{}/calendars", self.google.calendar_api_url))
                .header("authorization", bearer(access))
                .header("content-type", "application/json")
                .send(body),
        )?;
        written(created.status)?;
        let calendar: CalendarItem =
            serde_json::from_str(&created.body).map_err(|_parse_err| CalendarError::Malformed)?;
        if calendar.id.is_empty() {
            return Err(CalendarError::Malformed);
        }
        Ok(calendar.id)
    }

    /// Lists entries that end after `now`, so finished seshes never come back.
    fn upcoming(
        &self,
        access: &str,
        calendar_id: &str,
        now: Timestamp,
    ) -> Result<Vec<ListedEvent>, CalendarError> {
        let reply = read_reply(
            self.agent
                .get(&self.calendar_url(calendar_id, "/events"))
                .query("timeMin", now.format_utc_rfc3339())
                .query("singleEvents", "true")
                .query("maxResults", LIST_LIMIT)
                .header("authorization", bearer(access))
                .call(),
        )?;
        match reply.status {
            200 => {}
            401 => return Err(CalendarError::Revoked),
            404 | 410 => return Err(CalendarError::CalendarGone),
            status => return Err(CalendarError::Rejected { status }),
        }
        let page: EventPage =
            serde_json::from_str(&reply.body).map_err(|_parse_err| CalendarError::Malformed)?;
        Ok(page.items)
    }

    fn update_entry(
        &self,
        access: &str,
        calendar_id: &str,
        entry: &Entry,
    ) -> Result<(), CalendarError> {
        let reply = read_reply(
            self.agent
                .put(&self.event_url(calendar_id, &entry.id))
                .header("authorization", bearer(access))
                .header("content-type", "application/json")
                .send(entry.body()),
        )?;
        written(reply.status)
    }

    /// Adds an entry. Google keeps the IDs of deleted entries, so a conflict means the entry
    /// was deleted (restore it) or has already finished (leave it as part of the record).
    fn insert_entry(
        &self,
        access: &str,
        calendar_id: &str,
        entry: &Entry,
    ) -> Result<(), CalendarError> {
        let reply = read_reply(
            self.agent
                .post(&self.calendar_url(calendar_id, "/events"))
                .header("authorization", bearer(access))
                .header("content-type", "application/json")
                .send(entry.body()),
        )?;
        if reply.status != 409 {
            return written(reply.status);
        }
        let found = read_reply(
            self.agent
                .get(&self.event_url(calendar_id, &entry.id))
                .header("authorization", bearer(access))
                .call(),
        )?;
        written(found.status)?;
        let event: EventStatus = serde_json::from_str(&found.body).unwrap_or_default();
        if event.status == "cancelled" {
            self.update_entry(access, calendar_id, entry)
        } else {
            Ok(())
        }
    }

    fn delete_entry(
        &self,
        access: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<(), CalendarError> {
        let reply = read_reply(
            self.agent
                .delete(&self.event_url(calendar_id, event_id))
                .header("authorization", bearer(access))
                .call(),
        )?;
        match reply.status {
            // Already gone is as good as deleted.
            404 | 410 => Ok(()),
            status => written(status),
        }
    }

    /// Marks a future entry whose sesh vanished, keeping it so the record stays honest.
    fn mark_cancelled(
        &self,
        access: &str,
        calendar_id: &str,
        event: &ListedEvent,
    ) -> Result<(), CalendarError> {
        let line = event
            .summary
            .strip_prefix(HOSTING_PREFIX)
            .unwrap_or(&event.summary);
        let body =
            serde_json::json!({ "summary": format!("{CANCELLED_PREFIX}{line}") }).to_string();
        let reply = read_reply(
            self.agent
                .patch(&self.event_url(calendar_id, &event.id))
                .header("authorization", bearer(access))
                .header("content-type", "application/json")
                .send(body),
        )?;
        written(reply.status)
    }

    /// Withdraws Sesh's access. Failures are only logged: the cookie is cleared regardless,
    /// and the person can also remove Sesh from their Google account settings.
    fn revoke(&self, refresh_token: &str) {
        let result = read_reply(
            self.agent
                .post(&self.google.revoke_url)
                .send_form([("token", refresh_token)]),
        );
        match result {
            Ok(reply) if reply.status == 200 => {}
            Ok(reply) => tracing::warn!(
                status = reply.status,
                "google did not confirm the calendar revocation"
            ),
            Err(err) => tracing::warn!(error = %err, "google calendar revocation failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: [u8; 32] = [3_u8; 32];

    /// The cookie a device kept its link in before sync belonged to the account.
    fn device_cookie(link: &CalendarLink, secret: &[u8; 32]) -> String {
        let payload = format!(
            "{}.{}.{}",
            link.user_id.to_hex(),
            auth::encode_hex(link.calendar_id.as_bytes()),
            auth::encode_hex(link.refresh_token.as_bytes())
        );
        format!(
            "{LINK_COOKIE}={payload}.{}",
            auth::signature(secret, &payload)
        )
    }

    #[test]
    fn a_device_link_from_before_reads_back_only_for_its_own_person() {
        // Arrange
        let owner = UserId::from_bytes([1_u8; 32]);
        let someone_else = UserId::from_bytes([2_u8; 32]);
        let link = CalendarLink::new(
            owner,
            String::from("cal-1@group.calendar.google.com"),
            String::from("1//refresh-token"),
        );
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            device_cookie(&link, &SECRET)
                .parse()
                .expect("valid cookie header"),
        );

        // Act
        let read_back = CalendarLink::from_headers(&headers, owner, &SECRET);
        let stolen = CalendarLink::from_headers(&headers, someone_else, &SECRET);

        // Assert
        assert_eq!(read_back, Some(link), "the device's old link reads back");
        assert!(
            stolen.is_none(),
            "a link is bound to the person who connected it"
        );
    }

    #[tokio::test]
    async fn a_device_link_from_before_moves_to_the_account() {
        // Arrange
        let config = crate::config::AppConfig::for_testing();
        let secret = config.hmac_secret;
        let state = AppState::new(config);
        let session = AuthSession::from_iitgn_signin("asha@iitgn.ac.in", "Asha", &secret)
            .expect("a valid account");
        let session_cookie =
            session.to_set_cookie_header(&secret, Timestamp::now(), RunMode::Development);
        let session_pair = session_cookie.split(';').next().unwrap_or_default();
        let link = CalendarLink::new(
            session.user_id,
            String::from("cal-1@group.calendar.google.com"),
            String::from("1//refresh-token"),
        );
        let mut from_before = HeaderMap::new();
        from_before.insert(
            header::COOKIE,
            format!("{session_pair}; {}", device_cookie(&link, &secret))
                .parse()
                .expect("valid cookie header"),
        );
        let mut without_link = HeaderMap::new();
        without_link.insert(
            header::COOKIE,
            session_pair.parse().expect("valid cookie header"),
        );

        // Act
        let had_link = adopt_device_link(&state, &from_before).await;
        let had_none = adopt_device_link(&state, &without_link).await;

        // Assert
        assert!(
            had_link,
            "a device holding a link from before is told to clear it"
        );
        assert!(!had_none, "a device without one has nothing to clear");
        assert_eq!(
            state.calendar_link(session.user_id),
            Some(link.clone()),
            "the link now belongs to the account, so every device sees sync on"
        );
        let mut signed_out = HeaderMap::new();
        signed_out.insert(
            header::COOKIE,
            device_cookie(&link, &secret)
                .parse()
                .expect("valid cookie header"),
        );
        assert!(
            !adopt_device_link(&state, &signed_out).await,
            "without a session the old link is kept on the device until a signed-in visit"
        );
    }

    #[test]
    fn changes_entries_covers_actions_that_move_seshes_or_seats() {
        // Act and assert
        for path in [
            "/post",
            "/sesh/4/join",
            "/sesh/4/leave",
            "/sesh/4/edit",
            "/sesh/4/end",
        ] {
            assert!(changes_entries(path), "{path} changes the person's entries");
        }
        for path in ["/sesh/4/arrive", "/you/name", "/sesh/4/confirm-present"] {
            assert!(
                !changes_entries(path),
                "{path} leaves the person's entries as they are"
            );
        }
    }

    #[test]
    fn entry_id_is_valid_for_google_and_stable() {
        // Arrange
        let user = UserId::from_bytes([9_u8; 32]);

        // Act
        let first = entry_id(&SECRET, SeshId::new(7), user);
        let again = entry_id(&SECRET, SeshId::new(7), user);
        let other = entry_id(&SECRET, SeshId::new(8), user);

        // Assert
        assert_eq!(
            first, again,
            "the same sesh and person always map to one entry"
        );
        assert_ne!(first, other, "each sesh gets its own entry");
        assert!(
            first
                .chars()
                .all(|ch| ch.is_ascii_digit() || ('a'..='v').contains(&ch)),
            "Google event IDs use lowercase base32hex characters"
        );
    }
}
