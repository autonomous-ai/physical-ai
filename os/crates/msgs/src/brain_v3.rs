//! Brain v3's topics (`docs/brain-v3-contract.md`, version 0.3 of 20 Dec
//! 2026): the posture, how an act went, the turn and the heard line, the
//! skills' impulses, the choice's verdict on one and the mind's decision.
//! Nothing publishes them yet: each lands with the program that sends it.
//!
//! The contract's rules hold for each: times are microseconds on the
//! host's monotonic clock (`_us`), ids are opaque strings that a cause
//! carries to its outcome, and no topic carries a person's words or a name.
//! So every id, name and code here is checked to a closed alphabet with no
//! space: a sentence cannot pass for one. No topic here carries text at all:
//! an owed impulse says only whether its skill can say it plain (contract
//! 0.3), and the skill keeps the words.
use crate::{Decision, Invalid, StandAsked, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Duration};

/// The most bytes in an id.
pub const BRAIN_ID_MOST: usize = 64;
/// The most bytes in a short code (`why`, a state, a scope), as `pai-world`
/// makes one.
pub const BRAIN_CODE_MOST: usize = 64;
/// The most bytes in an act's, a verb's or a program's name.
pub const BRAIN_NAME_MOST: usize = 64;

/// An id: 1 to 64 ASCII letters, digits or `-_.:@`. Opaque: only its
/// equality means anything.
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= BRAIN_ID_MOST
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:@".contains(&b))
}

/// A short code: 1 to 64 lowercase ASCII letters, digits or `_-:.`, as
/// `pai-world` makes one.
pub fn is_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= BRAIN_CODE_MOST
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-:.".contains(&b))
}

/// A name of an act, a verb or a program: 1 to 64 lowercase ASCII
/// letters, digits or `_-./:`.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= BRAIN_NAME_MOST
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./:".contains(&b))
}

/// An act's name on `act/progress` (contract 0.10): a name ([`is_name`])
/// that is the verb, then, where it names what it acted on, a dot and that:
/// `say`, `say.<skill>`, `move.<move>`, or an action's own name such as
/// `set_reminder`. Neither the verb nor what follows its dot is empty.
pub fn is_act_name(name: &str) -> bool {
    is_name(name)
        && match name.split_once('.') {
            Some((verb, on)) => !verb.is_empty() && !on.is_empty(),
            None => true,
        }
}

/// A skill's name, as `skills/events` holds it: 1 to 64 lowercase ASCII
/// letters, digits or hyphens.
pub fn is_skill(skill: &str) -> bool {
    !skill.is_empty()
        && skill.len() <= 64
        && skill
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) fn check_id(what: &str, id: &str) -> Result<(), Invalid> {
    if is_id(id) {
        Ok(())
    } else {
        invalid(format!(
            "{what} {id:?} is not an id: 1 to {BRAIN_ID_MOST} letters, digits or -_.:@"
        ))
    }
}

pub(crate) fn check_code(what: &str, code: &str) -> Result<(), Invalid> {
    if is_code(code) {
        Ok(())
    } else {
        invalid(format!(
            "{what} {code:?} is not a code: 1 to {BRAIN_CODE_MOST} lowercase letters, digits or _-:."
        ))
    }
}

pub(crate) fn check_name(what: &str, name: &str) -> Result<(), Invalid> {
    if is_name(name) {
        Ok(())
    } else {
        invalid(format!(
            "{what} {name:?} is not a name: 1 to {BRAIN_NAME_MOST} lowercase letters, digits or _-./:"
        ))
    }
}

pub(crate) fn check_skill(skill: &str) -> Result<(), Invalid> {
    if is_skill(skill) {
        Ok(())
    } else {
        invalid(format!(
            "skill {skill:?}: 1 to 64 lowercase letters, digits or hyphens"
        ))
    }
}

pub(crate) fn check_unit(what: &str, value: f32) -> Result<(), Invalid> {
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        invalid(format!("{what} is {value}: from 0 to 1"))
    }
}

/// A person, as the lamp tells people apart without naming them: a small
/// number the hearing and the world view agree on. Never a name, never the
/// memory's person id.
pub type PersonSlot = u8;

/// Where the lamp's body is between folded and standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    Folded,
    Rising,
    Standing,
    Folding,
}

/// Where the head points, in radians from the body's home: yaw turns the
/// base (left positive), pitch tips the head (up positive).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
}

/// Who holds the body now, as its lease says (`body/lease`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseState {
    /// Nobody holds it: the lamp's own life, and the brain's moves, go on.
    Free,
    /// `pai-control` holds it for a paired computer, while someone talks to
    /// the lamp too: the lamp's own life stands back, and
    /// the brain's moves get no turn.
    Held,
    /// Held, but the voice keeps the lamp still for someone: the hold
    /// waits. A talk alone doesn't suspend it.
    Suspended,
}

/// Whether a paired computer holds the body (`body/lease`, contract 0.59),
/// written by `pai-body` alone from the lease `pai-control` takes by its
/// socket (`docs/body.md`, the lease): on change, and once a second. Read by
/// the action layer (`pai-act`), which gives the brain's moves no turn on the
/// body while it is held. A person's and safety's asks are the door's to
/// weigh, as before. Only `pai-control` takes this lease: an SDK app through
/// `pai-bridge` moves the body by `body/mood` and `body/gaze` and takes none,
/// so it reads `free` meanwhile, and the body weighs those moves as before.
/// It says whether the body is held, never by whom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyLease {
    pub state: LeaseState,
    /// Why a hold ended, while `free` after it: a lost why (`hand`,
    /// `slumped`, `private`, `paused`, `asleep`, `lapsed`), or `gone` when
    /// its holder went. Null otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Since when it has been in this state, on the host's monotonic clock.
    pub since_us: u64,
}

impl BodyLease {
    pub const TYPE: &str = "pai_msgs/BodyLease";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "body/lease";
    /// Said at once on a change, and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods: a reader that hears none takes the body as
    /// free, so a body gone never keeps the brain's moves back.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-body.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(why) = &self.why {
            check_code("why", why)?;
            if self.state != LeaseState::Free {
                return invalid("only a free body says why".into());
            }
        }
        if self.since_us == 0 {
            return invalid("since_us is 0".into());
        }
        Ok(())
    }
}

/// Direction of the body's stand controller, apart from any gesture laid over it.
/// Still says nothing about the joints being stationary or safe to unplug.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandMotion {
    Still,
    Rising,
    Folding,
}

/// A protective seat after repeated retreats. Independent of the normal sitting posture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmSeat {
    pub since_us: u64,
    pub joint: ArmJoint,
    pub reason: SeatReason,
    /// Deliberate touch of a head pad that releases the seat.
    pub head_hold_us: u64,
}

impl ArmSeat {
    /// Each turn for this seat shares a prefix, even after a restart.
    pub const NOTICE: &str = "arm-seat-";

    pub fn notice_prefix(&self) -> String {
        format!("{}{}-", Self::NOTICE, self.since_us)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmJoint {
    Shoulder,
    Elbow,
}

/// The guard reports the way back up along with the cause. Heat alone
/// doesn't say whether the lamp can rise again by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatReason {
    HotUntilCool,
    HotUntilHold,
    StrainedUntilHold,
}

/// What the body's head and arm really play now (`body/now`; stage 1, seam 1), written by `pai-body`
/// alone: on change, and once a second. While `reflex` plays the head isn't
/// free, so `pai-act` keeps what a person asked in its queue until it is null again. Both null: nothing asked by `body/move` plays, and no
/// reflex does. The body's own small shifts at rest, which any ask ends, aren't told here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyNow {
    /// The ask on `body/move` whose move plays, by its id.
    pub ask: Option<String>,
    /// The body's own reflex that plays, by short code: [`BodyNow::CALLED`].
    pub reflex: Option<String>,
    /// A move plays that didn't come by `body/move`: the voice's nod, an app's or a computer's, by the
    /// mood socket or `body/request`. No turn was given for it and no ask can name it, so the head
    /// isn't free until it ends.
    #[serde(default)]
    pub other: bool,
    /// Since when, on the lamp's one clock.
    pub since_us: u64,
    /// Since when it has sat at rest the way it sits now (contract 0.148); absent while it is folded,
    /// on its way into another posture, or held by something. A talk leaves it as it sits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sits_since_us: Option<u64>,
    /// Absent from an older body or while the stand controller isn't running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stand_motion: Option<StandMotion>,
    /// The arm is seated by its strain guard. Absent once released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arm_seat: Option<ArmSeat>,
}

impl BodyNow {
    pub const TYPE: &str = "pai_msgs/BodyNow";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "body/now";
    /// The look to someone who calls the lamp by its name.
    pub const CALLED: &str = "called";
    /// Said at once on a change, and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods, as [`BodyLease::LASTS`]: a body gone plays nothing.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = BodyLease::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(ask) = &self.ask {
            check_id("ask", ask)?;
        }
        if let Some(reflex) = &self.reflex {
            check_code("reflex", reflex)?;
        }
        if [self.ask.is_some(), self.reflex.is_some(), self.other]
            .iter()
            .filter(|&&is| is)
            .count()
            > 1
        {
            return invalid("one thing plays at a time".into());
        }
        if self.since_us == 0 {
            return invalid("since_us is 0".into());
        }
        if self
            .arm_seat
            .is_some_and(|seat| seat.since_us == 0 || seat.head_hold_us == 0)
        {
            return invalid("arm_seat start or hold is 0".into());
        }
        if self.sits_since_us == Some(0) {
            return invalid("sits_since_us is 0".into());
        }
        Ok(())
    }
}

/// The stand a person asked of the body (`body/stand_asked`, kept by the
/// bus) as `body/posture` tells it: the share, 1 to 100 of the stand as
/// made, and when the ask was said, in Unix milliseconds. An ask outlives a
/// restart of the body, so its time is the wall clock's, not a boot's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedStand {
    pub share: u8,
    pub at_unix_ms: u64,
}

/// Where the lamp's own body is (`body/posture`), from the joints' raw
/// angles and the body's folded and standing poses. Written by
/// `pai-posture`, read by `pai-world`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyPosture {
    pub stand: Stand,
    /// How far up it is, from folded (0) to standing (100), in percent.
    pub share: u8,
    pub aim: Aim,
    /// A joint is turning now.
    pub moving: bool,
    pub at_us: u64,
    /// When `stand` became what it is, on the same clock as `at_us`
    /// (contract 0.82): standing since then, folded since then; a lamp stands
    /// until it is folded, whatever its arm does meanwhile. 0 from a writer
    /// before 0.82.
    #[serde(default)]
    pub since_us: u64,
    /// The stand a person asked, which the body holds in place of its own
    /// (contract 0.82), or null when none is kept or it is 100, the stand as
    /// made: why a lamp stands at 30%.
    #[serde(default)]
    pub asked: Option<AskedStand>,
    /// A hand left it where it is (contract 0.82): the last move of the
    /// stand or the aim came while the body felt a hand (`body/hand`
    /// pushed). False once the body moves by itself. An arm let go at rest
    /// and moved isn't felt by the body as a hand, so it isn't said here.
    #[serde(default)]
    pub by_hand: bool,
    /// It lies as it fell or was left, and waits for a hand to set it straight (`body/hand`'s `wanted`):
    /// it neither stands nor moves until then. Its `stand` is `folded` meanwhile, its `share` 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_hand: bool,
}

impl BodyPosture {
    pub const TYPE: &str = "pai_msgs/BodyPosture";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "body/posture";
    /// Said at once on a change, and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// The aim moving this far, in radians (about 3 degrees), is a change.
    pub const AIM_STEP: f64 = 0.05;

