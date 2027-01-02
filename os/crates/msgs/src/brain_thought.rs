//! The stream (`thought/step`, `docs/brain-v3-contract.md` 0.33): one
//! message for each step of `pai-thought`'s one continuing conversation with
//! the model. A step answers ten questions in short text and ends in a set
//! of actions, which `pai-choice` carries out.
//!
//! Unlike every other Brain v3 topic, this one carries words: the answers,
//! what to say, a note. It never carries the line itself: the talker
//! (`pai-mind`) words every line. So it has one writer, checked by the kernel
//! ([`ThoughtStep::WRITERS`]), it never leaves the lamp
//! ([`crate::STAYS_ON_THE_LAMP`]), and no skill reads it (pai-skills'
//! `NEVER_READ`). Its readers are named in the contract's row.
use crate::brain_v3::{check_code, check_id};
use crate::{DrawnLight, DrawnMove, FeltKind, Invalid, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What started a step: something changed, or the clock came round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepCause {
    /// One of the world's events began it ([`crate::WorldEventKind::starts_a_step`]), or, while nobody was there, anything that
    /// happened and any line said ([`crate::WorldEventKind::starts_a_step_alone`]).
    Change,
    /// None of those: the next step begins as the last one ends.
    Clock,
}

/// The ten answers of a step, each short text and each possibly empty
/// (nothing to say on it this step).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepAnswers {
    /// What it sees.
    pub seeing: String,
    /// What it hears.
    pub listening: String,
    /// Who is there, and how they are.
    pub people: String,
    /// How it feels.
    pub mood: String,
    /// What it is aware of: itself, the room, the time.
    pub awareness: String,
    /// What it thinks.
    pub thought: String,
    /// The habits this moment calls up.
    pub habits: String,
    /// Why it chose the actions it chose, or none.
    pub selection: String,
    /// What it learned.
    pub learning: String,
    /// Its own running notes, which it is told again in its next moment (0.91): what it is
    /// curious about, how the person seems, something to bring up. Left out when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

impl StepAnswers {
    fn each(&self) -> [(&'static str, &str); 10] {
        [
            ("seeing", &self.seeing),
            ("listening", &self.listening),
            ("people", &self.people),
            ("mood", &self.mood),
            ("awareness", &self.awareness),
            ("thought", &self.thought),
            ("habits", &self.habits),
            ("selection", &self.selection),
            ("learning", &self.learning),
            ("notes", &self.notes),
        ]
    }

    pub fn check(&self) -> Result<(), Invalid> {
        for (what, text) in self.each() {
            check_text(what, text, ThoughtStep::TEXT_MOST, true)?;
        }
        Ok(())
    }
}

/// What kind of act an action is, and so which actor `pai-choice` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionKind {
    /// A move of the head: `body/move`. `what` is the move's name.
    Body,
    /// A light: `light/request`. `what` is what the light shows.
    Light,
    /// A skill's run: `skills/run`. `what` is the skill's name.
    Skill,
    /// Something to say: `pai-mind` words it, in one call, as `mind/moment`'s
    /// path. `what` is what to say ("greet him"), never the words: the
    /// talker words every line, so the lamp has one voice.
    Talk,
    /// A task: `pai-tasks`. `what` is the task.
    Task,
    /// A note to keep: `pai-memory`. `what` is the note.
    Note,
    /// Something it means to do later: back to the stream, no actor.
    Intention,
    /// A timer (0.51): `what` is its short label ("tea"), at most
    /// [`ThoughtStep::TIMER_LABEL_MOST`] bytes, and `args.seconds` whole
    /// seconds from now, 1 to [`ThoughtStep::TIMER_SECONDS_MOST`]. `pai-thought`
    /// asks `pai-schedule`'s `set_timer` with them, as the talker does.
    Timer,
    /// A setting, or a change of a timer or reminder (stage 1, seam 1), asked of the part that does
    /// it ([`crate::Actor::of_ask`]). `what` is its name (`set_volume`), `args` its arguments. The
    /// talker's, the app's or a skill's, never a step's own kind: a step's light with its time is
    /// asked as one (0.195).
    Call,
    /// Its asker no longer wants an act it asked (stage 1, seam 1): `what` is
    /// that act's own id. Waiting, it leaves its queue; a move under way ends.
    Withdraw,
    /// A person's stop (contract 0.151): `what` is how it was asked, `said` or
    /// `touch`, and [`ActRequest::said_us`] when. [`ActFrom::Gate`]'s alone,
    /// and never waits: `pai-act` ends every turn asked before it, and the
    /// voice, the body, the skills and the talker each take it from this same
    /// message, waiting for nobody ([`crate::GateStop`]).
    Stop,
    /// What the lamp feels (contract 0.175): `expression/feel`. `what` is a feeling's name or
    /// `calm` ([`crate::FeelAsk::named`]), and `args.strength` how strongly, small when absent.
    /// A step's `the mood` answer, never one of its actions.
    Feel,
    /// Something to look up on the web (0.180): `search/ask`. `what` is the words to look it up by.
    /// A read: the stream asks for it itself, no part does, and is told what came of it later.
    Search,
    /// An act of the library's (0.197, [`crate::ActLibrary`]): `what` is its name, `args` what its file takes.
    /// `pai-act` plays it itself: the file asks for the moves, the light and the settings inside the
    /// act's one turn, and it has one end.
    Act,
}

/// One action of a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StepAction {
    pub kind: ActionKind,
    /// What: a name, or short text, as [`ActionKind`] says for each kind.
    pub what: String,
    /// The line it answers (`hearing/line`'s `line`): for a
    /// [`ActionKind::Talk`], the line spoken to, and such a talk goes only once
    /// `pai-mind` says that line was for the lamp; for any other act, the line
    /// in which a person asked for it (stage 1, seam 1). None is the lamp's own
    /// idea, answering nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// The action's settings, by short code: what its actor's ask takes
    /// (a light's `colour` and `level`, a skill's arguments).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, serde_json::Value>,
}

impl StepAction {
    /// A [`ActionKind::Feel`]'s arg: how strongly.
    pub const STRENGTH: &str = "strength";
    /// An [`ActionKind::Talk`]'s arg: when it is said. Absent: now.
    pub const WHEN: &str = "when";
    /// The one time a talk waits for: somebody turns to the lamp, or speaks to it. Until then the
    /// stream keeps it, and lets it go if they leave first.
    pub const TURNED: &str = "turned";

    /// Whether it is a talk kept until somebody turns to the lamp ([`Self::TURNED`]).
    pub fn waits_for_a_turn(&self) -> bool {
        self.kind == ActionKind::Talk
            && self
                .args
                .get(Self::WHEN)
                .and_then(serde_json::Value::as_str)
                == Some(Self::TURNED)
    }

    /// How strongly a [`ActionKind::Feel`] is felt.
    pub fn strength(&self) -> Result<crate::FeltStrength, Invalid> {
        self.args.get(Self::STRENGTH).map_or_else(
            || Ok(crate::FeltStrength::default()),
            |said| {
                serde_json::from_value(said.clone())
                    .map_err(|_| Invalid("a feeling is small, medium or big".into()))
            },
        )
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let most = match self.kind {
            ActionKind::Talk => crate::MindTalk::WHAT_MOST,
            _ => ThoughtStep::TEXT_MOST,
        };
        check_text("what", &self.what, most, false)?;
        if let Some(line) = &self.answers {
            check_id("answers", line)?;
        }
        if self.kind == ActionKind::Withdraw {
            check_id("the act withdrawn", &self.what)?;
        }
        if self.kind == ActionKind::Feel {
            if crate::FeelAsk::named(&self.what).is_none() {
                return invalid("no feeling has that name".into());
            }
            self.strength()?;
        }
        // How many a setting takes is its program's to say, which checks each of its own.
        if self.kind != ActionKind::Call && self.args.len() > ThoughtStep::ARGS_MOST {
            return invalid(format!(
                "{} args: at most {}",
                self.args.len(),
                ThoughtStep::ARGS_MOST
            ));
        }
        for key in self.args.keys() {
            check_code("an arg's name", key)?;
        }
        if self.kind == ActionKind::Timer {
            if self.what.len() > ThoughtStep::TIMER_LABEL_MOST {
                return invalid(format!(
                    "a timer's label is {} bytes: at most {}",
                    self.what.len(),
                    ThoughtStep::TIMER_LABEL_MOST
                ));
            }
            match self.args.get("seconds").and_then(serde_json::Value::as_u64) {
                Some(seconds) if (1..=ThoughtStep::TIMER_SECONDS_MOST).contains(&seconds) => {}
                _ => {
                    return invalid(format!(
                        "a timer's seconds: a whole number from 1 to {}",
                        ThoughtStep::TIMER_SECONDS_MOST
                    ));
                }
            }
        }
        let bytes = serde_json::to_vec(&self.args).map_or(usize::MAX, |args| args.len());
        let most = if self.kind == ActionKind::Call && self.what == crate::Actor::SCHEDULE_CHANGE {
            crate::Actor::SCHEDULE_CHANGE_MOST
        } else if self.kind == ActionKind::Task && self.args.contains_key(ActRequest::ANSWER) {
            // All they said to it, as long as a line can be: a mail told anew is one.
            ThoughtStep::ARGS_BYTES_MOST + crate::HearingLine::WORDS_MOST
        } else {
            ThoughtStep::ARGS_BYTES_MOST
        };
        if bytes > most {
            return invalid(format!("args are {bytes} bytes: at most {most}"));
        }
        Ok(())
    }
}

