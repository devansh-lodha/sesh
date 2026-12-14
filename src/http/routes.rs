//! Axum router and HTTP handlers for every Sesh screen and action.
//!
//! Handlers stay thin: extract input, run one board action through [`AppState::act`], and
//! redirect. A failed action never ends on an error page: it leaves a one-time notice that
//! says what happened and returns to the screen the person came from.

use axum::Router;
use axum::extract::{Form, Path, Query, Request, State};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{AppendHeaders, Html, IntoResponse as _, Redirect, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::config::RunMode;
use crate::domain::{
    ArrivalCode, AskId, BoardState, Description, EtaMinutes, FeedbackMessage, FinderNote,
    FirstName, Place, PostSeshInput, SeatCapacity, SeatId, SeshId, Timestamp, UserId,
};
use crate::error::AppError;
use crate::http::auth::{AuthSession, FlowPurpose, SignInFlow};
use crate::http::{auth, feedback, google, google_calendar, pwa, sse};
use crate::state::AppState;
use crate::views;
use crate::views::ask::AskView;
use crate::views::auth::SignInOptions;
use crate::views::board::{BoardFilter, BoardView};
use crate::views::calendar::CalendarAudience;
use crate::views::detail::{DetailView, JoinState, MaybeState};
use crate::views::host::HostView;
use crate::views::layout::{PageContext, Theme};
use crate::views::on_way::OnTheWayView;
use crate::views::post::{PostFormValues, StartChoice};
use crate::views::you::{AccountKind, FeedbackBox, YouView};

/// Scripts, styles, images, and connections come only from Sesh itself (plus Google profile
/// avatars); the page cannot be framed and forms can only post back to Sesh.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data: https://*.googleusercontent.com; connect-src 'self'; manifest-src 'self'; worker-src 'self'; font-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// Cookie remembering that this browser has seen the "How Sesh works" screen.
const WELCOMED_COOKIE: &str = "sesh_welcomed";

/// Cookie remembering a Light or Dark appearance choice; absent means the dark start.
const THEME_COOKIE: &str = "sesh_theme";

/// Longest stretch a host can extend by, or a sesh can last from a quick choice (12 hours).
const MAX_DURATION_MINS: u64 = 720;

/// Constructs the complete application [`Router`] with security headers, compression, and tracing.
pub fn build_router(state: AppState) -> Router {
    let production = matches!(state.config().mode, RunMode::Production);
    let calendar_state = state.clone();
    // Production never registers development sign-in, so a post to it is refused before
    // its body is read and cannot hold a connection open.
    let base = if state.config().allows_dev_sign_in() {
        Router::new().route("/auth/dev", post(post_dev_signin))
    } else {
        Router::new()
    };
    let router = base
        .route("/health", get(health))
        .route("/manifest.webmanifest", get(pwa::serve_manifest))
        .route("/sw.js", get(pwa::serve_service_worker))
        .route("/offline", get(pwa::serve_offline))
        .route("/apple-touch-icon.png", get(pwa::serve_apple_touch_icon))
        .route("/assets/{file}", get(pwa::serve_asset))
        .route("/events", get(sse::sse_handler))
        .route("/signin", get(get_signin))
        .route("/auth/google", get(get_google_start))
        .route("/auth/google/callback", get(get_google_callback))
        .route("/auth/google/calendar", get(get_calendar_connect))
        .route("/welcome", get(get_welcome))
        .route("/signout", post(post_signout))
        .route("/", get(get_board))
        .route("/you", get(get_you))
        .route("/you/name", post(post_change_name))
        .route("/you/theme", post(post_theme))
        .route("/you/feedback", get(get_feedback).post(post_feedback))
        .route("/you/calendar/off", post(post_calendar_off))
        .route("/you/end-all", post(post_end_all_activity))
        .route("/settings", get(get_settings))
        .route("/post", get(get_post_form).post(post_create_sesh))
        .route("/asks", post(post_ask))
        .route("/asks/{id}", get(get_ask))
        .route("/asks/{id}/join", post(post_ask_join))
        .route("/asks/{id}/remove", post(post_ask_remove))
        .route("/sesh/{id}", get(get_sesh_detail))
        .route("/sesh/{id}/calendar.ics", get(get_calendar))
        .route(
            "/sesh/{id}/checkin",
            get(get_checkin_screen).post(post_checkin_sesh),
        )
        .route("/sesh/{id}/host", get(get_host_screen))
        .route("/sesh/{id}/join", post(post_join_sesh))
        .route("/sesh/{id}/maybe", post(post_say_maybe))
        .route("/sesh/{id}/maybe/withdraw", post(post_withdraw_maybe))
        .route("/sesh/{id}/on-the-way", get(get_on_the_way_screen))
        .route("/sesh/{id}/arrive", post(post_confirm_code))
        .route("/sesh/{id}/in-sesh", get(get_in_sesh_screen))
        .route("/sesh/{id}/cant-find-host", post(post_cant_find_host))
        .route("/sesh/{id}/leave", post(post_leave_sesh))
        .route("/sesh/{id}/confirm-present", post(post_confirm_present))
        .route(
            "/sesh/{id}/seats/{seat_id}/arrived",
            post(post_host_mark_arrived),
        )
        .route(
            "/sesh/{id}/seats/{seat_id}/remove",
            post(post_host_remove_seat),
        )
        .route("/sesh/{id}/extend", post(post_extend_sesh))
        .route("/sesh/{id}/end-time", post(post_end_time))
        .route("/sesh/{id}/schedule", post(post_schedule_sesh))
        .route("/sesh/{id}/edit", post(post_edit_sesh))
        .route("/sesh/{id}/end", post(post_end_sesh))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(
            calendar_state,
            sync_calendar_after,
        ))
        .layer(middleware::from_fn(refuse_cross_site_posts))
        .layer(CompressionLayer::new())
        // Spans name the path only. A query string can hold a one-time sign-in code, such as
        // Google's on the callback, which must never reach a log, even with debug logging on.
        .layer(TraceLayer::new_for_http().make_span_with(|request: &Request| {
            tracing::debug_span!("request", method = %request.method(), path = %request.uri().path())
        }));
    with_security_headers(router, production).with_state(state)
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    /// Which part of the board to show: `live`, `today`, `later`, or `asks`.
    #[serde(default)]
    show: String,
}