    /// Whether the head points where it did, as far as a change of it is told.
    pub fn same_aim(was: Aim, is: Aim) -> bool {
        (was.yaw_rad - is.yaw_rad).abs() <= Self::AIM_STEP
            && (was.pitch_rad - is.pitch_rad).abs() <= Self::AIM_STEP
    }

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    /// The share is a percentage, the aim a finite angle within a turn
    /// either way, and the time is set.
    pub fn check(&self) -> Result<(), Invalid> {
        if self.share > 100 {
            return invalid(format!("share is {}: 0 to 100", self.share));
        }
        for (what, angle) in [("yaw", self.aim.yaw_rad), ("pitch", self.aim.pitch_rad)] {
            if !angle.is_finite() || angle.abs() > std::f64::consts::TAU {
                return invalid(format!("{what} is {angle} rad: finite, within a turn"));
            }
        }
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if self.since_us > self.at_us {
            return invalid(format!(
                "since_us {} is after at_us {}",
                self.since_us, self.at_us
            ));
        }
        if let Some(asked) = self.asked
            && !(StandAsked::LEAST..=StandAsked::MOST).contains(&asked.share)
        {
            return invalid(format!("asked share is {}: 1 to 100", asked.share));
        }
        Ok(())
    }
}

/// An actor: the one program that owns an output and takes asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Voice,
    Body,
    Light,
    Actions,
    Skills,
    Tasks,
    /// `pai-schedule`: timers and reminders set, moved, snoozed or cancelled, never one said.
    Schedule,
    /// `pai-apps`: a running app's own tool, asked on the mind's word; the act's setting names the app.
    Apps,
}

impl Actor {
    /// The changes of a timer or reminder, each asked by its name (an ask's `call`) and done by
    /// `pai-schedule`. Reading the list is no act: it is asked of `schedule/call`.
    pub const SCHEDULE_CALLS: [&str; 8] = [
        "set_timer",
        "set_reminder",
        "repeat_reminder",
        "cancel_reminder",
        "snooze_reminder",
        "move_reminder",
        "change_timer",
        "skip_reminder",
    ];

    /// A line of the schedule's own door that isn't a read, whole in the ask's `args`: for a program
    /// written for the developer kit's `schedule/call`. Only an app asks it, and no model is
    /// offered it.
    pub const SCHEDULE_CHANGE: &str = "schedule_change";
    /// The longest line the schedule takes, in bytes, and so the most a [`Self::SCHEDULE_CHANGE`]
    /// carries.
    pub const SCHEDULE_CHANGE_MOST: usize = 8192;

    /// The changes of the speaker's volume, each asked by its name (an ask's `call`) and done by
    /// `pai-sound`: the talker's, then the app's and a paired computer's.
    pub const VOLUME_CALLS: [&str; 7] = [
        "volume_up",
        "volume_down",
        "volume_mute",
        "volume_unmute",
        "volume_to",
        "volume_step",
        "volume_muted",
    ];

    /// The part that does the function an ask's `call` names.
    pub fn of_call(name: &str) -> Self {
        if Self::VOLUME_CALLS.contains(&name) {
            Self::Voice
        } else if Self::SCHEDULE_CALLS.contains(&name) || name == Self::SCHEDULE_CHANGE {
            Self::Schedule
        } else if crate::ActionServer::of_setting(name) == Some(crate::ActionServer::Light) {
            Self::Light
        } else {
            Self::Actions
        }
    }

    /// [`Self::of_call`], with the arguments: the volume asked as one of the lamp's settings is the
    /// voice's too.
    pub fn of_ask(name: &str, args: &serde_json::Value) -> Self {
        let volume = name == crate::SET_SETTING
            && crate::Setting::asked(args)
                .is_some_and(|(setting, _)| setting.owner == crate::SettingOwner::Volume);
        if volume {
            Self::Voice
        } else {
            Self::of_call(name)
        }
    }
}

/// How an act ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Went {
    /// It was done, all of it.
    Did,
    /// It was not started: outranked, held or too late.
    Dropped,
    /// It was started and could not be done.
    Failed,
    /// It was started and stopped part way, by a person or by an ask that
    /// outranked it.
    Cut,
}

/// What an act that was done changed ([`RobotOutcome::effect`], contract 0.420), as the part that did it saw.
/// That a request was taken, that its part answered and that something changed are three things: a light at
/// its lowest, asked to go lower, was done like any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// What was asked for is so now, and wasn't before.
    Changed,
    /// It was so before, or it goes no further that way.
    Already,
    /// Some of it changed, and some didn't.
    Partly,
    /// There was nothing to change: none by that name.
    Nothing,
}

impl Effect {
    /// What a part's reply says of it: its `effect`, `already: true`, or what it [was and is](Change). None when
    /// it doesn't say.
    pub fn of_reply(result: &serde_json::Value) -> Option<Self> {
        Self::deserialize(&result["effect"])
            .ok()
            .or_else(|| (result["already"] == true).then_some(Self::Already))
            .or_else(|| Self::of(&Change::of_reply(result)))
    }

    /// What was before against what is now. None of no thing.
    pub fn of(changes: &[Change]) -> Option<Self> {
        let moved = (changes.iter())
            .filter(|change| change.was != change.now)
            .count();
        match moved {
            _ if changes.is_empty() => None,
            0 => Some(Self::Already),
            all if all == changes.len() => Some(Self::Changed),
            _ => Some(Self::Partly),
        }
    }

    /// Behind "you did it", for a model. None where that says it all.
    pub fn in_words(self) -> Option<&'static str> {
        match self {
            Self::Changed => None,
            Self::Already => Some("and nothing changed: it was so already"),
            Self::Partly => Some("but only a part of it changed"),
            Self::Nothing => Some("and nothing changed: there was nothing to change"),
        }
    }
}

/// One thing an act was about, as it was before and as it is after (contract 0.420): by it "put it back how it
/// was" has something to go back to, whoever changed it. In the part's own words for its own state, as a model
/// reads them: "your light", from "white at level 3 of 5" to "red at level 3 of 5".
///
/// Everybody reads an end, so only what everybody may know is on it. What is private, a timer's label or a wish,
/// a part says in its reply to who asked, in the same words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub thing: String,
    pub was: State,
    pub now: State,
    /// Whether it holds after a restart, where its part says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<bool>,
}

/// How a thing is: a number where it has one, or words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum State {
    Number(i64),
    Words(String),
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => number.fmt(f),
            Self::Words(words) => f.write_str(words),
        }
    }
}

impl Change {
    /// `thing`, that `was` and is `now`, each in words.
    pub fn of(thing: &str, was: &str, now: &str) -> Self {
        Self {
            thing: thing.to_owned(),
            was: State::Words(was.to_owned()),
            now: State::Words(now.to_owned()),
            kept: None,
        }
    }

    /// Its three names put beside what else `result` says, for who asked.
    pub fn beside(&self, result: &mut serde_json::Value) {
        if let (Some(result), Ok(serde_json::Value::Object(own))) =
            (result.as_object_mut(), serde_json::to_value(self))
        {
            result.extend(own);
        }
    }

    /// What a part's reply says of them: its `changes`, one for each thing, or its own `thing`, `was` and `now`.
    /// One that says nothing of how it was or is stays out: an end with it would be refused, and whoever asked
    /// would hear of none.
    pub fn of_reply(result: &serde_json::Value) -> Vec<Self> {
        let one = || Self::deserialize(result).map(|one| vec![one]);
        let said = Vec::<Self>::deserialize(&result["changes"]).or_else(|_| one());
        let mut said = said.unwrap_or_default();
        said.retain(|change| change.check().is_ok());
        said
    }

    /// `changes` behind an act, for a model: "your light: white at level 3 of 5 -> red at level 3 of 5".
    pub fn in_words(changes: &[Self]) -> Option<String> {
        let said: Vec<String> = (changes.iter())
            .map(|one| {
                let gone = (one.kept == Some(false)).then_some(", until you start again");
                let gone = gone.unwrap_or_default();
                if one.was == one.now {
                    format!("{}: {} as before{gone}", one.thing, one.now)
                } else {
                    format!("{}: {} -> {}{gone}", one.thing, one.was, one.now)
                }
            })
            .collect();
        (!said.is_empty()).then(|| said.join("; "))
    }

    fn check(&self) -> Result<(), Invalid> {
        let empty = |state: &State| matches!(state, State::Words(words) if words.trim().is_empty());
        if self.thing.trim().is_empty() || empty(&self.was) || empty(&self.now) {
            return invalid("a change names its thing, how it was and how it is".into());
        }
        Ok(())
    }
}

/// How one act went: an actor that takes an ask ends it with exactly one of
/// these, whose `ask` is that ask's id. It is told on `act/progress`
/// ([`crate::ActProgress`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobotOutcome {
    /// The ask's id.
    pub ask: String,
    /// The ask's cause, as the ask carried it. Null when none, as
    /// `pai-world`'s bridge writes it.
    #[serde(default)]
    pub cause: Option<String>,
    pub who: Actor,
    /// The act, by name ([`is_act_name`], contract 0.10): the verb, then
    /// after a dot what it acted on where it names one (`say`,
    /// `say.<skill>`, `move.nod`, `set_reminder`). [`RobotOutcome::act`]
    /// makes one.
    pub what: String,
    pub outcome: Went,
    /// Of one that was done: what it changed. Absent when its part doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    /// Each thing it was about, before and after, where its part says so. Of one that failed too: a switch that
    /// couldn't be saved has moved all the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Why, as a short code. Always given for `failed`.
    #[serde(default)]
    pub why: Option<String>,
    /// Who cut or outranked it: the claim's source (a part's name, or a
    /// skill's as `skill:<name>`). Never for `did`.
    #[serde(default)]
    pub by: Option<String>,
    /// Which ask of that one's (stage 1, seam 1): the ask that took this one's place, or that held it
    /// so that this one was dropped. Absent when no ask did, as for a person's hand or a stop, or when
    /// the actor doesn't know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    /// For an act nobody asked for by an id of their own, so that `ask` is only the actor's: what it
    /// came from. Absent when `ask` is an ask's, or when the actor doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<OutcomeFrom>,
    /// When it ended.
    pub at_us: u64,
    /// From the ask to the end, in milliseconds.
    pub took_ms: u64,
    /// Of a skill's run (contract 0.115), or an act of the library's: each of its steps that wasn't done. It may still be
    /// `did`, as a dance without its light is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<Undone>,
    /// Of a talk (`voice/say` in pieces, contract 0.153): how many of its characters were played to
    /// their end, spaces left out. Absent for everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
}

impl RobotOutcome {
    /// Of a talk that was cut, how many of its characters were heard, spaces left out: 0 when no word
    /// of it was heard to its end, none when nobody told.
    pub fn heard_when_cut(&self) -> Option<u32> {
        let cut = self.who == Actor::Voice && self.outcome == Went::Cut;
        self.heard.filter(|_| cut)
    }

    /// The voice's `why` of words cut by the button's stop.
    pub const HAND_STOP: &str = "hand_stop";
    /// By a touch on the head.
    pub const HEAD_STOP: &str = "head_stop";
    /// By "stop", said over them.
    pub const SPOKEN_STOP: &str = "spoken_stop";
    /// By "stop", said over them, in `pai-speak`'s word: the three above were `pai-voice`'s.
    pub const STOPPED: &str = "stopped";
    /// By a touch on the head, in `pai-speak`'s word.
    pub const TOUCHED: &str = "touched";

    /// The part that had it went away without a word of how it ended, and the one after it told that.
    pub const NOT_KNOWN: &str = "not_known";
    /// The part itself can't tell: a store or the sound card gave no answer it could read.
    pub const UNCERTAIN: &str = "uncertain";

