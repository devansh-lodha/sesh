//! IITGN account verification, HMAC-signed session cookies, and the session extractor.
//!
//! Email addresses are verified to end with `@iitgn.ac.in`, converted to an
//! opaque HMAC-SHA256 `UserId`, and discarded immediately without ever being stored.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, header};
use axum::response::Redirect;

use crate::config::RunMode;
use crate::domain::types::{FirstName, Timestamp, UserId, hmac_sha256};
use crate::error::AppError;
use crate::http::google::VerifiedAccount;
use crate::state::AppState;
use crate::views::layout::encode_query_value;

/// Name of the HTTP-only session cookie.
pub const SESSION_COOKIE_NAME: &str = "sesh_session";

/// Required email domain for IITGN accounts.
pub const IITGN_EMAIL_DOMAIN: &str = "@iitgn.ac.in";

/// Sessions last 7 days; after that the person signs in again.
pub const SESSION_MAX_AGE_SECS: u64 = 604_800;

/// Tolerated clock difference for a session issued "in the future".
const CLOCK_SKEW_SECS: u64 = 60;

/// Cookie that carries one Google sign-in round trip.
pub const SIGN_IN_FLOW_COOKIE: &str = "sesh_google";

/// Cookie that remembers a chosen display name on this device across sign-ins.
pub const CUSTOM_NAME_COOKIE: &str = "sesh_name";

/// Cookie that carries the verified Google profile photo URL for the active session.
pub const PICTURE_COOKIE: &str = "sesh_pic";

/// How long a Google sign-in round trip may take (10 minutes).
pub const SIGN_IN_FLOW_SECS: u64 = 600;

/// How long a chosen display name is remembered on this device (1 year).
const CUSTOM_NAME_MAX_AGE_SECS: u64 = 31_536_000;

/// First names a public preview gives its guests. None is a sample host's name, so a guest
/// never looks like one of them.
const GUEST_FIRST_NAMES: [&str; 12] = [
    "Asha", "Dev", "Ira", "Kiran", "Maya", "Neel", "Om", "Rhea", "Sam", "Tanvi", "Uday", "Zoya",
];

/// Ephemeral authenticated session extracted from the HMAC-signed cookie.
/// Contains only the opaque [`UserId`] and [`FirstName`]; never contains an email address.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AuthSession {
    /// Opaque HMAC-derived user identifier.
    pub user_id: UserId,
    /// Validated first name.
    pub first_name: FirstName,
    /// Optional Google profile avatar URL.
    pub picture: Option<String>,
}

impl AuthSession {
    /// Verifies that `raw_email` belongs to `@iitgn.ac.in`, derives an opaque [`UserId`],
    /// and discards the email address immediately.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::NonIitgnAccount`] if the email is not a valid `@iitgn.ac.in` address,
    /// or [`AppError::Validation`] if `raw_first_name` is invalid.
    pub fn from_iitgn_signin(
        raw_email: &str,
        raw_first_name: &str,
        secret: &[u8; 32],
    ) -> Result<Self, AppError> {
        let normalized_email = verify_iitgn_email(raw_email)?;
        let first_name = FirstName::try_new(raw_first_name)?;
        let user_id = UserId::from_verified_subject(&normalized_email, secret);
        drop(normalized_email);
        Ok(Self {
            user_id,
            first_name,
            picture: None,
        })
    }

    /// Builds a session for a verified IITGN Google account. The ID derives from Google's
    /// stable account ID, never from the email address.
    #[must_use]
    pub fn from_google(account: &VerifiedAccount, secret: &[u8; 32]) -> Self {
        let first_name = FirstName::try_new(&account.first_name)
            .unwrap_or_else(|_unusable| FirstName::fallback());
        let user_id = UserId::from_verified_subject(&format!("google:{}", account.subject), secret);
        Self {
            user_id,
            first_name,
            picture: account.picture.clone(),
        }
    }

