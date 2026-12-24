//! The mind's one message for each thing it takes up (`mind/turn`, contract 0.155,
//! `docs/brain-v3-contract.md`): one mind, step 3 of #12831. It takes the place of `call/verdict`,
//! `thought/listening`, `thought/step` and `mind/decision`, which told one thing in four parts.
use crate::brain_v3::{check_code, check_id};
use crate::{Called, Invalid, StepFelt, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// Which half of the mind a turn is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MindHalf {
    /// It answers a person.
    Talk,
    /// The thinking that goes on beside it.
    Think,
}

/// How a turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MindEnd {
    /// It said, did or left what it meant to.
    Done,
    /// The person stopped it.
    Stopped,
    /// A newer line for the lamp came before anything of it was heard: that line's turn has its
    /// lines too.
    Superseded,
    /// The model or an actor failed it, or nobody could say whom its lines were for: `why` says
    /// which.
    Failed,
}

/// Whether a line was said to the lamp, as the mind has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindLine {
    /// The line, as `hearing/line` names it.
    pub line: String,
    /// `why` is `for_me` when the model was asked, and otherwise the fact that came with the line.
    /// Absent when the model was asked and gave no answer: that is not a no.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<Called>,
    /// From the line's words until this was known, or given up.
    pub took_ms: u32,
}

/// One thing the mind took up (`mind/turn`). Said when a turn is over, and for one with lines also as
/// it begins, with no `end` yet: whether a line was for the lamp is known then, and whoever waits
/// for that waits no longer. Of two with one `id` the later stands. Every turn is said, also one that
/// came to nothing: a missing one is a fault. No words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindTurn {
    /// Unique across the writer's restarts. Its `act/request`s name it as their `cause`.
    pub id: String,
    /// When it was said. Every time here is on the host's monotonic clock.
    pub at_us: u64,
    pub began_us: u64,
    /// None for the question alone, whether lines were for the lamp, that ended in no or in no
    /// answer: what was said is then one more thing that happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half: Option<MindHalf>,
    /// The first of the entries of `world/state`'s `happened` that were new to it; absent when
    /// nothing new had come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_n: Option<u64>,
    /// How far into that list it had read; absent when it had read none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened_n: Option<u64>,
    /// When the newest picture it was shown was taken; absent when it was shown none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at_us: Option<u64>,
    /// The lines it answers, the oldest first, or that were asked about. A thought has none: it
    /// answers no line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<MindLine>,
    /// Absent while it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<MindEnd>,
    /// A short code: always when it failed, and when it is done with nothing asked, for why it said
    /// and did nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The feeling it held, and since when; absent while calm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt: Option<StepFelt>,
    /// The ids of the `act/request`s it made so far, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<String>,
}

impl MindTurn {
    pub const TYPE: &str = "pai_msgs/MindTurn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/turn";
    pub const WRITERS: &[pai_bus::Writer] = crate::MindDecision::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Whether its lines need nothing more: a mind that starts again leaves them. One that failed, or
    /// that a newer line cut before it was heard, leaves its lines unanswered.
    pub fn dealt_with(&self) -> bool {
        matches!(self.end, Some(MindEnd::Done | MindEnd::Stopped))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if self.began_us == 0 || self.began_us > self.at_us {
            return invalid("began_us is 0 or after at_us".into());
        }
        if self.new_n.is_some() && self.new_n > self.happened_n {
            return invalid("new_n is past happened_n".into());
        }
        for line in &self.lines {
            check_id("line", &line.line)?;
            if let Some(called) = &line.called {
                called.check()?;
            }
        }
        let said = |line: &MindLine| line.called.map(|called| called.open);
        let all = |open: Option<bool>| self.lines.iter().all(|line| said(line) == open);
        let fits = match self.half {
            Some(MindHalf::Talk) => {
                let ours = self.lines.iter().any(|line| said(line) == Some(true));
                ours && self.lines.iter().all(|line| said(line) != Some(false))
            }
            Some(MindHalf::Think) => self.lines.is_empty() && self.end.is_some(),
            None => {
                let known = match self.end {
                    Some(MindEnd::Done) => all(Some(false)),
                    Some(MindEnd::Failed | MindEnd::Stopped) => all(None),
                    _ => false,
                };
                !self.lines.is_empty() && known
            }
        };
        if !fits {
            return invalid(
                "a talk has a line for the lamp and none that is not, a thought has none and is \
                 over, and with no half the lines were not for it, or it failed or was stopped \
                 before anybody knew"
                    .into(),
            );
        }
        if self.half.is_none() && !self.asked.is_empty() {
            return invalid("a line that was not for the lamp asks for nothing".into());
        }
        let nothing = self.end == Some(MindEnd::Done) && self.asked.is_empty();
        let fits = match &self.why {
            Some(_) => self.end == Some(MindEnd::Failed) || nothing,
            None => self.end != Some(MindEnd::Failed),
        };
        if !fits {
            return invalid(
                "why is given when it failed, and else only when it is done and asked nothing"
                    .into(),
            );
        }
        if self.seen_at_us == Some(0) {
            return invalid("seen_at_us is 0".into());
        }
        if let Some(why) = &self.why {
            check_code("why", why)?;
        }
        for asked in &self.asked {
            check_id("asked", asked)?;
        }
        Ok(())
    }
}