/// Which post sheet to open: `mode=ask` for Ask, or `ask=<id>` to host that ask.
#[derive(Debug, Deserialize)]
struct PostQuery {
    #[serde(default)]
    mode: String,
    #[serde(default)]
    ask: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct AskForm {
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
struct NextQuery {
    #[serde(default)]
    next: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleCallbackQuery {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: String,
}

#[derive(Debug, Deserialize)]
struct DevSignInForm {
    #[serde(default)]
    email: String,
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    next: String,
}

#[derive(Debug, Deserialize)]
struct ThemeForm {
    #[serde(default)]
    theme: String,
}

#[derive(Debug, Deserialize)]
struct NameForm {
    #[serde(default)]
    first_name: String,
}

#[derive(Debug, Deserialize)]
struct FeedbackForm {
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct CalendarOffForm {
    #[serde(default)]
    next: String,
}

#[derive(Debug, Deserialize)]
struct ScheduleSeshForm {
    #[serde(default)]
    start_at: String,
    #[serde(default)]
    end_time: String,
}

#[derive(Debug, Deserialize)]
struct PostSeshForm {
    #[serde(default)]
    description: String,
    #[serde(default)]
    place: String,
    #[serde(default)]
    finder_note: String,
    #[serde(default)]
    start_mode: String,
    #[serde(default)]
    start_at: String,
    #[serde(default)]
    until: String,
    #[serde(default)]
    end_time: String,
    #[serde(default)]
    seats: String,
    #[serde(default)]
    from_ask: String,
}

impl PostSeshForm {
    /// Keeps exactly what was entered, so a validation error can show the form again.
    fn into_values(self, now: Timestamp) -> PostFormValues {
        let defaults = PostFormValues::defaults(now);
        let start = if self.start_mode.trim() == "later" {
            StartChoice::Later
        } else {
            StartChoice::Now
        };
        let or_default = |value: String, fallback: String| {
            if value.trim().is_empty() {
                fallback
            } else {
                value
            }
        };
        PostFormValues {
            description: self.description,
            place: self.place,
            finder_note: self.finder_note,
            start,
            start_at: or_default(self.start_at, defaults.start_at),
            until: or_default(self.until, defaults.until),
            end_time: or_default(self.end_time, defaults.end_time),
            // A cleared box stays empty, so the form says what is missing instead of
            // quietly posting the default.
            seats: self.seats.trim().to_owned(),
            from_ask: self.from_ask.trim().to_owned(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct CheckInForm {
    #[serde(default)]
    place: String,
}

#[derive(Debug, Deserialize)]
struct JoinForm {
    #[serde(default)]
    eta: String,
}

#[derive(Debug, Deserialize)]
struct ArriveCodeForm {
    #[serde(default)]
    code: String,
}

#[derive(Debug, Deserialize)]
struct ExtendForm {
    #[serde(default)]
    extra_mins: String,
}

#[derive(Debug, Deserialize)]
struct EndTimeForm {
    #[serde(default)]
    end: String,
}

#[derive(Debug, Deserialize)]
struct EditSeshForm {
    #[serde(default)]
    description: String,
    #[serde(default)]
    place: String,
    #[serde(default)]
    finder_note: String,
}

/// Where a page request should go before anything renders.
enum Route {
    /// Render the requested page.
    Show,
    /// Send the person to the screen that fits their role in this sesh.
    To(String),
    /// The sesh no longer exists.
    Ended,
}

async fn health() -> &'static str {
    "ok"
}

/// Refuses form posts that another website made the browser send, a second guard beside
/// the session cookie's `SameSite=Lax`.
async fn refuse_cross_site_posts(request: Request, next: Next) -> Response {
    if request.method() == Method::POST && is_cross_site(&request) {
        let page = views::layout::render_error_page(
            StatusCode::FORBIDDEN,
            "that form came from another website, so Sesh did not act on it",
            theme_of(request.headers()),
        );
        return (StatusCode::FORBIDDEN, Html(page)).into_response();
    }
    next.run(request).await
}

/// Starts a Google Calendar sync once the response is ready, for people who turned it on.
/// A link a device kept from before sync belonged to the account moves to the account first,
/// so the page already shows sync on. While nobody has sync on, requests skip the work.
async fn sync_calendar_after(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let device_link = google_calendar::adopt_device_link(&state, request.headers()).await;
    let version_before = state.version();
    let context = (device_link || state.has_calendar_links()).then(|| {
        (
            request.method().clone(),
            request.uri().path().to_owned(),
            request.headers().clone(),
        )
    });
    let mut response = next.run(request).await;
    if let Some((method, path, headers)) = context {
        let board_changed = state.version() != version_before;
        google_calendar::after_response(
            &state,
            &method,
            &path,
            &headers,
            board_changed,
            &mut response,
        );
    }
    if device_link
        && let Ok(value) =
            HeaderValue::from_str(&google_calendar::forget_device_link(state.config().mode))
    {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

/// Whether the browser says this request came from somewhere other than Sesh itself.
///
/// Current browsers send `Sec-Fetch-Site`, which is trusted when present. Pages here send no
/// referrer, so their own plain form posts carry `Origin: null`; only a real `Origin` that
/// differs from the address the request came to counts against older browsers.
fn is_cross_site(request: &Request) -> bool {
    let headers = request.headers();
    if let Some(site) = headers.get("sec-fetch-site") {
        return !matches!(site.as_bytes(), b"same-origin" | b"none");
    }
    let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    if origin == "null" {
        return false;
    }
    let origin_authority = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .or_else(|| request.uri().authority().map(Authority::as_str));
    host.is_none_or(|host| !origin_authority.eq_ignore_ascii_case(host))
}

async fn not_found(headers: HeaderMap) -> Response {
    not_found_page(&headers)
}

/// The missing-page answer, in the appearance this browser chose.
fn not_found_page(headers: &HeaderMap) -> Response {
    (
        StatusCode::NOT_FOUND,
        Html(views::layout::render_error_page(
            StatusCode::NOT_FOUND,
            "this page does not exist",
            theme_of(headers),
        )),
    )
        .into_response()
}

/// The appearance this browser chose, or the dark start.
fn theme_of(headers: &HeaderMap) -> Theme {
    auth::cookie_value(headers, THEME_COOKIE).map_or_else(Theme::default, Theme::from_choice)
}

fn sign_in_options(state: &AppState) -> SignInOptions<'_> {
    let config = state.config();
    SignInOptions::new(
        config.google.is_some(),
        config.allows_dev_sign_in(),
        &config.public_url,
    )
}

/// Where a fresh sign-in lands: the one-time explainer first, then `next`.
fn after_sign_in(headers: &HeaderMap, next: &str) -> String {
    if auth::cookie_value(headers, WELCOMED_COOKIE) == Some("1") {
        next.to_owned()
    } else {
        format!("/welcome?next={}", views::layout::encode_query_value(next))
    }
}

async fn get_signin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<NextQuery>,
) -> Response {
    let next = auth::safe_next(query.next.as_deref());
    let signed_in =
        AuthSession::from_headers(&headers, &state.config().hmac_secret, Timestamp::now())
            .is_some();
    if signed_in {
        return Redirect::to(next).into_response();
    }
    if state.config().signs_in_guests() {
        match AuthSession::new_guest(&state.config().hmac_secret) {
            Ok(guest) => return welcome_guest(&state, &guest, &headers, next),
            // Every made-up name is valid, so this never happens; the form still works.
            Err(err) => tracing::error!(error = %err, "failed to make a preview guest"),
        }
    }
    Html(views::auth::render_signin_screen(
        sign_in_options(&state),
        next,
        None,
        theme_of(&headers),
    ))
    .into_response()
}

async fn get_google_start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<NextQuery>,
) -> Response {
    let config = state.config();
    let Some(google_config) = config.google.as_ref() else {
        return not_found_page(&headers);
    };
    let flow = SignInFlow::start(&config.hmac_secret, auth::safe_next(query.next.as_deref()));
    let location = google::authorize_url(google_config, &flow.state, &flow.nonce);
    let cookie = flow.to_set_cookie_header(&config.hmac_secret, Timestamp::now(), config.mode);
    (
        StatusCode::SEE_OTHER,
        AppendHeaders([(header::SET_COOKIE, cookie), (header::LOCATION, location)]),
    )
        .into_response()
}

async fn get_google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallbackQuery>,
) -> Response {
    let config = state.config();
    let Some(google_config) = config.google.as_ref() else {
        return not_found_page(&headers);
    };
    let now = Timestamp::now();
    let theme = theme_of(&headers);
    let flow = SignInFlow::from_headers(&headers, &config.hmac_secret, now);
    // Connecting Google Calendar comes back to this same address, marked in its flow cookie.
    if let Some(calendar_flow) = flow.as_ref().filter(|f| f.purpose == FlowPurpose::Calendar) {
        return google_calendar::finish_connect(
            &state,
            &headers,
            calendar_flow,
            &query.code,
            &query.state,
            &query.error,
        )
        .await;
    }
    let next = flow.as_ref().map_or("/", |f| f.next.as_str()).to_owned();
    let fail = |status: StatusCode, message: &str| {
        (
            status,
            AppendHeaders([(
                header::SET_COOKIE,
                SignInFlow::clear_cookie_header(config.mode),
            )]),
            Html(views::auth::render_signin_screen(
                sign_in_options(&state),
                &next,
                Some(message),
                theme,
            )),
        )
            .into_response()
    };

    if !query.error.is_empty() {
        return fail(StatusCode::OK, "sign-in was cancelled");
    }
    let Some(flow) = flow
        .as_ref()
        .filter(|f| !query.state.is_empty() && f.state == query.state)
    else {
        return fail(
            StatusCode::BAD_REQUEST,
            "that sign-in took too long or was interrupted, so start again",
        );
    };
    let verified = match google::exchange_code(google_config, &query.code).await {
        Ok(id_token) => {
            google::verify_id_token(&id_token, &google_config.client_id, &flow.nonce, now)
        }
        Err(err) => Err(err),
    };
    let account = match verified {
        Ok(account) => account,
        Err(err) => {
            tracing::warn!(error = ?err, "google sign-in failed");
            let status = match err {
                google::GoogleError::NotIitgn | google::GoogleError::Unverified => {
                    StatusCode::FORBIDDEN
                }
                google::GoogleError::Unreachable(_)
                | google::GoogleError::Rejected { .. }
                | google::GoogleError::Malformed
                | google::GoogleError::Untrusted => StatusCode::BAD_GATEWAY,
            };
            return fail(status, &err.to_string());
        }
    };

    let mut session = AuthSession::from_google(&account, &config.hmac_secret);
    if let Some(custom_name) =
        AuthSession::custom_name_from_headers(&headers, session.user_id, &config.hmac_secret)
    {
        session = session.with_first_name(custom_name);
    }
    (
        StatusCode::SEE_OTHER,
        AppendHeaders([
            (
                header::SET_COOKIE,
                session.to_set_cookie_header(&config.hmac_secret, now, config.mode),
            ),
            (
                header::SET_COOKIE,
                session.picture_cookie_header(&config.hmac_secret, config.mode),
            ),
            (
                header::SET_COOKIE,
                SignInFlow::clear_cookie_header(config.mode),
            ),
            (header::LOCATION, after_sign_in(&headers, &flow.next)),
        ]),
    )
        .into_response()
}

async fn post_dev_signin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<DevSignInForm>,
) -> Response {
    let config = state.config();
    if !config.allows_dev_sign_in() {
        return not_found_page(&headers);
    }
    let next = auth::safe_next(Some(&form.next)).to_owned();
    match AuthSession::from_iitgn_signin(&form.email, &form.first_name, &config.hmac_secret) {
        Ok(session) => signed_in_as(&state, &session, &headers, &next),
        Err(err) => (
            err.status_code(),
            Html(views::auth::render_signin_screen(
                sign_in_options(&state),
                &next,
                Some(&err.to_string()),
                theme_of(&headers),
            )),
        )
            .into_response(),
    }
}

/// Starts `session` on this device and sends the person on, through the explainer on a
/// first visit.
fn signed_in_as(
    state: &AppState,
    session: &AuthSession,
    headers: &HeaderMap,
    next: &str,
) -> Response {
    let config = state.config();
    let cookie = session.to_set_cookie_header(&config.hmac_secret, Timestamp::now(), config.mode);
    (
        StatusCode::SEE_OTHER,
        AppendHeaders([
            (header::SET_COOKIE, cookie),
            (header::LOCATION, after_sign_in(headers, next)),
        ]),
    )
        .into_response()
}

/// Signs a preview guest in. A first visit gets the explainer in this same response, not
/// after a redirect: a client that keeps no cookies, such as a chat app building a link
/// preview, would otherwise bounce between sign-in and the explainer, and here it reads
/// Sesh's own card instead.
fn welcome_guest(
    state: &AppState,
    guest: &AuthSession,
    headers: &HeaderMap,
    next: &str,
) -> Response {
    if auth::cookie_value(headers, WELCOMED_COOKIE) == Some("1") {
        return signed_in_as(state, guest, headers, next);
    }
    let config = state.config();
    let session = guest.to_set_cookie_header(&config.hmac_secret, Timestamp::now(), config.mode);
    (
        AppendHeaders([
            (header::SET_COOKIE, session),
            (header::SET_COOKIE, welcomed_cookie(config.mode)),
        ]),
        Html(views::auth::render_welcome_screen(
            next,
            theme_of(headers),
            Some(&config.public_url),
        )),
    )
        .into_response()
}

/// Remembers for a year that this device has seen How Sesh works.
fn welcomed_cookie(mode: RunMode) -> String {
    format!(
        "{WELCOMED_COOKIE}=1; Path=/; Max-Age=31536000; SameSite=Lax{}",
        auth::secure_attribute(mode)
    )
}

async fn get_welcome(
    State(state): State<AppState>,
    _session: AuthSession,
    headers: HeaderMap,
    Query(query): Query<NextQuery>,
) -> Response {
    let next = auth::safe_next(query.next.as_deref());
    (
        [(header::SET_COOKIE, welcomed_cookie(state.config().mode))],
        Html(views::auth::render_welcome_screen(
            next,
            theme_of(&headers),
            None,
        )),
    )
        .into_response()
}

async fn post_signout(State(state): State<AppState>) -> Response {
    let mode = state.config().mode;
    signed_out(mode, google_calendar::forget_on_this_device(mode))
}

/// Signs out: clears the session and everything this device remembers about the person.
/// Calendar sync belongs to the account, so it stays on for the person's other devices.
fn signed_out(mode: RunMode, calendar_cookies: [String; 2]) -> Response {
    let [link, synced] = calendar_cookies;
    (
        StatusCode::SEE_OTHER,
        AppendHeaders([
            (header::SET_COOKIE, AuthSession::clear_cookie_header(mode)),
            (
                header::SET_COOKIE,
                AuthSession::clear_picture_cookie_header(mode),
            ),
            (
                header::SET_COOKIE,
                AuthSession::clear_custom_name_cookie_header(mode),
            ),
            (header::SET_COOKIE, link),
            (header::SET_COOKIE, synced),
            (header::LOCATION, String::from("/signin")),
        ]),
    )
        .into_response()
}

/// Starts connecting Google Calendar. It is a link, not a form: browsers hold the redirect
/// after a form post to the page's `form-action` rule, which would stop the trip to Google.
async fn get_calendar_connect(
    State(state): State<AppState>,
    session: AuthSession,
    Query(query): Query<NextQuery>,
) -> Response {
    google_calendar::start_connect(&state, &session, calendar_back(query.next.as_deref()))
}

/// Turns Google Calendar sync off for the person, on every device.
async fn post_calendar_off(
    State(state): State<AppState>,
    session: AuthSession,
    Form(form): Form<CalendarOffForm>,
) -> Response {
    let back = calendar_back(Some(&form.next));
    google_calendar::disconnect(&state, &session, back).await
}

/// Where to return after turning calendar sync on or off: the given page, or You.
fn calendar_back(next: Option<&str>) -> &str {
    match next.map(str::trim) {
        None | Some("") => "/you",
        Some(path) => auth::safe_next(Some(path)),
    }
}

async fn post_theme(
    State(state): State<AppState>,
    _session: AuthSession,
    Form(form): Form<ThemeForm>,
) -> Response {
    let mode = state.config().mode;
    let theme = Theme::from_choice(&form.theme);
    let cookie = format!(
        "{THEME_COOKIE}={}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax{}",
        theme.as_str(),
        auth::secure_attribute(mode)
    );
    (
        StatusCode::SEE_OTHER,
        AppendHeaders([
            (header::SET_COOKIE, cookie),
            (header::LOCATION, String::from("/you")),
        ]),
    )
        .into_response()
}

/// Adds the headers every response carries: no sniffing, no referrer, no powerful browser
/// features, the content security policy, a private cache, and HTTPS-only in production.
fn with_security_headers(router: Router<AppState>, production: bool) -> Router<AppState> {
    let router = router
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static(
                "geolocation=(), microphone=(), camera=(), payment=(), usb=()",
            ),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CONTENT_SECURITY_POLICY),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("cross-origin-opener-policy"),
            HeaderValue::from_static("same-origin"),
        ))
        // Pages are personal and change constantly: shared caches never keep them and the
        // browser always asks again, yet back and forward stay instant, which `no-store`
        // would rule out.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        ));
    if production {
        return router.layer(SetResponseHeaderLayer::if_not_present(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        ));
    }
    router
}

/// Finishes a [`Route`]: `None` means render the page, otherwise send the response.
fn reroute(
    board: &mut BoardState,
    route: Route,
    user_id: UserId,
    now: Timestamp,
) -> Option<Response> {
    match route {
        Route::Show => None,
        Route::To(path) => Some(Redirect::to(&path).into_response()),
        Route::Ended => {
            // Participants already have a notice saying why it ended; others get this one.
            if board.notices_for(user_id).is_empty() {
                board.push_flash(
                    user_id,
                    now,
                    "That sesh has ended",
                    "It finished or was cancelled, so it's no longer on the board.",
                );
            }
            Some(Redirect::to("/").into_response())
        }
    }
}

/// Explains a failed action with a one-time notice and returns to `back`. A missing sesh or
/// seat returns to the board instead. Internal failures still surface as errors.
fn explain_failure(
    state: &AppState,
    session: &AuthSession,
    now: Timestamp,
    title: &str,
    err: AppError,
    back: &str,
) -> Result<Response, AppError> {
    let target = match err {
        AppError::Internal(_) => return Err(err),
        AppError::NotFound(_) => "/",
        AppError::NonIitgnAccount
        | AppError::Validation(_)
        | AppError::Conflict(_)
        | AppError::Forbidden => back,
    };
    state.flash(
        session.user_id,
        now,
        title,
        &views::layout::sentence_case(&err.to_string()),
    );
    Ok(Redirect::to(target).into_response())
}

async fn get_board(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<Html<String>, AppError> {
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    let html = state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            let (live, upcoming) = board.list_board(&query.q);
            let asks = board.list_asks(&query.q);
            let hosted = board.seshes_hosted_by(session.user_id);
            let held = board.seat_held_by(session.user_id);
            views::board::render_board_screen(&BoardView {
                ctx: PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                user_id: session.user_id,
                query: &query.q,
                live: &live,
                upcoming: &upcoming,
                asks: &asks,
                hosted: &hosted,
                held,
                feedback: state.config().feedback_url.is_some(),
                filter: BoardFilter::from_query(&query.show),
            })
        })
        .await?;
    Ok(Html(html))
}

