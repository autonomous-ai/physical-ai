//! `act/holds/<part>`: the asks a part has and hasn't told the end of, kept by the bus while the part
//! itself is gone (contract 0.336).
use crate::{Actor, Declaration, Invalid, Kind, is_id};
use serde::{Deserialize, Serialize};

/// One ask, as its end will name it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActHeldAsk {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    pub who: Actor,
    /// The act by its name, as [`crate::RobotOutcome::what`]: never words.
    pub what: String,
    /// When its part took it.
    pub at_us: u64,
}

/// What one part has, from the moment before it says yes until its end is told. So who asked and got
/// no answer knows whether anybody has it, and a part that begins again knows what the last one left.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActHolds {
    pub asks: Vec<ActHeldAsk>,
}

impl ActHolds {
    pub const TYPE: &str = "pai_msgs/ActHolds";
    pub const VERSION: u32 = 1;

    /// Where `part` says it, by the name it publishes under.
    pub fn topic(part: &str) -> String {
        format!("act/holds/{part}")
    }

    /// Kept, and good for as long as it stands: it says what is still open, whoever is gone.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn has(&self, id: &str) -> bool {
        self.asks.iter().any(|ask| ask.id == id)
    }
}

impl ActHeldAsk {
    pub fn check(&self) -> Result<(), Invalid> {
        let named = is_id(&self.id) && self.cause.as_deref().is_none_or(is_id);
        (named && crate::brain_v3::is_act_name(&self.what))
            .then_some(())
            .ok_or(Invalid("a held ask has ids and an act's name".into()))
    }
}