/// The feeling the stream holds, and since when (0.116).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepFelt {
    pub kind: FeltKind,
    /// When the first of the steps that named it, one after another, began: on the host's
    /// monotonic clock.
    pub since_us: u64,
}

/// What the stream last saw, in its own words, and when that picture was taken (0.123).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepSaw {
    /// On the host's monotonic clock.
    pub at_us: u64,
    /// The `seeing` of the last step that was shown a picture.
    pub what: String,
}

/// What the lamp attends to when nothing asks for its head (0.143).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttendsTo {
    Person,
    Thing,
    /// Lost in thought: its eyes on nothing.
    Nothing,
}

/// What the stream attends to, in its own words, and since when (0.143).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepAttends {
    pub to: AttendsTo,
    /// Which one: "the mug by his hand". Always for a thing, never for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// When the step that named it began, on the host's monotonic clock.
    pub since_us: u64,
}

impl StepAttends {
    pub fn check(&self) -> Result<(), Invalid> {
        match (self.to, &self.what) {
            (AttendsTo::Thing, None) => return invalid("a thing attended to has no name".into()),
            (AttendsTo::Nothing, Some(_)) => {
                return invalid("nothing attended to has a name".into());
            }
            _ => {}
        }
        if let Some(what) = &self.what {
            check_text("attends", what, ThoughtStep::TEXT_MOST, false)?;
        }
        Ok(())
    }
}

/// One step of the stream (`thought/step`). Written by `pai-thought` alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThoughtStep {
    /// The step's id, unique across the writer's restarts.
    pub id: String,
    /// When the step began, on the host's monotonic clock.
    pub at_us: u64,
    /// When the newest picture the step was shown was taken (0.116), on the same clock: how old
    /// its `seeing` is. Absent when it was shown none, so its `seeing` is from no picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at_us: Option<u64>,
    /// What it last saw, for a step that was shown no picture (0.123): the camera is shut, or gave
    /// none for a while. Absent when it was shown one, and when it has seen nothing since it woke
    /// or was told to forget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_saw: Option<StepSaw>,
    /// The feeling it holds after this step, and since when (0.116). Absent when it is calm. A
    /// step whose `mood` names none, `still` above all, has the one `pai-expression` holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt: Option<StepFelt>,
    /// What it attends to after this step, and since when (0.143). Absent until a step names one,
    /// and after a wake or a forget. A step that names none leaves the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attends: Option<StepAttends>,
    /// It was told of a care turn's words, or may have been: it, and each act it asks, may say them
    /// again, so no record keeps their words (0.124). Absent when not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// The newest forget that all it was told from knows of (contract 0.238), by the time on memory's
    /// own message: its words may be from before a later one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    pub cause: StepCause,
    /// What changed, for a [`StepCause::Change`]: the line's, the event's
    /// or the outcome's id. Never with [`StepCause::Clock`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause_id: Option<String>,
    pub answers: StepAnswers,
    /// The actions it chose, in order; none is a step that only thought.
    #[serde(default)]
    pub actions: Vec<StepAction>,
}

impl ThoughtStep {
    pub const TYPE: &str = "pai_msgs/ThoughtStep";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "thought/step";
    /// The most bytes in one answer, or in an action's `what`.
    pub const TEXT_MOST: usize = 480;
    /// A timer's label at most, in bytes: `set_timer`'s `text` (0.51).
    pub const TIMER_LABEL_MOST: usize = 300;
    /// A timer's seconds at most: a year, `set_timer`'s own bound (`pai_schedule`'s
    /// `MAX_AFTER_SECONDS`), kept here so the contract needs no schedule crate.
    pub const TIMER_SECONDS_MOST: u64 = 31_536_000;
    /// The most actions in one step.
    pub const ACTIONS_MOST: usize = 8;
    /// The most settings in one action.
    pub const ARGS_MOST: usize = 8;
    /// The most bytes of one action's settings, as JSON.
    pub const ARGS_BYTES_MOST: usize = 1_024;
    /// The one unit a reader takes it from: `pai-thought.service`, as root
    /// like `pai-mind`, whose relay credential it uses
    /// (`pai_bus::Bus::subscribe_from`; bus.md, "Writers checked").
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-thought.service", "root")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if self.seen_at_us == Some(0) {
            return invalid("seen_at_us is 0".into());
        }
        if let Some(saw) = &self.last_saw {
            if saw.at_us == 0 || saw.at_us > self.at_us || self.seen_at_us.is_some() {
                return invalid("last_saw is at 0, after its step, or beside a picture".into());
            }
            if saw.what.trim().is_empty() || saw.what.len() > Self::TEXT_MOST {
                return invalid(format!(
                    "last_saw is empty or over {} bytes",
                    Self::TEXT_MOST
                ));
            }
        }
        if (self.felt).is_some_and(|felt| felt.since_us == 0 || felt.since_us > self.at_us) {
            return invalid("felt began at 0, or after its step".into());
        }
        if let Some(attends) = &self.attends {
            if attends.since_us == 0 || attends.since_us > self.at_us {
                return invalid("attends began at 0, or after its step".into());
            }
            attends.check()?;
        }
        match (self.cause, &self.cause_id) {
            (StepCause::Change, Some(id)) => check_id("cause_id", id)?,
            (StepCause::Change, None) => {}
            (StepCause::Clock, Some(_)) => {
                return invalid("a step the clock started names no cause_id".into());
            }
            (StepCause::Clock, None) => {}
        }
        self.answers.check()?;
        if self.actions.len() > Self::ACTIONS_MOST {
            return invalid(format!(
                "{} actions: at most {}",
                self.actions.len(),
                Self::ACTIONS_MOST
            ));
        }
        for action in &self.actions {
            if action.kind == ActionKind::Call {
                return invalid("a step asks no call by name".into());
            }
            if action.kind == ActionKind::Feel {
                return invalid("a step says what it feels in its answers".into());
            }
            action.check()?;
        }
        Ok(())
    }
}

/// What the lamp attends to when nothing asks for its head (contract 0.143): kept until a step names
/// another. [`MindState`] carries it. No words: what the thing is stays on `thought/step`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThoughtAttends {
    /// The step that named it (`thought/step`'s `id`).
    pub step: String,
    pub to: AttendsTo,
    /// When that step began, on the host's monotonic clock.
    pub since_us: u64,
    /// When the newest step that said it again began, on the same clock: what it knew by then, it
    /// knew as it chose this again. Absent until one has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_at_us: Option<u64>,
    /// When the newest picture that step was shown was taken, on the same clock; with a place, the
    /// picture that place is in, which a later step that says it again may move on. Absent when it
    /// was shown none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at_us: Option<u64>,
    /// Where the thing is in that picture (contract 0.134): the head looks there. Absent when the
    /// step didn't say, and for a person or nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Place>,
}

/// A place in a picture: from its left and from its top, each 0 to 1 of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub x: f32,
    pub y: f32,
}

impl ThoughtAttends {
    pub fn check(&self) -> Result<(), Invalid> {
        check_id("step", &self.step)?;
        if self.since_us == 0 || self.seen_at_us == Some(0) {
            return invalid("since_us or seen_at_us is 0".into());
        }
        if self.said_at_us.is_some_and(|said| said < self.since_us) {
            return invalid("said again before it was named".into());
        }
        if let Some(at) = self.at {
            if self.to != AttendsTo::Thing || self.seen_at_us.is_none() {
                return invalid("a place is of a thing, in a picture".into());
            }
            if ![at.x, at.y].iter().all(|part| (0.0..=1.0).contains(part)) {
                return invalid("a place is 0 to 1 of the picture".into());
            }
        }
        Ok(())
    }
}

