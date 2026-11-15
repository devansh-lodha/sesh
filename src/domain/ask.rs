//! Asks: one line saying what someone would like a sesh on, so whoever knows it can host.
//!
//! An ask has no time and no place. It shows only its line and how many people would join,
//! never who, and it leaves the board when someone hosts it, the asker removes it, or a
//! week passes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::types::{AskId, Description, Timestamp, UserId};

/// How long an ask stays on the board (7 days, the same horizon as scheduling a sesh).
pub const ASK_TTL_SECS: u64 = 604_800;

/// A request for a sesh, held until it is hosted, removed, or expires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Ask {
    /// Unique identifier for this ask.
    pub id: AskId,
    /// The person who asked; never shown to anyone.
    pub asker: UserId,
    /// What they would like a sesh on, in one line.
    pub text: Description,
    /// When it was asked.
    pub asked_at: Timestamp,
    /// People besides the asker who tapped I'd join; only their number is ever shown.
    pub joiners: BTreeSet<UserId>,
}

impl Ask {
    /// Returns how many people would join, counting the asker.
    #[must_use]
    pub fn would_join(&self) -> usize {
        self.joiners.len().saturating_add(1)
    }

    /// Returns `true` if `user_id` asked or tapped I'd join.
    #[must_use]
    pub fn wanted_by(&self, user_id: UserId) -> bool {
        self.asker == user_id || self.joiners.contains(&user_id)
    }

    /// Returns when the ask leaves the board on its own.
    #[must_use]
    pub const fn expires_at(&self) -> Timestamp {
        self.asked_at.plus_secs(ASK_TTL_SECS)
    }

    /// Says how long ago the ask was made, in lowercase words: today, yesterday, or a
    /// number of days ago.
    #[must_use]
    pub fn asked_ago(&self, now: Timestamp) -> String {
        match self.asked_at.ist_days_until(now) {
            0 => String::from("today"),
            1 => String::from("yesterday"),
            days => format!("{days} days ago"),
        }
    }

    /// Checks whether every word of `query` appears in the line, ignoring case.
    #[must_use]
    pub fn matches_search(&self, query: &str) -> bool {
        self.text.matches_search(query)
    }
}
