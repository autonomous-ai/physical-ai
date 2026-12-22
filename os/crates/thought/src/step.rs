//! `thought/step`, one message a step, written by `pai-thought` alone (contract 0.35, piece 1 of
//! the Dec 22 build, #11876 c7959402467). The crate's own copy of the message until the contract's
//! `pai_msgs` type is merged; then this module gives way to it, field for field.
use crate::record::{Action, Answers, Record};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

pub const TOPIC: &str = "thought/step";
pub const TYPE: &str = "pai_msgs/ThoughtStep";
pub const VERSION: u32 = 1;

/// What started a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cause {
    /// Something changed: an event of the world, a line heard.
    Change,
    /// Nothing changed; the clock's turn while awake.
    Clock,
}

impl Cause {
    pub fn name(self) -> &'static str {
        match self {
            Cause::Change => "change",
            Cause::Clock => "clock",
        }
    }
}

/// One step of the stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThoughtStep {
    /// The step's number since `pai-thought` started, from 1.
    pub id: u64,
    /// When its moment was taken, on the bus's monotonic clock.
    pub at_us: u64,
    pub cause: Cause,
    pub answers: Answers,
    pub actions: Vec<Action>,
}

impl ThoughtStep {
    pub fn new(id: u64, at_us: u64, cause: Cause, record: Record) -> Self {
        Self {
            id,
            at_us,
            cause,
            answers: record.answers,
            actions: record.actions,
        }
    }

    pub fn declaration() -> Declaration {
        Declaration::new(TYPE, VERSION, Kind::Event)
    }
}