/// Something the thinking wrote in a step, and when it was so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindNotice {
    /// On the host's monotonic clock.
    pub at_us: u64,
    pub what: String,
    /// [`ThoughtStep::forgot_us`] of the step that wrote it (contract 0.238).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

/// The thinking's own page of what was before its newest moments, as it wrote it: who was here, what was said and done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindPage {
    /// The time its first and its last moment were told, in words: "09:32 on Tuesday".
    pub from: String,
    pub until: String,
    pub text: String,
    /// The newest forget it knows of, as [`MindNotice::forgot_us`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

impl MindPage {
    /// The most bytes of its text. It is asked for in 150 words, and came to 235.
    pub const TEXT_MOST: usize = 4_000;
    const WHEN_MOST: usize = 64;

    pub fn check(&self) -> Result<(), Invalid> {
        let fits = |text: &str, most: usize| !text.trim().is_empty() && text.len() <= most;
        if !fits(&self.text, Self::TEXT_MOST)
            || ![&self.from, &self.until]
                .iter()
                .all(|when| fits(when, Self::WHEN_MOST))
        {
            return invalid("a page has a text and its times, none too long".into());
        }
        Ok(())
    }
}

/// Why a step asked for the acts it asked for: what it thought, and why it chose them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindReason {
    /// The step's id: the `cause` of each of its acts, and of a feeling's.
    pub step: String,
    #[serde(flatten)]
    pub notice: MindNotice,
}

/// The newest step that was told of words the record may not have (0.124).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindWithheld {
    /// When that step began, on the host's monotonic clock.
    pub at_us: u64,
    pub why: crate::memory_record::Withheld,
}

/// Whether somebody is at the lamp's own desk by what a look saw there, if only an arm or a hand (contract 0.580): the
/// eyes know people by their faces and bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearBy {
    /// When the picture was taken that shows it so, on the host's monotonic clock.
    pub at_us: u64,
    pub somebody: bool,
    /// When the newest picture was taken of which the model itself said so, where `at_us` is that of a later one that shows nothing else and
    /// wasn't asked of. Absent: `at_us`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_us: Option<u64>,
}

/// What the mind says back to the world (`mind/state`, contract 0.152): whether it can think, what
/// it attends to when nothing asks for its head, and what it noticed (0.162). On a change, and once a
/// second. `pai-world` alone reads it and passes it on whole as `world/state`'s `signals.mind`, as it
/// does the feeling; every other program reads it there. It has the thinking's own words, so it stays
/// on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
///
/// Its times are the writer's own clock. How long ago one was is counted from `at_us`, once, as a
/// message with a new `at_us` comes; they are the same clock on a lamp, and need not be on a desk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MindState {
    /// When it was said.
    pub at_us: u64,
    pub thinking: bool,
    /// What keeps it from thinking, one of [`MindState::WHYS`], or [`MindState::GONE`] in
    /// `pai-world`'s word; none while it thinks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Since when it can or can't.
    pub since_us: u64,
    /// What it attends to. Absent before a step names something, and while it can't think: nobody's
    /// head stays on a thing nobody thinks of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attends: Option<ThoughtAttends>,
    /// What it is aware of (0.162): the newest step's `awareness` that said anything, and when that
    /// step began. It and `saw` go as it falls asleep, and with a forget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aware: Option<MindNotice>,
    /// What it last saw (0.162): a step's `seeing`, and when the picture it was shown was taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saw: Option<MindNotice>,
    /// How the people there seemed (0.353): the `people` of the newest step that was shown a picture, and
    /// when that was taken. None when it said nothing of anybody. It goes as `saw` does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<MindNotice>,
    /// Its page of what was (contract 0.621). None before there is one, and while it was written of words the record may not
    /// have. It goes as `saw` does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<MindPage>,
    /// Why its newest steps that asked for an act did, the newest last, as many as the world keeps last acts
    /// ([`crate::WorldSelf::LAST_MOST`]). None of a step told of words the record may not have. They go as `saw` does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chose: Vec<MindReason>,
    /// The newest step told of words the record may not have (0.162): what the thinking says since
    /// then may say them again. Kept until a forget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<MindWithheld>,
    /// The number of the last entry of `world/state`'s `happened` that a whole thought was told ([`crate::Happened::n`], 0.592): what is above it is
    /// new to the thinking, also to one that begins anew. Absent before the first thought and since the lamp began to count from the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<u64>,
    /// Whether somebody is at its own desk, by its newest look that could tell (0.580). Absent before anybody was seen there, while its
    /// eyes are shut and asleep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<NearBy>,
    /// What it would like to tell them and found no room for yet (contract 0.612), the longest waiting first. It goes by itself once it is said or is no longer so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<MindWish>,
    /// What it has told them of that is so still (contract 0.612): said once, it is said until it clears. It goes as the world no longer says so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<MindSaid>,
}

/// A kind of a skill, as a fact of the world tells of it, that the lamp has told them of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindSaid {
    pub skill: String,
    pub kind: String,
    /// When it was said, on the thinking's clock.
    pub at_us: u64,
}

impl MindSaid {
    pub fn check(&self, now_us: u64) -> Result<(), Invalid> {
        crate::check_skill(&self.skill)?;
        check_id("said.kind", &self.kind)?;
        if self.at_us == 0 || self.at_us > now_us {
            return invalid("something was said at 0 or after at_us".into());
        }
        Ok(())
    }
}

/// A skill that the thinking picked by itself and whose words found no room, as others were talking. Its words are made when it's said, by what is so then: there are
/// none here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindWish {
    pub skill: String,
    /// Its kind, for a skill with several: "dusty".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// When it was picked, on the thinking's clock.
    pub since_us: u64,
    /// Whom it is for, by memory's ids. Empty: whoever is there, as for what is so of the room.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<String>,
}

impl MindWish {
    /// Whether it may be said at `at_us`.
    pub fn check(&self, at_us: u64) -> Result<(), Invalid> {
        crate::check_skill(&self.skill)?;
        if let Some(kind) = &self.kind {
            check_id("waits.kind", kind)?;
        }
        for person in &self.people {
            check_id("waits.people", person)?;
        }
        if self.since_us == 0 || self.since_us > at_us {
            return invalid("a wish waits since 0 or after at_us".into());
        }
        Ok(())
    }
}

