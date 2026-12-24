//! `mind/turn` (contract 0.155): each thing the mind took up, said as it begins and again as it ends.
use crate::brain_v3::{check_code, check_id};
use crate::{Called, Invalid, MindDecision, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// The half of the mind that ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MindHalf {
    /// It answers what somebody said to the lamp.
    Talk,
    /// It goes on by itself, whatever is said.
    Think,
}

/// One turn of the mind (`mind/turn`): what it was about, whether that was said to the lamp, which
/// half ran and how it ended. Said as the turn begins and once more, whole, as it ends, both with
/// the same `id`: one that began and never ended is still to be done. No words: those are in the
/// record of the day (`pai_msgs::memory_record`), under the same `id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindTurn {
    /// The turn's id, unique across the writer's restarts.
    pub id: String,
    /// When it began, on the host's monotonic clock, as every time here.
    pub began_us: u64,
    /// Absent for a line that wasn't for the lamp: nothing runs for it, and it is dealt with. A
    /// thought may read it later as one more thing that happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half: Option<MindHalf>,
    /// The line it took up, and whether it was said to the lamp. Never with a thought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<TurnLine>,
    /// The earlier lines it answers too, each dealt with as this turn ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// The entry of *just happened* that it is about, by its number. Absent when nothing new came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<u64>,
    /// The last entry it had read: what it could know. 0 when there was none.
    pub read_to: u64,
    /// When the picture it was shown was taken. Absent when it was shown none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at_us: Option<u64>,
    /// Absent while it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<TurnEnded>,
}

/// A line the mind took up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnLine {
    /// `hearing/line`'s `line`.
    pub line: String,
    pub called: Called,
    /// When that was settled: how long the question took is counted from the turn's `began_us`.
    pub judged_us: u64,
}

/// How a turn ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnEnded {
    pub at_us: u64,
    pub how: TurnHow,
    /// A short code: why it was cut or failed, or why a turn that is done asked for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The `act/request`s it made, by their ids, in order. What each came to is on `act/turns` and
    /// `robot/outcome`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TurnHow {
    Done,
    /// Something ended it: a stop, a forget, a newer line.
    Cut,
    /// The model gave nothing it could use.
    Failed,
}

impl MindTurn {
    pub const TYPE: &str = "pai_msgs/MindTurn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/turn";
    /// `pai-mind`, both its halves: the one that decides a line is answered.
    pub const WRITERS: &[pai_bus::Writer] = MindDecision::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if self.began_us == 0 || self.seen_at_us == Some(0) {
            return invalid("began_us or seen_at_us is 0".into());
        }
        if self.about == Some(0) || self.about.is_some_and(|n| n > self.read_to) {
            return invalid("it is about an entry it had read".into());
        }
        let for_lamp = self.line.as_ref().map(|line| line.called.open);
        match (self.half, for_lamp) {
            (Some(MindHalf::Talk), None | Some(true)) | (None, Some(false)) => {}
            (Some(MindHalf::Think), None) if self.also.is_empty() => {}
            _ => {
                return invalid(
                    "the talk alone takes a line for the lamp, and no half one that isn't".into(),
                );
            }
        }
        if self.half.is_none() && (self.ended.is_some() || !self.also.is_empty()) {
            return invalid("a line that wasn't for the lamp starts nothing that could end".into());
        }
        if let Some(line) = &self.line {
            check_id("line", &line.line)?;
            line.called.check()?;
            if line.judged_us < self.began_us {
                return invalid("a line is settled after it was taken up".into());
            }
        }
        for line in &self.also {
            check_id("also", line)?;
        }
        let Some(ended) = &self.ended else {
            return Ok(());
        };
        if ended.at_us < self.began_us {
            return invalid("it ended before it began".into());
        }
        for ask in &ended.asks {
            check_id("asks", ask)?;
        }
        let told = ended.why.is_some();
        match ended.how {
            TurnHow::Done if told && !ended.asks.is_empty() => {
                return invalid("a turn that asked for something needs no why".into());
            }
            TurnHow::Cut | TurnHow::Failed if !told => {
                return invalid("cut or failed, it says why".into());
            }
            _ => {}
        }
        match &ended.why {
            Some(why) => check_code("why", why),
            None => Ok(()),
        }
    }
}

pub fn mind_turn_topics() -> Vec<(&'static str, Declaration)> {
    vec![(MindTurn::TOPIC, MindTurn::declaration())]
}
