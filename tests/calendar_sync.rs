//! Google Calendar sync against a local stand-in for Google's token, revoke, and Calendar
//! endpoints: connecting, what entries carry, how they follow the board, and switching off.

use std::time::Duration;

use axum::http::StatusCode;

use sesh::domain::Timestamp;

/// Shared test helpers; inside a test-only module so they may use `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use std::collections::{BTreeMap, HashMap};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use axum::Router;
    use axum::body::Body;
    use axum::extract::{Form, Path, State};
    use axum::http::{HeaderMap, Request, Response, StatusCode, header};
    use axum::response::IntoResponse as _;
    use axum::routing::{get, post};
    use serde_json::{Value, json};
    use tower::ServiceExt as _;

    use sesh::config::{GoogleConfig, RunMode};
    use sesh::domain::Timestamp;
    use sesh::http::AuthSession;
    use sesh::{AppConfig, AppState, build_router};

    /// The only scope Sesh may ask for.
    pub(crate) const SCOPE: &str = "https://www.googleapis.com/auth/calendar.app.created";

    /// What the stand-in Google holds and has been asked to do.
    #[derive(Default)]
    pub(crate) struct Fake {
        /// Calendars created, in order.
        pub(crate) calendars: Vec<Value>,
        /// Entries by calendar ID, then event ID. Deleted ones keep `"status": "cancelled"`.
        pub(crate) events: BTreeMap<String, BTreeMap<String, Value>>,
        /// Refresh tokens Sesh revoked.
        pub(crate) revoked: Vec<String>,
        /// How many times Sesh listed a calendar's entries.
        pub(crate) lists: u32,
        /// When set, the next listing waits this long before reading the entries, so a test
        /// can act while a sync is still reading the calendar.
        pub(crate) pause_next_list: Option<Duration>,
    }

    pub(crate) type Shared = Arc<Mutex<Fake>>;

    /// Starts the stand-in and returns its address and its shared state. Codes decide what
    /// Google "grants": `grant-ok` gives the calendar scope with a working refresh token,
    /// `grant-doomed` gives one Google later refuses, and `grant-no-calendar` leaves the
    /// calendar scope out.
    pub(crate) async fn fake_google() -> (String, Shared) {
        let shared: Shared = Arc::new(Mutex::new(Fake::default()));
        let app = Router::new()
            .route("/token", post(token))
            .route("/revoke", post(revoke))
            .route("/calendar/users/me/calendarList", get(calendar_list))
            .route("/calendar/calendars", post(create_calendar))
            .route(
                "/calendar/calendars/{cal}/events",
                get(list_events).post(insert_event),
            )
            .route(
                "/calendar/calendars/{cal}/events/{id}",
                get(get_event)
                    .put(update_event)
                    .patch(patch_event)
                    .delete(delete_event),
            )
            .with_state(Arc::clone(&shared));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("fake google serves");
        });
        (format!("http://{address}"), shared)
    }

    async fn token(Form(form): Form<HashMap<String, String>>) -> Response<Body> {
        let field = |name: &str| form.get(name).cloned().unwrap_or_default();
        if field("grant_type") == "refresh_token" {
            if field("refresh_token") == "refresh-ok" {
                return axum::Json(
                    json!({ "access_token": "access-refreshed", "expires_in": 3599_u32 }),
                )
                .into_response();
            }
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(json!({ "error": "invalid_grant" })),
            )
                .into_response();
        }
        let (refresh, scope) = match field("code").as_str() {
            "grant-ok" => ("refresh-ok", format!("{SCOPE} openid")),
            "grant-doomed" => ("refresh-doomed", format!("{SCOPE} openid")),
            _ => ("refresh-ok", String::from("openid email")),
        };
        axum::Json(json!({
            "access_token": "access-first",
            "refresh_token": refresh,
            "scope": scope,
            "expires_in": 3599_u32,
        }))
        .into_response()
    }

    async fn revoke(
        State(shared): State<Shared>,
        Form(form): Form<HashMap<String, String>>,
    ) -> StatusCode {
        let mut fake = shared.lock().expect("fake lock");
        fake.revoked
            .push(form.get("token").cloned().unwrap_or_default());
        drop(fake);
        StatusCode::OK
    }

    fn signed_in(headers: &HeaderMap) -> bool {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("Bearer access-"))
    }

    /// Google may not let an app with this scope list calendars, so the stand-in refuses.
    async fn calendar_list() -> StatusCode {
        StatusCode::FORBIDDEN
    }

    async fn create_calendar(
        State(shared): State<Shared>,
        headers: HeaderMap,
        axum::Json(body): axum::Json<Value>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let mut fake = shared.lock().expect("fake lock");
        let id = format!("cal-{}@group.calendar.google.com", fake.calendars.len());
        fake.calendars.push(body);
        drop(fake);
        axum::Json(json!({ "id": id })).into_response()
    }

    async fn list_events(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path(cal): Path<String>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let pause = {
            let mut fake = shared.lock().expect("fake lock");
            fake.lists = fake.lists.saturating_add(1);
            fake.pause_next_list.take()
        };
        if let Some(pause) = pause {
            tokio::time::sleep(pause).await;
        }
        let mut items: Vec<Value> = Vec::new();
        let stored = shared
            .lock()
            .expect("fake lock")
            .events
            .get(&cal)
            .cloned()
            .unwrap_or_default();
        for event in stored.into_values() {
            if field(&event, "status") != "cancelled" {
                items.push(event);
            }
        }
        axum::Json(json!({ "items": items })).into_response()
    }

    async fn insert_event(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path(cal): Path<String>,
        axum::Json(mut body): axum::Json<Value>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let id = field(&body, "id").as_str().unwrap_or_default().to_owned();
        let mut fake = shared.lock().expect("fake lock");
        let calendar = fake.events.entry(cal).or_default();
        if calendar.contains_key(&id) {
            return StatusCode::CONFLICT.into_response();
        }
        set_field(&mut body, "status", json!("confirmed"));
        calendar.insert(id, body.clone());
        drop(fake);
        axum::Json(body).into_response()
    }

    async fn get_event(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path((cal, id)): Path<(String, String)>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let fake = shared.lock().expect("fake lock");
        let found = fake
            .events
            .get(&cal)
            .and_then(|events| events.get(&id))
            .cloned();
        drop(fake);
        found.map_or_else(
            || StatusCode::NOT_FOUND.into_response(),
            |event| axum::Json(event).into_response(),
        )
    }

    async fn update_event(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path((cal, id)): Path<(String, String)>,
        axum::Json(body): axum::Json<Value>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let mut fake = shared.lock().expect("fake lock");
        let Some(event) = fake
            .events
            .get_mut(&cal)
            .and_then(|events| events.get_mut(&id))
        else {
            return StatusCode::NOT_FOUND.into_response();
        };
        *event = body.clone();
        drop(fake);
        axum::Json(body).into_response()
    }

    async fn patch_event(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path((cal, id)): Path<(String, String)>,
        axum::Json(body): axum::Json<Value>,
    ) -> Response<Body> {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let mut fake = shared.lock().expect("fake lock");
        let Some(event) = fake
            .events
            .get_mut(&cal)
            .and_then(|events| events.get_mut(&id))
        else {
            return StatusCode::NOT_FOUND.into_response();
        };
        set_field(event, "summary", field(&body, "summary").clone());
        let patched = event.clone();
        drop(fake);
        axum::Json(patched).into_response()
    }

    async fn delete_event(
        State(shared): State<Shared>,
        headers: HeaderMap,
        Path((cal, id)): Path<(String, String)>,
    ) -> StatusCode {
        if !signed_in(&headers) {
            return StatusCode::UNAUTHORIZED;
        }
        let mut fake = shared.lock().expect("fake lock");
        let Some(event) = fake
            .events
            .get_mut(&cal)
            .and_then(|events| events.get_mut(&id))
        else {
            return StatusCode::NOT_FOUND;
        };
        set_field(event, "status", json!("cancelled"));
        drop(fake);
        StatusCode::NO_CONTENT
    }

    static NULL: Value = Value::Null;

    /// One field of a JSON object, or null when it is missing.
    pub(crate) fn field<'a>(value: &'a Value, key: &str) -> &'a Value {
        value.get(key).unwrap_or(&NULL)
    }

    fn set_field(value: &mut Value, key: &str, new: Value) {
        if let Some(object) = value.as_object_mut() {
            object.insert(key.to_owned(), new);
        }
    }

    /// Puts an entry straight into a calendar, as if Sesh had written it before.
    pub(crate) fn seed_entry(shared: &Shared, calendar: &str, event: Value) {
        let id = field(&event, "id").as_str().unwrap_or_default().to_owned();
        let mut fake = shared.lock().expect("fake lock");
        fake.events
            .entry(calendar.to_owned())
            .or_default()
            .insert(id, event);
        drop(fake);
    }

    /// Every entry Google holds, deleted ones included, across all calendars.
    pub(crate) fn entries(shared: &Shared) -> Vec<Value> {
        let fake = shared.lock().expect("fake lock");
        let mut all: Vec<Value> = Vec::new();
        for calendar in fake.events.values() {
            all.extend(calendar.values().cloned());
        }
        drop(fake);
        all
    }

    /// The live (not deleted) entry whose title is exactly `title`.
    /// Waits until Sesh has listed the calendar `count` times in all, for at most two seconds.
    pub(crate) async fn wait_for_lists(shared: &Shared, count: u32) {
        for _ in 0..200_u32 {
            if shared.lock().expect("fake lock").lists >= count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub(crate) fn entry_titled(shared: &Shared, title: &str) -> Option<Value> {
        entries(shared)
            .into_iter()
            .find(|event| field(event, "summary") == title && field(event, "status") != "cancelled")
    }

    pub(crate) struct TestApp {
        pub(crate) router: Router,
        pub(crate) state: AppState,
        pub(crate) secret: [u8; 32],
    }

    /// A development app whose Google endpoints are the stand-in at `google`.
    pub(crate) fn test_app(google: &str) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.google = Some(
            GoogleConfig::new(
                "client-1.apps.googleusercontent.com",
                "test-client-secret",
                "http://localhost",
            )
            .with_endpoints(&format!("{google}/authorize"), &format!("{google}/token"))
            .with_calendar_endpoints(&format!("{google}/revoke"), &format!("{google}/calendar")),
        );
        let secret = config.hmac_secret;
        let state = AppState::new(config);
        TestApp {
            router: build_router(state.clone()),
            state,
            secret,
        }
    }

    impl TestApp {
        /// The `name=value` session cookie for a signed-in person.
        pub(crate) fn session(&self, email: &str, name: &str) -> String {
            let header = AuthSession::from_iitgn_signin(email, name, &self.secret)
                .expect("test accounts are valid")
                .to_set_cookie_header(&self.secret, Timestamp::now(), RunMode::Development);
            header.split(';').next().unwrap_or_default().to_owned()
        }

        pub(crate) async fn send(
            &self,
            method: &str,
            uri: &str,
            cookie: &str,
            body: &str,
        ) -> Response<Body> {
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body.to_owned()))
                .expect("request builds");
            self.router
                .clone()
                .oneshot(request)
                .await
                .expect("router responds")
        }

        pub(crate) async fn post(&self, uri: &str, cookie: &str, body: &str) -> Response<Body> {
            self.send("POST", uri, cookie, body).await
        }

        pub(crate) async fn get(&self, uri: &str, cookie: &str) -> Response<Body> {
            self.send("GET", uri, cookie, "").await
        }

        /// Waits for background syncs to land, so their effects can be checked.
        pub(crate) async fn settle(&self) {
            self.state.wait_for_background(Duration::from_secs(5)).await;
        }

        /// Turns sync on for the account behind `session` with the given Google code.
        pub(crate) async fn connect(&self, session: &str, code: &str) {
            let started = self.get("/auth/google/calendar?next=%2Fyou", session).await;
            let flow = set_cookie(&started, "sesh_google");
            let state = query_param(&location(&started), "state");
            drop(
                self.get(
                    &format!("/auth/google/callback?code={code}&state={state}"),
                    &format!("{session}; {flow}"),
                )
                .await,
            );
            self.settle().await;
        }

        /// Posts an upcoming sesh starting `mins` from now for one hour; returns its path.
        pub(crate) async fn post_upcoming(
            &self,
            host: &str,
            description: &str,
            mins: u64,
        ) -> String {
            let start = Timestamp::now().plus_mins(mins).format_ist_datetime_local();
            let body = format!(
                "description={description}&place=Library&finder_note=blue+shirt&start_mode=later&start_at={start}&until=60&seats=3"
            );
            let response = self.post("/post", host, &body).await;
            self.settle().await;
            location(&response).trim_end_matches("/host").to_owned()
        }
    }

    pub(crate) fn location(response: &Response<Body>) -> String {
        response
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    }

    /// The whole `Set-Cookie` header a response sends for `name`, attributes included.
    pub(crate) fn set_cookie_header(response: &Response<Body>, name: &str) -> String {
        response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&format!("{name}=")))
            .unwrap_or_default()
            .to_owned()
    }

    /// The `name=value` part of the cookie a response sets, ready to send back.
    pub(crate) fn set_cookie(response: &Response<Body>, name: &str) -> String {
        set_cookie_header(response, name)
            .split(';')
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    /// Reads one query parameter from a URL, still percent-encoded.
    pub(crate) fn query_param(url: &str, name: &str) -> String {
        url.split(['?', '&'])
            .find_map(|part| part.strip_prefix(&format!("{name}=")))
            .unwrap_or_default()
            .to_owned()
    }

    pub(crate) async fn body_text(response: Response<Body>) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), 0x0010_0000)
            .await
            .expect("body reads");
        String::from_utf8(bytes.to_vec()).expect("body is utf-8")
    }
}