impl MindState {
    pub const TYPE: &str = "pai_msgs/MindState";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/state";
    /// Said at once on a change, and once a second.
    pub const EVERY: std::time::Duration = std::time::Duration::from_secs(1);
    /// Good for three periods: a mind that says nothing is gone.
    pub const LASTS: std::time::Duration = std::time::Duration::from_secs(3);
    /// The program that thinks.
    pub const WRITERS: &[pai_bus::Writer] = ThoughtStep::WRITERS;
    /// The sleep rule has it asleep.
    pub const ASLEEP: &str = "asleep";
    /// `robot/online` says the lamp isn't.
    pub const OFFLINE: &str = "offline";
    /// It has no model to ask.
    pub const NO_MODEL: &str = "no_model";
    /// No fresh `world/state`, so there is nothing to think about.
    pub const NO_WORLD: &str = "no_world";
    /// Its last ask of the model failed, and none has been answered since.
    pub const UNANSWERED: &str = "unanswered";
    /// What the mind itself says keeps it from thinking.
    pub const WHYS: [&str; 5] = [
        Self::ASLEEP,
        Self::OFFLINE,
        Self::NO_MODEL,
        Self::NO_WORLD,
        Self::UNANSWERED,
    ];
    /// The mind has stopped speaking. `pai-world` alone says so.
    pub const GONE: &str = "gone";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    /// The mind that said this last, gone at `now_us`.
    pub fn gone(now_us: u64) -> Self {
        Self {
            at_us: now_us,
            thinking: false,
            why: Some(Self::GONE.to_owned()),
            since_us: now_us,
            attends: None,
            aware: None,
            saw: None,
            people: None,
            page: None,
            chose: Vec::new(),
            withheld: None,
            told: None,
            near: None,
            waits: Vec::new(),
            said: Vec::new(),
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let known = |why: &str| why == Self::GONE || Self::WHYS.contains(&why);
        if self.why.as_deref().map(known) != (!self.thinking).then_some(true) {
            return invalid("why is one of its reasons exactly while it can't think".into());
        }
        if self.since_us == 0 || self.since_us > self.at_us {
            return invalid("since_us is 0 or after at_us".into());
        }
        if self.chose.len() > crate::WorldSelf::LAST_MOST {
            return invalid("chose has more steps than the world keeps acts".into());
        }
        for reason in &self.chose {
            check_id("chose.step", &reason.step)?;
        }
        (self.said.iter()).try_for_each(|said| said.check(self.at_us))?;
        for (at, wish) in self.waits.iter().enumerate() {
            wish.check(self.at_us)?;
            if self.waits[..at].iter().any(|one| one.skill == wish.skill) {
                return invalid("a skill waits once".into());
            }
        }
        let one = [
            ("aware", &self.aware),
            ("saw", &self.saw),
            ("people", &self.people),
        ];
        let one = one.map(|(what, notice)| (what, notice.as_ref()));
        let reasons = self.chose.iter().map(|why| ("chose", Some(&why.notice)));
        for (what, notice) in one.into_iter().chain(reasons) {
            if let Some(notice) = notice {
                if notice.at_us == 0 || notice.at_us > self.at_us {
                    return invalid(format!("{what} is at 0 or after at_us"));
                }
                if notice.what.trim().is_empty() || notice.what.len() > ThoughtStep::TEXT_MOST {
                    let most = ThoughtStep::TEXT_MOST;
                    return invalid(format!("{what} is empty or over {most} bytes"));
                }
            }
        }
        self.page.as_ref().map_or(Ok(()), MindPage::check)?;
        if (self.withheld).is_some_and(|told| told.at_us == 0 || told.at_us > self.at_us) {
            return invalid("withheld is at 0 or after at_us".into());
        }
        if (self.near).is_some_and(|near| {
            let asked_us = near.asked_us.unwrap_or(near.at_us);
            asked_us == 0 || asked_us > near.at_us || near.at_us > self.at_us
        }) {
            return invalid("near is at 0, asked after its picture or after at_us".into());
        }
        let Some(attends) = &self.attends else {
            return Ok(());
        };
        if !self.thinking {
            return invalid("a mind that can't think attends to nothing".into());
        }
        if attends.since_us > self.at_us {
            return invalid("it attends to something from after at_us".into());
        }
        attends.check()
    }
}

/// What the talk says back to the world (`talk/state`, contract 0.162): the last line it answered, and
/// its answer as far as it is written. As words of it go to the voice, and once a second. `pai-world`
/// alone reads it, and shows it as `world/state`'s `signals.talk` while the talk is at it, and for as
/// long as the voice says that it answers that line (`voice/now`): how long an answer is still being
/// said is never guessed. It has words, so it stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkState {
    /// When it was said, on the host's monotonic clock.
    pub at_us: u64,
    /// The line, by the id `voice/now` and `hearing/line` have it under. Absent before the first one,
    /// and after a forget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// The talk is still at that answer: words of it are to come, or it waits to hear that the voice
    /// has said them. An answer handed to the voice whole may still be playing (`voice/now`).
    #[serde(default)]
    pub at_it: bool,
    /// The answer so far; empty before its first words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// It was told of words the record may not have, so its own may say them again (0.124).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// The newest forget that all the answer was told from knows of (contract 0.238).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    /// What it looks up on the web for somebody, by the line that asked it, the oldest first (contract
    /// 0.315): from the look's start until what came is told, or let go of. "Let me look" is an answer
    /// that is over; this isn't.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looking: Vec<TalkLook>,
    /// Somebody here is in need: when they last said words that may mean they might harm themselves
    /// (contract 0.339), for as long as the care hold after them lasts.
    /// The body makes no move of its own then, and the thinking knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_need_us: Option<u64>,
    /// The last complete wake-up call, on this boot's clock. No words or identity.
    /// World leaves it out after a person stirs or speaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rang: Option<crate::Rang>,
    /// What can't go on until somebody does their part: their guess, their answer to a riddle, what it
    /// has to know for what they asked (contract 0.388). Absent while the talk waits for nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<TalkWait>,
    /// The answers it keeps the rest of, by the decisions their words were asked for under: they were cut short. It goes on
    /// with them if they want that, so nobody else does. One goes once it is told, at a "stop" or a forget, or after a while.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keeps: Vec<String>,
}

/// The wake-up time they set and when the speaker finished the call on this boot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rang {
    /// When the timer or reminder was due, in Unix milliseconds.
    pub due_unix_ms: i64,
    /// The speaker's playback completion time on this boot, in microseconds.
    pub at_us: u64,
}

/// What the talk waits for from somebody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkWait {
    /// In a few words, as they go on from "You are waiting for".
    pub what: String,
    /// Since when, on the host's monotonic clock.
    pub since_us: u64,
}

impl TalkWait {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.since_us == 0 {
            return invalid("it waits since 0".into());
        }
        check_text("waits_for.what", &self.what, ThoughtStep::TEXT_MOST, false)
    }
}

/// A look on the web that the talk owes somebody the end of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkLook {
    pub line: String,
    /// Since when, on the host's monotonic clock. Another look for the same line goes on from the first.
    pub since_us: u64,
    /// What it looks up for that line, each look's words as the model asked for them (contract 0.417): two questions in one
    /// line are two looks. Absent of a line in a care turn, whose words are kept nowhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub what: Vec<String>,
    /// What came is there, and is kept for whoever asked: they have gone, and nobody is there, or somebody else who isn't
    /// to hear it (contract 0.475). Nothing goes on for that line until they are back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// The ask of `pai-act` to tell what came, once there is one: by it a mind that starts again finds
    /// whether they have heard it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

impl TalkLook {
    pub(crate) fn check(&self) -> Result<(), Invalid> {
        check_id("looking.line", &self.line)?;
        if self.since_us == 0 {
            return invalid("it looks something up since 0".into());
        }
        for what in &self.what {
            if crate::memory_note::one_line(what).as_deref() != Some(what.as_str()) {
                return invalid("looking.what has words that aren't one line".into());
            }
        }
        self.ask
            .as_ref()
            .map_or(Ok(()), |ask| check_id("looking.ask", ask))
    }
}

impl TalkState {
    pub const TYPE: &str = "pai_msgs/TalkState";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "talk/state";
    pub const EVERY: std::time::Duration = std::time::Duration::from_secs(1);
    /// Good for three periods: a talk that says nothing is gone.
    pub const LASTS: std::time::Duration = std::time::Duration::from_secs(3);
    /// The most of an answer it carries, in bytes, from its beginning: the bus refuses a message that
    /// is too long, and then `world/state`, which passes it on, would be missing whole.
    pub const SAID_MOST: usize = 4_000;
    /// The program that talks.
    pub const WRITERS: &[pai_bus::Writer] = crate::MindDecision::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    /// The answer goes, as it may hold what was forgotten. What is looked up has no words, nor has that
    /// somebody is in need: they still are.
    pub fn forget(&mut self) {
        *self = Self {
            looking: std::mem::take(&mut self.looking),
            in_need_us: self.in_need_us,
            ..Self::default()
        };
    }

    /// More of the answer, as far as there is room.
    pub fn says(&mut self, text: &str) {
        let room = Self::SAID_MOST.saturating_sub(self.said.len());
        self.said.push_str(&text[..text.floor_char_boundary(room)]);
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if self.said.len() > Self::SAID_MOST {
            return invalid(format!("said is over {} bytes", Self::SAID_MOST));
        }
        if self
            .rang
            .is_some_and(|rang| rang.at_us == 0 || rang.at_us > self.at_us)
        {
            return invalid("rang.at_us is outside the talk's clock".into());
        }
        self.looking.iter().try_for_each(TalkLook::check)?;
        (self.waits_for.as_ref()).map_or(Ok(()), TalkWait::check)?;
        (self.keeps.iter()).try_for_each(|of| check_id("keeps", of))?;
        match &self.answers {
            Some(line) => check_id("answers", line),
            None if self.at_it || !self.said.is_empty() => invalid("it answers no line".into()),
            None => Ok(()),
        }
    }
}

/// Short text: at most `most` bytes, empty only where `may_be_empty`, and
/// no control characters (one line, as the model's record gives it).
pub(crate) fn check_text(
    what: &str,
    text: &str,
    most: usize,
    may_be_empty: bool,
) -> Result<(), Invalid> {
    if text.is_empty() && !may_be_empty {
        return invalid(format!("{what} is empty"));
    }
    if text.len() > most {
        return invalid(format!("{what} is {} bytes: at most {most}", text.len()));
    }
    if text.chars().any(char::is_control) {
        return invalid(format!("{what} has a control character"));
    }
    Ok(())
}