    /// Signs in a new guest for a public preview, with a made-up first name and an address
    /// nobody else holds, so a new visitor never inherits another guest's seats or seshes.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Validation`] if a made-up first name is invalid, which the fixed
    /// list rules out.
    pub fn new_guest(secret: &[u8; 32]) -> Result<Self, AppError> {
        let token = fresh_token(secret, b"guest");
        // The token is unguessable hex, so its first byte picks a name at random.
        let pick = token
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            .unwrap_or_default();
        let first_name = GUEST_FIRST_NAMES
            .iter()
            .cycle()
            .nth(usize::from(pick))
            .copied()
            .unwrap_or("Guest");
        Self::from_iitgn_signin(
            &format!("guest.{token}{IITGN_EMAIL_DOMAIN}"),
            first_name,
            secret,
        )
    }

    /// Replaces the display name on this session.
    #[must_use]
    pub fn with_first_name(self, first_name: FirstName) -> Self {
        Self { first_name, ..self }
    }

    /// Serializes and signs a device-level custom display name cookie bound to `user_id`.
    #[must_use]
    pub fn custom_name_cookie_header(&self, secret: &[u8; 32], mode: RunMode) -> String {
        let payload = format!(
            "{}.{}",
            self.user_id.to_hex(),
            encode_hex(self.first_name.as_str().as_bytes())
        );
        let sig_hex = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        format!(
            "{CUSTOM_NAME_COOKIE}={payload}.{sig_hex}; Path=/; HttpOnly; SameSite=Lax; Max-Age={CUSTOM_NAME_MAX_AGE_SECS}{}",
            secure_attribute(mode)
        )
    }

    /// Returns a `Set-Cookie` header value that clears the remembered display name.
    #[must_use]
    pub fn clear_custom_name_cookie_header(mode: RunMode) -> String {
        format!(
            "{CUSTOM_NAME_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
            secure_attribute(mode)
        )
    }

