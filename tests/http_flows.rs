//! End-to-end HTTP tests across Sesh screens, privacy boundaries, and failure paths.

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};

use sesh::config::RunMode;
use sesh::domain::{SeatCapacity, SeatId, Sesh, SeshId, Timestamp};
use sesh::http::AuthSession;

/// Shared test helpers; inside a test-only module so they may use `expect`.
#[cfg(test)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "rustc's unreachable_pub requires pub(crate) in a test crate, which this nursery lint rejects"
)]
mod support {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, Response, StatusCode, header};
    use axum::response::IntoResponse as _;
    use tower::ServiceExt as _;

    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use sesh::config::{GoogleConfig, RunMode};
    use sesh::domain::{SeshId, Timestamp};
    use sesh::http::AuthSession;
    use sesh::{AppConfig, AppState, build_router};

    /// The OAuth client the fake Google issues tokens for.
    pub(crate) const CLIENT_ID: &str = "client-1.apps.googleusercontent.com";

    pub(crate) struct TestApp {
        pub(crate) router: Router,
        pub(crate) state: AppState,
        pub(crate) secret: [u8; 32],
    }

    pub(crate) fn test_app(mode: RunMode) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.mode = mode;
        app_from(config)
    }

    /// A development app whose Google sign-in talks to the stand-in at `google`.
    pub(crate) fn test_app_with_google(google: &str) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.google = Some(
            GoogleConfig::new(CLIENT_ID, "test-client-secret", "http://localhost")
                .with_endpoints(&format!("{google}/authorize"), &format!("{google}/token")),
        );
        app_from(config)
    }

    /// An app in `mode` with the preview setting on.
    pub(crate) fn test_app_with_preview(mode: RunMode) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.mode = mode;
        config.preview = true;
        app_from(config)
    }

    /// A development app that passes feedback on to `url`.
    pub(crate) fn test_app_with_feedback(url: &str) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.feedback_url = Some(url.to_owned());
        app_from(config)
    }

    /// A development app that passes feedback on to `url` with a shared `secret`.
    pub(crate) fn test_app_with_feedback_secret(url: &str, secret: &str) -> TestApp {
        let mut config = AppConfig::for_testing();
        config.feedback_url = Some(url.to_owned());
        config.feedback_secret = Some(secret.to_owned());
        app_from(config)
    }

    fn app_from(config: AppConfig) -> TestApp {
        let secret = config.hmac_secret;
        let state = AppState::new(config);
        TestApp {
            router: build_router(state.clone()),
            state,
            secret,
        }
    }

    impl TestApp {
        pub(crate) fn cookie(&self, email: &str, name: &str) -> String {
            AuthSession::from_iitgn_signin(email, name, &self.secret)
                .expect("test accounts are valid")
                .to_set_cookie_header(&self.secret, Timestamp::now(), RunMode::Development)
        }

        pub(crate) async fn post(
            &self,
            uri: &str,
            cookie: Option<&str>,
            body: &str,
        ) -> Response<Body> {
            self.post_with(uri, cookie, body, &[]).await
        }

        /// Posts a form with extra request headers, such as the ones browsers add.
        pub(crate) async fn post_with(
            &self,
            uri: &str,
            cookie: Option<&str>,
            body: &str,
            headers: &[(&str, &str)],
        ) -> Response<Body> {
            let mut builder = Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            if let Some(value) = cookie {
                builder = builder.header(header::COOKIE, value);
            }
            for &(name, value) in headers {
                builder = builder.header(name, value);
            }
            let request = builder
                .body(Body::from(body.to_owned()))
                .expect("request builds");
            self.router
                .clone()
                .oneshot(request)
                .await
                .expect("router responds")
        }

        pub(crate) async fn get(&self, uri: &str, cookie: Option<&str>) -> Response<Body> {
            let mut builder = Request::builder().method("GET").uri(uri);
            if let Some(value) = cookie {
                builder = builder.header(header::COOKIE, value);
            }
            let request = builder.body(Body::empty()).expect("request builds");
            self.router
                .clone()
                .oneshot(request)
                .await
                .expect("router responds")
        }

        /// Posts a live sesh ending about two hours later and returns its id.
        pub(crate) async fn post_live_sesh(
            &self,
            cookie: &str,
            description: &str,
            seats: u8,
        ) -> SeshId {
            let body = format!(
                "description={description}&place=AB+7%2F103&finder_note=back+row+blue+shirt&start_mode=now&until=120&seats={seats}"
            );
            self.post_sesh(cookie, &body).await
        }

        /// Posts the form `body` and returns the new sesh's id.
        pub(crate) async fn post_sesh(&self, cookie: &str, body: &str) -> SeshId {
            let response = self.post("/post", Some(cookie), body).await;
            assert_eq!(
                response.status(),
                StatusCode::SEE_OTHER,
                "posting a valid sesh redirects to the host view"
            );
            let id: u64 = location(&response)
                .trim_start_matches("/sesh/")
                .trim_end_matches("/host")
                .parse()
                .expect("redirect names the new sesh");
            SeshId::new(id)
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

    /// The `name=value` part of the cookie a response sets, ready to send back.
    pub(crate) fn set_cookie(response: &Response<Body>, name: &str) -> String {
        response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&format!("{name}=")))
            .and_then(|value| value.split(';').next())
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

    /// Percent-encodes everything but unreserved characters.
    pub(crate) fn encode(value: &str) -> String {
        use std::fmt::Write as _;

        let mut out = String::new();
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                out.push(char::from(byte));
            } else {
                let _ = write!(out, "%{byte:02X}");
            }
        }
        out
    }

    /// Starts a stand-in for Google's token endpoint and returns its base URL. The code
    /// it is given reads `<email>|<nonce>`, so each test decides what Google "says".
    pub(crate) async fn fake_google() -> String {
        let app = Router::new().route("/token", axum::routing::post(fake_token));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("fake google serves");
        });
        format!("http://{address}")
    }

    async fn fake_token(
        axum::Form(form): axum::Form<HashMap<String, String>>,
    ) -> axum::Json<serde_json::Value> {
        let code = form.get("code").cloned().unwrap_or_default();
        let (email, nonce) = code.split_once('|').unwrap_or_default();
        let domain = email.split_once('@').map_or_default(|(_, domain)| domain);
        let claims = serde_json::json!({
            "iss": "https://accounts.google.com",
            "aud": CLIENT_ID,
            "sub": format!("google-{email}"),
            "exp": Timestamp::now().plus_secs(600).as_secs(),
            "email": email,
            "email_verified": true,
            "hd": domain,
            "given_name": "Asha",
            "nonce": nonce,
        });
        let token = format!(
            "{}.{}.signature",
            encode_base64_url(br#"{"alg":"RS256"}"#),
            encode_base64_url(claims.to_string().as_bytes())
        );
        axum::Json(serde_json::json!({ "id_token": token }))
    }

    fn encode_base64_url(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        let mut buffer = 0_u32;
        let mut bits = 0_u32;
        for &byte in bytes {
            buffer = (buffer << 8_u32) | u32::from(byte);
            bits = bits.saturating_add(8);
            while bits >= 6 {
                bits = bits.saturating_sub(6);
                let index = usize::try_from((buffer >> bits) & 0x3f).expect("six bits fit");
                out.push(char::from(*ALPHABET.get(index).expect("index below 64")));
            }
        }
        if bits > 0 {
            let index = usize::try_from((buffer << 6_u32.saturating_sub(bits)) & 0x3f)
                .expect("six bits fit");
            out.push(char::from(*ALPHABET.get(index).expect("index below 64")));
        }
        out
    }

    /// Notes the stand-in sheet received, in order.
    pub(crate) type Received = Arc<Mutex<Vec<String>>>;

    /// Starts a stand-in for the team's feedback sheet and returns its address and what it
    /// receives. When `accepting`, it answers a post the way an Apps Script web app does,
    /// with a redirect to the script's output; otherwise it fails with a server error.
    pub(crate) async fn fake_sheet(accepting: bool) -> (String, Received) {
        let received: Received = Arc::new(Mutex::new(Vec::new()));
        let sheet = Sheet {
            received: Arc::clone(&received),
            accepting,
        };
        let app = Router::new()
            .route("/exec", axum::routing::post(sheet_post))
            .route("/echo", axum::routing::get(sheet_echo))
            .with_state(sheet);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port is free");
        let address = listener.local_addr().expect("the listener has an address");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("fake sheet serves");
        });
        (format!("http://{address}/exec"), received)
    }

    #[derive(Clone)]
    struct Sheet {
        received: Received,
        accepting: bool,
    }

    async fn sheet_post(
        axum::extract::State(sheet): axum::extract::State<Sheet>,
        body: String,
    ) -> axum::response::Response {
        sheet.received.lock().expect("sheet lock").push(body);
        if sheet.accepting {
            axum::response::Redirect::to("/echo").into_response()
        } else {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }

    async fn sheet_echo() -> &'static str {
        "ok"
    }

    pub(crate) async fn body_text(response: Response<Body>) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), 0x0010_0000)
            .await
            .expect("body reads");
        String::from_utf8(bytes.to_vec()).expect("body is utf-8")
    }
}

