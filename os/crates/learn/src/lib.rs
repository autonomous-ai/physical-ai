//! pai-learn: the list of what the lamp has learned about the people it talks with
//! (`docs/learn.md`, contract 0.100). [`learner`] is when to make one and what is new since the
//! last, [`list`] what the model is told and how its answer is read. Here is what it takes from
//! the bus: whether a conversation with the lamp is open, as `pai-world` reports it.
pub mod learner;
pub mod left;
pub mod list;
pub mod night;

use pai_msgs::WorldState;
use std::sync::atomic::{AtomicU64, Ordering};

/// pai-learn's name as a publisher.
pub const PUBLISHER: &str = "learn";
/// pai-learn's name as a subscriber.
pub const SUBSCRIBER: &str = "learn";
/// Every name pai-learn takes on the bus, for the test that the bus takes
/// each.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The list and the night work between talks. Only a fresh picture from
/// `pai-world` can say the conversation is closed (contract 0.318).
#[derive(Debug, Default)]
pub struct BetweenTalks {
    closed_until_us: AtomicU64,
}

impl BetweenTalks {
    /// The bus drops expired messages on receipt. Keep the remaining decision
    /// on our clock, since the publisher can run on the virtual lamp's clock.
    pub fn read(&self, message: &pai_bus::Message) -> bool {
        let view = message.parse::<WorldState>().ok().filter(|state| {
            message.header.source == WorldState::SOURCE && !message.expired && state.check().is_ok()
        });
        self.update(
            pai_bus::monotonic_us(),
            view.map(|state| state.conversation_open),
        );
        view.is_some()
    }

    fn update(&self, now_us: u64, conversation_open: Option<bool>) {
        let until = match conversation_open {
            Some(false) => now_us.saturating_add(WorldState::LASTS.as_micros() as u64),
            _ => 0,
        };
        self.closed_until_us.store(until, Ordering::Relaxed);
    }

    /// No picture, an unreadable one or a publisher gone away leaves the work pending.
    pub fn now(&self, now_us: u64) -> bool {
        now_us < self.closed_until_us.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
