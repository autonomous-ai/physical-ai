//! What becomes of each ask (`act/progress`, `docs/brain-v3-contract.md`): the part that does it
//! tells that it started, where it lasts, and its end, once. `pai-act` tells what no part can: that one
//! waits, and the end of one it never gave on. An end is told here and nowhere else; in the code it is
//! a [`RobotOutcome`], which [`ActProgress::of`] and [`ActProgress::end`] turn into it and back.
use crate::{
    Actor, Change, Declaration, Effect, Invalid, Kind, OutcomeFrom, RobotOutcome, Undone, Went,
};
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
    /// A skill's run on the robot.
    Skill,
    /// Work asked of an agent: that it was handed over, stopped or signed in to. How the work itself
    /// stands is `tasks/progress`.
    Work,
}

impl ActSort {
    /// What the part `who` does. None for an app: its tool is a question, whose answer (`apps/called`) is
    /// its end.
    pub fn of(who: Actor) -> Option<Self> {
        Some(match who {
            Actor::Voice => Self::Speech,
            Actor::Body => Self::Move,
            Actor::Light => Self::Light,
            Actor::Schedule => Self::Timer,
            Actor::Actions => Self::Setting,
            Actor::Skills => Self::Skill,
            Actor::Tasks => Self::Work,
            Actor::Apps => return None,
        })
    }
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
    /// The ask's id; its part's own when nobody asked it by an id. A move that goes with a skill's line has that line's id and
    /// its place beside it: `x-1`.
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
    /// Of one that was done: what it changed (0.420). Absent when its part doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    /// Each thing it was about, before and after, where its part says so. Of one that failed too: a switch that
    /// couldn't be saved has moved all the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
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
    /// The parts that do the acts and `pai-act`, as the kernel names them. Nobody tells an end for another.
    pub const WRITERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new("pai-body.service", "pai"),
        pai_bus::Writer::new("pai-light.service", "pai"),
        pai_bus::Writer::new("pai-voice.service", "root"),
        pai_bus::Writer::new("pai-speak.service", "pai"),
        // The volume is a setting it does itself.
        pai_bus::Writer::new("pai-sound.service", "pai"),
        pai_bus::Writer::new("pai-schedule.service", "pai"),
        pai_bus::Writer::new("pai-skills.service", "pai"),
        pai_bus::Writer::new("pai-tasks.service", "pai"),
        pai_bus::Writer::new("pai-act.service", "pai"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The act `id` waits: taken at `at_us`, and can't go yet.
    pub fn waits(ask: (&str, Option<&str>), kind: ActSort, what: String, at_us: u64) -> Self {
        Self {
            status: ActStatus::Waits,
            began: false,
            ..Self::started(ask, kind, what, at_us, 0)
        }
    }

    /// The act `id` started at `at_us`, asked for `took_ms` before.
    pub fn started(
        (id, cause): (&str, Option<&str>),
        kind: ActSort,
        what: String,
        at_us: u64,
        took_ms: u64,
    ) -> Self {
        Self {
            id: id.to_owned(),
            status: ActStatus::Started,
            kind,
            what,
            cause: cause.map(str::to_owned),
            asked_by: None,
            from: None,
            task: None,
            heard: None,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: None,
            by_ask: None,
            began: true,
            undone: Vec::new(),
            at_us,
            took_ms,
        }
    }

    /// The act's end; none while it waits or goes on.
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
                ActSort::Skill => Actor::Skills,
                ActSort::Work => Actor::Tasks,
            },
            what: self.what.clone(),
            outcome,
            effect: self.effect,
            changes: self.changes.clone(),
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

    /// The same end, as this topic tells it. None of an app's ([`ActSort::of`]).
    pub fn of(end: &RobotOutcome) -> Option<Self> {
        let kind = ActSort::of(end.who)?;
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
            effect: end.effect,
            changes: end.changes.clone(),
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
        if self.effect.is_some() && self.status != ActStatus::Done {
            return invalid("only an act that was done says what it changed");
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
            effect: self.effect,
            changes: self.changes.clone(),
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