    /// Whether nobody knows if it was done: it may have been. A `failed` for one of these two is that and no failure, so
    /// an end has five meanings with four names. A fifth name would be one that no older reader can read, and an end it
    /// can't read is lost to it.
    pub fn is_not_known(outcome: Went, why: Option<&str>) -> bool {
        outcome == Went::Failed && matches!(why, Some(Self::NOT_KNOWN | Self::UNCERTAIN))
    }

    /// Whether a person stopped it, told so by the voice.
    pub fn stopped_by_a_person(&self) -> bool {
        let why = self.why.as_deref();
        let stops = [
            Self::HAND_STOP,
            Self::HEAD_STOP,
            Self::SPOKEN_STOP,
            Self::STOPPED,
            Self::TOUCHED,
        ];
        self.outcome == Went::Cut && stops.into_iter().any(|stop| why == Some(stop))
    }
}

/// A step of a run that wasn't done, or not to its end ([`RobotOutcome::undone`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undone {
    /// The step, by an act's name, as [`RobotOutcome::what`].
    pub what: String,
    /// Never `did`.
    pub outcome: Went,
    /// Why, as a short code.
    pub why: String,
    /// Who cut or outranked it, where it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl Undone {
    pub fn check(&self) -> Result<(), Invalid> {
        check_name("undone.what", &self.what)?;
        if !is_act_name(&self.what) {
            return invalid(format!("{:?} is no act's name", self.what));
        }
        check_code("undone.why", &self.why)?;
        if let Some(by) = &self.by {
            check_code("undone.by", by)?;
        }
        if self.outcome == Went::Did {
            return invalid("a step that was done is not undone".into());
        }
        Ok(())
    }
}

/// What an act with no ask of its own came from ([`RobotOutcome::from`]), in the words of
/// `body/now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeFrom {
    /// The body's own: the look to someone who calls it, giving way to a hand.
    Reflex,
    /// A program that asked with no id: by the mood socket or `body/request`, as the voice's nod or
    /// an app's move.
    Other,
}

impl RobotOutcome {
    /// The verb of a line the voice says, for the mind or for itself; and
    /// of a skill's say, as `say.<skill>`.
    pub const SAY: &str = "say";
    /// The verb of a body move, as `move.<move>`.
    pub const MOVE: &str = "move";

    /// An act's name (contract 0.10): `verb`, then `.on` where it names
    /// what it acted on. None when that is no act's name, so a writer
    /// chooses its own stand-in (`move.custom`) rather than send a bad one.
    pub fn act(verb: &str, on: Option<&str>) -> Option<String> {
        let name = match on {
            Some(on) => format!("{verb}.{on}"),
            None => verb.to_owned(),
        };
        (!verb.contains('.') && is_act_name(&name)).then_some(name)
    }

    /// The act's verb: its name up to the first dot.
    pub fn verb(&self) -> &str {
        self.what
            .split_once('.')
            .map_or(&self.what, |(verb, _)| verb)
    }

    /// What the act acted on, where its name says: after the first dot.
    pub fn acted_on(&self) -> Option<&str> {
        self.what.split_once('.').map(|(_, on)| on)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("ask", &self.ask)?;
        if let Some(cause) = &self.cause {
            check_id("cause", cause)?;
        }
        check_name("what", &self.what)?;
        if !is_act_name(&self.what) {
            return invalid(format!(
                "{:?} is no act's name: a verb, then a dot and what it acted on",
                self.what
            ));
        }
        if let Some(why) = &self.why {
            check_code("why", why)?;
        }
        if let Some(by) = &self.by {
            check_code("by", by)?;
        }
        if let Some(by_ask) = &self.by_ask {
            check_id("by_ask", by_ask)?;
            if self.by.is_none() || *by_ask == self.ask {
                return invalid("by_ask is another ask, of the one `by` names".into());
            }
        }
        if self.outcome == Went::Did && self.by.is_some() {
            return invalid("an act that was done was cut or outranked by nobody".into());
        }
        if self.outcome != Went::Did && self.effect.is_some() {
            return invalid("only an act that was done says what it changed".into());
        }
        if self.outcome == Went::Failed && self.why.is_none() {
            return invalid("a failed act says why".into());
        }
        self.undone.iter().try_for_each(Undone::check)?;
        self.changes.iter().try_for_each(Change::check)?;
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        Ok(())
    }
}

/// Where a person's line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnState {
    Speaking,
    Pausing,
    Ended,
    Resumed,
    /// Somebody speaks who did so already before the line that was just cut out of the same sound: a radio, or people in
    /// a talk of their own (contract 0.331). Said until that line ends, in its pauses too. Whoever asked the lamp has
    /// finished, and nobody who asks waits for this voice. Also somebody who begins while an answer is owed and whose voice is
    /// another than that of whoever asked (contract 0.531); `speaking` again once they call the lamp, or nobody is owed one
    /// any more.
    GoesOn,
}

/// The turn (`hearing/turn`): where the line a person is saying is, so the
/// body can nod at a pause and stop at a cut-in. Written by `pai-hear`
/// every 100 ms while a line is open, and once as it ends; read by
/// `pai-expression` and `pai-world`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingTurn {
    /// The line's id, as `hearing/line` carries it.
    pub line: String,
    pub state: TurnState,
    /// When this state began.
    pub since_us: u64,
    /// The voice's own number for the line, as `voice/heard` and `voice/turn`
    /// carry it: by it the voice knows which line it is answering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<u64>,
    /// Whether it has any words (contract 0.78). Never the words. Room sound has none. Of an ended line once it is read
    /// whole. Of an open one yes as soon as one is heard, though it may still change, and no in a pause up to which it was
    /// read and has none: what they say after it may have some, so it isn't known again when they go on. Not given: not
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<bool>,
    /// With `goes_on`: this voice wasn't there before whoever is owed an answer spoke. It began behind them, and is another's by
    /// its sound (contract 0.531).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub began_after: bool,
}

impl HearingTurn {
    pub const TYPE: &str = "pai_msgs/HearingTurn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "hearing/turn";
    /// Said every 100 ms while a line is open. Not a promise between
    /// lines, so the declaration names no period.
    pub const EVERY: Duration = Duration::from_millis(100);
    /// A turn not renewed for five periods is over, whatever it said:
    /// a voice that stopped leaves no line open.
    pub const LASTS: Duration = Duration::from_millis(500);

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).lasting(Self::LASTS)
    }

    /// Whether somebody is in the middle of a line that may be for the lamp: not one that is over, nor a voice that only
    /// goes on beside whoever asked.
    pub fn may_ask(&self) -> bool {
        !matches!(self.state, TurnState::Ended | TurnState::GoesOn)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        if self.since_us == 0 {
            return invalid("since_us is 0".into());
        }
        let goes_on = !matches!(self.state, TurnState::Pausing | TurnState::Ended);
        if goes_on && self.words == Some(false) {
            return invalid("nobody knows in the middle of a line that it has no words".into());
        }
        if self.began_after && self.state != TurnState::GoesOn {
            return invalid("began_after is of a voice that goes on".into());
        }
        Ok(())
    }
}

/// Up to which moment `pai-hear` has decided about what it hears (`hearing/heard`, contract 0.338): what
/// sounded before then belongs to a line that has begun, or to none. So whoever heard something in the
/// same sound knows, without waiting, that nobody spoke. It reaches the end of all the sound there was
/// once no more comes: a mute, the slide, a microphone that is gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingHeard {
    /// On the clock of `mic2/audio`'s own stamps. A little behind the sound: a line takes along what was
    /// said just before it is noticed.
    pub until_us: u64,
    /// The line that is open, if one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<OpenLine>,
}

/// The line that is open as [`HearingHeard`] is said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenLine {
    pub id: String,
    /// When it began, as `hearing/line` says it.
    pub start_us: u64,
}

impl HearingHeard {
    pub const TYPE: &str = "pai_msgs/HearingHeard";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "hearing/heard";
    pub const EVERY: Duration = Duration::from_millis(100);
    /// With nobody saying it for so long, nobody listens.
    pub const LASTS: Duration = Duration::from_secs(1);

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(line) = &self.line {
            check_id("line", &line.id)?;
            if line.start_us == 0 {
                return invalid("start_us is 0".into());
            }
        }
        Ok(())
    }
}

/// What stands in the sound a stop word was heard in (`hearing/word`, contract 0.356). A person over the lamp's voice is taken
/// out of the sound that lines begin by, and a line beside the lamp can go on for minutes, so the word is read by itself. It
/// is there to settle that word alone: nobody answers it, nothing keeps it, and most of its words can be the lamp's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingWord {
    /// Which word, as `stop/heard` names it.
    pub word_us: u64,
    /// The sound it was read from, on the clock of `mic2/over_voice`'s own stamps.
    pub from_us: u64,
    pub until_us: u64,
    /// Absent when there were none in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// It couldn't be read: what the word was isn't known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_unknown: bool,
    /// By the quicker reader, and the better one's follows: told only where it has words. From this one only a stop or a "wait" is
    /// taken, so that whoever says "stop" isn't talked over for as long as the better reading takes. Whatever else it says, the one that
    /// follows decides.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
}

impl HearingWord {
    pub const TYPE: &str = "pai_msgs/HearingWord";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "hearing/word";
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.word_us == 0 || !(self.from_us..=self.until_us).contains(&self.word_us) {
            return invalid("a word lies in the sound it was heard in".into());
        }
        if self.words.is_some() && self.words_unknown {
            return invalid("words that are there are known".into());
        }
        if self.first && self.words.is_none() {
            return invalid("a first reading is told for its words".into());
        }
        if (self.words.as_ref())
            .is_some_and(|words| words.trim().is_empty() || words.len() > HearingLine::WORDS_MOST)
        {
            return invalid("words are some, and no more than a line's".into());
        }
        Ok(())
    }
}

/// What a sleeping lamp heard before its ears opened at something like its name (private service `hearing/its_name`, contract 0.543):
/// `pai-name` attaches it from [`crate::NameHeard::BEFORE_US`] before the name's first sign on (16 kHz, one channel, S16LE). Taken only
/// while [`crate::GateSenses::LIKE_ITS_NAME`] stands, as the beginning of what the ears hear, which the room's own reader, a server, is given. Kept nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingItsName {
    /// Which hearing, as [`crate::NameHeard::hearing`] names it.
    pub hearing: u64,
    /// When the last of it was heard, on the clock of `mic2/audio`'s own stamps.
    pub until_us: u64,
}

impl HearingItsName {
    pub const SERVICE: &str = "hearing/its_name";
    pub const TYPE: &str = "pai_msgs/HearingItsName";
    /// `pai-name` alone has a sleeping lamp's sound.
    pub const CALLERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-name.service", "pai")];
    /// `pai-hear`: the only server it is given to.
    pub const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];
}

/// Why a line was taken as said to the lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalledWhy {
    /// Its name was heard.
    Name,
    /// It came inside the window after the lamp's words.
    Window,
    /// A hand on the lamp.
    Touch,
    /// A paired computer opened it, and a person said it.
    Computer,
    /// With none of the others: the model took it as said to the lamp, asked
    /// by `pai-mind` once its words were in (`call/verdict` only).
    ForMe,
    /// A person typed it on the lamp itself (Inside the lamp): it skips the name and the
    /// words' hearing, and is called at once.
    Typed,
}

/// Whether a line was meant for the lamp, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Called {
    pub open: bool,
    /// Given exactly when `open`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<CalledWhy>,
}

impl Called {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.open != self.why.is_some() {
            return invalid("a call says why exactly when it is open".into());
        }
        Ok(())
    }
}

