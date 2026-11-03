//! Core domain types, arrival code engine, and ephemeral board state machine.

pub mod board;
pub mod code;
pub mod sesh;
pub mod types;

pub use board::{BoardMutation, BoardSnapshot, BoardState, PostSeshInput};
pub use code::ArrivalCode;
pub use sesh::{HostPrompt, Seat, SeatStatus, Sesh, SeshStatus};
pub use types::{
    BlockedPerson, DailyTotals, Description, EtaMinutes, FeedbackEntry, FeedbackMessage,
    FinderNote, FirstName, Notice, Place, SeatCapacity, SeatId, SeshId, Timestamp, UserId,
};