#[tokio::test]
async fn turning_sync_on_creates_the_sesh_calendar_and_keeps_the_link_on_the_server() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let me = app.session("asha@iitgn.ac.in", "Asha");

    // Act
    let started = app.get("/auth/google/calendar?next=%2Fyou", &me).await;
    let flow = support::set_cookie(&started, "sesh_google");
    let authorize = support::location(&started);
    let state = support::query_param(&authorize, "state");
    let back = app
        .get(
            &format!("/auth/google/callback?code=grant-ok&state={state}"),
            &format!("{me}; {flow}"),
        )
        .await;
    app.settle().await;
    let device_cookie = support::set_cookie_header(&back, "sesh_gcal");
    let you = support::body_text(app.get("/you", &me).await).await;

    // Assert
    assert!(
        authorize.starts_with(&format!("{google}/authorize?")),
        "turning sync on starts at Google's consent screen"
    );
    assert_eq!(
        support::query_param(&authorize, "scope"),
        "https%3A//www.googleapis.com/auth/calendar.app.created",
        "Sesh asks only for calendars it creates"
    );
    assert!(
        authorize.contains("access_type=offline") && authorize.contains("prompt=consent"),
        "Google returns a refresh token so Sesh can keep syncing"
    );
    assert!(
        !authorize.contains("include_granted_scopes"),
        "the stored token reaches only the calendar, never the sign-in scopes that read a person's name or email"
    );
    assert_eq!(
        support::location(&back),
        "/you",
        "the person lands where they started"
    );
    assert!(
        !device_cookie.contains("refresh-ok")
            && (device_cookie.is_empty() || device_cookie.contains("Max-Age=0")),
        "the link stays on the server: the device never receives the token"
    );
    let calendars = fake.lock().expect("fake lock").calendars.clone();
    assert_eq!(calendars.len(), 1, "one calendar is created");
    let calendar = calendars.first().cloned().unwrap_or_default();
    assert!(
        support::field(&calendar, "summary") == "Sesh"
            && support::field(&calendar, "timeZone") == "Asia/Kolkata",
        "the calendar is called Sesh and keeps India time"
    );
    assert!(
        you.contains(r#"aria-checked="true""#) && you.contains("Google Calendar is on"),
        "the You tab shows the switch on and confirms it, with no link on the device"
    );
}