/// The old settings address, kept so saved links and home screen shortcuts still work.
async fn get_settings() -> Redirect {
    Redirect::permanent("/you")
}

async fn get_you(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
) -> Result<Html<String>, AppError> {
    render_you(&state, &session, &headers, FeedbackBox::default())
        .await
        .map(Html)
}

/// Renders the You tab. The feedback box shows only when notes have somewhere to go.
async fn render_you(
    state: &AppState,
    session: &AuthSession,
    headers: &HeaderMap,
    feedback: FeedbackBox<'_>,
) -> Result<String, AppError> {
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(headers);
    let calendar = google_calendar::sync_state(state, session.user_id);
    let feedback = state.config().feedback_url.is_some().then_some(feedback);
    let account = if state.config().signs_in_guests() {
        AccountKind::PreviewGuest
    } else {
        AccountKind::Google
    };
    state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            let hosted = board.seshes_hosted_by(session.user_id);
            let held = board.seat_held_by(session.user_id);
            views::you::render_you_screen(&YouView {
                ctx: PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref())
                    .with_calendar(calendar),
                first_name: &session.first_name,
                account,
                hosted: &hosted,
                held,
                feedback,
            })
        })
        .await
}

async fn post_change_name(
    State(state): State<AppState>,
    session: AuthSession,
    Form(form): Form<NameForm>,
) -> Result<Response, AppError> {
    let now = Timestamp::now();
    let trimmed = form.first_name.trim();
    if trimmed.contains(char::is_whitespace) {
        return explain_failure(
            &state,
            &session,
            now,
            "Couldn't update name",
            AppError::Validation(String::from("display name must be a single word")),
            "/you",
        );
    }
    let first_name = match FirstName::try_new(trimmed) {
        Ok(name) => name,
        Err(err) => {
            return explain_failure(&state, &session, now, "Couldn't update name", err, "/you");
        }
    };

    let updated = session.clone().with_first_name(first_name.clone());
    state
        .act(now, |board| {
            let mutation = board.rename_user(session.user_id, &first_name);
            board.push_flash(
                session.user_id,
                now,
                "Display name updated",
                &format!("Now showing as {}.", updated.first_name),
            );
            Ok(((), mutation))
        })
        .await?;

    let config = state.config();
    Ok((
        StatusCode::SEE_OTHER,
        AppendHeaders([
            (
                header::SET_COOKIE,
                updated.to_set_cookie_header(&config.hmac_secret, now, config.mode),
            ),
            (
                header::SET_COOKIE,
                updated.custom_name_cookie_header(&config.hmac_secret, config.mode),
            ),
            (header::LOCATION, String::from("/you")),
        ]),
    )
        .into_response())
}