/// How a line sounded, as numbers: never the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeardSound {
    /// From the person's first speech in the line to their last, in
    /// milliseconds.
    pub for_ms: u32,
    /// The loudest 100 ms of it over the room's own quiet, in whole dB
    /// (`ears/level`); absent when the ears said no level through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_room_db: Option<u8>,
    /// Under the speech split (`stt_model: "split"`), which model heard the
    /// line from its start; absent otherwise. A line `nova` heard is one in a
    /// conversation; one `parakeet` heard that is called is read again by
    /// Nova, whole, before it is answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_by: Option<HeardBy>,
    /// Its words are those speech to text had while the line was being said:
    /// its reading of the whole line came back empty, so some may be wrong or
    /// missing (contract 0.133).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
    /// Whose voice it was, among those heard lately (contract 0.215): the same number for each line of one voice. A
    /// passing number, never a name: when that voice was told apart first, in microseconds of the host's clock, so none is
    /// used again after a mute, the camera shut or a restart. Two alike voices can have one number.
    /// Absent when no print was made of it, for too short a line or one said over the lamp's own voice, and for a line
    /// like nobody's heard lately. It may be known better later ([`HearingLine::voices`], contract 0.512).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<u64>,
    /// How sure the ear is, by the melody of their voice alone and not by the words, that they had finished as they stopped,
    /// in hundredths (contract 0.546). A fact for who judges whether they have, never a bar: a pause behind a whole sentence
    /// sounds like an end. At a pause alone, absent when it couldn't say in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<u8>,
    /// The room's own reader, given the piece up to where something sounded like the lamp's name and no more, wrote a call by it
    /// (contract 0.547). The reading of the whole line loses other names than that one, so a line can be a call whose words don't say so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// How sure `voice` is, as [`WhoseVoice::sure`] (contract 0.548). Whoever only tells the number needs none of it; whoever lets
    /// somebody's yes go by it takes [`Self::surely`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure: Option<u8>,
    /// How likely this is the voice of whoever said the line that the lamp answers, or answered last in this talk: in hundredths, against
    /// all others heard lately and somebody new, as [`WhoseVoice::same`]. 0 is an answer. Absent when nobody can tell, which never means
    /// somebody else, and for that line itself. A likeness by the sound alone, wrong at times: a fact for who judges whom a line is for,
    /// never a bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_answered: Option<u8>,
}

impl HeardSound {
    /// From here on a number counts as known. Where it is less, 20 to 50 of 100 were another's at people's meetings, with it 1 to 7.
    pub const SURE: u8 = 99;

    /// The number of the voice where it is known, and no guess: what a yes may go by.
    pub fn surely(voice: Option<u64>, sure: Option<u8>) -> Option<u64> {
        voice.filter(|_| sure.is_some_and(|sure| sure >= Self::SURE))
    }

    /// Whether it is known that the number is a guess. That nobody can say how sure it is isn't that.
    pub fn a_guess(sure: Option<u8>) -> bool {
        sure.is_some_and(|sure| sure < Self::SURE)
    }
}

/// What `voices/whose` answers (contract 0.332): `pai-hear` attaches the first speech in a line, from the cleaned microphone
/// (16 kHz, one channel, S16LE), and is told whose voice it is among those heard lately. The sound is kept nowhere, the
/// print of the voice in that program's memory alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhoseVoice {
    /// As [`HeardSound::voice`]: a passing number, never who somebody is. Absent when no print could be made of it, as of a
    /// line with less than 1.2 s of speech.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<u64>,
    /// How sure `voice` is, in hundredths, rounded down: against all others known by then and somebody new together. Absent where it was no
    /// voice's yet that had a number before this line, and from an older server: then nobody knows (contract 0.549). At people's meetings 1 to 7 of 100
    /// with 99 were another's, and 20 to 50 of 100 of the others (`docs/same-voice.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure: Option<u8>,
    /// Of what was asked about before, by what the asker called it (`of` in the ask): whose voice that is by all that has been
    /// heard since, where another number was told of it, or none (contract 0.512).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<VoiceOf>,
    /// Who else is in what was asked about, as two people can speak at once (contract 0.532): of this one, and of those before
    /// where it isn't as it was told. Said of each that has a number, also when nobody else is; of one it says nothing of, it
    /// isn't known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<BesideOf>,
    /// Of an ask that names something asked about before as `against`: how likely the two are one voice, in hundredths, rounded
    /// down, against all other voices held and somebody new together. A likeness and nothing else: it says nothing of who,
    /// nor whether either is known. 99 is the most it says. **Not for a line in which others talk along:** with another as loud
    /// in either piece, the caller was under 5 in 24 to 54 of 100, against 0 to 1 alone (a made room, 1 Jan 2027).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<u8>,
    /// Why there is no `same` where `against` was named. It never means that they are two. Both absent: not asked, an older
    /// server, or no print could be made of the sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_unknown: Option<SameUnknown>,
}

/// Why it can't be told whether two are one voice ([`WhoseVoice::same_unknown`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SameUnknown {
    /// Less than 0.5 s of sound was asked about.
    TooShort,
    /// No print is held under the name: it had less than 1.2 s, or is no longer held.
    NothingToCompare,
    /// One of the two has a second voice in it. Told only where both voices have numbers: a voice nobody has heard before,
    /// mixed in, goes unseen.
    TwoVoices,
}

/// The voices that are likelier in something than not, beside the one whose it is ([`VoiceOf`]). Two lines with two numbers
/// are two people's only where this is said of both and neither has the other's number here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BesideOf {
    /// What the asker called it.
    pub of: String,
    /// Their numbers, as [`HeardSound::voice`]. Empty where it is likelier the one voice's alone.
    pub voices: Vec<u64>,
}

/// Whose voice something heard before is, as it is known now (contract 0.512).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceOf {
    /// A line's id.
    pub of: String,
    /// As [`HeardSound::voice`]. Absent when it is like nobody's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<u64>,
    /// As [`HeardSound::sure`]: of a number that came too late for its own line. Absent for one that lines since have put right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure: Option<u8>,
}

impl WhoseVoice {
    pub const SERVICE: &str = "voices/whose";
    pub const TYPE: &str = "pai_msgs/WhoseVoice";
    pub const CALLERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];
    /// `pai-same-voice`: the only server whose answers are taken.
    pub const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-same-voice.service", "pai")];
    /// The least speech in a line that is judged, in samples: 1.2 s. It was 1.5 s of sound, 0.3 s of them the quiet before
    /// the first word.
    pub const LEAST_SAMPLES: usize = 19_200;
    /// A line with less than that but this much speech in it, 0.5 s, is only held against the voices known already: it gets the
    /// number of one it is likelier of than of all others and of somebody new, and is kept for no later one. An older server
    /// has none for it.
    pub const LIKE_SAMPLES: usize = 8_000;
    /// What is judged of a longer one: the first 1.8 s of speech in it. They told the voices apart no worse than 3 s, and
    /// are there before the line is over (`docs/same-voice.md`).
    pub const ASKED_SAMPLES: usize = 28_800;
}

/// The speech-to-text model that heard a line ([`HeardSound::heard_by`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HeardBy {
    /// Deepgram's Nova.
    Nova,
    /// Parakeet, on our own GPUs.
    Parakeet,
}

/// What a speech-to-text model was opened for ([`SttUse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SttWhy {
    /// A line, heard as it is said.
    Line,
    /// A called line's kept sound, read again whole before it is answered.
    Reread,
}

/// A speech-to-text model opened or closed under the speech split
/// (`voice/stt`), for one line. Written by `pai-voice`, once at each; no
/// words. `request` ties it to its line, by `hearing/turn`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SttUse {
    pub model: HeardBy,
    /// Opened; false as it closes.
    pub open: bool,
    pub why: SttWhy,
    /// The voice's own number for the line.
    pub request: u64,
    /// A re-read's: when the sound it reads began, the line's lead included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_us: Option<u64>,
    /// How long it was open, in milliseconds, exactly as it closes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u32>,
    /// A re-read's, as it closes: its words are the ones answered. False when
    /// it heard nothing, failed or was late, and the line's own words are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<bool>,
}

impl SttUse {
    pub const TYPE: &str = "pai_msgs/SttUse";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "voice/stt";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.open == self.took_ms.is_some() {
            return invalid("took_ms is given exactly as it closes".into());
        }
        let reread = self.why == SttWhy::Reread;
        if self.used.is_some() != (reread && !self.open) {
            return invalid("used is given exactly as a re-read closes".into());
        }
        if self.from_us.is_some() && !reread {
            return invalid("from_us is a re-read's".into());
        }
        Ok(())
    }
}

/// Where the caller may be in a reading of the whole line (0.412).
/// The two voice comparisons are independent. An absent comparison is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameInLine {
    /// Approximate word at the sound of the name, counting from zero.
    pub word: u16,
    /// Whether the voice at the start differs from the caller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_other: Option<bool>,
    /// Whether the latest voice that was compared differs from the caller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_other: Option<bool>,
    /// With `after_other`: which words it was compared in, from the first up to, not with, the second number. Of those after
    /// them nobody has said yet whose voice they are in (0.495). Older senders don't say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_words: Option<(u16, u16)>,
}

/// A heard line (`hearing/line`): every one heard while the lamp is awake,
/// said to it or not. Written by `pai-hear`, and by `pai-mind` for a line typed on the lamp; read by `pai-thought` and `pai-mind` (its
/// words), `pai-mind` (the words of a line only the stream could tell was for the lamp), `pai-world`
/// (for `world/state`'s `happened`, and that somebody spoke), `pai-attention` and `pai-memory` (never them).
/// `pai-eyes`, `pai-setup` and `pai-update` go by it that somebody spoke, `pai-body` and `pai-skills` by a spoken yes too. `who` is null unless the eyes saw that person saying the line:
/// never just the one face in view. It never leaves the lamp
/// ([`crate::STAYS_ON_THE_LAMP`]), and no skill reads it: `pai-skills` makes their `voice/heard` of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingLine {
    /// The line's id.
    pub line: String,
    /// The line is over: what it said will not change.
    pub r#final: bool,
    pub called: Called,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<PersonSlot>,
    /// The eyes' own id of the face `who` is (`humans/faces/tracked`' `id`, as `pai-world` makes a
    /// code of it): `who` is a place, nearest first, and can be somebody else's by the time the
    /// line is over; this can't. A passing id, never a name. Without `who` once they have left:
    /// their place is somebody else's then (contract 0.354). Absent from a writer before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    /// Whether the eyes saw who said it, as `pai-world` found it: with the line from there alone ([`Self::as_seen_in`]).
    /// The hearing never says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_by: Option<crate::SpeakerSeen>,
    /// With `nobody_in_view`: the numbers (`people[].face.n`) of the faces that were there while it was said, and didn't say it.
    /// So whose voice it resembles is no proof that it was one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_by: Vec<u64>,
    /// Someone was turned to the lamp as it was said ([`crate::FacedLooks`]), said with the final
    /// line: a fact of the room, whoever it was and whoever the line was for (contract 0.141).
    /// Not typed: nobody was heard.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faced: bool,
    /// When the person began it.
    pub start_us: u64,
    /// What was said. On a line not final yet, what speech to text has settled
    /// of it so far, while it is still being said (contract 0.158): more may
    /// follow, and the final line has the words that count. Absent when no
    /// words were heard in it, or a mute or the privacy slide came before it
    /// was said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// On a line not final yet, at a pause: `words` are all that whoever began the line had said by
    /// this moment, and they have said nothing since. It can be before `start_us`, when the line of a
    /// word or two was noticed late. Said once for each pause, and again with the same moment when
    /// another voice has spoken in the line since. [`CallPause`] answers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_us: Option<u64>,
    /// On the whole line, including a pause: its reader already had words
    /// in the sound before a sure hearing of the name. Absent when unknown
    /// and on the separate reading from the name on. Says nothing of whose
    /// words they were.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_before_name: bool,
    /// With `since_name`, a timed reading from the beginning of speech (0.412).
    /// Older senders gave only the words from the name on, without this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_in_line: Option<NameInLine>,
    /// With `until_us`, but at no pause: whose words are they beside other speech?
    /// [`CallPause::theirs`] indexes the words sent, including any before the name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub since_name: bool,
    /// With `since_name`: by its sound the voice that speaks there is another than the one that called the lamp
    /// (`voices/whose`). Absent when it is the same, and when nobody can tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub another_voice: bool,
    /// How it sounded: with the final line, and at a pause (`until_us`), so far (contract 0.332).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<HeardSound>,
    /// Of lines said before this one, whose voice they are by all that has been heard since, where their own `sound.voice` said
    /// otherwise (contract 0.512). `world/state` tells them so from then on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<VoiceOf>,
    /// How sure the ears are that a person speaks in it, in hundredths, by its sound alone (contract 0.306): the lamp's
    /// motors sound like speech to who hears a line begin, and not to them. A fact for who judges the line, never a bar.
    /// On a final line, and at a pause. Absent when they didn't say in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_sure: Option<u8>,
    /// Who opened the line: a fact, not a judgment (contract 0.114). Absent
    /// from a writer before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<OpenedBy>,
    /// It belongs to a care turn (contract 0.121): its words say a person might harm themselves, or
    /// ask who they can call soon after such words. No reader keeps them, or a note of them, past
    /// the moment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
    /// Its own words say a person might harm themselves (contract 0.153): it is answered at once,
    /// whoever it was said to, so no reader waits for `call/verdict`. Then `care` is true too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub harm: bool,
    /// Of a sound with no words (contract 0.153): it ended the mind's answer part way, and the voice
    /// holds a turn open for what the mind says now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_answer: bool,
    /// Speech to text failed on it, so what was said is not known (contract
    /// 0.165): a final line with no `words`, which is not one with none in it. With a `sound.heard_by` of `parakeet` the better reader
    /// hasn't had it: a sleeping lamp keeps a line from that one, and once it was for the lamp it is read again (`again`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_unknown: bool,
    /// Whether its words are being read a second time, and how that went (contract 0.265). Absent when nothing
    /// follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<ReadAgain>,
    /// In which language `words` were read, where two were asked: one of [`crate::SetupLanguage::CODES`]. They are the surer
    /// reader's. It stands with each message's own words and can be another at the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// What the other of the two had of the same sound, for whoever judges the line: it can have the lamp's name where `words`
    /// doesn't. A person said it, so whatever clears `words` clears it. No memory and no record has it. `world/state`'s
    /// `happened` has it beside the words, as long as those (contract 0.589).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_reading: Option<OtherReading>,
    /// With `again: none` alone: what the first reader had written of the same sound, in which the better one found no word (contract
    /// 0.577). One of the two is wrong, and nobody knows which: some are made of a noise, and some are fifty words of somebody who
    /// spoke for 20 s. They don't count as the line's words, so nobody is answered by them. A person may have said them: whatever
    /// clears `words` clears them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_words: Option<String>,
}