#[tokio::test]
async fn entries_carry_the_reminder_and_name_no_one() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let host = app.session("kabir@iitgn.ac.in", "Kabir");
    let guest = app.session("zoya@iitgn.ac.in", "Zoya");
    app.connect(&host, "grant-ok").await;
    app.connect(&guest, "grant-ok").await;

    // Act
    let sesh = app.post_upcoming(&host, "Laser+cutter+basics", 120).await;
    drop(app.post(&format!("{sesh}/join"), &guest, "eta=5").await);
    app.settle().await;
    let hosted = support::entry_titled(&fake, "Hosting: Laser cutter basics");
    let joined = support::entry_titled(&fake, "Laser cutter basics");

    // Assert
    let hosted = hosted.expect("the host's sesh is in their calendar");
    let joined = joined.expect("the guest's seat is in their calendar");
    let description = |entry: &serde_json::Value| {
        support::field(entry, "description")
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    for entry in [&hosted, &joined] {
        let text = entry.to_string();
        assert_eq!(
            support::field(entry, "location"),
            "Library",
            "the entry says where"
        );
        assert_eq!(
            support::field(entry, "reminders"),
            &serde_json::json!({ "useDefault": false, "overrides": [{ "method": "popup", "minutes": 10_u8 }] }),
            "every entry reminds 10 minutes before"
        );
        assert!(
            description(entry).contains(&format!("http://localhost{sesh}")),
            "the entry links back to the sesh"
        );
        assert!(
            !text.contains("Kabir") && !text.contains("Zoya") && !text.contains("blue shirt"),
            "no entry names anyone or says how to find the host"
        );
    }
    assert!(
        description(&hosted).contains("hosting") && description(&joined).contains("seat"),
        "each entry says the person's role"
    );
}