/// Who asks for an act on [`ActRequest`]: the lamp's own minds, which `pai-act` ranks (the
/// design's row 19, the PM's 09:39 and 10:05 on #12464). A sender never sets its own rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActFrom {
    /// The stream's step (`pai-thought`).
    Thought,
    /// Turning to someone (`pai-attention`).
    Attention,
    /// The body's own feeling and breath (`pai-expression`).
    Expression,
    /// The talker's words (`pai-talk`).
    Talk,
    /// A person's own app: what they tap is theirs, as what they say is (`pai-cloud`).
    App,
    /// A program on a paired computer (`pai-control`). It asks as a skill does, below a talk (0.194).
    Computer,
    /// A step of a skill's run, its `cause` the run's id (stage 1, seam 1).
    Skill,
    /// A person's stop, from the reflexes (`pai-gate`).
    Gate,
    /// An agent, or a script it runs, doing the work [`ActRequest::task`] (0.188).
    Agent,
    /// A part of the lamp that has something of its own to say: set-up, of a new Wi-Fi (0.307); the eyes' promise and
    /// the app's page (0.325).
    Part,
    /// A developer's program, by the bridge: its own words and no more (`voice/say`).
    Program,
}

/// One act the lamp's mind wants done (`act/request`): the shared action layer's one way in.
/// `pai-act` alone reads it, gives each device one turn at a time by its fixed rank, and is
/// the one writer of the part topics; it reports done or cut on `act/progress` by [`Self::id`].
/// It carries the step's own action (`what` may be words: a talk, a note), so it stays on the
/// lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActRequest {
    /// Unique across the writer's restarts: a step's act is `<step>-<n>`, `n` its place.
    pub id: String,
    pub at_us: u64,
    /// What it is for: the step's id, or a reflex's own cause; none for an act with no cause
    /// to name (the PM's 10:46 on #12464).
    #[serde(default)]
    pub cause: Option<String>,
    /// The line in which a person asked for this act, or the touch or the app's ask that did.
    /// None is the lamp's own idea, as a move the talker marks in its words is (stage 1, seam 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    pub from: ActFrom,
    /// The act, as a step's record gives it. Never an `intention`, which stays in the stream.
    pub action: StepAction,
    /// When it goes: as the voice begins a phrase (`voice/phrase`), for a move, a light or a feeling the
    /// talker marks in its words, or at a moment, for an act. None, at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<ActWhen>,
    /// The step that asks it was told of words the record may not have (0.124, 0.162), so the act may
    /// say them again: no record keeps its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// [`ThoughtStep::forgot_us`] of the step that asks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    /// A move a skill drew, whole, as `body/move` takes it: `action.what` then only names it.
    /// `pai-act` passes it on unread, and what a joint may do is the body's to judge. Or, with a
    /// light, one over time, as `light/request` takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Drawn>,
    /// The words themselves, for a talk its asker writes: a piece of it, as it is written (contract
    /// 0.153). `what` then only names it. The first piece's request is the whole talk's. On
    /// [`crate::ActAskReply::SERVICE`] alone, which is private: no topic carries a word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<crate::TalkPiece>,
    /// With a stop: when the person asked it ([`crate::GateStop::said_us`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_us: Option<u64>,
    /// Whose timers and reminders a change of one is for. None is the room's. Of a [`crate::FORGET_FACE`], whose face, when
    /// the line they asked it in is forgotten already. It names a person, so
    /// it comes on [`crate::ActAskReply::SERVICE`] alone, as `piece` does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller: Option<crate::ScheduleCaller>,
    /// The work an agent's act is for: its number in `pai-tasks`. The door fills it in, never the
    /// model. It says whose act it is and gives no right (contract 0.188).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<u64>,
}

/// What an act's asker drew itself ([`ActRequest::drawn`]): their frames tell the two apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Drawn {
    Move(DrawnMove),
    Light(DrawnLight),
}

impl Drawn {
    pub fn a_move(&self) -> Option<&DrawnMove> {
        match self {
            Self::Move(drawn) => Some(drawn),
            Self::Light(_) => None,
        }
    }

    pub fn a_light(&self) -> Option<&DrawnLight> {
        match self {
            Self::Light(drawn) => Some(drawn),
            Self::Move(_) => None,
        }
    }
}

/// What an act waits for ([`ActRequest::when`]): their fields tell the two apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ActWhen {
    Phrase(ActPhrase),
    Moment(ActMoment),
}

/// A moment an act of the library begins at, on the lamp's own clock (contract 0.197): two lamps that agreed
/// on one start together. Its script starts at once, and its first ask waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActMoment {
    pub at_us: u64,
}

/// The phrase an act goes with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActPhrase {
    /// The speech: the line it answers, or the lamp's own say's ask id.
    pub of: String,
    /// The talker's own name for the phrase in it.
    pub mark: String,
}

/// A pose an act asks the body to hold ([`ActRequest::pose`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseAsked<'a> {
    pub name: &'a str,
    /// The place across the picture it is turned to, -1 (left) to 1.
    pub toward: Option<f64>,
}

impl ActRequest {
    /// The names in `arg`, [`Self::TELLS`] or [`Self::MAY_TELL`].
    pub fn names(&self, arg: &str) -> Vec<&str> {
        let names = (self.action.args).get(arg).and_then(|told| told.as_array());
        (names.into_iter().flatten())
            .filter_map(|name| name.as_str())
            .collect()
    }

