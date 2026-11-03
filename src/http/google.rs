//! Sign in with Google, restricted to IITGN accounts.
//!
//! Uses the OAuth 2.0 authorization code flow. The ID token arrives straight from Google's
//! token endpoint over TLS, which OIDC accepts in place of checking its signature,
//! so no signing keys are fetched. Every claim that matters is still checked. The email is
//! read once to confirm the account and then dropped; Sesh keeps only an opaque ID derived
//! from Google's stable account ID, plus the first name.

use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use crate::config::GoogleConfig;
use crate::domain::types::Timestamp;
use crate::views::layout::encode_query_value;

/// The Google Workspace domain whose accounts may sign in.
pub const IITGN_DOMAIN: &str = "iitgn.ac.in";

/// Issuer values Google uses in ID tokens.
const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

/// Longest wait for Google's token endpoint.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(10);

/// Why a Google sign-in did not complete. Display messages are written for the person
/// signing in.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GoogleError {
    /// The request to Google failed (network, TLS, or timeout).
    #[error("google could not be reached, so try again")]
    Unreachable(#[source] Box<ureq::Error>),
    /// Google refused the code: `invalid_grant` when it was already used or expired, and
    /// `redirect_uri_mismatch` or `invalid_client` when the OAuth client is misconfigured.
    #[error("google did not accept this sign-in, so try again")]
    Rejected {
        /// HTTP status Google returned.
        status: u16,
        /// Google's OAuth error code, for the operator's logs.
        reason: Box<str>,
    },
    /// Google's reply was not the ID token Sesh expects.
    #[error("google's reply could not be read, so try again")]
    Malformed,
    /// The token was meant for another app, came from elsewhere, or was stale.
    #[error("that sign-in could not be verified, so try again")]
    Untrusted,
    /// The account is not an IITGN account.
    #[error("only @iitgn.ac.in accounts can sign in")]
    NotIitgn,
    /// Google has not verified the account's email address.
    #[error("this google account's email is not verified yet")]
    Unverified,
}

/// A verified IITGN Google account, reduced to what Sesh needs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct VerifiedAccount {
    /// Google's stable account ID (`sub`), used only to derive the opaque user ID.
    pub subject: String,
    /// The best available first name.
    pub first_name: String,
    /// Google profile photo URL (`https://*.googleusercontent.com/...`), when provided.
    pub picture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    id_token: String,
}

/// Google's reply when the token endpoint refuses a code.
#[derive(Debug, Default, Deserialize)]
struct TokenError {
    #[serde(default)]
    error: String,
}

/// The ID token claims Sesh checks.
#[derive(Debug, Deserialize)]
struct IdClaims {
    iss: String,
    aud: String,
    sub: String,
    exp: u64,
    #[serde(default)]
    email: String,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    hd: String,
    #[serde(default)]
    given_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    picture: String,
    #[serde(default)]
    nonce: String,
}

/// Builds the address that starts Google sign-in. `hd` limits the account chooser to IITGN
/// accounts; the domain is checked again on return, since the hint alone proves nothing.
#[must_use]
pub fn authorize_url(config: &GoogleConfig, state: &str, nonce: &str) -> String {
    format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={}&nonce={}&hd={IITGN_DOMAIN}&prompt=select_account",
        config.authorize_url,
        encode_query_value(&config.client_id),
        encode_query_value(&config.redirect_uri),
        encode_query_value(state),
        encode_query_value(nonce)
    )
}

/// Trades the one-time `code` from Google for an ID token. The blocking HTTPS request runs
/// on tokio's blocking pool so it never stalls request handling.
///
/// # Errors
///
/// Returns [`GoogleError`] if Google cannot be reached, refuses the code, or replies with
/// something other than an ID token.
pub async fn exchange_code(config: &GoogleConfig, code: &str) -> Result<String, GoogleError> {
    let config = config.clone();
    let code = code.to_owned();
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TOKEN_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        let mut response = agent
            .post(&config.token_url)
            .send_form([
                ("code", code.as_str()),
                ("client_id", config.client_id.as_str()),
                ("client_secret", config.client_secret.as_str()),
                ("redirect_uri", config.redirect_uri.as_str()),
                ("grant_type", "authorization_code"),
            ])
            .map_err(|err| GoogleError::Unreachable(Box::new(err)))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|err| GoogleError::Unreachable(Box::new(err)))?;
        if status != 200 {
            let reply: TokenError = serde_json::from_str(&body).unwrap_or_default();
            return Err(GoogleError::Rejected {
                status,
                reason: reply.error.into_boxed_str(),
            });
        }
        let parsed: TokenResponse =
            serde_json::from_str(&body).map_err(|_parse_err| GoogleError::Malformed)?;
        Ok(parsed.id_token)
    })
    .await
    .map_err(|_join_err| GoogleError::Malformed)?
}