#[tokio::test]
async fn dev_sign_in_rejects_other_domains_and_never_stores_the_email() {
    // Arrange
    let app = support::test_app(RunMode::Development);

    // Act
    let rejected = app
        .post(
            "/auth/dev",
            None,
            "email=stranger%40gmail.com&first_name=Alice",
        )
        .await;
    let accepted = app
        .post(
            "/auth/dev",
            None,
            "email=devansh.l%40iitgn.ac.in&first_name=Devansh",
        )
        .await;

    // Assert
    assert_eq!(
        rejected.status(),
        StatusCode::FORBIDDEN,
        "non-IITGN accounts are refused"
    );
    assert!(
        support::body_text(rejected).await.contains("@iitgn.ac.in"),
        "the refusal says which accounts are allowed"
    );
    assert_eq!(
        accepted.status(),
        StatusCode::SEE_OTHER,
        "an IITGN account signs in"
    );
    let cookie = accepted
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("a session cookie is set");
    assert!(
        !cookie.contains("devansh.l") && !cookie.contains("iitgn.ac.in"),
        "the session cookie never contains the email address"
    );
}

#[tokio::test]
async fn dev_sign_in_does_not_exist_in_production() {
    // Arrange
    let app = support::test_app(RunMode::Production);

    // Act
    let attempt = app
        .post(
            "/auth/dev",
            None,
            "email=anyone%40iitgn.ac.in&first_name=Mallory",
        )
        .await;
    let signin_page = support::body_text(app.get("/signin", None).await).await;

    // Assert
    assert_eq!(
        attempt.status(),
        StatusCode::NOT_FOUND,
        "nobody can sign in as anyone by typing an email in production"
    );
    assert!(
        attempt.headers().get(header::SET_COOKIE).is_none(),
        "no session is issued"
    );
    assert!(
        !signin_page.contains("name=\"email\""),
        "the production sign-in screen has no email form"
    );
}

#[tokio::test]
async fn preview_signs_each_new_visitor_in_as_a_different_guest_except_in_production() {
    // Arrange
    let preview = support::test_app_with_preview(RunMode::Development);
    let production = support::test_app_with_preview(RunMode::Production);
    let session_of = |cookie: &str| {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(cookie).expect("a cookie is a valid header value"),
        );
        AuthSession::from_headers(&headers, &preview.secret, Timestamp::now())
    };

    // Act
    let first = preview.get("/signin?next=%2Fyou", None).await;
    let second = preview.get("/signin", None).await;
    let first_cookie = support::set_cookie(&first, "sesh_session");
    let second_cookie = support::set_cookie(&second, "sesh_session");
    let first_status = first.status();
    let first_page = support::body_text(first).await;
    let returning = preview
        .get("/signin?next=%2Fyou", Some(&first_cookie))
        .await;
    let seen_explainer = preview
        .get("/signin?next=%2Fyou", Some("sesh_welcomed=1"))
        .await;
    let you_tab = support::body_text(preview.get("/you", Some(&first_cookie)).await).await;
    let production_visit = production.get("/signin", None).await;

    // Assert
    assert_eq!(
        first_status,
        StatusCode::OK,
        "a new visitor gets the explainer in the first response, so a client that keeps no cookies is never bounced between sign-in and the explainer"
    );
    assert!(
        first_page.contains("How Sesh works") && first_page.contains(r#"href="/you""#),
        "the explainer comes instead of a sign-in screen, then goes where the visitor was headed"
    );
    assert!(
        first_page.contains(r#"<meta property="og:title" content="Sesh">"#),
        "a chat app building a link preview reads Sesh's own card"
    );
    let first_guest = session_of(&first_cookie).expect("the first visitor is signed in");
    let second_guest = session_of(&second_cookie).expect("the second visitor is signed in");
    assert_ne!(
        first_guest.user_id, second_guest.user_id,
        "every new visitor is a different person, so nobody inherits another guest's seats"
    );
    assert!(
        !first_guest.first_name.as_str().is_empty(),
        "a guest has a first name to show the people they meet"
    );
    assert_eq!(
        support::location(&returning),
        "/you",
        "a returning guest goes straight on"
    );
    assert!(
        returning.headers().get(header::SET_COOKIE).is_none(),
        "a returning guest stays the same person"
    );
    assert_eq!(
        support::location(&seen_explainer),
        "/you",
        "a new guest who has seen the explainer on this device goes straight on"
    );
    assert!(
        !support::set_cookie(&seen_explainer, "sesh_session").is_empty(),
        "a new guest who has seen the explainer is still signed in on the way"
    );
    assert!(
        you_tab.contains("A guest in this preview") && !you_tab.contains("Google account"),
        "the You tab says the person is a guest, not signed in with an account"
    );
    assert_eq!(
        production_visit.status(),
        StatusCode::OK,
        "production shows its sign-in screen whatever the setting says"
    );
    assert!(
        production_visit.headers().get(header::SET_COOKIE).is_none(),
        "production never signs in someone without an account"
    );
}

#[tokio::test]
async fn sessions_are_secure_in_production_and_expire_after_a_week() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let session = AuthSession::from_iitgn_signin("host@iitgn.ac.in", "Kabir", &app.secret)
        .expect("valid account");
    let eight_days_ago = Timestamp::now().minus_secs(691_200);

    // Act
    let production_cookie =
        session.to_set_cookie_header(&app.secret, Timestamp::now(), RunMode::Production);
    let stale_cookie =
        session.to_set_cookie_header(&app.secret, eight_days_ago, RunMode::Development);
    let stale_visit = app.get("/", Some(&stale_cookie)).await;

    // Assert
    assert!(
        production_cookie.contains("Secure") && production_cookie.contains("HttpOnly"),
        "production cookies are HTTPS-only and hidden from scripts"
    );
    assert_eq!(
        support::location(&stale_visit),
        "/signin",
        "the server rejects a session older than 7 days even if the browser kept it"
    );
}

#[tokio::test]
async fn shared_link_opens_the_sesh_right_after_sign_in() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let sesh_id = app.post_live_sesh(&host, "Compiler+study", 3).await;
    let link = format!("/sesh/{sesh_id}");

    // Act
    let signed_out = app.get(&link, None).await;
    let first_sign_in = app
        .post(
            "/auth/dev",
            None,
            &format!("email=friend%40iitgn.ac.in&first_name=Zoya&next={link}"),
        )
        .await;
    let returning = app
        .post(
            "/auth/dev",
            Some("sesh_welcomed=1"),
            &format!("email=friend%40iitgn.ac.in&first_name=Zoya&next={link}"),
        )
        .await;
    let off_site = app
        .post(
            "/auth/dev",
            Some("sesh_welcomed=1"),
            "email=friend%40iitgn.ac.in&first_name=Zoya&next=https%3A%2F%2Fevil.example",
        )
        .await;

    // Assert
    assert_eq!(
        support::location(&signed_out),
        format!("/signin?next={link}"),
        "a signed-out visitor goes to sign in, not to a dead end"
    );
    assert_eq!(
        support::location(&first_sign_in),
        format!("/welcome?next={link}"),
        "first sign-in shows how Sesh works, then continues to the link"
    );
    assert_eq!(
        support::location(&returning),
        link,
        "returning people go straight there"
    );
    assert_eq!(
        support::location(&off_site),
        "/",
        "sign-in never redirects to another website"
    );
}

#[tokio::test]
async fn public_board_hides_names_and_how_to_find_the_host() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let bystander = app.cookie("bystander@iitgn.ac.in", "Zoya");
    let sesh_id = app
        .post_live_sesh(&host, "Systems+programming+hack", 2)
        .await;

    // Act
    let board = support::body_text(app.get("/", Some(&bystander)).await).await;
    let host_view = app
        .get(&format!("/sesh/{sesh_id}/host"), Some(&bystander))
        .await;

    // Assert
    assert!(
        board.contains("Systems programming hack") && board.contains("AB 7/103"),
        "the board shows what and where"
    );
    assert!(
        !board.contains("Kabir") && !board.contains("back row blue shirt"),
        "the board never shows the host's name or how to find them"
    );
    assert_eq!(
        support::location(&host_view),
        format!("/sesh/{sesh_id}"),
        "someone else opening the host view lands on the sesh page instead"
    );
}