/// The reading of a line in the other of two languages ([`HearingLine::other_reading`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherReading {
    pub language: String,
    pub words: String,
}

/// The second reading of a final line (contract 0.265). Each [`ReadAgain::Coming`] has one of the others after it, on
/// the same line said once more, so a reader waits for a message and not for a time. An open line that was called has it
/// at a pause too, once it is read and while they still pause: [`ReadAgain::Better`], with the same `until_us` (0.361). So has one that the
/// better reader hears from the start, called or not, where in one piece it has other words than in the pieces (0.516).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadAgain {
    /// It is being read again: these are the first reading's words, if it had any.
    Coming,
    /// These are the second reading's words, and they count.
    Better,
    /// It was read whole, and that reader found no word in it. What the first one had, if anything, is in [`HearingLine::first_words`].
    None,
    /// The second reading failed: the first words are all there is.
    NotRead,
}

/// What the mind says of a line's second reading (contract 0.265).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgainHad {
    /// It has how that went, so it needn't be said any more.
    Had,
}

/// A paired computer opens the next line (`hearing/open`, contract 0.316), asked by `pai-control` of `pai-hear`:
/// whoever begins to speak within `for_ms` speaks to the lamp. Answered `{line}` as they begin, with that line's
/// `opened` then `computer`; or refused with `nobody_spoke`, `muted`, or `newer`, when another ask took its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingOpen {
    /// How long the asker waits for somebody to speak. 0 takes back the ask that waits, which then ends with `withdrawn`.
    pub for_ms: u32,
}

impl HearingOpen {
    pub const SERVICE: &str = "hearing/open";
    pub const TYPE: &str = "pai_msgs/HearingOpen";
    pub const CALLERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-control.service", "pai")];
    /// `pai-hear`: the only server whose answers are taken.
    pub const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];
}

/// Who opened a line (`hearing/line`'s `opened`, contract 0.114).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenedBy {
    /// Someone began to speak.
    Person,
    /// A hand on the lamp.
    Touch,
    /// A paired computer.
    Computer,
    /// A person typed it on the lamp itself.
    Typed,
}

impl HearingLine {
    /// The most bytes of words.
    pub const WORDS_MOST: usize = 4_000;
    pub const TYPE: &str = "pai_msgs/HearingLine";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "hearing/line";
    /// Where `pai-hear` says its lines while `pai-voice` still hears for the lamp: the same words, so it stays on
    /// the lamp as [`Self::TOPIC`] does. It goes with the old voice.
    pub const BESIDE: &str = "hear2/line";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// What somebody said aloud in the room, so far or whole: none of a sound with no words in it, and
    /// of what was typed. A line a computer opened is said by a person as any other.
    pub fn said_aloud(&self) -> Option<&str> {
        let aloud = self.opened != Some(OpenedBy::Typed);
        let words = self.words.as_deref().filter(|_| aloud)?;
        words.chars().any(char::is_alphanumeric).then_some(words)
    }

    /// Who said it, as far as the eyes saw: the one way to ask, as [`crate::HappenedLine::said_by`].
    pub fn said_by(&self) -> crate::SaidBy<'_> {
        crate::SaidBy::of(self.face.as_deref(), None, self.seen_by)
    }

    /// The line with who the eyes saw saying it and whether somebody was turned to the lamp, as `world`,
    /// `world/state`'s JSON, has it: while it is open in `signals.line`, once it is over in `happened`
    /// (contract 0.324). The hearing knows neither. What the line says of it itself stands.
    #[must_use]
    pub fn as_seen_in(mut self, world: &serde_json::Value) -> Self {
        let its = |id: &serde_json::Value| id.as_str() == Some(self.line.as_str());
        let entries = world["happened"]["entries"].as_array();
        let over = (entries.into_iter().flatten().rev())
            .find(|entry| its(&entry["ref"]) && entry["heard"].is_object())
            .map(|entry| &entry["heard"]);
        let open = Some(&world["signals"]["line"]).filter(|open| its(&open["line"]));
        let Some(seen) = over.or(open) else {
            return self;
        };
        let who = seen["who"]
            .as_u64()
            .and_then(|who| PersonSlot::try_from(who).ok());
        if let (None, Some(face)) = (&self.face, seen["face"].as_str()) {
            (self.face, self.who) = (Some(face.to_owned()), who);
        }
        self.seen_by = serde::Deserialize::deserialize(&seen["seen_by"]).ok();
        self.not_by = serde::Deserialize::deserialize(&seen["not_by"]).unwrap_or_default();
        self.faced |= self.r#final && seen["faced"] == true;
        // Whose voice it was may be known better since it was over. While it was open it was known less.
        let known = over.map(|over| &over["sound"]);
        let known = known.filter(|known| known.is_object());
        if let Some((sound, known)) = self.sound.as_mut().zip(known) {
            sound.voice = known["voice"].as_u64();
            sound.sure = known["sure"]
                .as_u64()
                .and_then(|sure| u8::try_from(sure).ok());
        }
        self
    }

    /// The same once those are the words that count: once for each line, whether or not it was read
    /// a second time ([`ReadAgain`]).
    pub fn said_whole(&self) -> Option<&str> {
        let whole = self.r#final && self.again != Some(ReadAgain::Coming);
        self.said_aloud().filter(|_| whole)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        self.called.check()?;
        for told in &self.voices {
            check_id("voices", &told.of)?;
        }
        if let Some(face) = &self.face {
            check_code("face", face)?;
        }
        if !self.r#final && self.faced {
            return invalid("a line has faced only once it is final".into());
        }
        if self.sound.is_some() && !self.r#final && self.until_us.is_none() {
            return invalid("a line has its sound at a pause, and once it is final".into());
        }
        if let Some(until_us) = self.until_us
            && (self.r#final || self.words.is_none() || until_us == 0)
        {
            return invalid("until_us is a moment, of an open line's words".into());
        }
        if let Some(name) = self.name_in_line
            && (!self.since_name
                || self
                    .words
                    .as_deref()
                    .and_then(|words| words.split_whitespace().nth(usize::from(name.word)))
                    .is_none())
        {
            return invalid("name_in_line needs a word in the caller reading".into());
        }
        if let Some((from, to)) = self.name_in_line.and_then(|name| name.after_words) {
            let words = self.words.as_deref().unwrap_or_default();
            let many = words.split_whitespace().count();
            let compared = self
                .name_in_line
                .is_some_and(|name| name.after_other.is_some());
            if from >= to || usize::from(to) > many || !compared {
                return invalid("after_words are words of the line that were compared".into());
            }
        }
        if self.since_name && self.words_before_name {
            return invalid("words_before_name belongs to the whole line".into());
        }
        if self.since_name && self.until_us.is_none() {
            return invalid("since_name is of the words until until_us".into());
        }
        if self.another_voice && !self.since_name {
            return invalid("another_voice is of the words since_name".into());
        }
        if (self.person_sure)
            .is_some_and(|sure| sure > 100 || !(self.r#final || self.until_us.is_some()))
        {
            return invalid("person_sure is 0 to 100, of a final line or a pause".into());
        }
        if (self.sound.as_ref().and_then(|sound| sound.finished))
            .is_some_and(|sure| sure > 100 || self.until_us.is_none())
        {
            return invalid("sound.finished is 0 to 100, of a pause".into());
        }
        let sound = self.sound.map(|sound| (sound.voice, sound.sure));
        let told = self.voices.iter().map(|known| (known.voice, known.sure));
        if (sound.into_iter().chain(told))
            .any(|(voice, sure)| sure.is_some_and(|sure| sure > 100 || voice.is_none()))
        {
            return invalid("how sure a voice's number is, 0 to 100, goes with a number".into());
        }
        if self.harm && !self.care {
            return invalid("words of harm belong to a care turn".into());
        }
        if self.cut_answer && (!self.r#final || self.words.is_some()) {
            return invalid("cut_answer is of a sound that is over and had no words".into());
        }
        if let Some(words) = &self.words
            && (words.trim().is_empty() || words.len() > Self::WORDS_MOST)
        {
            return invalid(format!("words: 1 to {} bytes", Self::WORDS_MOST));
        }
        if self.start_us == 0 {
            return invalid("start_us is 0".into());
        }
        if self.words_unknown && (!self.r#final || self.words.is_some()) {
            return invalid("words_unknown is a final line's, with no words".into());
        }
        let known = |code: &String| crate::SetupLanguage::CODES.contains(&code.as_str());
        if self
            .language
            .as_ref()
            .is_some_and(|code| self.words.is_none() || !known(code))
        {
            return invalid("language is one of setup's, of the words".into());
        }
        if let Some(other) = &self.other_reading
            && (!known(&other.language)
                || self
                    .language
                    .as_ref()
                    .is_none_or(|code| *code == other.language)
                || other.words.trim().is_empty()
                || other.words.len() > Self::WORDS_MOST)
        {
            return invalid("other_reading is some words in the other of two languages".into());
        }
        if let Some(first) = &self.first_words
            && (self.again != Some(ReadAgain::None)
                || first.trim().is_empty()
                || first.len() > Self::WORDS_MOST)
        {
            return invalid("first_words are some, of a line read again in vain".into());
        }
        let fits = match self.again {
            None => true,
            // A line called by its name, of which the first reader made nothing, is read again too.
            // So is one that it couldn't read, where the other hadn't had it: as long as that one hasn't told, nobody knows its words.
            Some(ReadAgain::Coming | ReadAgain::NotRead) => true,
            Some(ReadAgain::Better) => self.words.is_some(),
            Some(ReadAgain::None) => self.words.is_none() && !self.words_unknown,
        };
        // Of an open line it is told at a pause, once it is read.
        let whole =
            self.r#final || self.again == Some(ReadAgain::Better) && self.until_us.is_some();
        if !fits || (self.again.is_some() && !whole) {
            return invalid(
                "a second reading is of a final line or a pause, better with words, none without"
                    .into(),
            );
        }
        // Typed on the lamp itself, not heard (`called.why: typed`): its words are whole at
        // once, so it is said once, final, and nobody was seen saying it.
        if self.called.why == Some(CalledWhy::Typed)
            && (!self.r#final
                || self.words.is_none()
                || self.who.is_some()
                || self.sound.is_some()
                || self.faced)
        {
            return invalid(
                "a typed line is its words, final at once, with no who, sound or faced".into(),
            );
        }
        Ok(())
    }
}

/// What a line asked of the lamp, as `pai-mind` judged it (`call/verdict`'s
/// `kind`, contract 0.56); absent, a call as before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    /// Start: the lamp is called.
    Start,
    /// Stop what it does: `pai-gate` asks it on `act/request` at once.
    Stop,
    /// Pause what it does, to go on after.
    Pause,
}

