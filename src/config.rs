//! Application configuration loaded from environment variables.

use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use thiserror::Error;

/// Secrets shorter than this are rejected in production.
const MIN_SECRET_CHARS: usize = 32;

/// Fixed secret used only in development so local sessions survive restarts.
const DEV_SECRET: &str = "sesh-local-development-secret-not-for-production";

/// Whether the server runs for real users or for local development.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RunMode {
    /// Real deployment: HTTPS-only cookies, no development sign-in, a configured secret.
    Production,
    /// Local development: the email sign-in form is enabled and cookies work over plain HTTP.
    Development,
}

/// Google's OAuth 2.0 authorization endpoint.
const GOOGLE_AUTHORIZE_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";

/// Google's OAuth 2.0 token endpoint.
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// Google's endpoint for withdrawing a grant.
const GOOGLE_REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

/// Base address of the Google Calendar API.
const GOOGLE_CALENDAR_API_URL: &str = "https://www.googleapis.com/calendar/v3";

/// Settings for signing in with Google.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GoogleConfig {
    /// OAuth client ID from the Google Cloud console.
    pub client_id: String,
    /// OAuth client secret from the Google Cloud console.
    pub client_secret: String,
    /// Where Google sends people back: `{public_url}/auth/google/callback`.
    pub redirect_uri: String,
    /// Google's authorization endpoint (overridable for tests).
    pub authorize_url: String,
    /// Google's token endpoint (overridable for tests).
    pub token_url: String,
    /// Google's grant revocation endpoint (overridable for tests).
    pub revoke_url: String,
    /// Base address of the Google Calendar API (overridable for tests).
    pub calendar_api_url: String,
}

impl GoogleConfig {
    /// Creates Google settings for a client, using Google's real endpoints.
    #[must_use]
    pub fn new(client_id: &str, client_secret: &str, public_url: &str) -> Self {
        Self {
            client_id: client_id.to_owned(),
            client_secret: client_secret.to_owned(),
            redirect_uri: format!("{public_url}/auth/google/callback"),
            authorize_url: String::from(GOOGLE_AUTHORIZE_URL),
            token_url: String::from(GOOGLE_TOKEN_URL),
            revoke_url: String::from(GOOGLE_REVOKE_URL),
            calendar_api_url: String::from(GOOGLE_CALENDAR_API_URL),
        }
    }

    /// Points the sign-in flow at other endpoints, such as a local stand-in during tests.
    #[must_use]
    pub fn with_endpoints(self, authorize_url: &str, token_url: &str) -> Self {
        Self {
            authorize_url: authorize_url.to_owned(),
            token_url: token_url.to_owned(),
            ..self
        }
    }

    /// Points calendar sync at other endpoints, such as a local stand-in during tests.
    #[must_use]
    pub fn with_calendar_endpoints(self, revoke_url: &str, calendar_api_url: &str) -> Self {
        Self {
            revoke_url: revoke_url.to_owned(),
            calendar_api_url: calendar_api_url.to_owned(),
            ..self
        }
    }
}

/// Runtime configuration for the Sesh HTTP server and domain engine.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AppConfig {
    /// Socket address to bind the HTTP listener to.
    pub bind_addr: SocketAddr,
    /// Server-side secret key used for HMAC session signing, opaque user IDs, and arrival codes.
    pub hmac_secret: [u8; 32],
    /// Google sign-in, when a client ID and secret are configured.
    pub google: Option<GoogleConfig>,
    /// The address people use to reach Sesh, without a trailing slash; used in sign-in
    /// redirects and calendar links.
    pub public_url: String,
    /// Production or development behavior.
    pub mode: RunMode,
    /// Whether to post the three demo seshes at startup.
    pub seed_demo_seshes: bool,
    /// Whether visitors who are not signed in become new guests, so a public preview opens
    /// with no sign-in screen. Production ignores it; see [`AppConfig::signs_in_guests`].
    pub preview: bool,
    /// Where anonymous daily totals are saved; `None` keeps them in memory only.
    pub daily_totals_path: Option<PathBuf>,
    /// Where the live board waits across a restart; `None` starts empty every time.
    pub board_snapshot_path: Option<PathBuf>,
    /// Where the calendar links of people with Google Calendar sync on are kept; `None` keeps
    /// them in memory only, so sync turns off at every restart.
    pub calendar_links_path: Option<PathBuf>,
    /// Where pilot feedback notes are sent, such as a Google Sheet's Apps Script web app;
    /// `None` hides the feedback box.
    pub feedback_url: Option<String>,
    /// A shared secret sent with every note, so the receiving sheet can refuse notes that
    /// did not come from Sesh; `None` sends notes without one.
    pub feedback_secret: Option<String>,
}

/// Reasons the server refuses to start with the current environment.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// Production needs a secret so sessions and arrival codes cannot be forged.
    #[error("SESH_HMAC_SECRET must be set in production (or set SESH_DEV=1 for local development)")]
    MissingSecret,
    /// A short secret would make session cookies guessable.
    #[error("SESH_HMAC_SECRET must be at least {MIN_SECRET_CHARS} characters")]
    WeakSecret,
    /// Google sign-in needs both halves of the OAuth client.
    #[error("set both GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET, or neither")]
    IncompleteGoogle,
    /// Production links and secure cookies need the public HTTPS address.
    #[error("SESH_PUBLIC_URL must be set to the https:// address of the site in production")]
    MissingPublicUrl,
    /// Feedback notes must not travel over plain HTTP in production.
    #[error("SESH_FEEDBACK_URL must be an https:// address in production")]
    InsecureFeedbackUrl,
}