    /// A local skill at the time its owner enabled. Only the private
    /// schedule reader can attest that its time has come.
    pub fn scheduled_skill(id: String, cause: String, skill: String, at_us: u64) -> Self {
        // Like a reminder, use the due ask's own id. There is no new
        // heard line to wait for. Each step inherits its run's asker.
        Self {
            asked_by: Some(id.clone()),
            id,
            at_us,
            cause: Some(cause),
            from: ActFrom::Talk,
            action: StepAction {
                kind: ActionKind::Skill,
                what: skill,
                answers: None,
                args: BTreeMap::from([("at_its_time".into(), serde_json::Value::Bool(true))]),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
            task: None,
        }
    }

    /// The phrase it goes with, if it goes with one.
    pub fn phrase(&self) -> Option<&ActPhrase> {
        match &self.when {
            Some(ActWhen::Phrase(phrase)) => Some(phrase),
            _ => None,
        }
    }

    /// The moment it begins at, if it has one.
    pub fn moment_us(&self) -> Option<u64> {
        match &self.when {
            Some(ActWhen::Moment(moment)) => Some(moment.at_us),
            _ => None,
        }
    }

    /// [`Self::file`]'s place in the args, and the most bytes it has.
    pub const FILE: &str = "file";
    pub const FILE_MOST: usize = 512;
    /// [`Self::voice`]'s place in the args.
    pub const VOICE: &str = "voice";
    /// `true` on a part's words that are for whoever is there: with nobody there they aren't said
    /// ([`Self::only_if_here`]).
    pub const ONLY_IF_HERE: &str = "only_if_here";

    pub const TYPE: &str = "pai_msgs/ActRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/request";
    /// `pai-act`'s name on this topic: it alone carries an ask out. Others read it for a person's stop.
    pub const READER: &str = "act";
    /// A task's arg that stops work under way: its number, or `true` for the only one going.
    pub const STOP: &str = "stop";
    /// A task's arg, the talk's alone, about signing a person's computer in (contract 0.235): `"start"`
    /// for the code to say, `"state"` for how far it is and the account to ask about, or
    /// `{id, answer: "yes"|"no"}` for what they answered, by their line.
    pub const SIGN_IN: &str = "sign_in";
    /// The key that brings what the person said to the question their work waits with (contract
    /// 0.312): `{task, word, yes, words}`, the question's number, whether it was a yes, and their words.
    pub const ANSWER: &str = "answer";
    /// The arg of a step's task that names a skill on the robot. It is asked for on
    /// [`crate::TasksRequest`] (contract 0.217).
    pub const SKILL: &str = "skill";
    /// A task's arg, the talk's alone: memory's id of the known person whose line asks it
    /// ([`crate::known::is_person_id`]). Absent when nobody can tell who said it.
    pub const PERSON: &str = "person";
    /// A talk's arg, with its first piece: its words begin by then, on this boot's clock, or not at
    /// all. Without it the talk waits as long as others go before it.
    pub const BEGINS_BY: &str = "start_before_us";
    /// A talk's arg: it sounds on a lamp put to sleep too ([`crate::GateMaySay`], contract 0.367). The
    /// mind says it of what a person set to sound at its time, an alarm, a timer or a reminder;
    /// `pai-skills` of a warning, that the air reads like smoke. No model and no skill says it itself.
    pub const RINGS: &str = "rings";
    /// A talk's arg, and on an ask of the voice: a warning, as somebody may be hurt. It is said at once, into any talk and
    /// into the lamp's own words, and isn't over when somebody talks into it (contract 0.476). No model says it.
    pub const WARNS: &str = "warns";
    /// On the mind's ask of the voice, a remark's: it has judged that this one may be said beside people who talk to each other, a soft hello to
    /// whoever has just come. The voice waits for no line that is known to be said to others; for a call, and for one that may be for
    /// the lamp, it waits as ever (contract 0.581). No model says it.
    pub const BESIDE_TALK: &str = "beside_talk";
    /// A talk's arg: the names of what it is asked for to tell: a timer's delivery, a job's word, a look-up
    /// (`due-…`, `work-…`, `found-…`). Whoever owes the thing says it, no model. `pai-act` alone reads it, to see
    /// one thing told by two (`docs/one-telling.md`).
    pub const TELLS: &str = "tells";
    /// A talk's arg: the names of what stood in what its model was told, as due. It may have told them or not.
    pub const MAY_TELL: &str = "may_tell";
    /// An act's arg: whose it is among the ring's and the body's askers, `skill:<name>`,
    /// `control:<client>`, or for a program on the developer's bridge any name that isn't the lamp's
    /// ([`Self::source`]). Its program says it, never a model.
    pub const SOURCE: &str = "source";
    /// `true` on an act of the library asked for its moves alone (contract 0.347): its light and its
    /// sounds are left out. A program's gesture is one, as the program lights the ring itself.
    pub const MOVES_ALONE: &str = "moves_alone";
    /// A skill's linked account read. Only the speaker receives the words.
    pub const PRIVATE_READ: &str = "private_read";
    /// `true` on a skill's light that is owed ([`Self::owed`]).
    pub const OWED: &str = "owed";
    /// How high a `stand` is to be, 1 to 100 percent of the lamp's own ([`Self::share`]).
    pub const SHARE: &str = "share";
    /// The body word of a pose held ([`Self::pose`]), and its args.
    pub const POSE: &str = "pose";
    pub const NAME: &str = "name";
    pub const TOWARD: &str = "toward";
    /// The poses there are: over the desk, reading what lies on it.
    pub const POSES: [&str; 1] = ["reading"];
    /// A computer's arg: the priority its program names for the act ([`Self::priority`]). A skill's line has it as
    /// `safety` when it goes before the other skills' ([`Self::goes_first`]).
    pub const PRIORITY: &str = "priority";
    /// The app's name at the ring, over a paired computer's light: the person's own preview.
    pub const APP: &str = "cloud";
    /// The units a reader takes it from. Each sender adds its own line as it begins sending.
    pub const WRITERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new("pai-thought.service", "root"),
        // The talker: the moves and lights it marks in its words.
        pai_bus::Writer::new("pai-mind.service", "pai"),
        // Turning to someone who called, came or speaks.
        pai_bus::Writer::new("pai-attention.service", "pai"),
        // A person's stop. Who acts on one takes it from this sender alone
        // ([`crate::GateStop::WRITERS`]).
        pai_bus::Writer::new("pai-gate.service", "pai"),
        // The ring's lift for someone, the light of a feeling, and a medium or big one's gesture.
        pai_bus::Writer::new("pai-expression.service", "pai"),
    ];

    /// The `cause` of a feeling's light. It shows for as long as the feeling is
    /// felt, renewed under its id, and is no act of its own: its end is told to
    /// nobody, as the head's side of it isn't.
    pub const FEELING: &str = "feeling";
    /// The `cause` of the light's lift as the lamp is called: at its name, and for a line in an open
    /// conversation with it (contract 0.258).
    pub const CALLED: &str = "called";
    /// The same lift for a hand that opened the lamp's ear (`call/open`, contract 0.435): nobody has called it.
    pub const TOUCHED: &str = "touched";
    /// The `cause` of the point that goes round while the lamp thinks of what it was told: it shows as the answer to a
    /// call does ([`Self::answers_a_call`]), and its end says what it was for (contract 0.436).
    pub const THINKS: &str = "thinks";
    /// The `cause` of the light's lift as the lamp notices someone: who comes, looks at it, or says a line that may
    /// be for it (contract 0.163).
    pub const NOTICED: &str = "notice";
    /// The `cause` of the light's dip as the lamp starts at a sudden sound (contract 0.464).
    pub const STARTLED: &str = "startled";
    /// The `cause` of the one arc that goes round the ring as work the lamp does for somebody waits for their answer: it
    /// notices nobody then (contract 0.491).
    pub const WAITS: &str = "waits_for_them";

    /// Whether this is the light answering a call, or that it thinks of what was said. It goes with the head's turn
    /// to who called, so over a dance's light and a skill's, and is over with the line.
    pub fn answers_a_call(&self) -> bool {
        self.from == ActFrom::Expression
            && self.action.kind == ActionKind::Light
            && matches!(
                self.cause.as_deref(),
                Some(Self::CALLED | Self::TOUCHED | Self::THINKS)
            )
    }

    /// Whether it sounds on a sleeping lamp too ([`Self::RINGS`]).
    pub fn rings(&self) -> bool {
        let its_to_say = match self.from {
            ActFrom::Talk => self.asked_by.is_some(),
            ActFrom::Thought => {
                self.action.what == crate::MindTalk::WAKE_AGAIN
                    && self.action.answers.is_none()
                    && self
                        .action
                        .args
                        .get(crate::MindTalk::RANG_US)
                        .and_then(serde_json::Value::as_u64)
                        .is_some_and(|us| us > 0)
            }
            from => from == ActFrom::Skill,
        };
        its_to_say
            && self.action.kind == ActionKind::Talk
            && self.action.args.get(Self::RINGS) == Some(&serde_json::Value::Bool(true))
    }

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Whose act it is, for one that isn't the lamp's own: a skill's, a computer's or the app's.
    pub fn source(&self) -> Option<&str> {
        match self.from {
            ActFrom::App => Some(Self::APP),
            ActFrom::Skill | ActFrom::Computer | ActFrom::Part | ActFrom::Program => {
                self.action.args.get(Self::SOURCE)?.as_str()
            }
            _ => None,
        }
    }

    /// Whether a computer takes back everything asked in a line of its own (contract 0.335): the line
    /// is what it withdraws, and what it was asked by.
    pub fn ends_its_line(&self) -> bool {
        self.from == ActFrom::Computer
            && self.action.kind == ActionKind::Withdraw
            && self.asked_by.as_ref() == Some(&self.action.what)
    }

    /// Whether it asks the body for `word`.
    fn is_body(&self, word: &str) -> bool {
        self.action.kind == ActionKind::Body && self.action.what == word
    }

