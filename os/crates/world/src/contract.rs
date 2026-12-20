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

/// The lamp's feeling, as `mood/state` holds it, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mood {
    pub awake: f32,
    pub energy: f32,
    pub warmth: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt: Option<pai_msgs::FeltKind>,
}

/// The lamp's needs, each from 0 (met) to 1 (built up all the way), as
/// `mood/state` says them once `pai-mood` has them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Needs {
    pub company: f32,
    pub rest: f32,
    pub curiosity: f32,
}

impl Needs {
    /// Each is from 0 to 1.
    pub fn sound(&self) -> bool {
        [self.company, self.rest, self.curiosity]
            .iter()
            .all(|need| (0.0..=1.0).contains(need))
    }
}

/// Something the lamp is waiting on: an impulse held, an answer from the
/// mind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub kind: String,
    pub since_us: u64,
}

/// The lamp itself (`world/state`'s `self`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SelfView {
    pub doing: Vec<Doing>,
    /// Newest last, at most [`SelfView::LAST`].
    pub last: Vec<Last>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<Mood>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    /// Its health, as a short code: `ok`, or the level and the worst part
    /// (`warn:body`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<Posture>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
}

impl SelfView {
    pub const LAST: usize = 8;
    /// The most acts under way, and things waited on.
    pub const LIST_MOST: usize = 16;
}

/// One person the world view holds (`world/state`'s `people[]`): states
/// only, never who.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// The eyes' passing track id for the face, kept across a new track
    /// the eyes say follows it. It does not say who it is.
    pub track: String,
    /// The eyes recognise them.
    pub known: bool,
    /// How familiar, while known (`humans/familiar`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub familiar: Option<pai_msgs::FamiliarLevel>,
    /// Near enough to sit at the lamp: the face at least
    /// [`crate::NEAR_SHARE`] of the picture's height.
    pub near: bool,
    pub facing: bool,
    /// Talking now.
    pub speaking: bool,
    /// What they are at, as a short code (`reading`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// How long they have been in view, in seconds.
    pub here_s: u32,
}

/// A hold in force (`world/state`'s `hold[]`), as `gate/hold` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub scope: String,
    pub why: String,
}

/// What pai-world reads of `gate/hold` (kept, each second, from
/// `pai-gate`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateHold {
    pub scopes: Vec<String>,
    #[serde(default)]
    pub why: Option<String>,
}

impl GateHold {
    pub const TOPIC: &str = "gate/hold";
    /// Republished each second: three periods old, not known.
    pub const LASTS_US: u64 = 3_000_000;
}

/// What pai-world reads of one impulse on `skills/impulses`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpulseSeen {
    pub skill: String,
    /// `owed`, `moment` or `own`.
    pub kind: String,
    pub since_us: u64,
}

/// What pai-world reads of `skills/impulses` (kept, renewed each second
/// while any stands, from `pai-skills`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Impulses {
    pub impulses: Vec<ImpulseSeen>,
}

impl Impulses {
    pub const TOPIC: &str = "skills/impulses";
    /// Not renewed for three periods, the impulses mean nothing.
    pub const LASTS_US: u64 = 3_000_000;
}

/// What pai-world reads of `mood/state`: the feeling, and the needs once
/// `pai-mood` says them. The rest is passed over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoodSeen {
    pub awake: f32,
    pub energy: f32,
    pub warmth: f32,
    #[serde(default)]
    pub felt: Option<pai_msgs::Felt>,
    #[serde(default)]
    pub needs: Option<Needs>,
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldView {
    #[serde(flatten)]
    pub state: pai_msgs::WorldState,
    /// At most [`WorldView::PEOPLE_MOST`], nearest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Open>,
    #[serde(rename = "self")]
    pub me: SelfView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<Touch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<Air>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hold: Vec<Hold>,
}

impl WorldView {
    pub const PEOPLE_MOST: usize = 4;
    pub const HOLDS_MOST: usize = 16;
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