impl AppConfig {
    /// Builds the configuration from CLI arguments (`--port 4000` or `4000`) and environment
    /// variables: `PORT`, `HOST`, `SESH_DEV`, `SESH_HMAC_SECRET`, `SESH_PUBLIC_URL`,
    /// `SESH_DEMO_SESHES`, `SESH_PREVIEW`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`,
    /// `SESH_DAILY_TOTALS_PATH`, `SESH_SNAPSHOT_PATH`, `SESH_FEEDBACK_URL`, and
    /// `SESH_FEEDBACK_SECRET`.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if production lacks a strong secret, an `https://` public
    /// URL, or an `https://` feedback address, or if only half of the Google client is set.
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = parse_cli_port()
            .or_else(|| env::var("PORT").ok()?.parse().ok())
            .unwrap_or(3000);
        let host = env::var("HOST")
            .ok()
            .and_then(|val| val.parse::<IpAddr>().ok())
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));

        let mode = if env_flag("SESH_DEV") {
            RunMode::Development
        } else {
            RunMode::Production
        };

        let secret = match (env::var("SESH_HMAC_SECRET"), mode) {
            (Ok(val), _) if val.trim().chars().count() >= MIN_SECRET_CHARS => val,
            (Ok(_), RunMode::Production) => return Err(ConfigError::WeakSecret),
            (Err(_), RunMode::Production) => return Err(ConfigError::MissingSecret),
            (Ok(_) | Err(_), RunMode::Development) => String::from(DEV_SECRET),
        };

        let public_url = match (env_value("SESH_PUBLIC_URL"), mode) {
            (Some(url), RunMode::Development) => url,
            (Some(url), RunMode::Production) if url.starts_with("https://") => url,
            (Some(_) | None, RunMode::Production) => return Err(ConfigError::MissingPublicUrl),
            (None, RunMode::Development) => format!("http://localhost:{port}"),
        };
        let public_url = public_url.trim_end_matches('/').to_owned();

        let google = match (
            env_value("GOOGLE_CLIENT_ID"),
            env_value("GOOGLE_CLIENT_SECRET"),
        ) {
            (Some(client_id), Some(client_secret)) => {
                Some(GoogleConfig::new(&client_id, &client_secret, &public_url))
            }
            (None, None) => None,
            (Some(_), None) | (None, Some(_)) => return Err(ConfigError::IncompleteGoogle),
        };

        let daily_totals_path = Some(
            env::var("SESH_DAILY_TOTALS_PATH")
                .map_or_else(|_| PathBuf::from("logs/daily_totals.json"), PathBuf::from),
        );
        let board_snapshot_path = Some(
            env::var("SESH_SNAPSHOT_PATH")
                .map_or_else(|_| PathBuf::from("logs/board_snapshot.json"), PathBuf::from),
        );
        // Beside the daily totals unless set, so a server needs no new setting for it.
        let calendar_links_path = env::var("SESH_CALENDAR_LINKS_PATH").map_or_else(
            |_| {
                daily_totals_path
                    .as_deref()
                    .map(|totals| totals.with_file_name("calendar_links.json"))
            },
            |path| Some(PathBuf::from(path)),
        );
        let feedback_url = match (env_value("SESH_FEEDBACK_URL"), mode) {
            (Some(url), RunMode::Production) if !url.starts_with("https://") => {
                return Err(ConfigError::InsecureFeedbackUrl);
            }
            (url, RunMode::Production | RunMode::Development) => url,
        };

        Ok(Self {
            bind_addr: SocketAddr::new(host, port),
            hmac_secret: derive_key_bytes(secret.trim()),
            google,
            public_url,
            mode,
            seed_demo_seshes: env_flag("SESH_DEMO_SESHES"),
            preview: env_flag("SESH_PREVIEW"),
            daily_totals_path,
            board_snapshot_path,
            calendar_links_path,
            feedback_url,
            feedback_secret: env_value("SESH_FEEDBACK_SECRET"),
        })
    }

    /// Creates a deterministic development configuration for automated tests, with nothing
    /// written to disk and Google sign-in off.
    #[must_use]
    pub fn for_testing() -> Self {
        Self {
            bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            hmac_secret: [0x5a_u8; 32],
            google: None,
            public_url: String::from("http://localhost"),
            mode: RunMode::Development,
            seed_demo_seshes: false,
            preview: false,
            daily_totals_path: None,
            board_snapshot_path: None,
            calendar_links_path: None,
            feedback_url: None,
            feedback_secret: None,
        }
    }

    /// Returns `true` when the development email sign-in is available.
    #[must_use]
    pub const fn allows_dev_sign_in(&self) -> bool {
        matches!(self.mode, RunMode::Development)
    }

    /// Returns `true` when visitors who are not signed in become new guests. Only development
    /// mode honours `SESH_PREVIEW`, so production always asks for an account.
    #[must_use]
    pub const fn signs_in_guests(&self) -> bool {
        self.preview && self.allows_dev_sign_in()
    }
}

/// Reads a non-empty, trimmed environment value.
fn env_value(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|val| val.trim().to_owned())
        .filter(|val| !val.is_empty())
}

/// Reads a boolean environment flag: `1`, `true`, or `yes` turn it on.
fn env_flag(name: &str) -> bool {
    env::var(name).is_ok_and(|val| matches!(val.trim(), "1" | "true" | "TRUE" | "yes"))
}

fn parse_cli_port() -> Option<u16> {
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--port" || arg == "-p" {
            return args.next()?.parse::<u16>().ok();
        }
        if let Some(val) = arg.strip_prefix("--port=") {
            return val.parse::<u16>().ok();
        }
        if let Ok(port) = arg.parse::<u16>() {
            return Some(port);
        }
    }
    None
}

fn derive_key_bytes(input: &str) -> [u8; 32] {
    use sha2::{Digest as _, Sha256};

    let digest = Sha256::digest(input.as_bytes());
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    out
}