    /// Reads a signed custom display name for `user_id` from request headers, if present.
    #[must_use]
    pub fn custom_name_from_headers(
        headers: &HeaderMap,
        user_id: UserId,
        secret: &[u8; 32],
    ) -> Option<FirstName> {
        let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
        let token = cookie_header.split(';').find_map(|part| {
            part.trim()
                .strip_prefix(CUSTOM_NAME_COOKIE)?
                .strip_prefix('=')
        })?;
        let mut parts = token.split('.');
        let (Some(uid_hex), Some(name_hex), Some(sig_hex), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        let payload = format!("{uid_hex}.{name_hex}");
        let expected_sig = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        if !constant_time_eq(sig_hex.as_bytes(), expected_sig.as_bytes()) {
            return None;
        }
        if UserId::from_hex(uid_hex)? != user_id {
            return None;
        }
        let name_str = String::from_utf8(decode_hex(name_hex)?).ok()?;
        FirstName::try_new(&name_str).ok()
    }

    /// Serializes and signs the Google profile avatar cookie for this session.
    #[must_use]
    pub fn picture_cookie_header(&self, secret: &[u8; 32], mode: RunMode) -> String {
        let Some(pic) = self.picture.as_deref() else {
            return Self::clear_picture_cookie_header(mode);
        };
        let payload = format!("{}.{}", self.user_id.to_hex(), encode_hex(pic.as_bytes()));
        let sig_hex = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        format!(
            "{PICTURE_COOKIE}={payload}.{sig_hex}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}{}",
            secure_attribute(mode)
        )
    }

    /// Returns a `Set-Cookie` header value that clears the profile photo cookie.
    #[must_use]
    pub fn clear_picture_cookie_header(mode: RunMode) -> String {
        format!(
            "{PICTURE_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
            secure_attribute(mode)
        )
    }

    /// Reads a signed Google profile photo URL for `user_id` from request headers, if present.
    #[must_use]
    pub fn picture_from_headers(
        headers: &HeaderMap,
        user_id: UserId,
        secret: &[u8; 32],
    ) -> Option<String> {
        let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
        let token = cookie_header
            .split(';')
            .find_map(|part| part.trim().strip_prefix(PICTURE_COOKIE)?.strip_prefix('='))?;
        let mut parts = token.split('.');
        let (Some(uid_hex), Some(pic_hex), Some(sig_hex), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        let payload = format!("{uid_hex}.{pic_hex}");
        let expected_sig = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        if !constant_time_eq(sig_hex.as_bytes(), expected_sig.as_bytes()) {
            return None;
        }
        if UserId::from_hex(uid_hex)? != user_id {
            return None;
        }
        let url = String::from_utf8(decode_hex(pic_hex)?).ok()?;
        url.starts_with("https://").then_some(url)
    }

    /// Serializes and signs the session into an `HttpOnly` `Set-Cookie` header value.
    /// The signed payload carries the issue time so the server, not just the browser,
    /// enforces the 7-day lifetime.
    #[must_use]
    pub fn to_set_cookie_header(&self, secret: &[u8; 32], now: Timestamp, mode: RunMode) -> String {
        let payload = format!(
            "{}.{}.{}",
            self.user_id.to_hex(),
            encode_hex(self.first_name.as_str().as_bytes()),
            now.as_secs()
        );
        let sig_hex = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        format!(
            "{SESSION_COOKIE_NAME}={payload}.{sig_hex}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}{}",
            secure_attribute(mode)
        )
    }

    /// Returns a `Set-Cookie` header value that immediately clears the session cookie.
    #[must_use]
    pub fn clear_cookie_header(mode: RunMode) -> String {
        format!(
            "{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
            secure_attribute(mode)
        )
    }

    /// Extracts and verifies an [`AuthSession`] from request headers, if present, correctly
    /// signed, and not expired as of `now`.
    #[must_use]
    pub fn from_headers(headers: &HeaderMap, secret: &[u8; 32], now: Timestamp) -> Option<Self> {
        let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
        for part in cookie_header.split(';') {
            if let Some(val) = part
                .trim()
                .strip_prefix(SESSION_COOKIE_NAME)
                .and_then(|rest| rest.strip_prefix('='))
            {
                let mut session = Self::verify_token(val, secret, now)?;
                session.picture = Self::picture_from_headers(headers, session.user_id, secret);
                return Some(session);
            }
        }
        None
    }

    fn verify_token(token: &str, secret: &[u8; 32], now: Timestamp) -> Option<Self> {
        let mut parts = token.split('.');
        let uid_hex = parts.next()?;
        let name_hex = parts.next()?;
        let issued_str = parts.next()?;
        let sig_hex = parts.next()?;
        if parts.next().is_some() {
            return None;
        }

        let payload = format!("{uid_hex}.{name_hex}.{issued_str}");
        let expected_sig_hex = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        if !constant_time_eq(sig_hex.as_bytes(), expected_sig_hex.as_bytes()) {
            return None;
        }

        let issued: u64 = issued_str.parse().ok()?;
        let too_new = issued > now.as_secs().saturating_add(CLOCK_SKEW_SECS);
        let too_old = now.as_secs().saturating_sub(issued) > SESSION_MAX_AGE_SECS;
        if too_new || too_old {
            return None;
        }

        let user_id = UserId::from_hex(uid_hex)?;
        let name_str = String::from_utf8(decode_hex(name_hex)?).ok()?;
        let first_name = FirstName::try_new(&name_str).ok()?;
        Some(Self {
            user_id,
            first_name,
            picture: None,
        })
    }
}

impl FromRequestParts<AppState> for AuthSession {
    type Rejection = Redirect;

    /// Signed-out visitors are sent to sign in. For page visits the current path rides
    /// along as `next`, so a shared sesh link opens that sesh right after signing in.
    fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let session = Self::from_headers(
            &parts.headers,
            &state.config().hmac_secret,
            Timestamp::now(),
        );
        let result = session.ok_or_else(|| {
            let target = parts
                .uri
                .path_and_query()
                .map_or("/", axum::http::uri::PathAndQuery::as_str);
            if parts.method == Method::GET && target != "/" {
                Redirect::to(&format!("/signin?next={}", encode_query_value(target)))
            } else {
                Redirect::to("/signin")
            }
        });
        std::future::ready(result)
    }
}

/// What a Google round trip is for. It rides in the flow cookie, so the one callback address
/// registered with Google can finish either job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FlowPurpose {
    /// Signing in to Sesh.
    SignIn,
    /// Connecting the person's Google Calendar.
    Calendar,
}