/// The feedback box lives on the You tab. A failed send leaves this address in the
/// browser, so reloading it lands back there instead of on an error.
async fn get_feedback() -> Redirect {
    Redirect::to("/you#feedback")
}

/// Passes a note on to the team without the sender's name. If it cannot be sent, the You
/// tab comes back with the note still typed and the reason above it.
async fn post_feedback(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Form(form): Form<FeedbackForm>,
) -> Result<Response, AppError> {
    let now = Timestamp::now();
    let Some(url) = state.config().feedback_url.as_deref() else {
        let off = AppError::Conflict(String::from("feedback isn't set up on this server"));
        return explain_failure(&state, &session, now, "Couldn't send feedback", off, "/you");
    };
    let message = match FeedbackMessage::try_new(&form.message) {
        Ok(msg) => msg,
        Err(err) => {
            return explain_failure(&state, &session, now, "Couldn't send feedback", err, "/you");
        }
    };
    let user_id = session.user_id;
    if let Err(err) = state.with_board(|board| board.check_feedback_allowance(user_id, now))? {
        return explain_failure(&state, &session, now, "Couldn't send feedback", err, "/you");
    }
    let secret = state.config().feedback_secret.as_deref();
    if let Err(err) = feedback::send(url, secret, &message).await {
        tracing::warn!(error = %err, "feedback could not be passed on");
        let kept = FeedbackBox {
            draft: &form.message,
            error: Some(
                "Couldn't reach the Sesh team, so your note is still here. Try again in a moment.",
            ),
        };
        let html = render_you(&state, &session, &headers, kept).await?;
        return Ok((StatusCode::BAD_GATEWAY, Html(html)).into_response());
    }
    state.with_board_mut(|board| board.record_feedback(user_id, now))?;
    state.flash(
        session.user_id,
        now,
        "Thanks for the feedback",
        "It went to the Sesh team without your name.",
    );
    Ok(Redirect::to("/you").into_response())
}

