//! `act/holds/<part>`: the asks a part has and hasn't told the end of, kept by the bus while the part
//! itself is gone (contract 0.336).
use crate::{ActProgress, Actor, Declaration, Invalid, Kind, is_id};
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
    /// How asks ended whose end isn't told yet: written first, so a part that stops here tells the same
    /// end again as it starts, and no other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub telling: Vec<ActProgress>,
    /// The ends told last, the newest at the end, for who didn't hear one as it was told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<ActProgress>,
}

impl ActHolds {
    pub const TYPE: &str = "pai_msgs/ActHolds";
    pub const VERSION: u32 = 1;
    /// How many told ends are kept, so that the list has a size. An open ask is never left out for it.
    pub const ENDS_KEPT: usize = 64;

    /// Where `part` says it, by the name it publishes under.
    pub fn topic(part: &str) -> String {
        format!("act/holds/{part}")
    }

    /// Kept, and good for as long as it stands: it says what is still open, whoever is gone.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    /// Whether it is open: how it ends isn't known yet.
    pub fn has(&self, id: &str) -> bool {
        self.asks.iter().any(|ask| ask.id == id)
    }

    /// How `id` ended, for as long as it is kept, told or about to be.
    pub fn end_of(&self, id: &str) -> Option<&ActProgress> {
        let mut ends = self.ended.iter().chain(&self.telling);
        ends.find(|end| end.id == id)
    }

    /// `end` is how its ask ended, to be told next. The first end of an ask counts.
    pub fn ends(&mut self, end: ActProgress) {
        self.asks.retain(|ask| ask.id != end.id);
        if !self.telling.iter().any(|first| first.id == end.id) {
            self.telling.push(end);
        }
        // So many can't be told only while the bus is broken. The oldest is still found.
        if self.telling.len() > Self::ENDS_KEPT {
            let oldest = self.telling[0].id.clone();
            self.told(&oldest);
        }
    }

    /// The end of `id` is told.
    pub fn told(&mut self, id: &str) {
        let Some(at) = self.telling.iter().position(|end| end.id == id) else {
            return;
        };
        let end = self.telling.remove(at);
        if self.end_of(id).is_none() {
            self.ended.push(end);
        }
        let over = self.ended.len().saturating_sub(Self::ENDS_KEPT);
        self.ended.drain(..over);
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
