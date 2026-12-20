//! The Brain v3 contract's messages that pai-world writes or reads
//! (`docs/brain-v3-contract.md`, version 0), held here until they are in
//! `pai_msgs`: then each type here is replaced by a `pub use` of its
//! `pai_msgs` twin, with the same names and the same JSON. Counts, states and
//! closed names only: no word a person said, and no name.
use serde::{Deserialize, Serialize};

/// Which actor an act was of (`robot/outcome`'s `who`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Voice,
    Body,
    Light,
    Actions,
    Skills,
    Tasks,
}

/// How an act went (`robot/outcome`'s `outcome`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It was done.
    Did,
    /// It never began: refused, busy, outranked.
    Dropped,
    /// It began and could not be done.
    Failed,
    /// It began and was stopped before its end.
    Cut,
}

/// How an act went (`robot/outcome`, an event). One ask ends with exactly
/// one of these, whose `ask` is the ask's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobotOutcome {
    pub ask: String,
    pub cause: Option<String>,
    pub who: Actor,
    /// The act's closed name: a gesture's clip, a voice line's kind, an
    /// action's operation.
    pub what: String,
    pub outcome: Outcome,
    /// A short code, never words: `busy`, `voice_gone`, `unavailable`.
    pub why: Option<String>,
    /// Who cut or outranked it, as a closed name: `conversation`, `skill`.
    pub by: Option<String>,
    pub at_us: u64,
    pub took_ms: u64,
}

impl RobotOutcome {
    pub const TYPE: &str = "pai_msgs/RobotOutcome";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "robot/outcome";
    /// The longest id, act name, code or name it carries.
    pub const MOST: usize = 64;

    pub fn declaration() -> pai_bus::Declaration {
        pai_bus::Declaration::new(Self::TYPE, Self::VERSION, pai_bus::Kind::Event)
    }

    /// Every text in it is a short closed code: lower case, digits and
    /// `_ - : .`, so no words can ride in it.
    pub fn check(&self) -> Result<(), pai_msgs::Invalid> {
        let texts = [Some(&self.ask), Some(&self.what)]
            .into_iter()
            .chain([self.cause.as_ref(), self.why.as_ref(), self.by.as_ref()])
            .flatten();
        for text in texts {
            if !code(text) {
                return Err(pai_msgs::Invalid(format!(
                    "{text:?} is not a short code (a-z, 0-9, _-:., at most {} bytes)",
                    Self::MOST
                )));
            }
        }
        Ok(())
    }
}

/// A short closed code: 1 to [`RobotOutcome::MOST`] bytes of `a-z0-9_-:.`.
pub fn code(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= RobotOutcome::MOST
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-:.".contains(&b))
}

/// Text made into a [`code`]: lower case, anything else as `_`, cut to fit.
/// None when nothing of it is left.
pub fn to_code(text: &str) -> Option<String> {
    let made: String = text
        .trim()
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || "_-:.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(RobotOutcome::MOST)
        .collect();
    let made = made.trim_matches('_').to_string();
    (!made.is_empty()).then_some(made)
}

/// Standing or folded (`body/posture`'s `stand`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    Folded,
    Rising,
    Standing,
    Folding,
}

/// Where the head points, in radians.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub yaw_rad: f32,
    pub pitch_rad: f32,
}

/// Where the lamp's own body is (`body/posture`, kept), from `pai-posture`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyPosture {
    pub stand: Stand,
    /// How far up, 0 folded to 100 standing.
    pub share: u8,
    pub aim: Aim,
    pub moving: bool,
    pub at_us: u64,
}

impl BodyPosture {
    pub const TYPE: &str = "pai_msgs/BodyPosture";
    pub const TOPIC: &str = "body/posture";
    /// Said on change and each second: three periods old, not known.
    pub const LASTS_US: u64 = 3_000_000;
}

/// Where a person's line is (`hearing/turn`'s `state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnState {
    Speaking,
    Pausing,
    Ended,
    Resumed,
}

/// The turn (`hearing/turn`, kept, each 100 ms while a line is open), from
/// `pai-voice` once it says it (piece 3). Until then nothing comes, and the
/// world never says `paused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HearingTurn {
    pub line: String,
    pub state: TurnState,
    pub since_us: u64,
}