async fn get_post_form(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Query(query): Query<PostQuery>,
) -> Result<Html<String>, AppError> {
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    let html = state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            let ctx = PageContext::new(now, version, &notices)
                .with_theme(theme)
                .with_avatar(session.picture.as_deref());
            if query.mode == "ask" {
                return views::post::render_ask_form(ctx, "", None);
            }
            let mut values = PostFormValues::defaults(now);
            if let Some(ask) = query.ask.and_then(|id| board.get_ask(AskId::new(id))) {
                ask.text.as_str().clone_into(&mut values.description);
                values.from_ask = ask.id.to_string();
            }
            views::post::render_post_screen(ctx, &values, None)
        })
        .await?;
    Ok(Html(html))
}

async fn post_ask(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Form(form): Form<AskForm>,
) -> Result<Response, AppError> {
    let now = Timestamp::now();
    let outcome = if form.text.trim().is_empty() {
        Err(AppError::Validation(String::from(
            "say what you'd like a sesh on",
        )))
    } else {
        match Description::try_new(&form.text) {
            Ok(text) => {
                state
                    .act(now, |board| board.post_ask(session.user_id, text, now))
                    .await
            }
            Err(err) => Err(err),
        }
    };
    let err = match outcome {
        Ok(ask_id) => return Ok(Redirect::to(&format!("/asks/{ask_id}")).into_response()),
        Err(AppError::Internal(msg)) => return Err(AppError::Internal(msg)),
        Err(err) => err,
    };

    // Show the sheet again with the line kept and the reason above it.
    let version = state.version();
    let status = err.status_code();
    let message = err.to_string();
    let theme = theme_of(&headers);
    let html = state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            views::post::render_ask_form(
                PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                &form.text,
                Some(&message),
            )
        })
        .await?;
    Ok((status, Html(html)).into_response())
}

