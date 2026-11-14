//! Sesh: Ephemeral in-person campus board for IITGN.

pub mod config;
pub mod domain;
pub mod error;
pub mod http;
pub mod server;
pub mod state;
pub mod views;

pub use config::AppConfig;
pub use error::AppError;
pub use http::build_router;
pub use state::AppState;