impl HearingTurn {
    pub const TYPE: &str = "pai_msgs/HearingTurn";
    pub const TOPIC: &str = "hearing/turn";
    /// Said each 100 ms while a line is open: older than this, it is over.
    pub const LASTS_US: u64 = 500_000;
}

/// What pai-world reads of the mind's decision (`mind/decision`, an event,
/// from `pai-mind`): its id, and whether it said something. The rest of it
/// is passed over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindDecision {
    pub id: String,
    pub said: bool,
}

impl MindDecision {
    pub const TOPIC: &str = "mind/decision";
}

/// Whether the person is open to a word (`world/state`'s `open`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Open {
    /// Nobody at the lamp.
    Away,
    /// Someone here, taken up with others: talking with each other, or
    /// talking and not to the lamp.
    Busy,
    /// Someone here a while, quiet, not in a talk with the lamp.
    Settled,
    /// Someone came in the last [`crate::ARRIVED_US`].
    Arrived,
    /// The person's line to the lamp is pausing now: a moment for a nod.
    Paused,
    /// A talk with the lamp is under way: a turn, its window, or a call.
    ToMe,
}

/// An act going on now (`world/state`'s `self.doing[]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doing {
    pub who: Actor,
    pub what: String,
    pub since_us: u64,
}

/// One of the last acts and how it went (`self.last[]`), with its ask's
/// id and cause: something owed is seen said from the kept state too
/// (contract 0.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    pub ask: String,
    pub cause: Option<String>,
    pub act: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// The posture as the world tells it (`self.posture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posture {
    pub stand: Stand,
    pub share: u8,
}

/// The lamp's needs (`self.needs`), as `pai-mood` says them on
/// `mood/state`: each from 0 (met) to 1 (built up all the way), in
/// hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Needs {
    pub company: f32,
    pub rest: f32,
    pub curiosity: f32,
}

// Each need is read through `Needs::from_mood`, which keeps only finite
// values from 0 to 1, so no NaN ever makes equality partial.
impl Eq for Needs {}

impl Needs {
    /// The needs in a `mood/state`, if it has them and each is 0 to 1.
    pub fn from_mood(mood: &serde_json::Value) -> Option<Needs> {
        let need = |name: &str| {
            let value = mood["needs"][name].as_f64()?;
            (0.0..=1.0)
                .contains(&value)
                .then(|| ((value * 100.0).round() / 100.0) as f32)
        };
        Some(Needs {
            company: need("company")?,
            rest: need("rest")?,
            curiosity: need("curiosity")?,
        })
    }
}

/// The lamp itself (`world/state`'s `self`). The parts other pieces add
/// (mood, health, waiting) join here when they are built.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfView {
    pub doing: Vec<Doing>,
    /// Newest last, at most [`SelfView::LAST`].
    pub last: Vec<Last>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<Posture>,
}

impl SelfView {
    pub const LAST: usize = 8;
}

/// What a touch was (`touch.kind`): the controls' own gesture names.
pub type TouchKind = pai_msgs::TouchGesture;

/// The newest touch (`world/state`'s `touch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touch {
    pub kind: TouchKind,
    pub ms_ago: u64,
}

/// The air (`world/state`'s `air`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Air {
    pub feel: pai_msgs::AirFeel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub co2_ppm: Option<u16>,
}

/// What `world/state` is: today's fields, and the contract's added ones,
/// each left out while not known, so a reader of today's
/// [`pai_msgs::WorldState`] reads it as before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldView {
    #[serde(flatten)]
    pub state: pai_msgs::WorldState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Open>,
    #[serde(rename = "self")]
    pub me: SelfView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<Touch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<Air>,
}

/// What happened (`world/events`' `kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Arrived,
    Left,
    Paused,
    Touch,
    Outcome,
}

/// News of the moment (`world/events`, an event). Each also shows in the
/// kept `world/state`, so a lost one costs nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEvent {
    pub kind: EventKind,
    pub at_us: u64,
    /// For an outcome, its ask's id.
    #[serde(rename = "ref")]
    pub reference: Option<String>,
}

impl WorldEvent {
    pub const TYPE: &str = "pai_msgs/WorldEvent";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "world/events";

    pub fn declaration() -> pai_bus::Declaration {
        pai_bus::Declaration::new(Self::TYPE, Self::VERSION, pai_bus::Kind::Event)
    }
}