async fn get_ask(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let ask_id = AskId::new(id);
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    let page = state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            board.get_ask(ask_id).map(|ask| {
                views::ask::render_ask_screen(&AskView {
                    ctx: PageContext::new(now, version, &notices)
                        .with_theme(theme)
                        .with_avatar(session.picture.as_deref()),
                    ask,
                    viewer: session.user_id,
                })
            })
        })
        .await?;
    page.map_or_else(
        || {
            let gone = AppError::NotFound(String::from("this ask is no longer open"));
            explain_failure(&state, &session, now, "Couldn't open the ask", gone, "/")
        },
        |html| Ok(Html(html).into_response()),
    )
}

async fn post_ask_join(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let ask_id = AskId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .toggle_would_join(ask_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    let back = format!("/asks/{ask_id}");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't update the ask", err, &back),
    }
}

async fn post_ask_remove(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let ask_id = AskId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .remove_ask(ask_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    match outcome {
        Ok(()) => {
            state.flash(session.user_id, now, "Ask removed", "It's off the board.");
            Ok(Redirect::to("/").into_response())
        }
        Err(err) => {
            let back = format!("/asks/{ask_id}");
            explain_failure(&state, &session, now, "Couldn't remove the ask", err, &back)
        }
    }
}

/// Turns the post form into a validated input. Quick end choices round to the nearest
/// quarter hour; a custom end is the first time of day after the start.
fn parse_post(
    values: &PostFormValues,
    session: &AuthSession,
    now: Timestamp,
) -> Result<PostSeshInput, AppError> {
    let description = Description::try_new(&values.description)?;
    let place = Place::try_new(&values.place)?;
    let finder_note = FinderNote::parse_optional(Some(&values.finder_note))?;
    let capacity: SeatCapacity = values.seats.parse()?;
    let start_at = match values.start {
        StartChoice::Later => {
            Some(Timestamp::parse_ist_datetime_local(&values.start_at)?.round_to_minutes(5))
        }
        StartChoice::Now => None,
    };
    let effective_start = start_at.unwrap_or(now);
    let end_at = if values.until == "other" {
        let parsed_end = effective_start
            .next_ist_clock_time(&values.end_time)?
            .round_to_minutes(5);
        if parsed_end.secs_since(effective_start) > MAX_DURATION_MINS.saturating_mul(60) {
            return Err(AppError::Validation(String::from(
                "a sesh can last up to 12 hours (make sure end time is after start time)",
            )));
        }
        parsed_end
    } else {
        let minutes: u64 = values.until.trim().parse().map_err(|_parse_err| {
            AppError::Validation(String::from("choose when the sesh ends"))
        })?;
        if minutes == 0 || minutes > MAX_DURATION_MINS {
            return Err(AppError::Validation(String::from(
                "a sesh can last up to 12 hours",
            )));
        }
        views::post::quick_end(effective_start, minutes)
    };
    let input = PostSeshInput::new(
        session.user_id,
        session.first_name.clone(),
        description,
        place,
        finder_note,
        start_at,
        end_at,
        capacity,
    );
    // An ask that was hosted or removed meanwhile just leaves this an ordinary sesh.
    Ok(match values.from_ask.parse::<u64>() {
        Ok(ask) => input.answering(AskId::new(ask)),
        Err(_) => input,
    })
}

async fn post_create_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Form(form): Form<PostSeshForm>,
) -> Result<Response, AppError> {
    let now = Timestamp::now();
    let values = form.into_values(now);
    let outcome = match parse_post(&values, &session, now) {
        Ok(input) => state.act(now, |board| board.post_sesh(input, now)).await,
        Err(err) => Err(err),
    };
    let err = match outcome {
        Ok(sesh_id) => return Ok(Redirect::to(&format!("/sesh/{sesh_id}/host")).into_response()),
        Err(AppError::Internal(msg)) => return Err(AppError::Internal(msg)),
        Err(err) => err,
    };

    // Show the form again with everything the person typed and the reason above it.
    let version = state.version();
    let status = err.status_code();
    let message = err.to_string();
    let theme = theme_of(&headers);
    let html = state
        .render(now, |board| {
            let notices = board.take_notices(session.user_id);
            views::post::render_post_screen(
                PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                &values,
                Some(&message),
            )
        })
        .await?;
    Ok((status, Html(html)).into_response())
}

async fn get_sesh_detail(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let user_id = session.user_id;
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    state
        .render(now, |board| {
            let route = match board.get_sesh(sesh_id) {
                None => Route::Ended,
                Some(sesh) if sesh.host_id == user_id => Route::To(format!("/sesh/{sesh_id}/host")),
                Some(sesh) => match sesh.seats.iter().find(|s| s.user_id == user_id) {
                    Some(seat) if seat.is_on_the_way() => {
                        Route::To(format!("/sesh/{sesh_id}/on-the-way"))
                    }
                    Some(_) => Route::To(format!("/sesh/{sesh_id}/in-sesh")),
                    None => Route::Show,
                },
            };
            if let Some(response) = reroute(board, route, user_id, now) {
                return response;
            }

            let notices = board.take_notices(user_id);
            let Some(sesh) = board.get_sesh(sesh_id) else {
                return Redirect::to("/").into_response();
            };
            let join = if sesh.removed.contains(&user_id) {
                JoinState::Removed
            } else if let Some(hosted) = board.live_sesh_hosted_by(user_id) {
                JoinState::HostingLive { hosted }
            } else if let Some(hosted) = board
                .seshes_hosted_by(user_id)
                .into_iter()
                .find(|hosted| sesh.is_scheduled() && hosted.overlaps(sesh.start_at, sesh.end_at))
            {
                JoinState::HostingThen { hosted }
            } else if sesh.is_full() {
                JoinState::Full
            } else if sesh.seats_free_now() == 0 {
                JoinState::OpensAtCheckIn
            } else {
                JoinState::Open {
                    switching_from: board.seat_held_by(user_id).map(|(held, _)| held),
                }
            };
            // Maybe is offered only where a seat could be taken now, matching the board's rules.
            let maybe = match (sesh.maybe_of(user_id, now), join) {
                (Some(ends_at), _) => MaybeState::Said { ends_at },
                (None, JoinState::Open { .. } | JoinState::OpensAtCheckIn) => MaybeState::Available,
                (
                    None,
                    JoinState::Full
                    | JoinState::Removed
                    | JoinState::HostingLive { .. }
                    | JoinState::HostingThen { .. },
                ) => MaybeState::NotOffered,
            };
            Html(views::detail::render_detail_screen(&DetailView {
                ctx: PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                sesh,
                join,
                maybe,
            }))
            .into_response()
        })
        .await
}

