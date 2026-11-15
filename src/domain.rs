//! Core domain types, arrival code engine, and ephemeral board state machine.

pub mod ask;
pub mod board;
pub mod code;
pub mod sesh;
pub mod types;

pub use ask::Ask;
pub use board::{BoardMutation, BoardSnapshot, BoardState, PostSeshInput};
pub use code::ArrivalCode;
pub use sesh::{HostPrompt, Seat, SeatStatus, Sesh, SeshStatus};
pub use types::{
    AskId, DailyTotals, Description, EtaMinutes, FeedbackMessage, FinderNote, FirstName, Notice,
    Place, SeatCapacity, SeatId, SeshId, Timestamp, UserId,
};
