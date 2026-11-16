//! Unified application and domain error types.

use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use thiserror::Error;

use crate::views::layout::Theme;

/// Domain and HTTP error variants for Sesh.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AppError {
    /// Sign-in attempted with an account outside IITGN.
    #[error("only @iitgn.ac.in accounts can sign in")]
    NonIitgnAccount,

    /// Input validation failed on a form or domain boundary.
    #[error("{0}")]
    Validation(String),

    /// Requested sesh or seat does not exist or has already ended.
    #[error("{0}")]
    NotFound(String),

    /// Action violates a sesh or seat state machine invariant.
    #[error("{0}")]
    Conflict(String),

    /// Action attempted by a user who is not the host or seat owner.
    #[error("you do not have permission to perform this action")]
    Forbidden,

    /// Internal server or persistence failure.
    #[error("internal server error")]
    Internal(String),
}

impl AppError {
    /// Maps the error variant to its corresponding HTTP status code.
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match *self {
            Self::NonIitgnAccount | Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        if matches!(self, Self::Internal(_)) {
            tracing::error!(error = %self, "request failed with internal error");
        } else {
            tracing::debug!(status = %status.as_u16(), error = %self, "request rejected");
        }
        // Handler errors carry no request, so this rare page keeps the dark start. Missing pages
        // and refused posts know the browser's choice and render in it.
        let body =
            crate::views::layout::render_error_page(status, &self.to_string(), Theme::default());
        (status, Html(body)).into_response()
    }
}