/// What the lamp was at when a line was said over it ([`CallVerdict::over`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverWhat {
    /// It was speaking, or its words were paused.
    Words,
    /// Its body moved, or a skill ran.
    Move,
}

/// Whether somebody who paused in a line still open has finished (`call/pause`), by their words so
/// far: the answer to `hearing/line`'s `until_us`. Written by `pai-mind`; read by `pai-hear`, which
/// ends the line there or lets it stay open. A topic of its own, for `call/verdict` says of a line
/// whether it was called, and here that may not be known yet. While they stay quiet, a `no` may be
/// followed by another answer on the same pause.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallPause {
    /// The line's id, as `hearing/line` carries it.
    pub line: String,
    /// The pause it is of, as it came. It says nothing of a later one.
    pub until_us: u64,
    pub finished: Finished,
    /// Of a line told with [`HearingLine::since_name`]: which of its `words` whoever called the lamp said, from the first of
    /// them up to, not with, the second number. Only with a `yes`: they have finished. Where that is up to the last word, `pai-hear` cuts
    /// them out once somebody goes on of whom its reader hears no word, and not when more words come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<(u16, u16)>,
    /// Whether the line's words so far were said to somebody else, or by a radio (contract 0.389): said as that becomes
    /// known, and again once later words of the line say otherwise. Of a line that is over, too, while it waits whether
    /// somebody else answers it. Never of what no person may have said at all. Absent: nothing new of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_others: Option<bool>,
    /// By the words, somebody else has spoken on after whoever called the lamp, so the last of them aren't theirs (contract
    /// 0.450): `pai-hear` then has the caller's words cut out of the line. Only with a `no`, and good after they spoke on too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub others_follow: bool,
    /// Of a line that is over: the older line whose answer is under way and stays (contract 0.506). This one is somebody
    /// else's, or nobody can tell whose, and gets its answer behind that one, if it was for the lamp: `pai-speak` waits for no
    /// verdict on it, and none ends that answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<String>,
    pub at_us: u64,
}

impl CallPause {
    /// While it is being asked that is said again so often, so that one lost message cuts nobody off.
    pub const EVERY: Duration = Duration::from_millis(500);
    /// How long the word that it is being asked is good for. A mind that hangs says it no more.
    pub const LASTS: Duration = Duration::from_millis(1_500);
    pub const TYPE: &str = "pai_msgs/CallPause";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "call/pause";
    /// Its one writer, as the kernel names it: it ends what a person is saying.
    pub const WRITERS: &[pai_bus::Writer] = CallVerdict::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        if self.until_us == 0 || self.at_us < self.until_us {
            return invalid("a pause is answered after it began".into());
        }
        if self.to_others == Some(true) && self.finished == Finished::Yes {
            return invalid("what was said to others ends no line".into());
        }
        if (self.theirs).is_some_and(|(from, to)| from >= to || self.finished != Finished::Yes) {
            return invalid("theirs are some words, of somebody who has finished".into());
        }
        if self.others_follow && self.finished != Finished::No {
            return invalid("where others follow, the line isn't over there".into());
        }
        if let Some(leaves) = &self.leaves {
            check_id("leaves", leaves)?;
            if *leaves == self.line || self.finished != Finished::NotKnown {
                return invalid("a line that is over leaves another's answer alone".into());
            }
        }
        Ok(())
    }
}

/// Up to where `pai-mind` knows what every stop word heard was (`stop/settled`, contract 0.338): a stop,
/// a "wait", or neither. Read by `pai-gate`, which holds the lamp for a word until this has reached it.
/// A state, said again and again: one lost holds nobody, and two words in a row need no counting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopSettled {
    /// Every word up to this [`crate::StopHeard::word_us`] is known. 0 before any was heard.
    pub until_us: u64,
}

impl StopSettled {
    pub const TYPE: &str = "pai_msgs/StopSettled";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "stop/settled";
    /// Said again this often, and at once on a change.
    pub const EVERY: std::time::Duration = std::time::Duration::from_secs(1);
    /// Good for three periods: with nobody saying it, nobody judges.
    pub const LASTS: std::time::Duration = std::time::Duration::from_secs(3);
    /// Its one writer, as the kernel names it: it lets the lamp go on.
    pub const WRITERS: &[pai_bus::Writer] = CallVerdict::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }
}

/// That a line begun now is for the lamp without its name, as somebody has just touched it (`call/open`, contract
/// 0.435). Only `pai-mind` knows: a tap that stopped the lamp's words opens nothing. The ring shows it, so that they see
/// that it listens before they have said a word. A state, said again while it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallOpen {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<EarOpen>,
}

/// Since when the ear is open to them, and until when a line may begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarOpen {
    /// Why it needs no name: `touch` is the one told so far.
    pub why: CalledWhy,
    pub since_us: u64,
    pub until_us: u64,
}

impl CallOpen {
    pub const TYPE: &str = "pai_msgs/CallOpen";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "call/open";
    /// Said again this often, and at once on a change.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods: with nobody saying it, nothing is known to be open.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it: it shows people that they are heard.
    pub const WRITERS: &[pai_bus::Writer] = CallVerdict::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.open.is_some_and(|open| open.until_us <= open.since_us) {
            return invalid("an ear is open for some time".into());
        }
        Ok(())
    }
}

/// Whether they had finished at a pause ([`CallPause`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finished {
    /// What they wanted to say is said: the line ends there.
    Yes,
    /// They stopped in the middle of it: the line stays open.
    No,
    /// Nobody could be asked, or no answer came: how it sounded decides.
    NotKnown,
    /// Somebody is being asked and will say: the line stays open meanwhile (contract 0.377).
    Asked,
}

/// What the judge heard when the settled line wasn't addressed to the lamp (0.425).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaidTo {
    Person,
    Phone,
    #[serde(rename = "self")]
    Themselves,
    Pet,
    Radio,
    Own,
    Nobody,
    NotKnown,
}

/// Whether a line was meant for the lamp (`call/verdict`), decided before
/// its words are known: by the lamp's name heard in its sound, a tap on the
/// head, or the conversation's window; or, with none of these, by the
/// stream, which has read the words: that waits for its step. Written by `pai-mind`, once for each
/// line; read by `pai-hear`, which has a line's sound read again whole
/// once it is called, by `pai-gate` and by `pai-attention`. A paired computer's turn has
/// its settled verdict alone (contract 0.114).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CallVerdict {
    /// Only on a settled no. Absent from older verdicts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_to: Option<SaidTo>,
    /// The judge confirmed the address in the words of this line (0.376).
    /// A sound alone can give `why: name`, even on a settled verdict.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_confirmed: bool,
    /// While it is still being said, its words so far sound as if they were for the lamp (contract 0.399). A sign for the
    /// light, which shows it until the line is settled, or said again without it, as the judge has it for somebody else; and for
    /// `pai-hear`, which begins the line's better reading by it, at their pause. It calls nothing: `called.open` is false, and nobody else goes by it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seems_for_it: bool,
    /// Not settled: a sleeping lamp's name has been *read* in this line, written as a call, and more than a stop or a "wait" was said behind it
    /// (contract 0.562). By the sound alone it is never said. `pai-gate` wakes the lamp by it while they still speak: beside a television the
    /// line can go on for long after whoever called is done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_read: bool,
    /// The line's id, as `hearing/turn` carries it. Absent (empty) only with
    /// `kind` `stop` or `pause` (contract 0.56): the model can hear a stop
    /// before a line has begun. Kept a string, so a reader that keys on it
    /// reads it as before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    pub called: Called,
    /// The best hearing of the name in the line's window, 0 to 1, at the
    /// bar or not: a near miss shows, for the detector's tuning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f32>,
    /// From the line's start to the verdict, in milliseconds: what the
    /// voice held the line's sound for.
    pub waited_ms: u32,
    pub at_us: u64,
    /// What the line asked (contract 0.56): absent from a writer before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<CallKind>,
    /// What the line was, for good (contract 0.114): said once for every
    /// line, after `pai-mind` has read its words. One without it is an early
    /// sign from the sound.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settled: bool,
    /// With `settled` (contract 0.122): what the lamp was at as the line was
    /// said, each at most once. Empty when it was still and silent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<OverWhat>,
    /// `pai-stop` heard what may be a stop in the line, or just before it
    /// began (contract 0.122), and this verdict says what it was. One said
    /// while the model is asked about the line hasn't it. A fact for the model
    /// that answers, which judges by the words. `pai-gate` goes by
    /// `stop/settled` (contract 0.338).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_sound: bool,
    /// With `settled`, or on a stop (contract 0.122): when the line ended, the
    /// time of a stop asked in it. Absent when its end isn't known, as for one
    /// typed or still open. A stop with no line, as nobody could judge the word heard, has the word's own
    /// time here (contract 0.338).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_us: Option<u64>,
    /// The mind has how the line's second reading went (contract 0.265): until this is said, `hearing/line` says it
    /// again and again, as an event may be lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<AgainHad>,
    /// With `settled` (contract 0.566): the line belongs to a care turn, as `care` on `hearing/line` has it, whoever it was said
    /// to. The voice ends what rings and hasn't begun, and says the answer to it first. No reader keeps it past the moment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
}