impl FlowPurpose {
    /// The value stored in the flow cookie.
    const fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "signin",
            Self::Calendar => "calendar",
        }
    }

    /// Reads a stored value back.
    fn from_token(value: &str) -> Option<Self> {
        match value {
            "signin" => Some(Self::SignIn),
            "calendar" => Some(Self::Calendar),
            _ => None,
        }
    }
}

/// One Google round trip in progress, carried in a short-lived signed cookie between leaving
/// for Google and coming back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SignInFlow {
    /// Unguessable value Google echoes back, tying the return trip to this browser.
    pub state: String,
    /// Unguessable value Google puts in the ID token, so an old token cannot be replayed.
    pub nonce: String,
    /// Where to go afterwards (already validated).
    pub next: String,
    /// Whether this trip signs in or connects Google Calendar.
    pub purpose: FlowPurpose,
}

impl SignInFlow {
    /// Starts a sign-in that returns to `next` afterwards.
    #[must_use]
    pub fn start(secret: &[u8; 32], next: &str) -> Self {
        Self::start_for(secret, next, FlowPurpose::SignIn)
    }

    /// Starts connecting Google Calendar, returning to `next` afterwards.
    #[must_use]
    pub fn start_calendar(secret: &[u8; 32], next: &str) -> Self {
        Self::start_for(secret, next, FlowPurpose::Calendar)
    }

    fn start_for(secret: &[u8; 32], next: &str, purpose: FlowPurpose) -> Self {
        Self {
            state: fresh_token(secret, b"state"),
            nonce: fresh_token(secret, b"nonce"),
            next: safe_next(Some(next)).to_owned(),
            purpose,
        }
    }

    /// Serializes and signs the flow into a `Set-Cookie` header scoped to `/auth/google`.
    #[must_use]
    pub fn to_set_cookie_header(&self, secret: &[u8; 32], now: Timestamp, mode: RunMode) -> String {
        let payload = format!(
            "{}.{}.{}.{}.{}",
            self.state,
            self.nonce,
            encode_hex(self.next.as_bytes()),
            self.purpose.as_str(),
            now.as_secs()
        );
        let sig_hex = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        format!(
            "{SIGN_IN_FLOW_COOKIE}={payload}.{sig_hex}; Path=/auth/google; HttpOnly; SameSite=Lax; Max-Age={SIGN_IN_FLOW_SECS}{}",
            secure_attribute(mode)
        )
    }

    /// Returns a `Set-Cookie` header value that deletes the flow cookie.
    #[must_use]
    pub fn clear_cookie_header(mode: RunMode) -> String {
        format!(
            "{SIGN_IN_FLOW_COOKIE}=; Path=/auth/google; HttpOnly; SameSite=Lax; Max-Age=0{}",
            secure_attribute(mode)
        )
    }