#[tokio::test]
async fn join_code_arrival_and_early_end_lifecycle_succeeds() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let joiner = app.cookie("joiner@iitgn.ac.in", "Meera");
    let bystander = app.cookie("bystander@iitgn.ac.in", "Zoya");
    let sesh_id = app.post_live_sesh(&host, "Compiler+study", 2).await;

    // Act and assert: join
    let join_response = app
        .post(&format!("/sesh/{sesh_id}/join"), Some(&joiner), "eta=10")
        .await;
    assert_eq!(
        support::location(&join_response),
        format!("/sesh/{sesh_id}/on-the-way"),
        "joining leads to the on-the-way screen"
    );
    let on_way = support::body_text(
        app.get(&format!("/sesh/{sesh_id}/on-the-way"), Some(&joiner))
            .await,
    )
    .await;
    assert!(
        on_way.contains("Kabir") && on_way.contains("back row blue shirt"),
        "a seat holder sees the host's first name and how to find them"
    );
    let host_view =
        support::body_text(app.get(&format!("/sesh/{sesh_id}/host"), Some(&host)).await).await;
    assert!(
        host_view.contains("Meera") && host_view.contains("10 min"),
        "the host sees who is coming and when"
    );

    // Act and assert: arrive with the current code
    let now = Timestamp::now();
    let code = app
        .state
        .with_board(|board| {
            board
                .get_sesh(sesh_id)?
                .arrival_code_for_seat(SeatId::new(1), &app.secret, now)
        })
        .expect("lock ok")
        .expect("code exists");
    let arrived = app
        .post(
            &format!("/sesh/{sesh_id}/arrive"),
            Some(&joiner),
            &format!("code={code}"),
        )
        .await;
    assert_eq!(
        support::location(&arrived),
        format!("/sesh/{sesh_id}/in-sesh"),
        "the right code confirms arrival"
    );
    let timer = support::body_text(
        app.get(&format!("/sesh/{sesh_id}/in-sesh"), Some(&joiner))
            .await,
    )
    .await;
    assert!(
        timer.contains("Put your phone away") && timer.contains("Leave"),
        "the in-sesh screen shows only the timer, the reminder, and Leave"
    );

    // Act and assert: the host ends it and it disappears
    let ended = app
        .post(&format!("/sesh/{sesh_id}/end"), Some(&host), "")
        .await;
    assert_eq!(
        support::location(&ended),
        "/",
        "ending returns the host to the board"
    );
    let stale = app.get(&format!("/sesh/{sesh_id}"), Some(&bystander)).await;
    assert_eq!(
        support::location(&stale),
        "/",
        "an ended sesh is gone; its link leads back to the board"
    );
    let board = support::body_text(app.get("/", Some(&bystander)).await).await;
    assert!(
        !board.contains("Compiler study"),
        "the ended sesh is no longer listed"
    );
}

#[tokio::test]
async fn failed_join_of_a_full_sesh_keeps_the_existing_seat_and_explains_why() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let open_host = app.cookie("open@iitgn.ac.in", "Ishaan");
    let full_host = app.cookie("full@iitgn.ac.in", "Tara");
    let filler = app.cookie("filler@iitgn.ac.in", "Neel");
    let joiner = app.cookie("joiner@iitgn.ac.in", "Meera");
    let open = app.post_live_sesh(&open_host, "Open+sesh", 3).await;
    let full = app.post_live_sesh(&full_host, "Full+sesh", 1).await;
    drop(
        app.post(&format!("/sesh/{full}/join"), Some(&filler), "eta=5")
            .await,
    );
    drop(
        app.post(&format!("/sesh/{open}/join"), Some(&joiner), "eta=5")
            .await,
    );

    // Act
    let attempt = app
        .post(&format!("/sesh/{full}/join"), Some(&joiner), "eta=5")
        .await;
    let explained =
        support::body_text(app.get(&format!("/sesh/{full}"), Some(&joiner)).await).await;
    let still_held = app.get(&format!("/sesh/{open}"), Some(&joiner)).await;

    // Assert
    assert_eq!(
        support::location(&attempt),
        format!("/sesh/{full}"),
        "a refused join returns to the sesh page"
    );
    assert!(
        explained.contains("hold a seat") && explained.contains("full"),
        "the page explains why the join failed"
    );
    assert_eq!(
        support::location(&still_held),
        format!("/sesh/{open}/on-the-way"),
        "the seat already held is untouched"
    );
}

#[tokio::test]
async fn five_wrong_codes_lock_entry_even_for_the_right_code() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let joiner = app.cookie("joiner@iitgn.ac.in", "Meera");
    let sesh_id = app.post_live_sesh(&host, "Guessing+target", 2).await;
    drop(
        app.post(&format!("/sesh/{sesh_id}/join"), Some(&joiner), "eta=5")
            .await,
    );
    let right = app
        .state
        .with_board(|board| {
            board.get_sesh(sesh_id)?.arrival_code_for_seat(
                SeatId::new(1),
                &app.secret,
                Timestamp::now(),
            )
        })
        .expect("lock ok")
        .expect("code exists");
    let wrong = if right.get() == 100 { "101" } else { "100" };

    // Act
    for _ in 0..5_u8 {
        drop(
            app.post(
                &format!("/sesh/{sesh_id}/arrive"),
                Some(&joiner),
                &format!("code={wrong}"),
            )
            .await,
        );
    }
    let right_after = app
        .post(
            &format!("/sesh/{sesh_id}/arrive"),
            Some(&joiner),
            &format!("code={right}"),
        )
        .await;

    // Assert
    assert_eq!(
        support::location(&right_after),
        format!("/sesh/{sesh_id}/on-the-way"),
        "code entry stays locked, so nobody can guess their way in"
    );
}

#[tokio::test]
async fn upcoming_sesh_says_the_rest_of_its_seats_open_at_check_in() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let saver = app.cookie("saver@iitgn.ac.in", "Asha");
    let viewer = app.cookie("viewer@iitgn.ac.in", "Meera");
    let start = Timestamp::now().plus_mins(180).format_ist_datetime_local();
    let body = format!(
        "description=Chess+openings&place=Library&start_mode=later&start_at={start}&until=60&seats=2"
    );
    let sesh_id = app.post_sesh(&host, &body).await;
    drop(
        app.post(&format!("/sesh/{sesh_id}/join"), Some(&saver), "eta=5")
            .await,
    );

    // Act
    let page = support::body_text(app.get(&format!("/sesh/{sesh_id}"), Some(&viewer)).await).await;
    let board = support::body_text(app.get("/", Some(&viewer)).await).await;
    let refused = app
        .post(&format!("/sesh/{sesh_id}/join"), Some(&viewer), "eta=5")
        .await;

    // Assert
    assert!(
        page.contains("The rest open when the host checks in"),
        "the sesh page says why its other seat cannot be saved yet"
    );
    assert!(
        page.contains("Room for 1 at check-in"),
        "the sesh page counts seats the way the board does, saying when the free one opens"
    );
    assert!(
        !page.contains(&format!(r#"action="/sesh/{sesh_id}/join""#)),
        "there is nothing to tap until check-in"
    );
    assert!(
        board.contains("At check-in"),
        "the board says the remaining seat opens at check-in"
    );
    assert_eq!(
        support::location(&refused),
        format!("/sesh/{sesh_id}"),
        "a forced save is refused and returns to the sesh"
    );
}

#[tokio::test]
async fn early_check_in_is_refused_with_a_reason() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let start = Timestamp::now().plus_mins(180).format_ist_datetime_local();
    let body = format!(
        "description=Later+sesh&place=AB+1%2F101&start_mode=later&start_at={start}&until=60&seats=2"
    );
    let posted = app.post("/post", Some(&host), &body).await;
    let checkin = support::location(&posted).replace("/host", "/checkin");

    // Act
    let attempt = app.post(&checkin, Some(&host), "place=AB+1%2F101").await;
    let page = support::body_text(app.get(&checkin, Some(&host)).await).await;

    // Assert
    assert_eq!(
        support::location(&attempt),
        checkin,
        "the host stays on the check-in screen"
    );
    assert!(
        page.contains("Check-in opens at"),
        "the screen says when check-in opens"
    );
    let still_upcoming = app
        .state
        .with_board(|board| board.get_sesh(SeshId::new(1)).map(Sesh::is_scheduled))
        .expect("lock ok");
    assert_eq!(
        still_upcoming,
        Some(true),
        "the sesh does not go live hours early"
    );
}

#[tokio::test]
async fn ended_sesh_leaves_no_names_on_the_hosts_board() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let joiner = app.cookie("joiner@iitgn.ac.in", "Meera");
    let sesh_id = app.post_live_sesh(&host, "Short+sesh", 2).await;
    drop(
        app.post(&format!("/sesh/{sesh_id}/join"), Some(&joiner), "eta=5")
            .await,
    );

    // Act
    drop(
        app.post(&format!("/sesh/{sesh_id}/end"), Some(&host), "")
            .await,
    );
    let host_board = support::body_text(app.get("/", Some(&host)).await).await;

    // Assert
    assert!(
        !host_board.contains("Meera"),
        "after a sesh ends, nothing names the people who joined it"
    );
}