impl CallVerdict {
    pub const TYPE: &str = "pai_msgs/CallVerdict";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "call/verdict";
    /// Its one writer, as the kernel names it: a reader that acts on a
    /// verdict (`pai-choice`, a step's talk that answers a line) takes it
    /// from `pai-mind` alone, which judges it, as the lamp's user `pai`.
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "pai")];

    /// Whether the line was said to the lamp, once that is settled; none before. A stop or a wait was,
    /// though it asks for no answer and so opens nothing (`called.open` is false).
    pub fn to_the_lamp(&self) -> Option<bool> {
        let halts = matches!(self.kind, Some(CallKind::Stop | CallKind::Pause));
        self.settled.then_some(self.called.open || halts)
    }

    /// Kept: the newest verdict stays, so a reader that is busy or starts
    /// late still finds the line's. One for each line, and none between.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if !self.line.is_empty() {
            check_id("line", &self.line)?;
        } else if !matches!(self.kind, Some(CallKind::Stop | CallKind::Pause)) {
            return invalid("only a stop or a pause comes with no line".into());
        }
        self.called.check()?;
        if self.name_confirmed
            && !(self.settled
                && self.called.open
                && matches!(self.called.why, Some(CalledWhy::ForMe | CalledWhy::Name))
                && !matches!(self.kind, Some(CallKind::Stop | CallKind::Pause)))
        {
            return invalid("only a settled spoken call can confirm a name".into());
        }
        let calls_by_name = self.called.open
            && self.called.why == Some(CalledWhy::Name)
            && !matches!(self.kind, Some(CallKind::Stop | CallKind::Pause));
        if self.name_read && (self.settled || !calls_by_name) {
            return invalid("a name is read in an open line that it calls by".into());
        }
        if self.said_to.is_some() && self.to_the_lamp() != Some(false) {
            return invalid("said_to belongs to a settled line for someone else".into());
        }
        if self.seems_for_it && (self.settled || self.called.open || self.line.is_empty()) {
            return invalid("what a line seems is said only until it is known".into());
        }
        // A computer's turn has no sound to judge early: only its settled
        // verdict says it (contract 0.114).
        if self.called.why == Some(CalledWhy::Computer) && !self.settled {
            return invalid("a computer's turn has a settled verdict alone".into());
        }
        if self.settled && self.line.is_empty() {
            return invalid("a settled verdict names its line".into());
        }
        if !self.settled && !self.over.is_empty() {
            return invalid("only a settled verdict says what the line was over".into());
        }
        let halts = matches!(self.kind, Some(CallKind::Stop | CallKind::Pause));
        if self.ended_us.is_some() && !self.settled && !halts {
            return invalid(
                "only a settled verdict, a stop or a wait says when the line ended".into(),
            );
        }
        if self.again.is_some() && !self.settled {
            return invalid("only a settled verdict has a second reading".into());
        }
        if self.care && !self.settled {
            return invalid(
                "only a settled verdict says that a line belongs to a care turn".into(),
            );
        }
        if self.over.len() > 2 || (self.over.len() == 2 && self.over[0] == self.over[1]) {
            return invalid("over names each thing once".into());
        }
        if let Some(score) = self.score
            && !(0.0..=1.0).contains(&score)
        {
            return invalid(format!("score is {score}: 0 to 1"));
        }
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        Ok(())
    }
}

/// What kind of thing a skill would start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpulseKind {
    /// Something the lamp owes a person: a reminder, a timer, a task's
    /// news. Renewed until an end on `act/progress` says it was said.
    Owed,
    /// Something that fits a moment: a hello, a glance.
    Moment,
    /// Something the lamp wants by itself.
    Own,
}

/// A fact an impulse carries for the choice and the mind: a number, a
/// state (a short code) or a yes or no. Never words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Fact {
    Flag(bool),
    Number(f64),
    State(String),
}

/// The most facts an impulse, or an ask's arguments, carry.
pub const FACTS_MOST: usize = 16;

pub(crate) fn check_facts(facts: &BTreeMap<String, Fact>) -> Result<(), Invalid> {
    if facts.len() > FACTS_MOST {
        return invalid(format!("{} facts: at most {FACTS_MOST}", facts.len()));
    }
    for (key, fact) in facts {
        check_code("a fact's name", key)?;
        match fact {
            Fact::Flag(_) => {}
            Fact::Number(number) if number.is_finite() => {}
            Fact::Number(number) => return invalid(format!("fact {key} is {number}: finite")),
            Fact::State(state) => check_code(&format!("fact {key}"), state)?,
        }
    }
    Ok(())
}

/// One impulse: something a skill would start, held until the choice lets
/// it through, holds it or drops it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impulse {
    pub id: String,
    pub skill: String,
    pub kind: ImpulseKind,
    /// It needs words, so a go goes to the mind.
    pub words: bool,
    /// Its skill can say it in its own words if the mind is late (contract
    /// 0.3, 0.8): an owed impulse, and a moment that has a plain way (the
    /// hello), with words; never the lamp's own. The choice runs it plain
    /// once when the mind has not begun it within its window or answers
    /// without taking it. The words never travel here; the skill keeps them
    /// and says them when the choice runs it plain. Absent or null reads as
    /// false.
    #[serde(
        default,
        deserialize_with = "null_is_false",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub plain: bool,
    /// The person it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonSlot>,
    /// Raised at.
    pub since_us: u64,
    /// Means nothing after.
    pub until_us: u64,
    /// Numbers and states only.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub facts: BTreeMap<String, Fact>,
}

/// A yes or no that a writer may also leave null.
fn null_is_false<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(false))
}

impl Impulse {
    pub fn check(&self) -> Result<(), Invalid> {
        check_id("impulse", &self.id)?;
        check_skill(&self.skill)?;
        if self.plain && (self.kind == ImpulseKind::Own || !self.words) {
            return invalid(format!(
                "impulse {}: plain only for an owed impulse or a moment, with words",
                self.id
            ));
        }
        if self.since_us == 0 || self.until_us < self.since_us {
            return invalid(format!(
                "impulse {}: since_us set and until_us not before it",
                self.id
            ));
        }
        check_facts(&self.facts)
    }
}

/// Every impulse a skill holds now (`skills/impulses`), written by
/// `pai-skills`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impulses {
    pub impulses: Vec<Impulse>,
}

impl Impulses {
    pub const TYPE: &str = "pai_msgs/Impulses";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/impulses";
    /// Renewed once a second while any impulse stands, and once, empty,
    /// when the last ends. Not a promise when none stands, so the
    /// declaration names no period.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Not renewed for three periods, the impulses mean nothing: a skills
    /// program that stopped leaves none standing.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// The most impulses at once.
    pub const MOST: usize = 32;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.impulses.len() > Self::MOST {
            return invalid(format!(
                "{} impulses: at most {}",
                self.impulses.len(),
                Self::MOST
            ));
        }
        for (at, impulse) in self.impulses.iter().enumerate() {
            impulse.check()?;
            if self.impulses[..at]
                .iter()
                .any(|before| before.id == impulse.id)
            {
                return invalid(format!("impulse {} twice", impulse.id));
            }
        }
        Ok(())
    }
}

/// Whether the person is open to a word, as the world view judges it: the
/// opening the choice and the mind act at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opening {
    /// Nobody there.
    Away,
    /// Someone there, at something: not now.
    Busy,
    /// Someone there and at rest.
    Settled,
    /// Someone just came.
    Arrived,
    /// Someone paused what they were at.
    Paused,
    /// Someone is turned to the lamp or talking with it.
    ToMe,
}

impl Impulse {
    /// Past its `until_us` at `now_us`: the choice drops it (`expired`)
    /// before anything else.
    pub fn lapsed(&self, now_us: u64) -> bool {
        self.until_us <= now_us
    }

    /// The choice's verdict, with its why code, for this impulse once it
    /// has not lapsed and nothing holds it (contract 0.10, "When the choice
    /// gives a go"): by its kind and the `opening`, or with no world view
    /// (`None`) what is owed goes and the rest waits. A go while another
    /// of the choice's is under way (`busy`) waits (`one_at_a_time`). The
    /// holds come first and are the caller's: the gate unheard, a hold of
    /// its scope ([`crate::GateHold::holds`]) or a person's kept rule means wait,
    /// for anything not owed.
    pub fn verdict(
        &self,
        opening: Option<Opening>,
        busy: bool,
        now_us: u64,
    ) -> (ImpulseVerdict, &'static str) {
        use ImpulseKind::{Moment, Owed, Own};
        use ImpulseVerdict::{Dropped, Go, Wait};
        use Opening::{Arrived, Away, Busy, Paused, Settled, ToMe};
        let waited = Duration::from_micros(now_us.saturating_sub(self.since_us));
        let verdict = match (self.kind, opening) {
            (Owed, None) => (Go, "owed"),
            (Moment | Own, None) => (Wait, "no_world"),
            // The hello: when they come and sit down, never into talk, and
            // gone with them.
            (Moment, Some(Away)) => (Dropped, "left"),
            (Moment, Some(Arrived | Settled)) => (Go, "open"),
            (Moment, Some(Paused)) => (Wait, "pausing"),
            (Moment, Some(Busy | ToMe)) => (Wait, "talking"),
            // What a person asked for: at any quiet, never over them
            // talking to the lamp, and over others' talk only once it has
            // waited long.
            (Owed, Some(Away)) => (Go, "owed"),
            (Owed, Some(Arrived | Settled | Paused)) => (Go, "open"),
            (Owed, Some(Busy)) if waited >= ImpulseDecision::OWED_WAITS_AT_MOST => {
                (Go, "waited_long")
            }
            (Owed, Some(Busy)) => (Wait, "talking"),
            (Owed, Some(ToMe)) => (Wait, "talking_to_lamp"),
            // The lamp's own idea: only to someone at the desk and at rest.
            (Own, Some(Away)) => (Wait, "nobody"),
            (Own, Some(Arrived | Settled)) => (Go, "open"),
            (Own, Some(Paused)) => (Wait, "pausing"),
            (Own, Some(Busy | ToMe)) => (Wait, "talking"),
        };
        if verdict.0 == Go && busy {
            return (Wait, ImpulseDecision::ONE_AT_A_TIME);
        }
        verdict
    }
}

/// The choice's verdict on an impulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpulseVerdict {
    Go,
    Wait,
    Dropped,
}

impl ImpulseVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Wait => "wait",
            Self::Dropped => "dropped",
        }
    }
}

/// Where a go goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionTo {
    /// No words: `skills/run`.
    Skill,
    /// With words: `mind/moment`.
    Mind,
}

/// The choice's verdict on one impulse, on `policy/decisions`. It is
/// today's [`Decision`] on the same topic and under the same type, with
/// `about` `impulse` and `choice` the verdict, and the contract's fields
/// beside it: a reader of today's decisions reads it as one and passes
/// over the fields it does not know. Written by `pai-policy`, read by
/// `pai-learn` and the why tool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImpulseDecision {
    #[serde(flatten)]
    pub decision: Decision,
    /// The impulse's id.
    pub impulse: String,
    pub verdict: ImpulseVerdict,
    /// Why, as a short code.
    pub why: String,
    /// Where a go goes; only for a go, and always for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<DecisionTo>,
    /// The opening it saw.
    pub opening: Opening,
    /// How long the go's taker has, in milliseconds; only for a go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u32>,
}

impl ImpulseDecision {
    /// The same wire type as today's decisions: one type a topic.
    pub const TYPE: &str = Decision::TYPE;
    pub const VERSION: u32 = Decision::VERSION;
    pub const TOPIC: &str = Decision::TOPIC;
    /// Its `about`.
    pub const ABOUT: &str = "impulse";
    /// The most questions a decision model answered for one verdict.
    pub const ANSWERS_MOST: usize = 16;
    /// The why of a go held back because another is under way.
    pub const ONE_AT_A_TIME: &str = "one_at_a_time";
    /// The why of an impulse dropped past its `until_us`.
    pub const EXPIRED: &str = "expired";

