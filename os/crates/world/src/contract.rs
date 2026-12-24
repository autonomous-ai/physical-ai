//! The Brain v3 contract's messages that pai-world writes or reads
//! (`docs/brain-v3-contract.md`), as `pai_msgs` defines them, and the few
//! things pai-world adds: how it makes a short code, and what it reads of
//! `mood/state`. Counts, states and closed
//! names only: no word a person said, and no name.
pub use pai_msgs::{
    Actor, BodyPosture, FocusWhy, GateHold, HearingTurn, Impulse, Impulses, LastAct, MindDecision,
    RobotOutcome, SelfDoing, SelfMood, SelfPosture, Stand, TurnState, Waiting, Went, WorldAir,
    WorldEvent, WorldEventKind, WorldFocus, WorldHeard, WorldHere, WorldHold, WorldPerson,
    WorldPlace, WorldSeen, WorldSelf, WorldTouch, WorldTurn, WorldView,
};
use serde::{Deserialize, Serialize};

/// The longest code pai-world makes.
pub const CODE_MOST: usize = pai_msgs::BRAIN_CODE_MOST;

/// A short closed code, as the contract takes one ([`pai_msgs::is_code`]).
pub fn code(text: &str) -> bool {
    pai_msgs::is_code(text)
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
        .take(CODE_MOST)
        .collect();
    let made = made.trim_matches('_').to_string();
    (!made.is_empty()).then_some(made)
}

/// A closed value's wire name (`owed`, `reading`): what serde writes it as.
pub fn wire_name<T: Serialize>(value: &T) -> Option<String> {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().and_then(to_code))
}

/// What pai-world reads of the focus (`attention/focus`, kept, from
/// `pai-attention`): the face and why. Its aim and times are passed over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusSeen {
    pub track: Option<String>,
    pub why: Option<FocusWhy>,
}

impl FocusSeen {
    pub const TOPIC: &str = "attention/focus";
    /// Said each second: three periods old, it is not known.
    pub const LASTS_US: u64 = 3_000_000;
}

/// What pai-world reads of `hearing/line`: which line, whether it is over,
/// when it began and that it had words. What was said and how it sounded are for
/// `pai-thought` alone (contract 0.42): this shape has no field for them,
/// so they are never kept here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineSeen {
    pub line: String,
    pub r#final: bool,
    pub start_us: u64,
    /// Words were heard in it: a line of the room's noise has none.
    #[serde(
        default,
        rename = "words",
        deserialize_with = "is_said",
        skip_serializing
    )]
    pub worded: bool,
    /// Whose face said it, by the eyes' own id (contract 0.137).
    #[serde(default, skip_serializing)]
    pub face: Option<String>,
    /// Its words say a person might harm themselves (contract 0.121): nothing
    /// of it is kept.
    #[serde(default, skip_serializing)]
    pub care: bool,
}

/// Whether a field says anything: what it says is let go here.
fn is_said<'de, D: serde::Deserializer<'de>>(value: D) -> Result<bool, D::Error> {
    Option::<serde::de::IgnoredAny>::deserialize(value).map(|said| said.is_some())
}

/// What pai-world reads of `mood/state`: the feeling's numbers. The rest is
/// passed over, `felt` with it: it never reaches the world view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoodSeen {
    pub awake: f32,
    pub energy: f32,
    pub warmth: f32,
}

/// `body/posture` is said on change and each second: three periods old, it
/// is not known.
pub const POSTURE_US: u64 = 3_000_000;
/// `hearing/turn` is said each 100 ms while a line is open: older than
/// this, the line is over.
pub const TURN_US: u64 = 500_000;
/// `gate/hold` is republished each second: three periods old, not known.
pub const HOLD_US: u64 = 3_000_000;
/// `skills/impulses` not renewed for three periods mean nothing.
pub const IMPULSES_US: u64 = 3_000_000;