    /// A pose to hold (`what: "pose"`, contract 0.194), one of [`Self::POSES`]. None when it asks for
    /// none, or for one there isn't.
    pub fn pose(&self) -> Option<PoseAsked<'_>> {
        let args = self.is_body(Self::POSE).then_some(&self.action.args)?;
        let name = args.get(Self::NAME)?.as_str()?;
        let toward = match args.get(Self::TOWARD) {
            None | Some(serde_json::Value::Null) => None,
            Some(toward) => Some(toward.as_f64().filter(|at| (-1.0..=1.0).contains(at))?),
        };
        (Self::POSES.contains(&name)).then_some(PoseAsked { name, toward })
    }

    /// Whether its `args.share` is no height a `stand` can be asked at.
    pub fn is_no_height(&self) -> bool {
        self.is_body(crate::BodyMoveRequest::STAND)
            && self.action.args.contains_key(Self::SHARE)
            && self.share().is_none()
    }

    /// The height a `stand` is asked at, in percent of the lamp's own, kept until the next (contract
    /// 0.194). None is the height a person asked for last, else the lamp's own (0.222).
    pub fn share(&self) -> Option<u8> {
        let share = self
            .action
            .args
            .get(Self::SHARE)
            .filter(|_| self.is_body(crate::BodyMoveRequest::STAND))?;
        let share = u8::try_from(share.as_u64()?).ok()?;
        crate::StandAsked::theirs(share)
            .check()
            .ok()
            .map(|()| share)
    }

    /// Whether it is a light that is owed ([`crate::ActFor::Owed`]): the sign that the lamp keeps
    /// watch, so that nobody is watched without it, a warning's, or that of news a person waits for.
    /// No hold and no stop puts it out: its asker takes it back.
    pub fn owed(&self) -> bool {
        self.action.args.contains_key(Self::OWED)
    }

    /// Whether `source` is a name the lamp itself shows light under: the app's, its programs', a
    /// feeling's or its agent's. A program on a computer has any other.
    fn the_lamps(source: &str) -> bool {
        source == Self::APP
            || source == "pai-act"
            || source == "pai-light"
            || crate::LightRequest::NAMES.contains(&source)
            || source.starts_with("agent:")
            || source == "expression"
            || source.starts_with("expression-")
    }

    /// Whose light an agent's is at `light/call`: its work's, so that it never takes the place of
    /// one a person asked for, and goes as the work does.
    pub fn agents(task: u64) -> String {
        format!("{}{task}", Self::AGENTS)
    }

    /// How [`Self::agents`] begins: an act's claim that has it is some work's own.
    pub const AGENTS: &str = "agent:";

    /// The recording a talk plays in place of words (`args.file`), of a skill's, a computer's or a part's own.
    pub fn file(&self) -> Option<&str> {
        self.action.args.get(Self::FILE)?.as_str()
    }

    /// The voice a part's words are said in, by its name, in place of the lamp's own (`args.voice`): somebody listens to
    /// one before they choose it.
    pub fn voice(&self) -> Option<&str> {
        self.action.args.get(Self::VOICE)?.as_str()
    }

    /// Whether these words are for whoever is there, and for nobody else: "I'm updating now" to an empty room says
    /// nothing to anybody. A reminder is no such line, as somebody may hear it from the next room.
    pub fn only_if_here(&self) -> bool {
        self.action.args.contains_key(Self::ONLY_IF_HERE)
    }

    /// The end of the work `task`, as its own door asks it: all it has under way goes back.
    pub fn work_over(task: u64, at_us: u64) -> Self {
        Self {
            id: format!("work-over-{task}"),
            at_us,
            cause: None,
            asked_by: None,
            piece: None,
            from: ActFrom::Agent,
            task: Some(task),
            action: StepAction {
                kind: ActionKind::Withdraw,
                what: task.to_string(),
                answers: None,
                args: BTreeMap::new(),
            },
            withheld: None,
            forgot_us: None,
            drawn: None,
            when: None,
            said_us: None,
            caller: None,
        }
    }

    /// Whether it is a warning ([`Self::WARNS`]): it waits for no turn. A skill's or a part's alone.
    pub fn warns(&self) -> bool {
        matches!(self.from, ActFrom::Skill | ActFrom::Part)
            && self.action.kind == ActionKind::Talk
            && (self.action.args.get(Self::WARNS))
                .is_some_and(|warns| *warns == serde_json::json!(true))
    }

    /// Whether it is a line that can't stand in a row behind the others: the air reads like smoke, or the lamp is about
    /// to go off.
    pub fn goes_first(&self) -> bool {
        matches!(self.from, ActFrom::Skill | ActFrom::Part)
            && self.action.kind == ActionKind::Talk
            && (self.action.args.get(Self::PRIORITY))
                .is_some_and(|named| *named == serde_json::json!(crate::Priority::Safety))
    }

    /// The priority a computer's program names for its act, if it names one.
    pub fn priority(&self) -> Option<crate::Priority> {
        let named = self.action.args.get(Self::PRIORITY);
        let named = named.filter(|_| self.from == ActFrom::Computer)?;
        serde_json::from_value(named.clone()).ok()
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        let said = self.from == ActFrom::Skill && self.action.args.contains_key(Self::SOURCE);
        if said
            || matches!(
                self.from,
                ActFrom::Computer | ActFrom::Part | ActFrom::Program
            )
        {
            let named = |source: &str| {
                let own = match self.from {
                    ActFrom::Skill => source.starts_with("skill:"),
                    ActFrom::Part => source.starts_with("part:"),
                    ActFrom::Program => source.starts_with("program:"),
                    _ => !Self::the_lamps(source),
                };
                own && !source.is_empty()
                    && !source.ends_with(':')
                    && source.len() <= crate::Claim::SOURCE_MOST
                    && !source.chars().any(char::is_control)
            };
            if !self.source().is_some_and(named) {
                return invalid(
                    "a skill, a computer, a part or a program names itself, and nobody else".into(),
                );
            }
        }
        if self.from == ActFrom::Computer
            && self.action.args.contains_key(Self::PRIORITY)
            && self.priority().is_none()
        {
            return invalid("args.priority is one of the claims' priorities".into());
        }
        if let Some(owed) = self.action.args.get(Self::OWED) {
            let lights = self.from == ActFrom::Skill && self.action.kind == ActionKind::Light;
            if !lights || !said || *owed != true {
                return invalid(
                    "args.owed is true, on a light a skill asks in its own name".into(),
                );
            }
        }
        if self.from == ActFrom::Part
            && !matches!(self.action.kind, ActionKind::Talk | ActionKind::Withdraw)
        {
            return invalid("a part has something to say, and nothing else".into());
        }
        if self.action.args.contains_key(Self::FILE) && self.action.kind == ActionKind::Talk {
            let theirs = matches!(
                self.from,
                ActFrom::Skill | ActFrom::Computer | ActFrom::Part
            );
            let file = self.file().is_some_and(|file| {
                file.starts_with('/') && file.len() <= Self::FILE_MOST && !file.contains("/../")
            });
            if !theirs || !file || self.piece.is_some() {
                return invalid(
                    "a recording is played for a skill, a computer or a part, by its whole path"
                        .into(),
                );
            }
        }
        if self.action.args.contains_key(Self::VOICE) && self.action.kind == ActionKind::Talk {
            let one = |name| matches!(crate::chosen_voice::fit_voice(name), Ok(Some(_)));
            if self.from != ActFrom::Part || self.piece.is_none() || !self.voice().is_some_and(one)
            {
                return invalid("a part's own words are said in a voice of the lamp's".into());
            }
        }
        if let Some(private) = self.action.args.get(Self::PRIVATE_READ)
            && (*private != true
                || self.from != ActFrom::Skill
                || self.action.kind != ActionKind::Talk
                || self.piece.is_none())
        {
            return invalid("args.private_read is true on a skill's exact line".into());
        }
        if let Some(here) = self.action.args.get(Self::ONLY_IF_HERE)
            && (self.from != ActFrom::Part || self.action.kind != ActionKind::Talk || *here != true)
        {
            return invalid("args.only_if_here is true, on what a part has to say".into());
        }
        let stop = self.action.kind == ActionKind::Stop;
        if stop != (self.from == ActFrom::Gate) || stop != self.said_us.is_some() {
            return invalid("a stop is the gate's, and says when it was asked".into());
        }
        if stop && crate::GateStop::of(self).is_none_or(|stop| stop.check().is_err()) {
            return invalid("a stop out of its bounds".into());
        }
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        let agent = self.from == ActFrom::Agent;
        if agent != self.task.is_some_and(|task| task > 0) || agent != self.task.is_some() {
            return invalid("an agent's act names its work, and no other act does".into());
        }
        if agent {
            // Who asked for the work is known by the work: an agent doesn't say it.
            if self.asked_by.is_some() || self.action.answers.is_some() || self.when.is_some() {
                return invalid("an agent says nothing of who asked".into());
            }
            let kinds = [
                ActionKind::Act,
                ActionKind::Body,
                ActionKind::Light,
                ActionKind::Withdraw,
            ];
            // The `light` tool is a call, as the talk's is, with its end: without `seconds` it
            // would be the person's own light.
            let light = self.action.kind == ActionKind::Call
                && crate::ActionServer::of_setting(&self.action.what)
                    == Some(crate::ActionServer::Light)
                && self.action.args.contains_key("seconds");
            // The `timer` tool, whose door says who asked for the work: what it sets is that person's.
            let timer = self.action.kind == ActionKind::Call
                && crate::Actor::SCHEDULE_CALLS.contains(&self.action.what.as_str())
                && (self.caller.as_ref()).is_some_and(|caller| !caller.everyone);
            if !light && !timer && !kinds.contains(&self.action.kind) {
                return invalid(
                    "an agent moves, lights, sets timers for whoever asked for its work, and takes \
                     its own acts back"
                        .into(),
                );
            }
        }
        if let Some(cause) = &self.cause {
            check_id("cause", cause)?;
        }
        if let Some(asked_by) = &self.asked_by {
            check_id("asked_by", asked_by)?;
        }
        if self.moment_us().is_some() && self.action.kind != ActionKind::Act {
            return invalid("only an act of the library begins at a moment".into());
        }
        if let Some(when) = self.phrase() {
            check_id("when.of", &when.of)?;
            check_id("when.mark", &when.mark)?;
            let kinds = [
                ActionKind::Act,
                ActionKind::Body,
                ActionKind::Light,
                ActionKind::Feel,
            ];
            if !kinds.contains(&self.action.kind) {
                return invalid(
                    "only an act, a move, a light or a feeling goes with a phrase".into(),
                );
            }
        }
        if let Some(drawn) = &self.drawn {
            let draws = matches!(
                (self.from, drawn),
                (ActFrom::Skill | ActFrom::Computer, _) | (ActFrom::Expression, Drawn::Move(_))
            );
            match (drawn, self.action.kind) {
                _ if !draws => {
                    return invalid(
                        "only a skill, a computer or expression (a move) draws one".into(),
                    );
                }
                (Drawn::Move(drawn), ActionKind::Body) => drawn.check()?,
                (Drawn::Light(drawn), ActionKind::Light) => drawn.check()?,
                _ => return invalid("a move is drawn as a move, and a light as a light".into()),
            }
        }
        if matches!(self.action.kind, ActionKind::Intention | ActionKind::Search) {
            return invalid("an intention or a search stays in the stream".into());
        }
        if self.action.kind == ActionKind::Call && self.action.what == crate::SET_SETTING {
            if self.from != ActFrom::Talk || self.asked_by.is_none() {
                return invalid("a setting is changed for a person's line alone".into());
            }
            let args = serde_json::json!(self.action.args);
            if crate::Setting::asked(&args).is_none() {
                return invalid("no such setting, or not a value it takes".into());
            }
        }
        if self.action.kind == ActionKind::Call && self.action.what == crate::TURN_SKILLS {
            if self.from != ActFrom::Talk || self.asked_by.is_none() {
                return invalid("a skill is turned off or on for a person's line alone".into());
            }
            if crate::SkillsTurnRequest::of(&serde_json::json!(self.action.args)).is_none() {
                return invalid("not what is asked of a skill".into());
            }
        }
        if self.action.kind == ActionKind::Call && crate::is_their_face(&self.action.what) {
            if self.from != ActFrom::Talk || self.asked_by.is_none() {
                return invalid("a face is learned or forgotten for a person's line alone".into());
            }
            let args = serde_json::json!(self.action.args);
            if !crate::asks_their_face(&self.action.what, &args) {
                return invalid("not what is asked of a face".into());
            }
        }
        if self.action.kind == ActionKind::Task {
            let stop = self.action.args.get(Self::STOP);
            if stop.is_some_and(|stop| *stop != true && stop.as_u64().is_none_or(|n| n == 0)) {
                return invalid("args.stop is a work's number, or true".into());
            }
            // One door for each: work begins on `tasks/request` alone.
            let answer = self.action.args.contains_key(Self::ANSWER);
            if stop.is_none() && !answer && !self.action.args.contains_key(Self::SIGN_IN) {
                return invalid("work and a skill are asked for on tasks/request".into());
            }
            let person = self.action.args.get(Self::PERSON);
            if person.is_some_and(|id| !id.as_str().is_some_and(crate::known::is_person_id)) {
                return invalid("args.person is memory's id of a person".into());
            }
            // All are a person's line's: the thinking has none.
            if (stop.is_some() || answer || person.is_some()) && self.from != ActFrom::Talk {
                return invalid("only the talk stops work, answers it or says who asks".into());
            }
        }
        if let Some(piece) = &self.piece {
            if self.action.kind != ActionKind::Talk {
                return invalid("only a talk comes in pieces".into());
            }
            piece.check()?;
        }
        if let Some(caller) = &self.caller {
            let of_theirs = crate::Actor::of_call(&self.action.what) == crate::Actor::Schedule
                || self.action.what == crate::FORGET_FACE;
            if self.action.kind != ActionKind::Call || !of_theirs {
                return invalid(
                    "only a change of a timer or reminder, or a face forgotten, has a caller"
                        .into(),
                );
            }
            caller.check()?;
        }
        if self.action.kind == ActionKind::Call
            && self.action.what == crate::Actor::SCHEDULE_CHANGE
            && (self.from != ActFrom::App || self.caller.is_some())
        {
            return invalid("the schedule's own request is an app's, and says itself whose".into());
        }
        self.action.check()
    }
}