    // The times (contract 0.10, "When the choice gives a go").
    /// An owed impulse held only because people are talking with each
    /// other goes once it has waited this long.
    pub const OWED_WAITS_AT_MOST: Duration = Duration::from_secs(120);
    /// From a go to the mind, how long it has to begin an impulse with a
    /// plain way before its skill says it plain once.
    pub const MIND_BEGINS_WITHIN: Duration = Duration::from_secs(2);
    /// The lamp's first words for something owed begin within this of the
    /// go: the first loop's bar.
    pub const FIRST_WORDS_WITHIN: Duration = Duration::from_secs(3);
    /// How long past a moment's deadline the choice waits for the mind's
    /// answer before taking it as lost.
    pub const MIND_ANSWER_GRACE: Duration = Duration::from_millis(1_500);
    /// When the mind didn't answer, how long the choice goes straight to
    /// the skills.
    pub const MIND_AWAY_FOR: Duration = Duration::from_secs(30);
    /// After a refusal or a failure, the soonest the same impulse goes
    /// again, doubling each time up to [`Self::AGAIN_AT_MOST`].
    pub const AGAIN_AFTER: Duration = Duration::from_secs(5);
    pub const AGAIN_AT_MOST: Duration = Duration::from_secs(300);
    /// A begun act with no outcome after this long is decided again.
    pub const OUTCOME_WITHIN: Duration = Duration::from_secs(30);

    pub fn declaration() -> Declaration {
        Decision::declaration()
    }

    /// A verdict decided by the choice's rules, with today's fields filled
    /// as such a decision fills them: `by` `rule`, no model's answers, a
    /// probability of 1 for a go and 0 otherwise, acted on.
    pub fn new(
        impulse: &str,
        verdict: ImpulseVerdict,
        why: &str,
        opening: Opening,
        go: Option<(DecisionTo, u32)>,
        took_ms: u32,
    ) -> Self {
        Self {
            decision: Decision {
                about: Self::ABOUT.into(),
                choice: verdict.as_str().into(),
                probability: if verdict == ImpulseVerdict::Go {
                    1.0
                } else {
                    0.0
                },
                answers: BTreeMap::new(),
                by: "rule".into(),
                took_ms,
                shadow: false,
                request: None,
                task: None,
                arrival: None,
                ask: None,
                proposal: None,
            },
            impulse: impulse.into(),
            verdict,
            why: why.into(),
            to: go.map(|(to, _)| to),
            opening,
            deadline_ms: go.map(|(_, deadline)| deadline),
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        self.decision.check()?;
        if self.decision.about != Self::ABOUT || self.decision.choice != self.verdict.as_str() {
            return invalid(format!(
                "an impulse's decision is about {:?} with the choice {:?}, not {:?} and {:?}",
                Self::ABOUT,
                self.verdict.as_str(),
                self.decision.about,
                self.decision.choice
            ));
        }
        check_name("by", &self.decision.by)?;
        if self.decision.answers.len() > Self::ANSWERS_MOST {
            return invalid(format!(
                "{} answers: at most {}",
                self.decision.answers.len(),
                Self::ANSWERS_MOST
            ));
        }
        for question in self.decision.answers.keys() {
            check_code("a question", question)?;
        }
        check_id("impulse", &self.impulse)?;
        check_code("why", &self.why)?;
        let go = self.verdict == ImpulseVerdict::Go;
        if go != self.to.is_some() || go != self.deadline_ms.is_some() {
            return invalid("a go, and only a go, says where it goes and by when".into());
        }
        Ok(())
    }
}

/// Why the mind decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MindCause {
    /// A person's line, settled as said to the lamp.
    Line,
    /// An opening with impulses, by `mind/moment`.
    Moment,
    /// An act that went wrong, by its end on `act/progress`.
    Repair,
}

/// One act the mind asked for: the actor, the verb, and a closed setting:
/// one short code, as every act's is. A tasks act (`prepare`, `run`,
/// `stop`, `cancel`, `sign_in`, `make_skill`, `remove_skill`) says `accepted` or its refusal's code, and never its target
/// (contract 0.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindAct {
    pub actor: Actor,
    pub verb: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    /// A look back asked for it, once its words were out: they had said it, or it was asked, and nothing had been
    /// called for it (contract 0.416).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub looked_back: bool,
}

impl MindAct {
    /// The verbs of a tasks act: a `cancel` is a plain no to an offer.
    pub const TASK_VERBS: [&str; 8] = [
        "prepare",
        "run",
        "stop",
        "cancel",
        "sign_in",
        "answer",
        "make_skill",
        "remove_skill",
    ];

    pub fn check(&self) -> Result<(), Invalid> {
        check_name("verb", &self.verb)?;
        if self.actor == Actor::Tasks && !Self::TASK_VERBS.contains(&self.verb.as_str()) {
            return invalid(format!(
                "a tasks act is {}, not {}",
                Self::TASK_VERBS.join(", "),
                self.verb
            ));
        }
        match &self.setting {
            Some(code) => check_code("setting", code),
            None => Ok(()),
        }
    }
}

/// What the mind decided (`mind/decision`): names and closed settings, no
/// words. Written by `pai-mind`, read by `pai-learn` and `pai-world`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindDecision {
    pub id: String,
    pub cause: MindCause,
    /// The line's, the moment's or the outcome's id.
    pub cause_id: String,
    /// The earlier lines it answers too (contract 0.117).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(default)]
    pub acts: Vec<MindAct>,
    /// The models that answered, by name, each once (contract 0.422): more than one when the first gave
    /// no answer to one of its questions and the next was asked it. None when no model was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// It said something.
    pub said: bool,
    /// The `voice/say` asks that carry the words of a moment or a talk, in order: it is over when
    /// each has ended (contract 0.115). None for a line's answer, which the voice says itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// Why it stayed quiet, as a short code: never with `said`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<String>,
    /// Why its words must stay out of records and off paired computers. An
    /// answer may acquire a reason after its first words. A reader sharing
    /// replies needs the final decision and must respect any earlier mark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// Its answer to a line is over, and how: told again with this once the last of its words were
    /// said (contract 0.359). An answer may be said in parts, so no one end the voice tells is that.
    /// Never of one that said nothing: that is over as it is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<AnswerOver>,
    /// Of a remark of the lamp's own, said or not: the earlier one it is about, by that one's ask on `says`, as the
    /// talk's model judged it (contract 0.456). None when it is about none of them, or nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Whether anybody answered that earlier one, or talked with the lamp about it. Only beside `about`; none when that
    /// isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_up: Option<bool>,
    /// The skills whose wish ([`crate::MindState::waits`]) its words have told them of, so that it isn't said once more (contract 0.612). Only of what was said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tells: Vec<String>,
}

/// How an answer that was said ended ([`MindDecision::over`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerOver {
    /// All of its words were said.
    Whole,
    /// It was ended before its end, or its end isn't known.
    Cut,
}

impl MindDecision {
    pub const TYPE: &str = "pai_msgs/MindDecision";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/decision";
    /// What somebody answers to stays on the lamp, and what they leave open too.
    pub const ABOUT: &str = "about";
    pub const TAKEN_UP: &str = "taken_up";
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Whether the talk's model answered: a line got words or acts, and a model is named that took it. The lamp's own
    /// sentence in place of an answer that never began names none. A moment's words may be plain ones, said without it.
    pub fn model_answered(&self) -> bool {
        self.cause == MindCause::Line && self.answered() && !self.models.is_empty()
    }

    /// Whether whoever said it got words or acts, by whichever way: a "sorry" of the lamp's own is an answer to them, too.
    pub fn answered(&self) -> bool {
        self.said || !self.acts.is_empty()
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        check_id("cause_id", &self.cause_id)?;
        for line in &self.also {
            check_id("also", line)?;
        }
        for say in &self.says {
            check_id("says", say)?;
        }
        for model in &self.models {
            if !crate::own_model::fits_model(model) {
                return invalid("a model's name has other letters, or is too long".into());
            }
        }
        for act in &self.acts {
            act.check()?;
        }
        if let Some(quiet) = &self.quiet {
            if self.said {
                return invalid("a decision that said something did not stay quiet".into());
            }
            check_code("quiet", quiet)?;
        }
        for skill in &self.tells {
            crate::check_skill(skill)?;
        }
        if !self.tells.is_empty() && !self.said {
            return invalid("a decision that said nothing told of no wish".into());
        }
        if self.over.is_some() && !(self.said && self.cause == MindCause::Line) {
            return invalid("only an answer that was said is told as over".into());
        }
        if let Some(about) = &self.about {
            check_id("about", about)?;
            if self.cause != MindCause::Moment {
                return invalid("only a remark of the lamp's own is about an earlier one".into());
            }
        } else if self.taken_up.is_some() {
            return invalid("taken_up without what it is about".into());
        }
        Ok(())
    }
}

/// One of the body's motors, as it reads itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motor {
    /// The joint it turns, as `body/joint_states` names it.
    pub name: String,
    /// Its own reading, in degrees Celsius.
    pub temperature_c: u8,
    /// How hard it pushes now, of all it can: 0 to 1.
    pub load: f64,
}

/// How the body's motors are (`body/motors`, contract 0.144), written by `pai-body` alone, once a
/// second: readings, and no word for them. Whether that is warm, or tired, is for who reads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyMotors {
    pub motors: Vec<Motor>,
    /// The body sits down by itself, whatever was asked, once any motor reads this.
    pub folds_at_c: u8,
}

impl BodyMotors {
    pub const TYPE: &str = "pai_msgs/BodyMotors";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "body/motors";
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Good for three periods.
    pub const LASTS: Duration = Duration::from_secs(3);
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &[pai_bus::Writer] = BodyLease::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.motors.is_empty() {
            return invalid("no motor is told".into());
        }
        for motor in &self.motors {
            check_code("motor", &motor.name)?;
            if !(0.0..=1.0).contains(&motor.load) {
                return invalid(format!("load is {}: 0 to 1", motor.load));
            }
        }
        Ok(())
    }
}

/// Brain v3's topics: what `declaration_of` finds for each.
pub fn brain_v3_topics() -> Vec<(&'static str, Declaration)> {
    let mut topics = vec![
        (BodyPosture::TOPIC, BodyPosture::declaration()),
        (BodyLease::TOPIC, BodyLease::declaration()),
        (BodyNow::TOPIC, BodyNow::declaration()),
        (BodyMotors::TOPIC, BodyMotors::declaration()),
        (crate::ActProgress::TOPIC, crate::ActProgress::declaration()),
        (HearingTurn::TOPIC, HearingTurn::declaration()),
        (HearingHeard::TOPIC, HearingHeard::declaration()),
        (HearingWord::TOPIC, HearingWord::declaration()),
        (HearingLine::TOPIC, HearingLine::declaration()),
        (SttUse::TOPIC, SttUse::declaration()),
        (CallVerdict::TOPIC, CallVerdict::declaration()),
        (CallPause::TOPIC, CallPause::declaration()),
        (StopSettled::TOPIC, StopSettled::declaration()),
        (CallOpen::TOPIC, CallOpen::declaration()),
        (crate::VoicePhrase::TOPIC, crate::VoicePhrase::declaration()),
        (
            crate::VoiceSentence::TOPIC,
            crate::VoiceSentence::declaration(),
        ),
        (crate::VoiceSaying::TOPIC, crate::VoiceSaying::declaration()),
        (crate::VoiceNow::TOPIC, crate::VoiceNow::declaration()),
        (crate::VoiceCare::TOPIC, crate::VoiceCare::declaration()),
        (Impulses::TOPIC, Impulses::declaration()),
        (MindDecision::TOPIC, MindDecision::declaration()),
    ];
    topics.extend(crate::brain_world_topics());
    topics.extend(crate::brain_lamps_topics());
    topics.extend(crate::brain_ask_topics());
    topics.extend(crate::brain_vision_topics());
    topics.extend(crate::brain_thought_topics());
    topics.extend(crate::brain_act_topics());
    topics.extend(crate::memory_told_topics());
    // A private channel moved onto the bus (#10709's A41).
    topics.extend(crate::setup_language_topics());
    topics.extend(crate::setup_zone_topics());
    topics.extend(crate::setup_place_topics());
    topics.extend(crate::setup_character_topics());
    topics.extend(crate::setup_voice_topics());
    topics.extend(crate::setup_meeting_topics());
    topics.extend(crate::skill_yes_topics());
    topics
}