async fn get_calendar(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let public_url = state.config().public_url.clone();
    let calendar = state.with_board(|board| {
        board.get_sesh(sesh_id).map(|sesh| {
            let audience = if sesh.host_id == session.user_id {
                CalendarAudience::Host
            } else {
                CalendarAudience::Guest
            };
            views::calendar::render_calendar(sesh, &public_url, now, audience)
        })
    })?;
    let Some(body) = calendar else {
        return Ok(Redirect::to("/").into_response());
    };
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "inline; filename=\"sesh.ics\""),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response())
}

async fn get_checkin_screen(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let user_id = session.user_id;
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    state
        .render(now, |board| {
            let route = match board.get_sesh(sesh_id) {
                None => Route::Ended,
                Some(sesh) if sesh.host_id != user_id => Route::To(format!("/sesh/{sesh_id}")),
                Some(sesh) if sesh.is_live() => Route::To(format!("/sesh/{sesh_id}/host")),
                Some(_) => Route::Show,
            };
            if let Some(response) = reroute(board, route, user_id, now) {
                return response;
            }
            let notices = board.take_notices(user_id);
            let Some(sesh) = board.get_sesh(sesh_id) else {
                return Redirect::to("/").into_response();
            };
            Html(views::checkin::render_checkin_screen(
                PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                sesh,
            ))
            .into_response()
        })
        .await
}

async fn get_host_screen(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let user_id = session.user_id;
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    let calendar = google_calendar::sync_state(&state, user_id);
    state
        .render(now, |board| {
            let route = match board.get_sesh(sesh_id) {
                None => Route::Ended,
                Some(sesh) if sesh.host_id != user_id => Route::To(format!("/sesh/{sesh_id}")),
                Some(_) => Route::Show,
            };
            if let Some(response) = reroute(board, route, user_id, now) {
                return response;
            }
            let notices = board.take_notices(user_id);
            let Some(sesh) = board.get_sesh(sesh_id) else {
                return Redirect::to("/").into_response();
            };
            let codes = sesh.current_arrival_codes(board.hmac_secret(), now);
            Html(views::host::render_host_screen(&HostView {
                ctx: PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref())
                    .with_calendar(calendar),
                sesh,
                codes: &codes,
            }))
            .into_response()
        })
        .await
}

async fn get_on_the_way_screen(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let user_id = session.user_id;
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    let calendar = google_calendar::sync_state(&state, user_id);
    state
        .render(now, |board| {
            let route = match board.get_sesh(sesh_id) {
                None => Route::Ended,
                Some(sesh) if sesh.host_id == user_id => Route::To(format!("/sesh/{sesh_id}/host")),
                Some(sesh) => match sesh.seats.iter().find(|s| s.user_id == user_id) {
                    None => Route::To(format!("/sesh/{sesh_id}")),
                    Some(seat) if seat.is_arrived() => {
                        Route::To(format!("/sesh/{sesh_id}/in-sesh"))
                    }
                    Some(_) => Route::Show,
                },
            };
            if let Some(response) = reroute(board, route, user_id, now) {
                return response;
            }
            let notices = board.take_notices(user_id);
            let Some(sesh) = board.get_sesh(sesh_id) else {
                return Redirect::to("/").into_response();
            };
            let Some(seat) = sesh.seats.iter().find(|s| s.user_id == user_id) else {
                return Redirect::to(&format!("/sesh/{sesh_id}")).into_response();
            };
            Html(views::on_way::render_on_the_way_screen(&OnTheWayView {
                ctx: PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref())
                    .with_calendar(calendar),
                sesh,
                seat,
            }))
            .into_response()
        })
        .await
}

async fn get_in_sesh_screen(
    State(state): State<AppState>,
    session: AuthSession,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let user_id = session.user_id;
    let now = Timestamp::now();
    let version = state.version();
    let theme = theme_of(&headers);
    state
        .render(now, |board| {
            let route = match board.get_sesh(sesh_id) {
                None => Route::Ended,
                Some(sesh) if sesh.host_id == user_id => Route::To(format!("/sesh/{sesh_id}/host")),
                Some(sesh) => match sesh.seats.iter().find(|s| s.user_id == user_id) {
                    None => Route::To(format!("/sesh/{sesh_id}")),
                    Some(seat) if seat.is_on_the_way() => {
                        Route::To(format!("/sesh/{sesh_id}/on-the-way"))
                    }
                    Some(_) => Route::Show,
                },
            };
            if let Some(response) = reroute(board, route, user_id, now) {
                return response;
            }
            let notices = board.take_notices(user_id);
            let Some(sesh) = board.get_sesh(sesh_id) else {
                return Redirect::to("/").into_response();
            };
            Html(views::in_sesh::render_in_sesh_screen(
                PageContext::new(now, version, &notices)
                    .with_theme(theme)
                    .with_avatar(session.picture.as_deref()),
                sesh,
            ))
            .into_response()
        })
        .await
}