#[tokio::test]
async fn leaving_removes_the_entry_and_a_cancelled_sesh_is_marked() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let host = app.session("kabir@iitgn.ac.in", "Kabir");
    let guest = app.session("zoya@iitgn.ac.in", "Zoya");
    app.connect(&guest, "grant-ok").await;
    let mine = guest.clone();
    let first = app.post_upcoming(&host, "Chess+openings", 120).await;
    let second = app.post_upcoming(&host, "Ukulele+chords", 300).await;
    let started = Timestamp::now().minus_secs(600).as_secs();
    let past_entry = serde_json::json!({
        "id": "past-entry",
        "summary": "Earlier sesh",
        "status": "confirmed",
        "extendedProperties": { "private": {
            "seshId": "999",
            "start": started.to_string(),
            "end": started.saturating_add(3_600).to_string(),
        } },
    });
    support::seed_entry(&fake, "cal-0@group.calendar.google.com", past_entry);

    // Act
    drop(app.post(&format!("{first}/join"), &mine, "eta=5").await);
    app.settle().await;
    let while_held = support::entry_titled(&fake, "Chess openings");
    drop(app.post(&format!("{first}/leave"), &mine, "").await);
    app.settle().await;
    let after_leaving = support::entry_titled(&fake, "Chess openings");
    drop(app.post(&format!("{second}/join"), &mine, "eta=5").await);
    app.settle().await;
    drop(app.post(&format!("{second}/end"), &host, "").await);
    drop(app.get("/", &mine).await);
    app.settle().await;

    // Assert
    assert!(
        while_held.is_some(),
        "a reserved seat appears in the calendar"
    );
    assert!(
        after_leaving.is_none(),
        "giving up the seat removes its future entry"
    );
    assert!(
        support::entry_titled(&fake, "Cancelled: Ukulele chords").is_some(),
        "a sesh cancelled by its host keeps its entry, marked cancelled, after the next page load"
    );
    assert!(
        support::entry_titled(&fake, "Earlier sesh").is_some(),
        "an entry that has started is never changed"
    );
}

