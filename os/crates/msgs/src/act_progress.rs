//! How the lamp's own acts go (`act/progress`, `docs/brain-v3-contract.md`): the part that does an act
//! tells that it started, where it lasts, and its end, once. `pai-act` tells what no part can: that one
//! waits, and the end of one it never gave on. It takes the place of `robot/outcome`, whose readers
//! move to it one by one; until then each end is told on both, made here from the one, so the two can't
//! come to differ.
use crate::{Actor, Declaration, Invalid, Kind, OutcomeFrom, RobotOutcome, Undone, Went};
use serde::{Deserialize, Serialize};

/// How an act stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActStatus {
    /// Taken, and it can't go yet: something has its turn, or its line isn't judged. By `pai-act` alone.
    Waits,
    /// A person can notice it: the arm goes, the light shows. Never of an act that ends at once.
    Started,
    /// All of it was done.
    Done,
    /// Its part couldn't.
    Failed,
    /// Something ended it, or had the turn, or it was too late: [`ActProgress::by`] says who, where known.
    Stopped,
}

/// What kind of act it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActSort {
    /// Every line the voice says: an answer, a skill's line, a fixed one.
    Speech,
    /// A move, a look, and an act of the library's.
    Move,
    Light,
    /// Of a timer, a reminder or an alarm: set, moved or ended.
    Timer,
    Setting,
}

fn yes() -> bool {
    true
}

fn is_true(began: &bool) -> bool {
    *began
}

/// How one act goes: that it waits, its start, or its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActProgress {
    /// The ask's id; its part's own when nobody asked it by an id.
    pub id: String,
    pub status: ActStatus,
    pub kind: ActSort,
    /// The act by its name, as [`RobotOutcome::what`]: never words.
    pub what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// The line, touch or app's ask in which a person asked for it, by `pai-act` as an act starts or
    /// waits. Absent: the lamp's own idea, or one marked in its words, of which nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// For an act nobody asked for by an id: what it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<OutcomeFrom>,
    /// The work it was for, by `pai-tasks`' number, where its teller knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<u64>,
    /// Of speech: how many of its characters were played to their end, spaces left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Who ended it, or had the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Which ask of theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    /// False when it was let go before it began, so that nobody says it was tried. Absent: it began.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub began: bool,
    /// Of an act of the library's: each step that wasn't done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<Undone>,
    /// When it was so, by the part that tells it.
    pub at_us: u64,
    /// From the ask until then.
    pub took_ms: u64,
}