#[tokio::test]
async fn google_sign_in_admits_iitgn_accounts_and_turns_others_away() {
    // Arrange
    let google = support::fake_google().await;
    let app = support::test_app_with_google(&google);
    let started = app.get("/auth/google?next=%2Fsesh%2F1", None).await;
    let flow = support::set_cookie(&started, "sesh_google");
    let authorize = support::location(&started);
    let state = support::query_param(&authorize, "state");
    let nonce = support::query_param(&authorize, "nonce");
    let callback = |email: &str, sent_state: &str| {
        format!(
            "/auth/google/callback?code={}&state={sent_state}",
            support::encode(&format!("{email}|{nonce}"))
        )
    };

    // Act
    let admitted = app
        .get(&callback("asha.r@iitgn.ac.in", &state), Some(&flow))
        .await;
    let outsider = app
        .get(&callback("asha@gmail.com", &state), Some(&flow))
        .await;
    let forged = app
        .get(&callback("asha.r@iitgn.ac.in", "forged"), Some(&flow))
        .await;
    let session = support::set_cookie(&admitted, "sesh_session");
    let board = app.get("/", Some(&session)).await;
    let signin = support::body_text(app.get("/signin", None).await).await;

    // Assert
    assert!(
        authorize.starts_with(&format!("{google}/authorize?"))
            && authorize.contains("hd=iitgn.ac.in"),
        "sign-in starts at Google with the account chooser limited to IITGN"
    );
    assert_eq!(
        support::location(&admitted),
        "/welcome?next=/sesh/1",
        "a first sign-in explains Sesh once, then returns to the shared link"
    );
    assert_eq!(
        board.status(),
        StatusCode::OK,
        "the session from Google opens the board"
    );
    assert_eq!(
        outsider.status(),
        StatusCode::FORBIDDEN,
        "accounts outside IITGN are refused"
    );
    assert!(
        support::body_text(outsider)
            .await
            .contains("Only @iitgn.ac.in accounts can sign in"),
        "the refusal says which accounts are allowed"
    );
    assert_eq!(
        forged.status(),
        StatusCode::BAD_REQUEST,
        "a callback that did not start here is refused"
    );
    assert!(
        signin.contains("data-embedded-hint hidden"),
        "the hint for in-app browsers, where Google refuses sign-in, is ready but hidden"
    );
}

#[tokio::test]
async fn pages_are_private_and_revalidated_while_assets_are_cached_for_good() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("student@iitgn.ac.in", "Riya");
    let version = sesh::views::assets::version();

    // Act
    let page = app.get("/", Some(&user)).await;
    let css = app.get(&format!("/assets/app.css?v={version}"), None).await;
    let cache_control = |response: &axum::http::Response<axum::body::Body>| {
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };

    // Assert
    assert_eq!(
        cache_control(&page),
        "private, no-cache",
        "personal pages stay out of shared caches but remain eligible for instant back and forward"
    );
    assert!(
        cache_control(&css).contains("immutable"),
        "this deploy's stylesheet never needs fetching twice"
    );
}

#[tokio::test]
async fn google_sign_in_is_hidden_until_configured() {
    // Arrange
    let app = support::test_app(RunMode::Development);

    // Act
    let start = app.get("/auth/google", None).await;
    let page = support::body_text(app.get("/signin", None).await).await;

    // Assert
    assert_eq!(
        start.status(),
        StatusCode::NOT_FOUND,
        "without a client ID there is no Google flow to start"
    );
    assert!(
        !page.contains("Continue with Google"),
        "the sign-in page offers only what works"
    );
}

#[tokio::test]
async fn appearance_starts_dark_and_a_choice_renders_on_first_paint() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("student@iitgn.ac.in", "Riya");

    // Act
    let first_visit = support::body_text(app.get("/", Some(&user)).await).await;
    let light = app.post("/you/theme", Some(&user), "theme=light").await;
    let theme = support::set_cookie(&light, "sesh_theme");
    let page = support::body_text(app.get("/", Some(&format!("{user}; {theme}"))).await).await;
    let you = support::body_text(app.get("/you", Some(&format!("{user}; {theme}"))).await).await;
    let missing = support::body_text(
        app.get("/no-such-page", Some(&format!("{user}; {theme}")))
            .await,
    )
    .await;

    // Assert
    assert!(
        first_visit.contains(r#"<html lang="en" data-theme="dark">"#),
        "a first visit starts dark on every device"
    );
    assert_eq!(theme, "sesh_theme=light", "the choice is kept in a cookie");
    assert!(
        page.contains(r#"<html lang="en" data-theme="light">"#),
        "the server renders the chosen appearance, so pages never flash the other one"
    );
    assert!(
        you.contains(r#"value="light" checked"#) && !you.contains("Automatic"),
        "the choice is Light or Dark, with no third option that follows the phone"
    );
    assert!(
        missing.contains(r#"<html lang="en" data-theme="light">"#),
        "a missing page keeps the chosen appearance too"
    );
}

#[tokio::test]
async fn old_settings_address_opens_the_you_tab() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("student@iitgn.ac.in", "Riya");

    // Act
    let response = app.get("/settings", Some(&user)).await;

    // Assert
    assert_eq!(
        support::location(&response),
        "/you",
        "saved links and home screen shortcuts still work"
    );
}

#[tokio::test]
async fn upcoming_sesh_can_be_added_to_a_calendar() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let guest = app.cookie("guest@iitgn.ac.in", "Zoya");
    let start = Timestamp::now().plus_mins(120).format_ist_datetime_local();
    let body = format!(
        "description=Later%2C+with+commas&place=Library&start_mode=later&start_at={start}&until=60&seats=2"
    );
    drop(app.post("/post", Some(&host), &body).await);

    // Act
    let response = app.get("/sesh/1/calendar.ics", Some(&guest)).await;
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let calendar = support::body_text(response).await;

    // Assert
    assert!(
        content_type.starts_with("text/calendar"),
        "phones open the file in their calendar app"
    );
    assert!(
        calendar.contains("BEGIN:VEVENT") && calendar.contains("TRIGGER:-PT10M"),
        "the event carries a reminder 10 minutes before"
    );
    assert!(
        calendar.contains(r"SUMMARY:Later\, with commas"),
        "text is escaped as iCalendar requires"
    );
}

#[tokio::test]
async fn custom_end_time_and_no_seat_limit_post_as_chosen() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let now = Timestamp::now();
    let end = now.plus_mins(200).round_to_minutes(5);
    let body = format!(
        "description=Jam+session&place=Amphitheatre&start_mode=now&until=other&end_time={}&seats=20",
        end.format_ist_time_input()
    );

    // Act
    let response = app.post("/post", Some(&host), &body).await;
    let sesh = app
        .state
        .with_board(|board| {
            board
                .get_sesh(SeshId::new(1))
                .map(|sesh| (sesh.end_at, sesh.capacity))
        })
        .expect("lock ok");

    // Assert
    assert_eq!(
        response.status(),
        StatusCode::SEE_OTHER,
        "a custom end and the most seats are valid choices"
    );
    assert_eq!(
        sesh,
        Some((end, SeatCapacity::try_new(20).expect("20 seats are valid"))),
        "the sesh ends at the chosen clock time and holds 20 seats"
    );
}

#[tokio::test]
async fn host_sets_an_exact_end_time_on_a_five_minute_boundary() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let sesh_id = app.post_live_sesh(&host, "Late+night+push", 2).await;
    let wanted = Timestamp::now().plus_mins(300).round_to_minutes(5);

    // Act
    let response = app
        .post(
            &format!("/sesh/{sesh_id}/end-time"),
            Some(&host),
            &format!("end={}", wanted.format_ist_time_input()),
        )
        .await;
    let end_at = app
        .state
        .with_board(|board| board.get_sesh(sesh_id).map(|sesh| sesh.end_at))
        .expect("lock ok");

    // Assert
    assert_eq!(
        support::location(&response),
        format!("/sesh/{sesh_id}/host"),
        "the host returns to the badge"
    );
    assert_eq!(end_at, Some(wanted), "the sesh now ends at the chosen time");
}

#[tokio::test]
async fn live_updates_tell_pages_from_before_a_restart_to_refresh() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let viewer = app.cookie("viewer@iitgn.ac.in", "Zoya");

    // Act
    let events = support::body_text(app.get("/events?since=500", Some(&viewer)).await).await;

    // Assert
    assert!(
        events.contains("event: change") && events.contains("data: 0"),
        "a page that saw change 500 on a server now at 0 must refresh right away"
    );
}

#[tokio::test]
async fn live_updates_report_which_sesh_changed() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let sesh_id = app.post_live_sesh(&host, "Live+updates", 2).await;

    // Act
    let events = support::body_text(app.get("/events?since=0", Some(&host)).await).await;

    // Assert
    assert!(
        events.contains("event: change") && events.contains(&format!("data: {sesh_id}")),
        "a page that missed changes learns exactly which sesh changed"
    );
}

#[tokio::test]
async fn manifest_icons_and_security_headers_are_served() {
    // Arrange
    let app = support::test_app(RunMode::Development);

    // Act
    let response = app.get("/manifest.webmanifest", None).await;
    let headers = response.headers().clone();
    let manifest = support::body_text(response).await;
    let icon = app.get("/assets/icon-192.png", None).await;

    // Assert
    assert!(
        manifest.contains("\"icons\"") && manifest.contains("icon-512.png"),
        "the manifest lists icons, which installing the app requires"
    );
    assert_eq!(icon.status(), StatusCode::OK, "manifest icons are served");
    let header_text = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        header_text("permissions-policy").contains("geolocation=()"),
        "location access is explicitly disabled"
    );
    assert!(
        header_text("content-security-policy").contains("script-src 'self'"),
        "only Sesh's own scripts can run"
    );
}