/// The stream's topics: what `declaration_of` finds for each.
pub fn brain_thought_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (ThoughtStep::TOPIC, ThoughtStep::declaration()),
        (ActRequest::TOPIC, ActRequest::declaration()),
        (MindState::TOPIC, MindState::declaration()),
        (crate::LookFound::TOPIC, crate::LookFound::declaration()),
        (crate::Missed::TOPIC, crate::Missed::declaration()),
        (crate::LookAt::TOPIC, crate::LookAt::declaration()),
        (TalkState::TOPIC, TalkState::declaration()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// To "Shall I send it?" somebody may dictate the whole mail anew: what they said goes as long as a line can
    /// be, and any other act's settings stay as small as they were.
    #[test]
    fn what_they_answer_an_agent_may_be_as_long_as_a_line() {
        let act = |what: &str, args: serde_json::Value| {
            serde_json::from_value::<StepAction>(
                serde_json::json!({"kind": "task", "what": what, "args": args}),
            )
            .unwrap()
        };
        let answer = |long: usize| {
            let words = "n".repeat(long);
            act(
                "answer",
                serde_json::json!({"answer": {"task": 7, "word": 5, "yes": false, "words": words}}),
            )
        };
        assert_eq!(answer(crate::HearingLine::WORDS_MOST).check(), Ok(()));
        let more = crate::HearingLine::WORDS_MOST + ThoughtStep::ARGS_BYTES_MOST;
        assert!(answer(more).check().is_err());
        assert!(
            act(
                "stop",
                serde_json::json!({"stop": 7, "note": "n".repeat(1_100)})
            )
            .check()
            .is_err()
        );
    }

    /// A part of the lamp says something, a recording too, and does nothing else.
    #[test]
    fn a_part_has_something_to_say_and_nothing_else() {
        let act = |from: &str, kind: &str, args: serde_json::Value| -> ActRequest {
            serde_json::from_value(serde_json::json!({"id": "p-1", "at_us": 1, "from": from,
                "action": {"kind": kind, "what": "say", "args": args}}))
            .unwrap()
        };
        let lost = serde_json::json!({"source": "part:wifi", "file": "/notices/lost.wav"});
        let right = act("part", "talk", lost.clone());
        assert_eq!(right.check(), Ok(()));
        assert_eq!(
            (right.source(), right.file()),
            (Some("part:wifi"), Some("/notices/lost.wav"))
        );
        let mut hers = act(
            "part",
            "talk",
            serde_json::json!({"source": "part:page", "voice": "Sarah"}),
        );
        let wordless = hers.clone();
        hers.piece =
            serde_json::from_value(serde_json::json!({"talk": "p-1", "n": 1, "text": "Hi."}))
                .unwrap();
        assert_eq!((hers.check(), hers.voice()), (Ok(()), Some("Sarah")));
        let mut nobodys = hers.clone();
        (nobodys.action.args).insert(ActRequest::VOICE.into(), "Nobody".into());
        let mut the_minds = hers;
        the_minds.from = ActFrom::Talk;
        for wrong in [
            wordless,
            nobodys,
            the_minds,
            act("part", "body", lost.clone()),
            act("talk", "talk", lost),
            act("talk", "talk", serde_json::json!({"only_if_here": true})),
            act("part", "talk", serde_json::json!({"source": "skill:tea"})),
            act(
                "part",
                "talk",
                serde_json::json!({"source": "part:wifi", "file": "lost.wav"}),
            ),
            act(
                "part",
                "talk",
                serde_json::json!({"source": "part:wifi", "file": "/notices/../lost.wav"}),
            ),
        ] {
            assert!(wrong.check().is_err(), "{wrong:?}");
        }
        for unit in (crate::ActAskReply::PARTS.into_iter()).chain([
            crate::ActAskReply::UPDATER,
            "pai-seen.service",
            "pai-cloud.service",
        ]) {
            assert!(crate::ActAskReply::may_ask(Some(unit), ActFrom::Part));
            assert!(!crate::ActAskReply::may_ask(Some(unit), ActFrom::Agent));
        }
    }
}