#[tokio::test]
async fn turning_off_withdraws_access_on_every_device_and_signing_out_leaves_sync_on() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let phone = app.session("asha@iitgn.ac.in", "Asha");
    let laptop = app.session("asha@iitgn.ac.in", "Asha");
    let switch_on = |page: &str| page.contains(r#"aria-checked="true""#);
    app.connect(&phone, "grant-ok").await;

    // Act
    let signed_out = app.post("/signout", &laptop, "").await;
    app.settle().await;
    let after_sign_out = support::body_text(app.get("/you", &phone).await).await;
    let revoked_by_sign_out = fake.lock().expect("fake lock").revoked.len();
    drop(app.post("/you/calendar/off", &laptop, "next=%2Fyou").await);
    app.settle().await;
    let after_off = support::body_text(app.get("/you", &phone).await).await;
    app.connect(&phone, "grant-ok").await;
    drop(app.post("/you/end-all", &laptop, "").await);
    app.settle().await;
    let after_end_all = support::body_text(app.get("/you", &phone).await).await;

    // Assert
    assert_eq!(
        support::location(&signed_out),
        "/signin",
        "the laptop signs out"
    );
    assert!(
        switch_on(&after_sign_out) && revoked_by_sign_out == 0,
        "signing out of one device leaves sync on for the account"
    );
    assert!(
        !switch_on(&after_off) && after_off.contains("off on all your devices"),
        "turning sync off on the laptop turns it off on the phone too"
    );
    assert!(
        !switch_on(&after_end_all),
        "ending all activity turns sync off as well"
    );
    let google_state = fake.lock().expect("fake lock");
    let revoked = google_state.revoked.clone();
    let calendars = google_state.calendars.len();
    drop(google_state);
    assert_eq!(
        revoked,
        vec![String::from("refresh-ok"), String::from("refresh-ok")],
        "turning off and ending all activity each withdraw Google's grant"
    );
    assert_eq!(
        calendars, 2,
        "each Sesh calendar stays in the account; nothing deletes it"
    );
}