impl ActProgress {
    pub const TYPE: &str = "pai_msgs/ActProgress";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/progress";
    /// The parts that do the acts, `pai-act`, and `pai-world` for the voice's lines and the receipts it
    /// still turns into ends, as the kernel names them.
    pub const WRITERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new("pai-body.service", "pai"),
        pai_bus::Writer::new("pai-light.service", "pai"),
        pai_bus::Writer::new("pai-voice.service", "root"),
        pai_bus::Writer::new("pai-speak.service", "pai"),
        // The volume is a setting it does itself.
        pai_bus::Writer::new("pai-sound.service", "pai"),
        pai_bus::Writer::new("pai-actions.service", "pai"),
        pai_bus::Writer::new("pai-schedule.service", "pai"),
        pai_bus::Writer::new("pai-act.service", "pai"),
        pai_bus::Writer::new("pai-world.service", "pai"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The act `id` of the part `who` waits: taken at `at_us`, and can't go yet. None as [`Self::started`].
    pub fn waits(ask: (&str, Option<&str>), who: Actor, what: String, at_us: u64) -> Option<Self> {
        Some(Self {
            status: ActStatus::Waits,
            began: false,
            ..Self::started(ask, who, what, at_us, 0)?
        })
    }

    /// The act `id` of the part `who` started at `at_us`, asked for `took_ms` before. None for a part
    /// whose own is no act.
    pub fn started(
        (id, cause): (&str, Option<&str>),
        who: Actor,
        what: String,
        at_us: u64,
        took_ms: u64,
    ) -> Option<Self> {
        let end = RobotOutcome {
            ask: id.to_owned(),
            cause: cause.map(str::to_owned),
            who,
            what,
            outcome: Went::Did,
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us,
            took_ms,
            undone: Vec::new(),
            heard: None,
        };
        Some(Self {
            status: ActStatus::Started,
            ..Self::of(&end)?
        })
    }

    /// The act's end as `robot/outcome` tells it; none while it waits or goes on.
    pub fn end(&self) -> Option<RobotOutcome> {
        let outcome = match self.status {
            ActStatus::Waits | ActStatus::Started => return None,
            ActStatus::Done => Went::Did,
            ActStatus::Failed => Went::Failed,
            ActStatus::Stopped if self.began => Went::Cut,
            ActStatus::Stopped => Went::Dropped,
        };
        Some(RobotOutcome {
            ask: self.id.clone(),
            cause: self.cause.clone(),
            who: match self.kind {
                ActSort::Speech => Actor::Voice,
                ActSort::Move => Actor::Body,
                ActSort::Light => Actor::Light,
                ActSort::Timer => Actor::Schedule,
                ActSort::Setting => Actor::Actions,
            },
            what: self.what.clone(),
            outcome,
            why: self.why.clone(),
            by: self.by.clone(),
            by_ask: self.by_ask.clone(),
            from: self.from,
            at_us: self.at_us,
            took_ms: self.took_ms,
            undone: self.undone.clone(),
            heard: self.heard,
        })
    }

    /// The same end, as this topic tells it. None for a skill's run and for work, which are no act
    /// (`tasks/progress` tells them), and for an app's tool, which answers its caller.
    pub fn of(end: &RobotOutcome) -> Option<Self> {
        let kind = match end.who {
            Actor::Voice => ActSort::Speech,
            Actor::Body => ActSort::Move,
            Actor::Light => ActSort::Light,
            Actor::Schedule => ActSort::Timer,
            Actor::Actions => ActSort::Setting,
            Actor::Skills | Actor::Tasks | Actor::Apps => return None,
        };
        let status = match end.outcome {
            Went::Did => ActStatus::Done,
            Went::Failed => ActStatus::Failed,
            Went::Cut | Went::Dropped => ActStatus::Stopped,
        };
        Some(Self {
            id: end.ask.clone(),
            status,
            kind,
            what: end.what.clone(),
            cause: end.cause.clone(),
            asked_by: None,
            from: end.from,
            task: None,
            heard: end.heard,
            why: end.why.clone(),
            by: end.by.clone(),
            by_ask: end.by_ask.clone(),
            began: end.outcome != Went::Dropped,
            undone: end.undone.clone(),
            at_us: end.at_us,
            took_ms: end.took_ms,
        })
    }

    /// What was done began, was stopped by nobody, and a part that couldn't says why; the names and
    /// ids are such.
    pub fn check(&self) -> Result<(), Invalid> {
        let invalid = |why: &str| Err(Invalid(why.into()));
        let outcome = match (self.status, self.began) {
            (ActStatus::Started | ActStatus::Done, true) => Went::Did,
            (ActStatus::Started | ActStatus::Done, false) => {
                return invalid("what never began neither started nor was done");
            }
            (ActStatus::Waits, false) => Went::Did,
            (ActStatus::Waits, true) => return invalid("what waits hasn't begun"),
            (ActStatus::Failed, _) => Went::Failed,
            (ActStatus::Stopped, true) => Went::Cut,
            (ActStatus::Stopped, false) => Went::Dropped,
        };
        if self.heard.is_some() && self.kind != ActSort::Speech {
            return invalid("only speech is heard");
        }
        if let Some(asked_by) = &self.asked_by {
            crate::check_id("asked_by", asked_by)?;
        }
        if self.task == Some(0) {
            return invalid("a work's number is positive");
        }
        RobotOutcome {
            ask: self.id.clone(),
            cause: self.cause.clone(),
            who: Actor::Voice,
            what: self.what.clone(),
            outcome,
            why: self.why.clone(),
            by: self.by.clone(),
            by_ask: self.by_ask.clone(),
            from: self.from,
            at_us: self.at_us,
            took_ms: self.took_ms,
            undone: self.undone.clone(),
            heard: self.heard,
        }
        .check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pai-world` takes a line's start and the volume's end from the programs that say and do them, by
    /// their units' names and users.
    #[test]
    fn the_programs_that_speak_and_set_the_volume_are_named_as_their_units_have_them() {
        for (name, unit) in [
            (
                "pai-speak.service",
                include_str!("../../../deploy/product/pai-speak.service"),
            ),
            (
                "pai-sound.service",
                include_str!("../../../deploy/product/pai-sound.service"),
            ),
        ] {
            let user = unit.lines().find_map(|line| line.strip_prefix("User="));
            let mut writers = ActProgress::WRITERS.iter();
            let does = writers.find(|writer| writer.unit == name);
            assert_eq!(does.map(|writer| writer.user), user, "{name}");
            assert!(user.is_some());
        }
    }
}