#[tokio::test]
async fn stale_seat_urls_and_seat_switching_redirect_gracefully() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    app.state
        .with_board_mut(|board| board.seed_demo_seshes(Timestamp::now()))
        .expect("seed demo seshes");
    let user = app.cookie("student@iitgn.ac.in", "Riya");

    // Act
    let stale_on_way = app.get("/sesh/1/on-the-way", Some(&user)).await;
    let stale_in_sesh = app.get("/sesh/1/in-sesh", Some(&user)).await;
    let join_first = app.post("/sesh/1/join", Some(&user), "eta=5").await;
    let switch = app.post("/sesh/2/join", Some(&user), "eta=10").await;

    // Assert
    assert_eq!(
        support::location(&stale_on_way),
        "/sesh/1",
        "an on-the-way link without a seat goes to the sesh page"
    );
    assert_eq!(
        support::location(&stale_in_sesh),
        "/sesh/1",
        "an in-sesh link without a seat goes to the sesh page"
    );
    assert_eq!(
        support::location(&join_first),
        "/sesh/1/on-the-way",
        "joining the first sesh works"
    );
    assert_eq!(
        support::location(&switch),
        "/sesh/2/on-the-way",
        "tapping On my way elsewhere moves the seat in one step"
    );
}

#[tokio::test]
async fn changing_display_name_updates_the_you_tab_and_hosted_seshes() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("student@iitgn.ac.in", "Oldname");
    let sesh_id = app.post_live_sesh(&user, "Afternoon study", 3).await;

    // Act
    let rename = app
        .post("/you/name", Some(&user), "first_name=Newname")
        .await;
    let new_cookie = support::set_cookie(&rename, "sesh_session");
    let you_page = app.get("/you", Some(&new_cookie)).await;
    let you_html = support::body_text(you_page).await;
    let host_name = app
        .state
        .with_board(|board| {
            board
                .get_sesh(sesh_id)
                .map(|s| s.host_first_name.as_str().to_owned())
        })
        .expect("board read");

    // Assert
    assert_eq!(
        rename.status(),
        StatusCode::SEE_OTHER,
        "changing display name redirects back to You"
    );
    assert!(
        you_html.contains(r#"<h1 class="large-title">Newname</h1>"#),
        "the You page reflects the updated display name"
    );
    assert_eq!(
        host_name.as_deref(),
        Some("Newname"),
        "active hosted seshes immediately show the updated display name"
    );
}

#[tokio::test]
async fn email_addresses_are_never_shown_on_any_page_or_kept_on_the_server() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host_signin = app
        .post(
            "/auth/dev",
            Some("sesh_welcomed=1"),
            "email=kabir.host%40iitgn.ac.in&first_name=Kabir",
        )
        .await;
    let joiner_signin = app
        .post(
            "/auth/dev",
            Some("sesh_welcomed=1"),
            "email=meera.joiner%40iitgn.ac.in&first_name=Meera",
        )
        .await;
    let host = support::set_cookie(&host_signin, "sesh_session");
    let joiner = support::set_cookie(&joiner_signin, "sesh_session");
    let sesh_id = app.post_live_sesh(&host, "Email+privacy", 2).await;
    drop(
        app.post(&format!("/sesh/{sesh_id}/join"), Some(&joiner), "eta=5")
            .await,
    );

    // Act
    let pages = [
        ("/", &host),
        ("/you", &host),
        (&format!("/sesh/{sesh_id}/host"), &host),
        (&format!("/sesh/{sesh_id}/on-the-way"), &joiner),
        ("/you", &joiner),
    ];
    let mut seen = String::new();
    for (uri, cookie) in pages {
        seen.push_str(&support::body_text(app.get(uri, Some(cookie)).await).await);
    }
    let snapshot = app
        .state
        .snapshot(Timestamp::now())
        .expect("the board can be read");
    let kept = serde_json::to_string(&snapshot).expect("snapshots serialize");

    // Assert
    assert!(
        seen.contains("Kabir") && seen.contains("Meera"),
        "the pages read are the ones that show first names"
    );
    for local_part in ["kabir.host", "meera.joiner"] {
        assert!(
            !seen.contains(local_part),
            "no page shows anyone's email address"
        );
        assert!(
            !kept.contains(local_part),
            "the server's copy of the board holds no email address"
        );
    }
    assert!(
        !kept.contains("iitgn.ac.in"),
        "the server keeps no part of any email address"
    );
}

#[tokio::test]
async fn app_scripts_never_ask_for_location() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let version = sesh::views::assets::version();

    // Act
    let script =
        support::body_text(app.get(&format!("/assets/app.js?v={version}"), None).await).await;
    let worker = support::body_text(app.get("/sw.js", None).await).await;

    // Assert
    assert!(
        !script.is_empty() && !worker.is_empty(),
        "both scripts are served, so the check below reads real code"
    );
    for code in [&script, &worker] {
        assert!(
            !code.contains("geolocation")
                && !code.contains("getCurrentPosition")
                && !code.contains("watchPosition"),
            "no script Sesh serves calls the browser's location API"
        );
    }
}

#[tokio::test]
async fn sesh_page_hides_names_and_how_to_find_the_host_from_people_without_a_seat() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let joiner = app.cookie("joiner@iitgn.ac.in", "Meera");
    let bystander = app.cookie("bystander@iitgn.ac.in", "Zoya");
    let sesh_id = app.post_live_sesh(&host, "Signals+revision", 3).await;
    drop(
        app.post(&format!("/sesh/{sesh_id}/join"), Some(&joiner), "eta=5")
            .await,
    );

    // Act
    let page =
        support::body_text(app.get(&format!("/sesh/{sesh_id}"), Some(&bystander)).await).await;

    // Assert
    assert!(
        page.contains("Signals revision"),
        "the bystander is looking at the sesh page itself"
    );
    assert!(
        !page.contains("Kabir") && !page.contains("Meera"),
        "people without a seat never see the host's or seat holders' names"
    );
    assert!(
        !page.contains("back row blue shirt"),
        "people without a seat never see how to find the host"
    );
}

#[tokio::test]
async fn quick_ends_land_on_a_quarter_hour_and_typed_times_on_five_minutes() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let sesh_id = app.post_live_sesh(&host, "Rounding+check", 2).await;
    let quick_end = app
        .state
        .with_board(|board| board.get_sesh(sesh_id).map(|sesh| sesh.end_at))
        .expect("lock ok")
        .expect("sesh exists");
    let boundary = Timestamp::now().plus_mins(300).round_to_minutes(5);
    let typed = boundary.plus_mins(2);

    // Act
    drop(
        app.post(
            &format!("/sesh/{sesh_id}/end-time"),
            Some(&host),
            &format!("end={}", typed.format_ist_time_input()),
        )
        .await,
    );
    let end_at = app
        .state
        .with_board(|board| board.get_sesh(sesh_id).map(|sesh| sesh.end_at))
        .expect("lock ok");

    // Assert
    assert_eq!(
        quick_end.as_secs() % 900,
        0,
        "a quick end choice lands on a quarter hour"
    );
    assert_eq!(
        end_at,
        Some(boundary),
        "a typed end two minutes past a boundary is rounded to the nearest 5 minutes"
    );
}