#[tokio::test]
async fn a_sync_planned_before_a_post_never_cancels_the_new_entry() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let phone = app.session("asha@iitgn.ac.in", "Asha");
    let laptop = app.session("asha@iitgn.ac.in", "Asha");
    app.connect(&phone, "grant-ok").await;
    let lists_so_far = fake.lock().expect("fake lock").lists;
    fake.lock().expect("fake lock").pause_next_list = Some(Duration::from_millis(400));

    // Act: a page load starts a sync that is still reading the calendar when the post lands.
    drop(app.get("/you", &laptop).await);
    support::wait_for_lists(&fake, lists_so_far.saturating_add(1)).await;
    app.post_upcoming(&laptop, "Pottery+wheel+basics", 120)
        .await;

    // Assert
    assert!(
        support::entry_titled(&fake, "Hosting: Pottery wheel basics").is_some(),
        "a sync planned before the post never marks the new sesh cancelled"
    );
}

#[tokio::test]
async fn sync_follows_the_account_to_every_device() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let phone = app.session("asha@iitgn.ac.in", "Asha");
    let laptop = app.session("asha@iitgn.ac.in", "Asha");
    app.connect(&phone, "grant-ok").await;

    // Act
    let laptop_you = support::body_text(app.get("/you", &laptop).await).await;
    app.post_upcoming(&laptop, "Pottery+wheel+basics", 120)
        .await;

    // Assert
    assert!(
        laptop_you.contains(r#"aria-checked="true""#),
        "a device that never turned sync on shows it on for the account"
    );
    assert!(
        support::entry_titled(&fake, "Hosting: Pottery wheel basics").is_some(),
        "a sesh posted on the laptop reaches the calendar the phone connected"
    );
    assert_eq!(
        fake.lock().expect("fake lock").calendars.len(),
        1,
        "every device uses the one Sesh calendar"
    );
}

#[tokio::test]
async fn page_loads_sync_at_most_every_two_minutes() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let me = app.session("asha@iitgn.ac.in", "Asha");
    app.connect(&me, "grant-ok").await;
    let lists = || fake.lock().expect("fake lock").lists;
    let just_now = format!("sesh_gcal_sync={}", Timestamp::now().as_secs());
    let long_ago = format!(
        "sesh_gcal_sync={}",
        Timestamp::now().minus_secs(121).as_secs()
    );

    // Act
    let before = lists();
    let fresh = app.get("/", &format!("{me}; {just_now}")).await;
    app.settle().await;
    let after_fresh = lists();
    let stale = app.get("/", &format!("{me}; {long_ago}")).await;
    app.settle().await;
    let after_stale = lists();

    // Assert
    assert_eq!(
        after_fresh, before,
        "a page within two minutes of a sync does not sync again"
    );
    assert!(
        support::set_cookie(&fresh, "sesh_gcal_sync").is_empty(),
        "and leaves the last sync time alone"
    );
    assert_eq!(
        after_stale,
        before.saturating_add(1),
        "a page after two minutes syncs once"
    );
    assert!(
        !support::set_cookie(&stale, "sesh_gcal_sync").is_empty(),
        "and records the new sync time on the device"
    );
}

