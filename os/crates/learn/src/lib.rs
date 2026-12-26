//! pai-learn: the list of what the lamp has learned about the people it talks with
//! (`docs/learn.md`, contract 0.100). [`learner`] is when to make one and what is new since the
//! last, [`list`] what the model is told and how its answer is read. Here is what it takes from
//! the bus: that somebody was heard, from what just happened as `pai-world` lists it.
pub mod learner;
pub mod list;
pub mod night;

use pai_msgs::{WorldEventKind, WorldHappened};

/// pai-learn's name as a publisher.
pub const PUBLISHER: &str = "learn";
/// pai-learn's name as a subscriber.
pub const SUBSCRIBER: &str = "learn";
/// Every name pai-learn takes on the bus, for the test that the bus takes
/// each.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The one part of `world/state` pai-learn reads: the rest is passed over.
#[derive(Debug, Default, serde::Deserialize)]
pub struct World {
    pub happened: Option<WorldHappened>,
}

impl World {
    /// Whether what it read is as the contract has it.
    pub fn fits(&self) -> bool {
        self.happened.iter().all(|list| list.check().is_ok())
    }
}

/// How far into the world's list it has read; none before the first.
#[derive(Debug, Default)]
pub struct Heard {
    taken_n: Option<u64>,
}

impl Heard {
    /// Whether the list tells of a line heard since it was last read, whoever it was said to. The
    /// first list is only read up to its end.
    pub fn hears(&mut self, world: &World) -> bool {
        let Some(list) = &world.happened else {
            return false;
        };
        let from = match self.taken_n.replace(list.n) {
            None => return false,
            // The lamp started again, and the count with it.
            Some(taken) if taken > list.n => 0,
            Some(taken) => taken,
        };
        list.entries
            .iter()
            .any(|entry| entry.n > from && entry.kind == WorldEventKind::Heard)
    }
}

#[cfg(test)]
mod tests;