    /// Reads the flow back, if the cookie is present, correctly signed, and under 10 minutes old.
    #[must_use]
    pub fn from_headers(headers: &HeaderMap, secret: &[u8; 32], now: Timestamp) -> Option<Self> {
        let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
        let value = cookie_header.split(';').find_map(|part| {
            part.trim()
                .strip_prefix(SIGN_IN_FLOW_COOKIE)
                .and_then(|rest| rest.strip_prefix('='))
        })?;
        let mut parts = value.split('.');
        let (
            Some(state),
            Some(nonce),
            Some(next_hex),
            Some(purpose),
            Some(issued_str),
            Some(sig_hex),
            None,
        ) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        )
        else {
            return None;
        };
        let payload = format!("{state}.{nonce}.{next_hex}.{purpose}.{issued_str}");
        let expected = encode_hex(&hmac_sha256(secret, payload.as_bytes()));
        if !constant_time_eq(sig_hex.as_bytes(), expected.as_bytes()) {
            return None;
        }
        let issued: u64 = issued_str.parse().ok()?;
        if issued > now.as_secs().saturating_add(CLOCK_SKEW_SECS)
            || now.as_secs().saturating_sub(issued) > SIGN_IN_FLOW_SECS
        {
            return None;
        }
        let next = String::from_utf8(decode_hex(next_hex)?).ok()?;
        Some(Self {
            state: state.to_owned(),
            nonce: nonce.to_owned(),
            next: safe_next(Some(&next)).to_owned(),
            purpose: FlowPurpose::from_token(purpose)?,
        })
    }
}

/// Reads one cookie's value from the request.
#[must_use]
pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| part.trim().strip_prefix(name)?.strip_prefix('='))
}

/// Signs `payload` with the server secret, as hex, for a cookie the server reads back.
#[must_use]
pub(crate) fn signature(secret: &[u8; 32], payload: &str) -> String {
    encode_hex(&hmac_sha256(secret, payload.as_bytes()))
}

/// Whether `sig_hex` is the server's signature of `payload`, compared in constant time.
#[must_use]
pub(crate) fn signed_by_server(secret: &[u8; 32], payload: &str, sig_hex: &str) -> bool {
    constant_time_eq(sig_hex.as_bytes(), signature(secret, payload).as_bytes())
}

/// Makes an unguessable token: an HMAC, under the server secret, of a counter and the
/// current time. Nobody without the secret can predict it.
fn fresh_token(secret: &[u8; 32], label: &[u8]) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let mut message = Vec::with_capacity(label.len().saturating_add(24));
    message.extend_from_slice(label);
    message.extend_from_slice(&count.to_le_bytes());
    message.extend_from_slice(&nanos.to_le_bytes());
    encode_hex(&hmac_sha256(secret, &message))
}

/// Returns `next` when it is a same-site path, or `/` otherwise, so sign-in can never
/// redirect someone to another website.
#[must_use]
pub fn safe_next(next: Option<&str>) -> &str {
    match next {
        Some(path)
            if path.starts_with('/')
                && !path.starts_with("//")
                && !path.contains('\\')
                && path.len() <= 512
                && !path.chars().any(char::is_control) =>
        {
            path
        }
        Some(_) | None => "/",
    }
}

/// Validates that an email address is a well-formed `@iitgn.ac.in` address.
///
/// # Errors
///
/// Returns [`AppError::NonIitgnAccount`] if the domain is not `iitgn.ac.in` or the local part is invalid.
pub fn verify_iitgn_email(raw_email: &str) -> Result<String, AppError> {
    let normalized = raw_email.trim().to_ascii_lowercase();
    let Some(local_part) = normalized.strip_suffix(IITGN_EMAIL_DOMAIN) else {
        return Err(AppError::NonIitgnAccount);
    };
    if local_part.is_empty() || local_part.contains('@') || local_part.contains(char::is_whitespace)
    {
        return Err(AppError::NonIitgnAccount);
    }
    Ok(normalized)
}

/// Cookie attribute that keeps a cookie on HTTPS in production; empty in development so
/// cookies work on `http://localhost`.
#[must_use]
pub const fn secure_attribute(mode: RunMode) -> &'static str {
    match mode {
        RunMode::Production => "; Secure",
        RunMode::Development => "",
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&l, &r) in left.iter().zip(right.iter()) {
        diff |= l ^ r;
    }
    diff == 0
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for &b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub(crate) fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len().wrapping_div(2));
    let mut idx = 0_usize;
    while idx < bytes.len() {
        let hi = decode_nibble(*bytes.get(idx)?)?;
        let lo = decode_nibble(*bytes.get(idx.saturating_add(1))?)?;
        out.push((hi << 4_u32) | lo);
        idx = idx.saturating_add(2);
    }
    Some(out)
}

