//! The stream (`thought/step`, `docs/brain-v3-contract.md` 0.33): one
//! message for each step of `pai-thought`'s one continuing conversation with
//! the model. A step answers nine questions in short text and ends in a set
//! of actions, which `pai-choice` carries out.
//!
//! Unlike every other Brain v3 topic, this one carries words: the answers,
//! what to say, a note. It never carries the line itself: the talker
//! (`pai-mind`) words every line. So it has one writer, checked by the kernel
//! ([`ThoughtStep::WRITERS`]), it never leaves the lamp
//! ([`crate::STAYS_ON_THE_LAMP`]), and no skill reads it (pai-skills'
//! `NEVER_READ`). Its readers are named in the contract's row.
use crate::brain_v3::{check_code, check_id};
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What started a step: something changed, or the clock came round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepCause {
    /// A new moment: a line heard, an event in the world, a new look.
    Change,
    /// Nothing changed: the step the stream takes every 5 to 15 s awake.
    Clock,
}

/// The nine answers of a step, each short text and each possibly empty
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
}

impl StepAnswers {
    fn each(&self) -> [(&'static str, &str); 9] {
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
    /// asks `pai-actions`' `set_timer` with them, as the talker does.
    Timer,
}

/// One action of a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StepAction {
    pub kind: ActionKind,
    /// What: a name, or short text, as [`ActionKind`] says for each kind.
    pub what: String,
    /// For a [`ActionKind::Talk`] only: the line it answers (`hearing/line`'s
    /// `line`). Such a talk goes only once `pai-call` says that line was for
    /// the lamp; a talk with none is the lamp's own, answering nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// The action's settings, by short code: what its actor's ask takes
    /// (a light's `colour` and `level`, a skill's arguments).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, serde_json::Value>,
}

impl StepAction {
    pub fn check(&self) -> Result<(), Invalid> {
        check_text("what", &self.what, ThoughtStep::TEXT_MOST, false)?;
        if let Some(line) = &self.answers {
            if self.kind != ActionKind::Talk {
                return invalid("only a talk answers a line".into());
            }
            check_id("answers", line)?;
        }
        if self.args.len() > ThoughtStep::ARGS_MOST {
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
        if bytes > ThoughtStep::ARGS_BYTES_MOST {
            return invalid(format!(
                "args are {bytes} bytes: at most {}",
                ThoughtStep::ARGS_BYTES_MOST
            ));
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
            action.check()?;
        }
        Ok(())
    }
}

/// Whether the stream took a line as said to the lamp (`thought/listening`):
/// one step's answer for one line, said by `pai-thought` just before the
/// step's record. No words, so a reader needs none of `thought/step`'s.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoughtListening {
    /// The step that says so (`thought/step`'s `id`).
    pub step: String,
    /// The line (`hearing/line`'s `line`): one a `talk` of the step answers.
    pub line: String,
    /// The step's `listening` answer says it was said to the lamp.
    pub for_me: bool,
    pub at_us: u64,
}

impl ThoughtListening {
    pub const TYPE: &str = "pai_msgs/ThoughtListening";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "thought/listening";
    /// The one unit a reader takes it from, as [`ThoughtStep::WRITERS`]: it
    /// decides that a line is answered.
    pub const WRITERS: &[pai_bus::Writer] = ThoughtStep::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("step", &self.step)?;
        check_id("line", &self.line)?;
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        Ok(())
    }
}

/// Short text: at most `most` bytes, empty only where `may_be_empty`, and
/// no control characters (one line, as the model's record gives it).
fn check_text(what: &str, text: &str, most: usize, may_be_empty: bool) -> Result<(), Invalid> {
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
    /// A person's own app or computer, once one sends here (the PM's 10:46 on #12464): until
    /// then the apps keep their own paths, and nothing sends it.
    App,
}