#[tokio::test]
async fn a_link_google_rejects_is_deleted_and_the_next_page_says_why() {
    // Arrange
    let (google, _fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let phone = app.session("asha@iitgn.ac.in", "Asha");
    let laptop = app.session("asha@iitgn.ac.in", "Asha");
    app.connect(&phone, "grant-doomed").await;

    // Act
    drop(app.get("/you", &phone).await);
    app.settle().await;
    let next = support::body_text(app.get("/you", &laptop).await).await;
    let later = support::body_text(app.get("/you", &phone).await).await;

    // Assert
    assert!(
        next.contains("Google Calendar stopped syncing"),
        "once Google refuses the link, the person's next page says why, on any device"
    );
    assert!(
        !next.contains(r#"aria-checked="true""#) && !later.contains(r#"aria-checked="true""#),
        "and the link is gone, so sync shows off everywhere"
    );
}

#[tokio::test]
async fn declining_calendar_access_keeps_sync_off_and_says_why() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let me = app.session("asha@iitgn.ac.in", "Asha");

    // Act
    app.connect(&me, "grant-no-calendar").await;
    let you = support::body_text(app.get("/you", &me).await).await;

    // Assert
    assert!(
        you.contains(r#"aria-checked="false""#),
        "no link is kept without calendar access"
    );
    assert!(
        fake.lock().expect("fake lock").calendars.is_empty(),
        "no calendar is created"
    );
    assert!(
        you.contains("allow calendar access"),
        "the person is told what happened"
    );
}

#[tokio::test]
async fn calendar_controls_offer_every_calendar_and_show_when_sync_is_on() {
    // Arrange
    let (google, _fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let host = app.session("kabir@iitgn.ac.in", "Kabir");
    let sesh = app.post_upcoming(&host, "Board+games", 120).await;
    let host_screen = format!("{sesh}/host");

    // Act
    let off = support::body_text(app.get(&host_screen, &host).await).await;
    app.connect(&host, "grant-ok").await;
    let on_response = app.get(&host_screen, &host).await;
    let status = on_response.status();
    let on = support::body_text(on_response).await;

    // Assert
    assert!(
        off.contains("data-calendar-ics") && off.contains("Keep every sesh in Google Calendar"),
        "without sync the host can add the sesh by hand or turn sync on"
    );
    assert!(
        off.contains("Google Calendar")
            && off.contains("Outlook")
            && off.contains("Calendar file")
            && off.contains("Google and Outlook use your usual reminder"),
        "the picker offers every calendar and says which choices set the reminder"
    );
    assert_eq!(status, StatusCode::OK, "the host screen opens");
    assert!(
        on.contains("In your Google Calendar")
            && !on.contains("Keep every sesh in Google Calendar"),
        "with sync on the screen says the sesh is already in Google Calendar"
    );
}

#[tokio::test]
async fn a_post_that_changes_nothing_starts_no_sync() {
    // Arrange
    let (google, fake) = support::fake_google().await;
    let app = support::test_app(&google);
    let me = app.session("asha@iitgn.ac.in", "Asha");
    app.connect(&me, "grant-ok").await;
    let lists = || fake.lock().expect("fake lock").lists;
    let before = lists();

    // Act
    for _ in 0_u8..5 {
        drop(app.post("/sesh/999999/leave", &me, "").await);
    }
    app.settle().await;
    let after_refused = lists();
    app.post_upcoming(&me, "Pottery+wheel+basics", 120).await;
    let after_posting = lists();

    // Assert
    assert_eq!(
        after_refused, before,
        "refused actions change nothing, so they start no call to Google"
    );
    assert_eq!(
        after_posting,
        before.saturating_add(1),
        "an action that changes the board still syncs once"
    );
}
