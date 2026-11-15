//! HTTP routing, IITGN authentication, PWA assets, and Server-Sent Events endpoints.

pub mod auth;
pub mod feedback;
pub mod google;
pub mod google_calendar;
pub mod pwa;
pub mod routes;
pub mod sse;

pub use auth::AuthSession;
pub use routes::build_router;