/// One act the lamp's mind wants done (`act/request`): the shared action layer's one way in.
/// `pai-act` alone reads it, gives each device one turn at a time by its fixed rank, and is
/// the one writer of the part topics; it reports done or cut on `robot/outcome` by [`Self::id`].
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
    pub from: ActFrom,
    /// The act, as a step's record gives it. Never an `intention`, which stays in the stream.
    pub action: StepAction,
}

impl ActRequest {
    pub const TYPE: &str = "pai_msgs/ActRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "act/request";
    /// The units a reader takes it from. Each sender adds its own line as it begins sending.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-thought.service", "root")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if let Some(cause) = &self.cause {
            check_id("cause", cause)?;
        }
        if self.action.kind == ActionKind::Intention {
            return invalid("an intention stays in the stream".into());
        }
        self.action.check()
    }
}

/// Awake or asleep (`thought/state`), by the one sleep rule: someone seen or heard keeps the
/// lamp awake, 15 minutes of nobody and it sleeps, and someone who comes, its name, a touch or
/// a reminder wakes it. Said at each change and every second, with a model or without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoughtState {
    /// When it was said, on the host's monotonic clock.
    pub at_us: u64,
    pub asleep: bool,
    /// Since when it has been so.
    pub since_us: u64,
}

impl ThoughtState {
    pub const TYPE: &str = "pai_msgs/ThoughtState";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "thought/state";
    /// How long one is good for. Past it, a reader stays as it was.
    pub const TTL_US: u64 = 2_500_000;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(std::time::Duration::from_secs(1))
            .lasting(std::time::Duration::from_micros(Self::TTL_US))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_since(self.at_us, self.since_us)
    }

    /// The state in a bus message if it holds at `now_us`: from `pai-thought`, unexpired,
    /// checked, said no later than now and within [`Self::TTL_US`]. Every reader takes it here.
    pub fn fresh_in(message: &pai_bus::Message, now_us: u64) -> Option<Self> {
        if message.expired || message.header.source != "thought" {
            return None;
        }
        let state = message.parse::<Self>().ok()?;
        state.check().ok()?;
        let since = now_us.checked_sub(state.at_us)?;
        (since < Self::TTL_US).then_some(state)
    }
}

/// How the lamp feels (`thought/mood`): the feeling the stream last named, or none. Said only
/// when it changes, and kept, so it never runs out by itself: a reader takes it only while a
/// fresh [`ThoughtState`] says the lamp is awake. It stays on the lamp, as every feeling does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThoughtMood {
    pub at_us: u64,
    pub felt: Option<crate::FeltKind>,
    pub since_us: u64,
}

impl ThoughtMood {
    pub const TYPE: &str = "pai_msgs/ThoughtMood";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "thought/mood";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_since(self.at_us, self.since_us)
    }

    /// The feeling in a bus message at `now_us`, beside the newest `thought/state` message:
    /// none without a fresh state that is awake.
    pub fn felt_in(
        mood: &pai_bus::Message,
        state: &pai_bus::Message,
        now_us: u64,
    ) -> Option<crate::FeltKind> {
        if ThoughtState::fresh_in(state, now_us)?.asleep || mood.header.source != "thought" {
            return None;
        }
        let mood = mood.parse::<Self>().ok()?;
        mood.check().ok()?;
        mood.felt
    }
}

fn check_since(at_us: u64, since_us: u64) -> Result<(), Invalid> {
    if at_us == 0 || since_us > at_us {
        return invalid(format!(
            "since_us {since_us} is after at_us {at_us}, or at_us is 0"
        ));
    }
    Ok(())
}

/// The stream's topics: what `declaration_of` finds for each.
pub fn brain_thought_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (ThoughtStep::TOPIC, ThoughtStep::declaration()),
        (ThoughtListening::TOPIC, ThoughtListening::declaration()),
        (ActRequest::TOPIC, ActRequest::declaration()),
        (ThoughtState::TOPIC, ThoughtState::declaration()),
        (ThoughtMood::TOPIC, ThoughtMood::declaration()),
    ]
}