async fn post_checkin_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<CheckInForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = match Place::try_new(&form.place) {
        Ok(place) => {
            state
                .act(now, |board| {
                    board
                        .check_in_sesh(sesh_id, session.user_id, place, now)
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    match outcome {
        Ok(()) => Ok(Redirect::to(&format!("/sesh/{sesh_id}/host")).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't check in",
            err,
            &format!("/sesh/{sesh_id}/checkin"),
        ),
    }
}

async fn post_join_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<JoinForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = match parse_eta(&form.eta) {
        Ok(eta) => {
            state
                .act(now, |board| {
                    board.join_sesh(
                        sesh_id,
                        session.user_id,
                        session.first_name.clone(),
                        eta,
                        now,
                    )
                })
                .await
        }
        Err(err) => Err(err),
    };
    match outcome {
        Ok(_) => Ok(Redirect::to(&format!("/sesh/{sesh_id}/on-the-way")).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't hold a seat",
            err,
            &format!("/sesh/{sesh_id}"),
        ),
    }
}

async fn post_say_maybe(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .say_maybe(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    let back = format!("/sesh/{sesh_id}");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't say maybe", err, &back),
    }
}

async fn post_withdraw_maybe(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .withdraw_maybe(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    let back = format!("/sesh/{sesh_id}");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't withdraw", err, &back),
    }
}

fn parse_eta(raw: &str) -> Result<EtaMinutes, AppError> {
    let minutes: u8 = raw
        .trim()
        .parse()
        .map_err(|_parse_err| AppError::Validation(String::from("pick 5, 10, or 15 minutes")))?;
    EtaMinutes::try_from_u8(minutes)
}

async fn post_confirm_code(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<ArriveCodeForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = match ArrivalCode::parse_input(&form.code) {
        Ok(code) => {
            state
                .act(now, |board| {
                    board
                        .confirm_arrival_by_code(sesh_id, session.user_id, code, now)
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    match outcome {
        Ok(()) => Ok(Redirect::to(&format!("/sesh/{sesh_id}/in-sesh")).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Code not accepted",
            err,
            &format!("/sesh/{sesh_id}/on-the-way"),
        ),
    }
}

async fn post_cant_find_host(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .report_cant_find_host(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    match outcome {
        Ok(()) => Ok(Redirect::to(&format!("/sesh/{sesh_id}/on-the-way")).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't reach the host",
            err,
            &format!("/sesh/{sesh_id}/on-the-way"),
        ),
    }
}

async fn post_leave_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .leave_sesh(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    // A seat that already expired or ended needs no explanation: the board is the next stop.
    match outcome {
        Err(AppError::Internal(msg)) => Err(AppError::Internal(msg)),
        Ok(()) | Err(_) => Ok(Redirect::to("/").into_response()),
    }
}

async fn post_confirm_present(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .confirm_host_present(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    match outcome {
        Ok(()) => Ok(Redirect::to(&format!("/sesh/{sesh_id}/host")).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't confirm",
            err,
            &format!("/sesh/{sesh_id}/host"),
        ),
    }
}

async fn post_host_mark_arrived(
    State(state): State<AppState>,
    session: AuthSession,
    Path((id, seat_raw)): Path<(u64, u64)>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let seat_id = SeatId::new(seat_raw);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .confirm_arrival_by_host(sesh_id, session.user_id, seat_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't mark arrived", err, &back),
    }
}

async fn post_host_remove_seat(
    State(state): State<AppState>,
    session: AuthSession,
    Path((id, seat_raw)): Path<(u64, u64)>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let seat_id = SeatId::new(seat_raw);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .remove_seat_holder(sesh_id, session.user_id, seat_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't remove them", err, &back),
    }
}

async fn post_schedule_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<ScheduleSeshForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let parsed = Timestamp::parse_ist_datetime_local(&form.start_at)
        .map(|s| s.round_to_minutes(5))
        .and_then(|start_at| {
            let end_at = start_at
                .next_ist_clock_time(&form.end_time)?
                .round_to_minutes(5);
            Ok((start_at, end_at))
        });
    let outcome = match parsed {
        Ok((start_at, end_at)) => {
            state
                .act(now, |board| {
                    board
                        .reschedule_sesh(sesh_id, session.user_id, start_at, end_at, now)
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't change the time",
            err,
            &back,
        ),
    }
}

async fn post_extend_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<ExtendForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let extra: Result<u64, AppError> = form.extra_mins.trim().parse().map_err(|_parse_err| {
        AppError::Validation(String::from("extension must be a number of minutes"))
    });
    let outcome = match extra {
        Ok(extra_mins) => {
            state
                .act(now, |board| {
                    board
                        .extend_sesh(sesh_id, session.user_id, extra_mins, now)
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't change the time",
            err,
            &back,
        ),
    }
}

async fn post_end_time(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<EndTimeForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    // A clock time means its next occurrence, so "1:00" late at night means 1 AM.
    let outcome = match now.next_ist_clock_time(&form.end) {
        Ok(end_at) => {
            state
                .act(now, |board| {
                    board
                        .set_end_time(sesh_id, session.user_id, end_at.round_to_minutes(5), now)
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(
            &state,
            &session,
            now,
            "Couldn't change the time",
            err,
            &back,
        ),
    }
}

/// Validated fields from the host's edit form.
type EditedSesh = (Description, Place, Option<FinderNote>);

fn parse_edit(form: &EditSeshForm) -> Result<EditedSesh, AppError> {
    Ok((
        Description::try_new(&form.description)?,
        Place::try_new(&form.place)?,
        FinderNote::parse_optional(Some(&form.finder_note))?,
    ))
}

async fn post_edit_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
    Form(form): Form<EditSeshForm>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = match parse_edit(&form) {
        Ok((description, place, finder_note)) => {
            state
                .act(now, |board| {
                    let end_at = board
                        .get_sesh(sesh_id)
                        .map(|sesh| sesh.end_at)
                        .ok_or_else(|| AppError::NotFound(String::from("this sesh has ended")))?;
                    board
                        .update_sesh(
                            sesh_id,
                            session.user_id,
                            description,
                            place,
                            finder_note,
                            end_at,
                            now,
                        )
                        .map(|mutation| ((), mutation))
                })
                .await
        }
        Err(err) => Err(err),
    };
    let back = format!("/sesh/{sesh_id}/host");
    match outcome {
        Ok(()) => Ok(Redirect::to(&back).into_response()),
        Err(err) => explain_failure(&state, &session, now, "Couldn't save changes", err, &back),
    }
}

async fn post_end_sesh(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<u64>,
) -> Result<Response, AppError> {
    let sesh_id = SeshId::new(id);
    let now = Timestamp::now();
    let outcome = state
        .act(now, |board| {
            board
                .end_sesh_early(sesh_id, session.user_id, now)
                .map(|mutation| ((), mutation))
        })
        .await;
    // Ending twice, or after it already ended, lands on the board just the same.
    match outcome {
        Err(AppError::Internal(msg)) => Err(AppError::Internal(msg)),
        Ok(()) | Err(_) => Ok(Redirect::to("/").into_response()),
    }
}

async fn post_end_all_activity(
    State(state): State<AppState>,
    session: AuthSession,
) -> Result<Response, AppError> {
    let now = Timestamp::now();
    state
        .act(now, |board| {
            Ok(((), board.end_all_user_activity(session.user_id, now)))
        })
        .await?;
    // Ending everything turns calendar sync off too, after one last sync marks the ended
    // seshes in the calendar.
    let calendar_cookies =
        google_calendar::turn_off(&state, session.user_id, google_calendar::LastSync::Run).await;
    Ok(signed_out(state.config().mode, calendar_cookies))
}