const fn decode_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
        b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
        b'A'..=b'F' => Some(byte.saturating_sub(b'A').saturating_add(10)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: [u8; 32] = [7_u8; 32];
    const ISSUED: Timestamp = Timestamp::from_secs(1_800_000_000);

    fn cookie_request(set_cookie: &str) -> HeaderMap {
        let pair = set_cookie.split(';').next().unwrap_or_default();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, pair.parse().expect("valid cookie header"));
        headers
    }

    fn issued_cookie() -> String {
        AuthSession::from_iitgn_signin("asha@iitgn.ac.in", "Asha", &SECRET)
            .expect("valid account")
            .to_set_cookie_header(&SECRET, ISSUED, RunMode::Development)
    }

    #[test]
    fn from_headers_valid_cookie_returns_session() {
        // Arrange
        let headers = cookie_request(&issued_cookie());

        // Act
        let session = AuthSession::from_headers(&headers, &SECRET, ISSUED.plus_mins(5));

        // Assert
        assert_eq!(
            session.map(|s| s.first_name.as_str().to_owned()),
            Some(String::from("Asha")),
            "a fresh, correctly signed cookie is accepted"
        );
    }

    #[test]
    fn from_headers_edited_name_is_rejected() {
        // Arrange: swap the signed name for "Eve" while keeping the old signature.
        let cookie = issued_cookie();
        let forged = cookie.replacen(&encode_hex(b"Asha"), &encode_hex(b"Eve"), 1);

        // Act
        let session = AuthSession::from_headers(&cookie_request(&forged), &SECRET, ISSUED);

        // Assert
        assert!(
            session.is_none(),
            "any edit to a signed cookie invalidates it"
        );
    }

    #[test]
    fn from_headers_after_seven_days_is_rejected() {
        // Arrange
        let headers = cookie_request(&issued_cookie());

        // Act
        let last_second =
            AuthSession::from_headers(&headers, &SECRET, ISSUED.plus_secs(SESSION_MAX_AGE_SECS));
        let expired = AuthSession::from_headers(
            &headers,
            &SECRET,
            ISSUED.plus_secs(SESSION_MAX_AGE_SECS.saturating_add(1)),
        );

        // Assert
        assert!(last_second.is_some(), "a session lasts the full 7 days");
        assert!(expired.is_none(), "the server ends sessions after 7 days");
    }

    #[test]
    fn from_headers_issued_in_the_future_is_rejected() {
        // Arrange
        let headers = cookie_request(&issued_cookie());

        // Act
        let session = AuthSession::from_headers(&headers, &SECRET, ISSUED.minus_secs(3_600));

        // Assert
        assert!(
            session.is_none(),
            "a cookie claiming a future issue time is not trusted"
        );
    }

    #[test]
    fn safe_next_other_sites_fall_back_to_root() {
        // Act
        let targets = [
            safe_next(Some("https://evil.example")),
            safe_next(Some("//evil.example")),
            safe_next(Some("/\\evil.example")),
            safe_next(None),
        ];

        // Assert
        for target in targets {
            assert_eq!(target, "/", "sign-in never redirects off the site");
        }
        assert_eq!(
            safe_next(Some("/sesh/4")),
            "/sesh/4",
            "local paths are kept so shared links work"
        );
    }

    #[test]
    fn verify_iitgn_email_lookalike_addresses_are_rejected() {
        // Act
        let lookalikes = [
            "someone@iitgn.ac.in.evil.com",
            "someone@mail.iitgn.ac.in",
            "@iitgn.ac.in",
            "some one@iitgn.ac.in",
            "a@b@iitgn.ac.in",
        ];

        // Assert
        for email in lookalikes {
            assert!(
                verify_iitgn_email(email).is_err(),
                "only plain @iitgn.ac.in addresses are accepted"
            );
        }
        assert!(
            verify_iitgn_email("  Asha.R@IITGN.ac.in ").is_ok(),
            "case and surrounding spaces do not matter"
        );
    }
}
