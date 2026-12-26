//! `memory/night` (contract 0.295): what `pai-memory` has still to write about the people from what
//! they said on the days that are over, and the one way to have it written. Memory runs with no
//! network, so `pai-learn`, its one caller, asks the model in between: it takes a job, gives the model
//! what memory attached to it, and hands back what the model said. Memory alone knows what is owed and
//! checks every item before it keeps it. A private service: the texts are people's words, go as
//! attachments (`docs/bus.md`, "Attachments"), and are never logged.
use pai_bus::Writer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The service's name on the bus.
pub const SERVICE: &str = "memory/night";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryNight";
/// `pai-memory`: the only server the answers are taken from.
pub const SERVER: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];

/// One ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    /// What is still to be written: [`Owed`].
    Owed {},
    /// What `person` said on `day` after the record `after_id`, attached as the model is given it.
    /// Nothing attached: there is nothing to read.
    Day {
        person: String,
        day: String,
        after_id: u64,
    },
    /// What was kept of `person`'s week from its Monday, attached the same way.
    Week { person: String, week: String },
    /// What the model said to the job `job`, attached as one JSON object: [`Kept`].
    Keep { person: String, job: String },
}

/// What is still to be written, ids and days only: the days first, since the weeks are
/// written from them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owed {
    /// The days that are over and not read to their end, the oldest first.
    pub days: Vec<Day>,
    /// Who has things kept of the week just over, no unread day in it, and no chapter of it.
    pub weeks: Vec<Week>,
}

/// One person's day, read up to `after_id` so far.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Day {
    pub person: String,
    pub day: String,
    pub after_id: u64,
}

/// One person's week, by its Monday.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Week {
    pub person: String,
    pub week: String,
}

/// What became of a job's answer: how many items memory kept and how many it didn't, and why not, by
/// its own short codes. Never a word of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub accepted: u64,
    pub dropped: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reasons: BTreeMap<String, u64>,
}
