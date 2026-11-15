//! Passes pilot feedback on to the team, such as to a Google Sheet, with nothing that says
//! who sent it.
//!
//! The note is posted as `{"message": "..."}` to the configured address and is never kept
//! by Sesh. When a shared secret is configured it travels in the same body as `"secret"`,
//! so the receiver can refuse notes from anywhere else. The intended receiver is
//! `deploy/feedback-sheet.gs`, a Google Apps Script web app that adds each note to a sheet.

use std::time::Duration;

use serde::Serialize;
use thiserror::Error;

use crate::domain::FeedbackMessage;

/// How long passing on one note may take before the sender is told it did not go through.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// Why a note could not be passed on.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum FeedbackError {
    /// The address could not be reached or did not answer in time.
    #[error("the feedback address could not be reached")]
    Unreachable(#[source] Box<ureq::Error>),
    /// The address answered, but not with success.
    #[error("the feedback address answered with status {status}")]
    Refused {
        /// HTTP status of the final reply.
        status: u32,
    },
    /// The note could not be prepared or the sending task stopped.
    #[error("the feedback note could not be sent")]
    Failed,
}

/// Everything the receiver gets: the note and, when configured, the shared secret. Never a
/// name, account, or time.
#[derive(Debug, Serialize)]
struct Payload<'a> {
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<&'a str>,
}

/// Posts `message` to `url`, with `secret` when one is configured.
///
/// The blocking HTTPS request runs on tokio's blocking pool so it never stalls request
/// handling. Redirects are followed, as Apps Script web apps answer a post with one.
///
/// # Errors
///
/// Returns [`FeedbackError`] if the address cannot be reached in time or does not answer
/// with a success status.
pub async fn send(
    url: &str,
    secret: Option<&str>,
    message: &FeedbackMessage,
) -> Result<(), FeedbackError> {
    let body = serde_json::to_string(&Payload {
        message: message.as_str(),
        secret,
    })
    .map_err(|_json_err| FeedbackError::Failed)?;
    let url = url.to_owned();
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(SEND_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        let response = agent
            .post(&url)
            .header("content-type", "application/json")
            .send(body)
            .map_err(|err| FeedbackError::Unreachable(Box::new(err)))?;
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(FeedbackError::Refused {
                status: u32::from(status.as_u16()),
            })
        }
    })
    .await
    .map_err(|_join_err| FeedbackError::Failed)?
}