#[tokio::test]
async fn feedback_reaches_the_team_without_a_name_and_is_not_kept() {
    // Arrange
    let (url, received) = support::fake_sheet(true).await;
    let app = support::test_app_with_feedback(&url);
    let user = app.cookie("meera.r@iitgn.ac.in", "Meera");

    // Act
    let sent = app
        .post("/you/feedback", Some(&user), "message=Board+feels+fast")
        .await;
    let you_html = support::body_text(app.get("/you", Some(&user)).await).await;
    let saved = serde_json::to_string(&app.state.snapshot(Timestamp::now()).expect("board"))
        .expect("snapshot serializes");

    // Assert
    assert_eq!(
        sent.status(),
        StatusCode::SEE_OTHER,
        "a sent note returns to You"
    );
    let notes = received.lock().expect("sheet lock").clone();
    assert_eq!(
        notes,
        vec![String::from(r#"{"message":"Board feels fast"}"#)],
        "the sheet gets the note and nothing else"
    );
    assert!(
        notes
            .iter()
            .all(|note| !note.to_lowercase().contains("meera")),
        "the note never names who sent it"
    );
    assert!(
        you_html.contains("without your name"),
        "the sender is told where the note went"
    );
    assert!(
        !saved.contains("Board feels fast"),
        "Sesh itself keeps no copy of the note"
    );
}

#[tokio::test]
async fn feedback_is_limited_to_five_notes_an_hour_and_carries_the_sheet_secret() {
    // Arrange
    let (url, received) = support::fake_sheet(true).await;
    let app = support::test_app_with_feedback_secret(&url, "sheet-secret");
    let user = app.cookie("meera.r@iitgn.ac.in", "Meera");

    // Act
    let mut sent = Vec::new();
    for note in 1_u8..=6 {
        let body = format!("message=Note+{note}");
        sent.push(app.post("/you/feedback", Some(&user), &body).await.status());
    }
    let after_limit = support::body_text(app.get("/you", Some(&user)).await).await;

    // Assert
    let notes = received.lock().expect("sheet lock").clone();
    assert_eq!(
        notes.len(),
        5,
        "one person reaches the sheet at most five times an hour"
    );
    assert!(
        notes
            .iter()
            .all(|note| note.contains(r#""secret":"sheet-secret""#)),
        "every note carries the shared secret, so the sheet can refuse notes from anywhere else"
    );
    assert!(
        sent.iter().all(|status| *status == StatusCode::SEE_OTHER),
        "each attempt returns to You, the refused one included"
    );
    assert!(
        after_limit.contains("5 notes an hour"),
        "the sixth note is refused with the reason"
    );
}

#[tokio::test]
async fn feedback_that_cannot_be_sent_keeps_the_note_and_says_why() {
    // Arrange
    let (url, _received) = support::fake_sheet(false).await;
    let app = support::test_app_with_feedback(&url);
    let user = app.cookie("meera.r@iitgn.ac.in", "Meera");

    // Act
    let failed = app
        .post(
            "/you/feedback",
            Some(&user),
            "message=Search+should+match+places",
        )
        .await;
    let status = failed.status();
    let html = support::body_text(failed).await;

    let reload = app.get("/you/feedback", Some(&user)).await;

    // Assert
    assert_eq!(
        status,
        StatusCode::BAD_GATEWAY,
        "a note the sheet refused is not reported as sent"
    );
    assert_eq!(
        support::location(&reload),
        "/you#feedback",
        "reloading the address a failed send leaves behind returns to the feedback box"
    );
    assert!(
        html.contains(r#"value="Search should match places""#),
        "the typed note is still in the box, ready to send again"
    );
    assert!(
        html.contains("reach the Sesh team"),
        "the screen says why the note did not go"
    );
}

#[tokio::test]
async fn feedback_box_is_hidden_when_there_is_nowhere_to_send_it() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("meera.r@iitgn.ac.in", "Meera");

    // Act
    let you_html = support::body_text(app.get("/you", Some(&user)).await).await;
    let board_html = support::body_text(app.get("/", Some(&user)).await).await;
    let posted_anyway = app
        .post("/you/feedback", Some(&user), "message=Hello")
        .await;
    let after = support::body_text(app.get("/you", Some(&user)).await).await;

    // Assert
    assert!(
        !you_html.contains(r#"action="/you/feedback""#),
        "no feedback box promises to send notes that have nowhere to go"
    );
    assert!(
        !board_html.contains("/you#feedback"),
        "the board does not point to a feedback box that is not there"
    );
    assert_eq!(
        support::location(&posted_anyway),
        "/you",
        "a stray post returns to You"
    );
    assert!(
        after.contains("set up"),
        "and says feedback is not set up here"
    );
}

#[tokio::test]
async fn failed_post_keeps_a_custom_end_time_instead_of_resetting_it() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("asha@iitgn.ac.in", "Asha");

    // Act
    let failed = app
        .post(
            "/post",
            Some(&user),
            "description=+++&place=Library&finder_note=&start_mode=now&until=other&end_time=21%3A00&seats=3",
        )
        .await;
    let status = failed.status();
    let html = support::body_text(failed).await;

    // Assert
    assert!(
        status.is_client_error(),
        "a blank description is refused, with the form shown again"
    );
    assert!(
        html.contains(r#"name="end_time" value="21:00" data-user-edited"#),
        "the chosen end time comes back marked as typed, so the page never swaps in a default"
    );
    assert!(
        html.contains(r#"id="until-other" name="until" value="other" checked"#),
        "Other stays chosen"
    );
}

#[tokio::test]
async fn live_updates_are_refused_to_people_who_are_signed_out() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    app.post_live_sesh(&host, "Quiet+reading", 2).await;

    // Act
    let signed_out = app.get("/events?since=0", None).await;
    let status = signed_out.status();
    let body = support::body_text(signed_out).await;

    // Assert
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "which seshes changed, and how often, is only for signed-in people"
    );
    assert!(
        !body.contains("data:"),
        "a signed-out request learns nothing about the board"
    );
}

#[tokio::test]
async fn forms_posted_from_other_websites_are_refused() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("asha@iitgn.ac.in", "Asha");
    let form = "description=Free+snacks&place=Library&finder_note=&start_mode=now&until=60&seats=3";

    // Act
    let from_elsewhere = app
        .post_with(
            "/post",
            Some(&user),
            form,
            &[("origin", "https://evil.example")],
        )
        .await;
    let marked_cross_site = app
        .post_with(
            "/post",
            Some(&user),
            form,
            &[("sec-fetch-site", "cross-site"), ("origin", "null")],
        )
        .await;
    let own_form = app
        .post_with(
            "/post",
            Some(&user),
            form,
            &[("sec-fetch-site", "same-origin"), ("origin", "null")],
        )
        .await;
    let posted = app
        .state
        .with_board(|board| board.list_board("").0.len())
        .expect("board read");

    // Assert
    assert_eq!(
        from_elsewhere.status(),
        StatusCode::FORBIDDEN,
        "a post whose Origin is another site is refused"
    );
    assert_eq!(
        marked_cross_site.status(),
        StatusCode::FORBIDDEN,
        "a post the browser marks cross-site is refused"
    );
    assert_eq!(
        own_form.status(),
        StatusCode::SEE_OTHER,
        "Sesh's own forms still post, even when the browser hides their origin"
    );
    assert_eq!(posted, 1, "only the genuine post created a sesh");
}

#[tokio::test]
async fn signing_out_clears_the_name_and_photo_remembered_on_this_device() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("asha@iitgn.ac.in", "Asha");

    // Act
    let signed_out = app.post("/signout", Some(&user), "").await;
    let ended_all = app.post("/you/end-all", Some(&user), "").await;

    // Assert
    for response in [&signed_out, &ended_all] {
        let cleared: Vec<&str> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .filter(|value| value.contains("Max-Age=0"))
            .collect();
        for name in ["sesh_session=", "sesh_name=", "sesh_pic="] {
            assert!(
                cleared.iter().any(|value| value.starts_with(name)),
                "signing out clears {name} so the next person on this device starts fresh"
            );
        }
    }
}

#[tokio::test]
async fn post_form_says_the_seat_count_does_not_include_the_host() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("asha@iitgn.ac.in", "Asha");

    // Act
    let html = support::body_text(app.get("/post", Some(&user)).await).await;

    // Assert
    assert!(
        html.contains(r#"for="seats">Room for</label>"#) && html.contains("Not counting you"),
        "a first-time poster can tell from the form alone that the host is not one of the seats"
    );
}

#[tokio::test]
async fn empty_board_explains_how_to_try_joining() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let viewer = app.cookie("viewer@iitgn.ac.in", "Asha");

    // Act
    let board = support::body_text(app.get("/", Some(&viewer)).await).await;

    // Assert
    assert!(
        board.contains("Nothing on right now"),
        "the board is empty, so the empty state shows"
    );
    assert!(
        board.contains("ask a friend to post one"),
        "an empty board says how to see joining, since there is nothing to join yet"
    );
}

#[tokio::test]
async fn maybe_is_offered_wherever_a_seat_could_be_taken() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Tara");
    let full_host = app.cookie("full@iitgn.ac.in", "Kabir");
    let taker = app.cookie("taker@iitgn.ac.in", "Ishaan");
    let viewer = app.cookie("viewer@iitgn.ac.in", "Meera");
    let form = support::body_text(app.get("/post", Some(&host)).await).await;
    let open = app.post_live_sesh(&host, "Open+sesh", 3).await;
    let full = app.post_live_sesh(&full_host, "Full+sesh", 1).await;
    drop(
        app.post(&format!("/sesh/{full}/join"), Some(&taker), "eta=5")
            .await,
    );

    // Act
    let open_page =
        support::body_text(app.get(&format!("/sesh/{open}"), Some(&viewer)).await).await;
    let full_page =
        support::body_text(app.get(&format!("/sesh/{full}"), Some(&viewer)).await).await;
    let refused = app
        .post(&format!("/sesh/{full}/maybe"), Some(&viewer), "")
        .await;
    let said = app
        .post(&format!("/sesh/{open}/maybe"), Some(&viewer), "")
        .await;
    let after = support::body_text(app.get(&format!("/sesh/{open}"), Some(&viewer)).await).await;

    // Assert
    assert!(
        !form.contains("allow_maybe"),
        "posting asks nothing extra about maybes, so it stays two lines and one tap"
    );
    assert!(
        open_page.contains(&format!(r#"action="/sesh/{open}/maybe""#)),
        "a sesh with a free seat offers Maybe"
    );
    assert!(
        !full_page.contains(&format!(r#"action="/sesh/{full}/maybe""#)),
        "a full sesh offers no Maybe, since no seat could be taken"
    );
    assert_eq!(
        support::location(&refused),
        format!("/sesh/{full}"),
        "a forced maybe on a full sesh is refused and returns to its page"
    );
    assert_eq!(
        support::location(&said),
        format!("/sesh/{open}"),
        "saying maybe returns to the sesh page"
    );
    assert!(
        after.contains("You said maybe") && after.contains("Not anymore"),
        "the page shows the maybe and how to withdraw it"
    );
}

#[tokio::test]
async fn host_sees_how_many_said_maybe_but_not_who() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let first = app.cookie("meera@iitgn.ac.in", "Meera");
    let second = app.cookie("zoya@iitgn.ac.in", "Zoya");
    let bystander = app.cookie("bystander@iitgn.ac.in", "Ishaan");
    let sesh_id = app
        .post_sesh(
            &host,
            "description=Chess&place=Library&start_mode=now&until=120&seats=2",
        )
        .await;
    for cookie in [&first, &second] {
        drop(
            app.post(&format!("/sesh/{sesh_id}/maybe"), Some(cookie), "")
                .await,
        );
    }

    // Act
    let host_view =
        support::body_text(app.get(&format!("/sesh/{sesh_id}/host"), Some(&host)).await).await;
    let public =
        support::body_text(app.get(&format!("/sesh/{sesh_id}"), Some(&bystander)).await).await;
    let board = support::body_text(app.get("/", Some(&bystander)).await).await;

    // Assert
    assert!(
        host_view.contains("2 said maybe"),
        "the host sees how many said maybe"
    );
    assert!(
        !host_view.contains("Meera") && !host_view.contains("Zoya"),
        "the host never sees who said maybe"
    );
    assert!(
        public.contains("Room for 2 more"),
        "maybes hold no seats, so both seats are still free"
    );
    assert!(
        !public.contains("said maybe") && !board.contains("said maybe"),
        "nobody but the host sees the count"
    );
}

#[tokio::test]
async fn seat_count_is_a_number_from_1_to_20_set_with_a_stepper() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let first = app.cookie("first@iitgn.ac.in", "Asha");
    let second = app.cookie("second@iitgn.ac.in", "Kabir");
    let third = app.cookie("third@iitgn.ac.in", "Meera");
    let fourth = app.cookie("fourth@iitgn.ac.in", "Zoya");
    let base = "place=Library&start_mode=now&until=120";

    // Act
    let form = support::body_text(app.get("/post", Some(&first)).await).await;
    let typed = app
        .post(
            "/post",
            Some(&first),
            &format!("description=Typed&{base}&seats=7"),
        )
        .await;
    let most = app
        .post(
            "/post",
            Some(&second),
            &format!("description=Most&{base}&seats=20"),
        )
        .await;
    let too_many = app
        .post(
            "/post",
            Some(&third),
            &format!("description=Too+many&{base}&seats=25"),
        )
        .await;
    let too_many_status = too_many.status();
    let refused = support::body_text(too_many).await;
    let cleared = app
        .post(
            "/post",
            Some(&fourth),
            &format!("description=Cleared&{base}&seats="),
        )
        .await;
    let cleared_status = cleared.status();
    let capacities = app
        .state
        .with_board(|board| {
            [SeshId::new(1), SeshId::new(2)].map(|id| board.get_sesh(id).map(|s| s.capacity))
        })
        .expect("lock ok");

    // Assert
    assert!(
        form.contains("data-stepper")
            && form.contains(r#"id="seats" name="seats" type="text" inputmode="numeric""#)
            && !form.contains("<select"),
        "seats are a short number with minus and plus, not a long list"
    );
    assert!(
        !form.contains("No limit") && !form.contains("seats_open"),
        "there is no unlimited choice: a sesh is a group, not an audience"
    );
    assert_eq!(
        (typed.status(), most.status()),
        (StatusCode::SEE_OTHER, StatusCode::SEE_OTHER),
        "any count from 1 to 20 posts"
    );
    assert_eq!(
        capacities,
        [
            Some(SeatCapacity::try_new(7).expect("7 seats is valid")),
            Some(SeatCapacity::try_new(20).expect("20 seats is valid"))
        ],
        "the sesh takes the count that was set"
    );
    assert!(
        too_many_status.is_client_error()
            && refused.contains("from 1 to 20")
            && refused.contains(r#"value="25""#)
            && refused.contains("Too many"),
        "a count above 20 is refused with the reason, keeping what was typed"
    );
    assert!(
        cleared_status.is_client_error(),
        "a cleared count is refused rather than quietly posting a default"
    );
}

#[tokio::test]
async fn asking_puts_one_line_on_the_board_that_anyone_can_host() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let asker = app.cookie("riya@iitgn.ac.in", "Riya");
    let viewer = app.cookie("arjun@iitgn.ac.in", "Arjun");
    let ask_sheet = support::body_text(app.get("/post?mode=ask", Some(&asker)).await).await;

    // Act
    let posted_ask = app
        .post("/asks", Some(&asker), "text=Laser+cutter+basics")
        .await;
    let ask_path = support::location(&posted_ask);
    let board = support::body_text(app.get("/", Some(&viewer)).await).await;
    let joined = app
        .post(&format!("{ask_path}/join"), Some(&viewer), "")
        .await;
    let ask_page = support::body_text(app.get(&ask_path, Some(&viewer)).await).await;
    let ask_id = ask_path.trim_start_matches("/asks/").to_owned();
    let host_sheet =
        support::body_text(app.get(&format!("/post?ask={ask_id}"), Some(&viewer)).await).await;

    // Assert
    assert!(
        ask_sheet.contains(r#"action="/asks""#)
            && ask_sheet.contains(r#"aria-current="page">Ask</a>"#),
        "the post sheet has an Ask mode with one line to fill in"
    );
    assert!(ask_path.starts_with("/asks/"), "asking opens the new ask");
    assert!(
        board.contains("Asked for") && board.contains("Laser cutter basics"),
        "the board lists asks below the seshes"
    );
    assert!(!board.contains("Riya"), "an ask never shows who asked");
    assert_eq!(
        support::location(&joined),
        ask_path,
        "I'd join returns to the ask"
    );
    assert!(
        ask_page.contains("2 people") && ask_page.contains("Not anymore"),
        "the ask counts the asker and the new joiner, and offers to take it back"
    );
    assert!(
        host_sheet.contains(r#"value="Laser cutter basics""#)
            && host_sheet.contains(&format!(r#"name="from_ask" value="{ask_id}""#)),
        "Host this opens the post form with the line filled in"
    );
}

#[tokio::test]
async fn wide_screens_open_seshes_and_asks_in_a_pane_and_post_and_you_as_sheets() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let viewer = app.cookie("viewer@iitgn.ac.in", "Asha");
    let sesh_id = app.post_live_sesh(&host, "Chess+openings", 3).await;
    let asked = app
        .post("/asks", Some(&viewer), "text=Laser+cutter+basics")
        .await;
    let ask_path = support::location(&asked);

    // Act
    let board = support::body_text(app.get("/", Some(&viewer)).await).await;
    let detail =
        support::body_text(app.get(&format!("/sesh/{sesh_id}"), Some(&viewer)).await).await;
    let ask = support::body_text(app.get(&ask_path, Some(&viewer)).await).await;
    let post = support::body_text(app.get("/post", Some(&viewer)).await).await;
    let you = support::body_text(app.get("/you", Some(&viewer)).await).await;
    let badge =
        support::body_text(app.get(&format!("/sesh/{sesh_id}/host"), Some(&host)).await).await;

    // Assert
    assert!(
        board.contains(r#"<section id="pane" class="pane""#)
            && board.contains("Pick a sesh or an ask to see it here."),
        "the board has a pane beside the list, quiet until something is picked"
    );
    assert!(
        board.contains(&format!(
            r#"<a class="row row-link" href="/sesh/{sesh_id}">"#
        )) && board.contains(&format!(r#"href="{ask_path}""#)),
        "every row stays a plain link to its own page, for phones and for scripts off"
    );
    assert!(
        board.contains(r#"class="button button-prominent toolbar-post" href="/post""#)
            && board.contains(r#"<dialog id="desk-sheet""#),
        "the toolbar's Post is a plain link too, and the board holds the sheet it opens in"
    );
    assert!(
        detail.contains(r#"data-wide="pane""#) && ask.contains(r#"data-wide="pane""#),
        "a sesh and an ask say they open in the pane"
    );
    assert!(
        post.contains(r#"data-wide="sheet""#) && you.contains(r#"data-wide="sheet""#),
        "Post and You say they open as sheets over the board"
    );
    assert!(
        !badge.contains("data-wide=") && !board.contains("data-wide="),
        "the host badge stays a page of its own that fills the window, and the board is the window"
    );
}

#[tokio::test]
async fn a_sesh_at_the_time_you_host_offers_no_seat_and_names_your_sesh() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let me = app.cookie("me@iitgn.ac.in", "Riya");
    let other = app.cookie("other@iitgn.ac.in", "Kabir");
    let mine_start = Timestamp::now().plus_mins(180);
    let mine_body = format!(
        "description=Origami+cranes&place=Library&start_mode=later&start_at={}&until=60&seats=2",
        mine_start.format_ist_datetime_local()
    );
    let theirs_body = format!(
        "description=Chess+openings&place=Library&start_mode=later&start_at={}&until=60&seats=2",
        mine_start.plus_mins(30).format_ist_datetime_local()
    );
    let mine = app.post_sesh(&me, &mine_body).await;
    let theirs = app.post_sesh(&other, &theirs_body).await;

    // Act
    let page = support::body_text(app.get(&format!("/sesh/{theirs}"), Some(&me)).await).await;

    // Assert
    assert!(
        page.contains("at that time") && page.contains(&format!(r#"href="/sesh/{mine}/host""#)),
        "the sesh page says the viewer hosts a sesh at that time and links to it"
    );
    assert!(
        !page.contains(&format!(r#"action="/sesh/{theirs}/join""#)),
        "there is no seat to save while the viewer hosts at that time"
    );
}

#[tokio::test]
async fn how_sesh_works_explains_the_main_features_and_opens_again_from_you() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("asha@iitgn.ac.in", "Asha");

    // Act
    let guide = support::body_text(app.get("/welcome?next=/", Some(&user)).await).await;
    let you = support::body_text(app.get("/you", Some(&user)).await).await;

    // Assert
    for feature in [
        "On my way",
        "Save me a seat",
        "Maybe",
        "3-digit code",
        "up to 3 seshes",
        "Ask",
        "Host this",
        "Google Calendar",
    ] {
        assert!(
            guide.contains(feature),
            "How Sesh works mentions {feature}, so a new person learns it exists"
        );
    }
    assert!(
        you.contains(r#"href="/welcome?next=/you""#),
        "How Sesh works can be opened again from You"
    );
}

#[tokio::test]
async fn a_fourth_sesh_says_the_limit_and_how_to_make_room() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let now = Timestamp::now();
    let later = |hours: u64| {
        format!(
            "place=Library&start_mode=later&start_at={}&until=60&seats=3",
            now.plus_mins(hours.saturating_mul(120))
                .format_ist_datetime_local()
        )
    };
    for hours in 1..=3 {
        let _posted = app
            .post_sesh(&host, &format!("description=Sesh+{hours}&{}", later(hours)))
            .await;
    }

    // Act
    let fourth = app
        .post(
            "/post",
            Some(&host),
            &format!("description=One+more&{}", later(4)),
        )
        .await;
    let status = fourth.status();
    let page = support::body_text(fourth).await;

    // Assert
    assert!(
        status.is_client_error(),
        "a fourth sesh on the board is refused"
    );
    assert!(
        page.contains("already have 3 seshes") && page.contains("end or cancel one"),
        "the refusal says the limit and how to make room"
    );
    assert!(
        page.contains("One more"),
        "everything typed is kept on the form"
    );
}

#[tokio::test]
async fn you_page_is_titled_with_the_name_and_shows_no_email() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let user = app.cookie("arjun.d@iitgn.ac.in", "Arjun");

    // Act
    let html = support::body_text(app.get("/you", Some(&user)).await).await;

    // Assert
    assert!(
        html.contains(r#"<h1 class="large-title">Arjun</h1>"#),
        "the You page is titled with the person's name"
    );
    assert!(
        html.contains("Signed in with your IITGN Google account"),
        "the You page says which kind of account is signed in"
    );
    assert!(
        !html.contains("arjun.d@iitgn.ac.in") && !html.contains("@iitgn.ac.in</"),
        "the email address is never shown"
    );
}

#[tokio::test]
async fn search_appears_once_the_board_holds_anything() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let viewer = app.cookie("viewer@iitgn.ac.in", "Riya");
    let host = app.cookie("host@iitgn.ac.in", "Kabir");

    // Act
    let empty = support::body_text(app.get("/", Some(&viewer)).await).await;
    let _posted = app.post_live_sesh(&host, "Origami", 3).await;
    let one = support::body_text(app.get("/", Some(&viewer)).await).await;

    // Assert
    assert!(
        !empty.contains(r#"role="search""#) && !empty.contains("filter-menu"),
        "an empty board offers only Post, with nothing to search or narrow"
    );
    assert!(
        one.contains(r#"role="search""#),
        "search is there with a single sesh on the board"
    );
}

#[tokio::test]
async fn board_filters_show_live_today_later_and_asks() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let viewer = app.cookie("viewer@iitgn.ac.in", "Riya");
    let live_host = app.cookie("live@iitgn.ac.in", "Kabir");
    let later_host = app.cookie("later@iitgn.ac.in", "Tara");
    let asker = app.cookie("asker@iitgn.ac.in", "Neel");
    let _live = app.post_live_sesh(&live_host, "Live+jam", 3).await;
    let in_two_days = Timestamp::now().plus_mins(48 * 60);
    let _later = app
        .post_sesh(
            &later_host,
            &format!(
                "description=Weekend+chess&place=Library&start_mode=later&start_at={}&until=60&seats=3",
                in_two_days.format_ist_datetime_local()
            ),
        )
        .await;
    drop(app.post("/asks", Some(&asker), "text=Learn+guitar").await);
    let page = |path: &'static str| {
        let app = &app;
        let viewer = &viewer;
        async move { support::body_text(app.get(path, Some(viewer)).await).await }
    };

    // Act
    let all = page("/").await;
    let live = page("/?show=live").await;
    let today = page("/?show=today").await;
    let later = page("/?show=later").await;
    let asks = page("/?show=asks").await;
    let searched = page("/?show=later&q=jam").await;

    // Assert
    let shows = |html: &str| {
        [
            html.contains("Live jam"),
            html.contains("Weekend chess"),
            html.contains("Learn guitar"),
        ]
    };
    assert_eq!(shows(&all), [true, true, true], "All shows everything");
    assert_eq!(
        shows(&live),
        [true, false, false],
        "Live shows only live seshes"
    );
    assert_eq!(
        shows(&today),
        [true, false, false],
        "Today shows live seshes and leaves out one two days away"
    );
    assert_eq!(
        shows(&later),
        [false, true, false],
        "Later shows only upcoming seshes after today"
    );
    assert_eq!(
        shows(&asks),
        [false, false, true],
        "Asked for shows only asks"
    );
    assert_eq!(
        shows(&searched),
        [false, false, false],
        "a choice and a search narrow the board together"
    );
    assert!(
        all.contains(r#"Asked for <span class="filter-count">1</span>"#),
        "each choice shows how many it holds"
    );
    assert!(
        live.contains(r#"<input type="hidden" name="show" value="live">"#),
        "searching keeps the chosen view"
    );
    assert!(
        all.contains(r#"<details class="filter-menu">"#) && !all.contains("board-filters"),
        "the choices sit in a menu beside search, not a row that runs off the screen"
    );
    assert!(
        live.contains(r#"aria-label="Show: Live""#),
        "the menu button names the current choice"
    );
}

#[tokio::test]
async fn the_list_beside_the_pane_has_a_resize_handle() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let viewer = app.cookie("viewer@iitgn.ac.in", "Riya");

    // Act
    let board = support::body_text(app.get("/", Some(&viewer)).await).await;

    // Assert
    assert!(
        board.contains(r#"class="split-handle" role="separator" aria-orientation="vertical""#),
        "the edge between the list and the pane is a separator that can be dragged"
    );
    assert!(
        board.contains(r#"aria-label="Resize the list""#) && board.contains(r#"tabindex="0""#),
        "the edge is named and can be reached with the keyboard, so the arrow keys work too"
    );
}

#[tokio::test]
async fn shared_sesh_link_opened_signed_out_previews_only_seshs_card() {
    // Arrange
    let app = support::test_app(RunMode::Development);
    let host = app.cookie("host@iitgn.ac.in", "Kabir");
    let id = app.post_live_sesh(&host, "Origami+cranes", 3).await;

    // Act
    let shared = app.get(&format!("/sesh/{id}"), None).await;
    let landing = support::location(&shared);
    let page = support::body_text(app.get(&landing, None).await).await;

    // Assert
    assert!(
        landing.starts_with("/signin"),
        "a link opened without signing in lands on sign-in, which is all a chat app's preview fetcher sees"
    );
    for tag in [
        r#"<meta property="og:title" content="Sesh">"#,
        r#"<meta property="og:description" content="See what people at IITGN are up to right now, and walk over to join.">"#,
        r#"<meta property="og:image" content="http://localhost/assets/icon-maskable-512.png">"#,
    ] {
        assert!(
            page.contains(tag),
            "the preview card carries {tag}, with the icon at a full address as chat apps need"
        );
    }
    assert!(
        !page.contains("Origami") && !page.contains("AB 7/103") && !page.contains("Kabir"),
        "the preview never shows the sesh's line, place, or host"
    );
}