/// Checks an ID token received directly from Google: issuer, audience, expiry, the nonce
/// from this sign-in, a verified email, and the IITGN domain.
///
/// # Errors
///
/// Returns [`GoogleError`] describing the first check that failed.
pub fn verify_id_token(
    id_token: &str,
    client_id: &str,
    nonce: &str,
    now: Timestamp,
) -> Result<VerifiedAccount, GoogleError> {
    let mut parts = id_token.split('.');
    let (Some(_header), Some(payload), Some(_signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(GoogleError::Malformed);
    };
    let bytes = decode_base64_url(payload).ok_or(GoogleError::Malformed)?;
    let claims: IdClaims =
        serde_json::from_slice(&bytes).map_err(|_parse_err| GoogleError::Malformed)?;

    if !ISSUERS.contains(&claims.iss.as_str())
        || claims.aud != client_id
        || claims.exp <= now.as_secs()
        || nonce.is_empty()
        || claims.nonce != nonce
        || claims.sub.is_empty()
    {
        return Err(GoogleError::Untrusted);
    }
    if !claims.email_verified {
        return Err(GoogleError::Unverified);
    }
    let email = claims.email.trim().to_ascii_lowercase();
    let on_domain = email
        .strip_suffix(IITGN_DOMAIN)
        .and_then(|rest| rest.strip_suffix('@'))
        .is_some_and(|local| !local.is_empty() && !local.contains('@'));
    if !claims.hd.eq_ignore_ascii_case(IITGN_DOMAIN) || !on_domain {
        return Err(GoogleError::NotIitgn);
    }

    Ok(VerifiedAccount {
        subject: claims.sub,
        first_name: first_name(&claims.given_name, &claims.name, &email),
        picture: clean_google_picture(&claims.picture),
    })
}

/// Validates a Google profile avatar URL so only safe `googleusercontent.com` HTTPS URLs are kept.
fn clean_google_picture(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    let rest = trimmed.strip_prefix("https://")?;
    let host = rest.split('/').next()?;
    let valid_host = host == "googleusercontent.com"
        || host
            .strip_suffix(".googleusercontent.com")
            .is_some_and(|sub| {
                !sub.is_empty()
                    && sub
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
            });
    valid_host.then(|| trimmed.to_owned())
}

/// Picks a first name: Google's given name, else the first word of the full name, else
/// the first part of the email address, capitalised.
fn first_name(given_name: &str, name: &str, email: &str) -> String {
    let given = given_name.split_whitespace().next().unwrap_or_default();
    if !given.is_empty() {
        return given.to_owned();
    }
    let from_name = name.split_whitespace().next().unwrap_or_default();
    if !from_name.is_empty() {
        return from_name.to_owned();
    }
    let local = email
        .split('@')
        .next()
        .and_then(|part| part.split(['.', '_', '-']).next())
        .unwrap_or_default();
    let mut chars = local.chars();
    chars.next().map_or_else(
        || String::from("Friend"),
        |first| {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(chars.as_str());
            out
        },
    )
}

/// Decodes unpadded base64url, the encoding of JWT segments.
fn decode_base64_url(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len().saturating_mul(3).wrapping_div(4));
    let mut buffer = 0_u32;
    let mut bits = 0_u32;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte.saturating_sub(b'A'),
            b'a'..=b'z' => byte.saturating_sub(b'a').saturating_add(26),
            b'0'..=b'9' => byte.saturating_sub(b'0').saturating_add(52),
            b'-' => 62,
            b'_' => 63,
            b'=' => continue,
            _ => return None,
        };
        buffer = (buffer << 6_u32) | u32::from(value);
        bits = bits.saturating_add(6);
        if bits >= 8 {
            bits = bits.saturating_sub(8);
            out.push(u8::try_from((buffer >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = "client-123.apps.googleusercontent.com";
    const NOW: Timestamp = Timestamp::from_secs(1_800_000_000);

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

    fn token(claims: &serde_json::Value) -> String {
        format!(
            "{}.{}.signature",
            encode_base64_url(br#"{"alg":"RS256"}"#),
            encode_base64_url(claims.to_string().as_bytes())
        )
    }

    fn set_claim(claims: &mut serde_json::Value, key: &str, value: serde_json::Value) {
        if let Some(object) = claims.as_object_mut() {
            object.insert(key.to_owned(), value);
        }
    }

    fn good_claims() -> serde_json::Value {
        serde_json::json!({
            "iss": "https://accounts.google.com",
            "aud": CLIENT,
            "sub": "1234567890",
            "exp": NOW.plus_secs(600).as_secs(),
            "email": "asha.r@iitgn.ac.in",
            "email_verified": true,
            "hd": "iitgn.ac.in",
            "given_name": "Asha",
            "nonce": "nonce-1",
        })
    }

    #[test]
    fn verify_id_token_good_iitgn_account_is_accepted() {
        // Act
        let account = verify_id_token(&token(&good_claims()), CLIENT, "nonce-1", NOW);

        // Assert
        let account = account.expect("a valid IITGN token is accepted");
        assert_eq!(
            account.subject, "1234567890",
            "the stable account ID is kept"
        );
        assert_eq!(account.first_name, "Asha", "the given name is used");
    }

    #[test]
    fn verify_id_token_outside_iitgn_is_rejected() {
        // Arrange
        let mut claims = good_claims();
        set_claim(&mut claims, "email", serde_json::json!("asha@gmail.com"));
        set_claim(&mut claims, "hd", serde_json::json!(""));

        // Act
        let result = verify_id_token(&token(&claims), CLIENT, "nonce-1", NOW);

        // Assert
        assert!(
            matches!(result, Err(GoogleError::NotIitgn)),
            "only IITGN accounts may sign in"
        );
    }

    #[test]
    fn verify_id_token_lookalike_domain_is_rejected() {
        // Arrange
        let mut claims = good_claims();
        set_claim(
            &mut claims,
            "email",
            serde_json::json!("asha@notiitgn.ac.in"),
        );

        // Act
        let result = verify_id_token(&token(&claims), CLIENT, "nonce-1", NOW);

        // Assert
        assert!(
            matches!(result, Err(GoogleError::NotIitgn)),
            "an address that merely ends in iitgn.ac.in is not an IITGN account"
        );
    }

    #[test]
    fn verify_id_token_wrong_audience_nonce_or_expiry_is_untrusted() {
        // Arrange
        let mut other_app = good_claims();
        set_claim(&mut other_app, "aud", serde_json::json!("someone-else"));
        let mut expired = good_claims();
        set_claim(
            &mut expired,
            "exp",
            serde_json::json!(NOW.minus_secs(1).as_secs()),
        );

        // Act
        let results = [
            verify_id_token(&token(&other_app), CLIENT, "nonce-1", NOW),
            verify_id_token(&token(&good_claims()), CLIENT, "replayed-nonce", NOW),
            verify_id_token(&token(&expired), CLIENT, "nonce-1", NOW),
        ];

        // Assert
        for result in results {
            assert!(
                matches!(result, Err(GoogleError::Untrusted)),
                "tokens for another app, another sign-in, or past expiry are refused"
            );
        }
    }

    #[test]
    fn verify_id_token_unverified_email_is_rejected() {
        // Arrange
        let mut claims = good_claims();
        set_claim(&mut claims, "email_verified", serde_json::json!(false));

        // Act
        let result = verify_id_token(&token(&claims), CLIENT, "nonce-1", NOW);

        // Assert
        assert!(
            matches!(result, Err(GoogleError::Unverified)),
            "an unverified email cannot prove IITGN membership"
        );
    }

    #[test]
    fn first_name_falls_back_to_name_then_email() {
        // Act and assert
        assert_eq!(
            first_name("", "Rohan Mehta", "r.m@iitgn.ac.in"),
            "Rohan",
            "the full name's first word is used when there is no given name"
        );
        assert_eq!(
            first_name("", "", "priya.s@iitgn.ac.in"),
            "Priya",
            "the email's first part is used as a last resort"
        );
    }

    #[test]
    fn decode_base64_url_round_trips_every_length() {
        for len in 0..12_usize {
            // Arrange
            let bytes: Vec<u8> = (0..len)
                .map(|i| u8::try_from(i.wrapping_mul(37)).unwrap_or(7))
                .collect();

            // Act
            let decoded = decode_base64_url(&encode_base64_url(&bytes));

            // Assert
            assert_eq!(decoded, Some(bytes), "decoding undoes encoding");
        }
    }
}
