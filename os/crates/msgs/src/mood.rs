//! What the lamp feels, and the one breath that shows it. These values describe manner only: they
//! never grant microphone, camera, speech, motion or listening authority.
use crate::{Invalid, WorldView};
use serde::{Deserialize, Serialize};

/// How long a reader goes by the last [`Mood`] it was told, once nobody says it any more.
pub const MOOD_LASTS_US: u64 = 2_500_000;

/// The lamp's one resting breath at the plain pace: the ring's breath and the
/// head's (`ring_face.rs`, Expression's `alive.rs`) on the boot clock's
/// seconds within the hour, when nobody says otherwise.
pub const MOOD_BREATH_US: u64 = 5_200_000;
/// The quickest pace of that breath, as a share of the plain pace (#1670): a
/// 5.2 s breath is about 4.2 s at the quickest. Authored, small on purpose.
pub const MOOD_PACE_QUICKEST: f32 = 1.25;
/// The calm energy, which adds no pace, and the highest, which adds the most.
const CALM_ENERGY: f32 = 0.30;
const MOST_ENERGY: f32 = 0.70;

/// How quickly the lamp breathes with this energy, as a share of the plain
/// pace: 1 when calm, quicker with energy over the calm.
pub fn mood_pace(energy: f32) -> f32 {
    1.0 + (MOOD_PACE_QUICKEST - 1.0) * lively(energy)
}

/// How far the lamp's moves go from their authored style with this energy,
/// from 0 to 0.5, so the moves are livelier exactly where the breath is
/// quicker. Expression adds it to its catalogue's energy (#1670).
pub fn mood_liveliness(energy: f32) -> f32 {
    0.5 * lively(energy)
}

/// How lively, from energy over the calm: 0 to 1.
fn lively(energy: f32) -> f32 {
    ((energy - CALM_ENERGY) / (MOST_ENERGY - CALM_ENERGY)).clamp(0.0, 1.0)
}

/// The lamp's one breath: where it was at `at_us`, from 0 (out) through 0.5
/// (in) to 1, and the pace it goes on at. It is said anew only when the pace
/// changes, and never leaps. Every reader takes its phase from this, so the
/// ring and the head breathe as one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoodBreath {
    pub phase: f32,
    pub pace: f32,
    /// On the lamp's monotonic clock.
    pub at_us: u64,
}

impl MoodBreath {
    /// Its phase at `now_us`. For a moment before `at_us`, the phase it had then.
    pub fn phase_at(&self, now_us: u64) -> f64 {
        let since = now_us.saturating_sub(self.at_us) as f64;
        (f64::from(self.phase) + since / MOOD_BREATH_US as f64 * f64::from(self.pace)).fract()
    }
}

/// What the lamp feels, as its own mind names it. Feeling calm is no feeling
/// held, so it isn't here.
// The PM's twelve (22:57 on #12464, 23 Dec): each has a move of v1's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeltKind {
    Curious,
    Excited,
    Happy,
    Amused,
    Playful,
    Surprised,
    Scared,
    Shy,
    Sad,
    Sleepy,
    Confused,
}

impl FeltKind {
    /// Each with its name, as it is said on the bus and as a step answers it.
    pub const NAMED: [(Self, &'static str); 11] = [
        (Self::Curious, "curious"),
        (Self::Excited, "excited"),
        (Self::Happy, "happy"),
        (Self::Amused, "amused"),
        (Self::Playful, "playful"),
        (Self::Surprised, "surprised"),
        (Self::Scared, "scared"),
        (Self::Shy, "shy"),
        (Self::Sad, "sad"),
        (Self::Sleepy, "sleepy"),
        (Self::Confused, "confused"),
    ];

    /// What it is made of, from the living lamp's table (#12872, section 3). The body and the light
    /// are meant to read this and no name.
    pub const fn dials(self) -> Dials {
        let (energy, warmth, direction) = match self {
            Self::Curious => (0.5, 1.0, 1.0),
            Self::Excited => (1.0, 1.0, 1.0),
            Self::Happy => (0.9, 1.0, 1.0),
            Self::Amused => (0.7, 1.0, 0.0),
            // Livelier than amused, and a little toward whoever it plays with.
            Self::Playful => (0.8, 1.0, 0.4),
            Self::Surprised => (0.9, 0.0, -1.0),
            Self::Scared => (0.9, -1.0, -1.0),
            Self::Shy => (0.15, 1.0, -1.0),
            Self::Sad => (0.15, -1.0, 0.0),
            Self::Sleepy => (0.0, 1.0, 0.0),
            Self::Confused => (0.5, 0.0, 0.0),
        };
        Dials {
            comes: self.comes(),
            ..Dials::new(energy, warmth, direction)
        }
    }

    /// How it comes. The four glad ones are nearly the same by the three numbers alone, and readers took
    /// them for each other; told how each comes, they didn't (#12964, 26 Dec).
    const fn comes(self) -> Comes {
        match self {
            Self::Curious | Self::Playful => Comes::Around,
            Self::Amused => Comes::InBursts,
            _ => Comes::Steady,
        }
    }
}

/// How a feeling comes over time (contract 0.327), whatever it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comes {
    /// It goes on as it is: a joy, a sadness.
    #[default]
    Steady,
    /// It goes from one side to the next: looking about, or playing.
    Around,
    /// A few quick beats, then a rest: a laugh.
    InBursts,
}

impl Comes {
    fn is_steady(&self) -> bool {
        *self == Self::Steady
    }
}

/// What a feeling is made of (the living lamp, #12872): the movement and the light read the same
/// three, so that they say one thing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dials {
    /// Low to high, 0 to 1.
    pub energy: f32,
    /// Cold to warm, -1 to 1.
    pub warmth: f32,
    /// Away, neutral or toward, -1 to 1. From or to what, the lamp's attention says.
    pub direction: f32,
    /// How it comes. Left out when steady.
    #[serde(default, skip_serializing_if = "Comes::is_steady")]
    pub comes: Comes,
}

impl Dials {
    /// One that comes steadily.
    pub const fn new(energy: f32, warmth: f32, direction: f32) -> Self {
        Self {
            energy,
            warmth,
            direction,
            comes: Comes::Steady,
        }
    }

    /// How tall it stands and how bright it is, from 0, sunk, through 0.5, as at rest, to 1. The
    /// energy says it, but one that pulls away goes low however lively it is.
    pub fn height(&self) -> f32 {
        self.energy.min(1.0 + self.direction).clamp(0.0, 1.0)
    }

    /// From this energy on a feeling beats wholly.
    const LIVELY: f32 = 0.8;

    /// How much the light of such a feeling beats, from 0 to 1: the livelier the more, and a laugh always. The others only
    /// breathe. The ring draws by it, and who asks for that light in an act's time goes by it too.
    pub fn beats(&self) -> f32 {
        let least = f32::from(u8::from(self.comes == Comes::InBursts));
        ((self.energy - 0.5) / (Self::LIVELY - 0.5)).clamp(least, 1.0)
    }

    /// Where `at`, from 0 to 1, falls between what is shown at the least, at rest and at the most.
    /// The head, the breath and the ring all read a dial by this, so they change together.
    pub fn along(at: f32, [least, rest, most]: [f32; 3]) -> f32 {
        if at < 0.5 {
            least + (rest - least) * at * 2.0
        } else {
            rest + (most - rest) * (at - 0.5) * 2.0
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let sides = [self.warmth, self.direction];
        let fits = (0.0..=1.0).contains(&self.energy)
            && sides.iter().all(|dial| (-1.0..=1.0).contains(dial));
        if fits {
            Ok(())
        } else {
            Err(Invalid(
                "a feeling's energy goes from 0 to 1, its warmth and direction from -1 to 1".into(),
            ))
        }
    }
}

/// How strongly it is felt, in the mind's own word, which sets the size of what shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeltStrength {
    /// Posture and light alone.
    #[default]
    Small,
    /// The head joins.
    Medium,
    /// One whole-body gesture.
    Big,
}

/// A feeling and until when it holds, on the stamp's monotonic clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Felt {
    /// True when a spoken line named this feeling (0.262). Only its owner may release it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_talk: bool,
    pub kind: FeltKind,
    pub until_us: u64,
    /// What it is made of. Absent from an older writer: its name's own ([`Self::dials`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dials: Option<Dials>,
    #[serde(default)]
    pub strength: FeltStrength,
    /// When it began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// The step that named it first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
}

impl Felt {
    /// `kind` as its name has it, small, until `until_us`.
    pub fn named(kind: FeltKind, until_us: u64) -> Self {
        Self {
            by_talk: false,
            kind,
            until_us,
            dials: Some(kind.dials()),
            strength: FeltStrength::Small,
            since_us: None,
            step: None,
        }
    }

    pub fn dials(&self) -> Dials {
        self.dials.unwrap_or_else(|| self.kind.dials())
    }
}

/// The lamp is to feel something ([`Self::SERVICE`], private, served by `pai-expression`):
/// `pai-act` asks what the mind named ([`crate::ActionKind::Feel`]), and a test asks by hand, so
/// that how it shows can be filmed and scored (#12872).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeelAsk {
    /// Who named it. Older steps omit this. A test has no id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<crate::ActFrom>,
    /// The step that named it. A test says none, and [`Self::STEP`] begins the one it is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// A feeling's name, or [`Self::CALM`], which ends the one held.
    pub kind: String,
    /// In place of its name's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dials: Option<Dials>,
    #[serde(default)]
    pub strength: FeltStrength,
}

impl FeelAsk {
    pub const SERVICE: &str = "expression/feel";
    pub const STEM: &str = "pai_msgs/ExpressionFeel";
    pub const CALM: &str = "calm";
    /// What a test's `felt.step` begins with. No step's own id does.
    pub const STEP: &str = "test.";

    /// The feeling `name` names, in any case: `Some(None)` is calm, `None` no feeling's name.
    pub fn named(name: &str) -> Option<Option<FeltKind>> {
        if name.eq_ignore_ascii_case(Self::CALM) {
            return Some(None);
        }
        FeltKind::NAMED
            .into_iter()
            .find_map(|(kind, own)| name.eq_ignore_ascii_case(own).then_some(Some(kind)))
    }
}

/// What the lamp feels and how it breathes, as `pai-expression` holds it: `expression/state`'s
/// `mood`, which `pai-world` passes on whole as `world/state`'s `self.mood`. Everybody but those
/// two reads it there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mood {
    /// Each from 0 to 1. They leave the lamp and `felt` doesn't, so a low feeling has calm's.
    pub energy: f32,
    pub warmth: f32,
    pub breath: MoodBreath,
    /// Absent while it feels nothing to name. It stays on the lamp
    /// ([`crate::FIELDS_STAY_ON_THE_LAMP`]): a face read starts some of it (#1671, #3691).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt: Option<Felt>,
}

impl Mood {
    pub fn check(&self) -> Result<(), Invalid> {
        for (name, value) in [("energy", self.energy), ("warmth", self.warmth)] {
            if !(0.0..=1.0).contains(&value) {
                return Err(Invalid(format!("mood.{name} is a share from 0 to 1")));
            }
        }
        if !(0.0..1.0).contains(&self.breath.phase)
            || !(1.0..=MOOD_PACE_QUICKEST).contains(&self.breath.pace)
        {
            return Err(Invalid(
                "mood.breath needs a phase from 0 to 1 and a pace in its bounds".into(),
            ));
        }
        if let Some(felt) = &self.felt {
            felt.dials().check()?;
            if felt.since_us.is_some_and(|since| since >= felt.until_us)
                || felt.step.as_ref().is_some_and(|step| !crate::is_id(step))
            {
                return Err(Invalid(
                    "mood.felt ends after it began, and its step is an id".into(),
                ));
            }
        }
        Ok(())
    }

    /// What it feels at `now_us`: nothing once that has ended.
    pub fn felt_at(&self, now_us: u64) -> Option<&Felt> {
        self.felt.as_ref().filter(|felt| now_us < felt.until_us)
    }

    /// How lively the lamp's own moves are with it ([`mood_liveliness`]).
    pub fn liveliness(&self) -> f32 {
        mood_liveliness(self.energy)
    }

    /// `self.mood` in a `world/state`, while that is fresh. Every reader takes it here.
    pub fn in_world(message: &pai_bus::Message) -> Option<Self> {
        #[derive(Deserialize)]
        struct Seen {
            #[serde(rename = "self")]
            lamp: Option<Lamp>,
        }
        #[derive(Deserialize)]
        struct Lamp {
            mood: Option<Mood>,
        }
        if message.expired || message.header.source != crate::WorldState::SOURCE {
            return None;
        }
        let mood = message.parse::<Seen>().ok()?.lamp?.mood?;
        mood.check().ok()?;
        Some(mood)
    }

    /// `felt`'s path in `expression/state`.
    pub const FELT: &str = "mood.felt";

    /// A message on `topic` as skills may see it: what the lamp feels is taken
    /// out of `expression/state` and `world/state` unless `allowed`, the
    /// face-expressions yes as `consent/state` holds it now
    /// ([`crate::ConsentFollow::allowed`]: no message, one run out, a kept no
    /// or a file the voice can't read is no yes), says so; it is asked only
    /// for a message that carries a feeling. A skill can send what it reads
    /// off the lamp. Any other message is passed as it came.
    pub fn for_skills<'a>(
        topic: &str,
        payload: &'a [u8],
        allowed: impl FnOnce() -> bool,
    ) -> std::borrow::Cow<'a, [u8]> {
        use std::borrow::Cow;
        let field = match topic {
            crate::ExpressionState::TOPIC => Self::FELT,
            WorldView::TOPIC => WorldView::FELT,
            _ => return Cow::Borrowed(payload),
        };
        match crate::without(payload, &[field]) {
            Some(without) if !allowed() => Cow::Owned(without),
            _ => Cow::Borrowed(payload),
        }
    }
}

/// The plain breath's phase at `now_us`, from 0 to 1: the boot clock's
/// seconds within the hour over [`MOOD_BREATH_US`], as the ring and the head
/// have always breathed without a mood.
pub fn plain_breath_phase(now_us: u64) -> f64 {
    let seconds = (now_us % 3_600_000_000) as f64;
    (seconds / MOOD_BREATH_US as f64).fract()
}

/// A part's journal line for what it took from Mood (the first builder on
/// #1722, 20 Oct 03:54, for `trials.sh mood`): said only while it takes a
/// fresh state, so a lamp with Mood off writes nothing new; first on the
/// first, then on a change of [`MOOD_TAKEN_CHANGE`] or more, never more
/// often than [`MOOD_TAKEN_EVERY_US`]. A number only.
pub const MOOD_TAKEN_CHANGE: f32 = 0.05;
pub const MOOD_TAKEN_EVERY_US: u64 = 60_000_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct MoodTaken {
    said: Option<(f32, u64)>,
}

impl MoodTaken {
    /// `value` taken from a fresh state at `now_us`: whether to say it now.
    pub fn due(&mut self, value: f32, now_us: u64) -> bool {
        if let Some((was, at)) = self.said
            && ((value - was).abs() < MOOD_TAKEN_CHANGE
                || now_us.saturating_sub(at) < MOOD_TAKEN_EVERY_US)
        {
            return false;
        }
        self.said = Some((value, now_us));
        true
    }

    /// No fresh state now: the value is forgotten, the time kept. When Mood
    /// comes again its first state is said once the minute since the last
    /// line has passed, even at the same value (Jarvis on #2042: a second
    /// trial at night, Mood asleep at the same pace, wrote nothing).
    pub fn gone(&mut self) {
        if let Some((_, at)) = self.said {
            self.said = Some((f32::NAN, at));
        }
    }
}

#[cfg(test)]
mod taken_tests {
    use super::*;

    /// The first, then only a change of 0.05 or more and a minute on.
    #[test]
    fn what_was_taken_is_said_first_then_on_a_change_at_most_once_a_minute() {
        let mut taken = MoodTaken::default();
        assert!(taken.due(0.81, 0));
        assert!(!taken.due(0.81, MOOD_TAKEN_EVERY_US * 5));
        assert!(!taken.due(0.83, MOOD_TAKEN_EVERY_US * 5));
        assert!(!taken.due(1.10, MOOD_TAKEN_EVERY_US - 1));
        assert!(taken.due(1.10, MOOD_TAKEN_EVERY_US));
        assert!(!taken.due(0.81, MOOD_TAKEN_EVERY_US + 1));
        assert!(taken.due(0.81, MOOD_TAKEN_EVERY_US * 2));
        assert_eq!(MOOD_TAKEN_EVERY_US, 60_000_000, "a minute");
    }

    /// Mood gone and back at the same value: said again once a minute has
    /// passed since the last line, not before; nothing said while gone.
    #[test]
    fn mood_back_at_the_same_value_is_said_after_the_minute() {
        let mut taken = MoodTaken::default();
        taken.gone();
        assert!(taken.due(0.70, 0));
        taken.gone();
        assert!(!taken.due(0.70, 59_000_000));
        assert!(taken.due(0.70, 60_000_000));
    }
}

#[cfg(test)]
mod felt_tests {
    use super::*;
    use serde_json::json;

    fn mood(felt: Option<Felt>) -> Mood {
        Mood {
            energy: 0.4,
            warmth: 0.63,
            breath: MoodBreath {
                phase: 0.25,
                pace: 1.0625,
                at_us: 10_000_000,
            },
            felt,
        }
    }

    /// With a feeling: said as `{kind, until_us}` in snake_case, and read back the same. With
    /// none: no `felt` key.
    #[test]
    fn a_mood_goes_and_comes_back_whole() {
        for (kind, name) in FeltKind::NAMED {
            let sent = mood(Some(Felt::named(kind, 30_000_000)));
            let said = serde_json::to_value(&sent).unwrap();
            assert_eq!(said["felt"]["kind"], name);
            assert_eq!(said["felt"]["until_us"], 30_000_000u64);
            assert_eq!(said["felt"]["strength"], "small");
            assert_eq!(serde_json::from_value::<Mood>(said).unwrap(), sent);
            assert!(sent.check().is_ok());
            assert!(sent.felt_at(29_999_999).is_some());
            assert_eq!(sent.felt_at(30_000_000), None, "it has ended");
        }
        let calm = serde_json::to_value(mood(None)).unwrap();
        assert!(calm.get("felt").is_none(), "{calm}");
        assert_eq!(serde_json::from_value::<Mood>(calm).unwrap(), mood(None));
    }

    #[test]
    fn the_breath_goes_on_from_where_it_was_said() {
        let breath = mood(None).breath;
        assert_eq!(breath.phase_at(10_000_000), 0.25);
        let round = (MOOD_BREATH_US as f64 / 1.0625) as u64;
        assert!((breath.phase_at(10_000_000 + round / 2) - 0.75).abs() < 1e-5);
        assert!((breath.phase_at(10_000_000 + round) - 0.25).abs() < 1e-5);
        assert_eq!(breath.phase_at(0), 0.25, "before it was said");
    }

    /// Steady is left out, so a message from before 0.327 is read as steady.
    #[test]
    fn how_a_feeling_comes_is_said_unless_it_is_steady() {
        for (kind, name) in FeltKind::NAMED {
            let said = serde_json::to_value(kind.dials()).unwrap();
            let comes = match name {
                "curious" | "playful" => Some("around"),
                "amused" => Some("in_bursts"),
                _ => None,
            };
            assert_eq!(said.get("comes").and_then(|comes| comes.as_str()), comes);
            assert_eq!(
                serde_json::from_value::<Dials>(said).unwrap(),
                kind.dials(),
                "{name}"
            );
        }
        let before = r#"{"energy": 0.9, "warmth": 1.0, "direction": 1.0}"#;
        let read: Dials = serde_json::from_str(before).unwrap();
        assert_eq!(read, FeltKind::Happy.dials());
    }

    #[test]
    fn a_mood_out_of_its_bounds_is_refused() {
        let made_of = |energy, warmth, direction| Felt {
            dials: Some(Dials::new(energy, warmth, direction)),
            ..Felt::named(FeltKind::Happy, 30_000_000)
        };
        assert!(mood(Some(made_of(1.0, -1.0, 1.0))).check().is_ok());
        for felt in [
            made_of(1.1, 0.0, 0.0),
            made_of(-0.1, 0.0, 0.0),
            made_of(0.5, 1.1, 0.0),
            made_of(0.5, 0.0, f32::NAN),
            Felt {
                since_us: Some(30_000_000),
                ..made_of(0.5, 0.0, 0.0)
            },
            Felt {
                step: Some("two words".into()),
                ..made_of(0.5, 0.0, 0.0)
            },
        ] {
            assert!(mood(Some(felt.clone())).check().is_err(), "{felt:?}");
        }
        for (energy, phase, pace) in [
            (1.1, 0.0, 1.0),
            (f32::NAN, 0.0, 1.0),
            (0.4, 1.0, 1.0),
            (0.4, 0.0, 0.99),
            (0.4, 0.0, 1.26),
        ] {
            let mut bad = mood(None);
            (bad.energy, bad.breath.phase, bad.breath.pace) = (energy, phase, pace);
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

    /// The moves are livelier exactly where the breath is quicker, and calm is the plain breath.
    #[test]
    fn calm_is_the_plain_pace_and_energy_quickens_breath_and_moves_together() {
        assert_eq!((mood_pace(0.30), mood_liveliness(0.30)), (1.0, 0.0));
        assert_eq!(
            (mood_pace(0.70), mood_liveliness(0.70)),
            (MOOD_PACE_QUICKEST, 0.5)
        );
        assert!((mood_pace(0.50) - 1.125).abs() < 1e-6);
        for energy in 0..=20 {
            let energy = energy as f32 / 20.0;
            assert!((1.0..=MOOD_PACE_QUICKEST).contains(&mood_pace(energy)));
            assert_eq!(mood_pace(energy) > 1.0, mood_liveliness(energy) > 0.0);
        }
    }

    /// What it is made of and how strong it is say as much as its name, so they go with it, on
    /// both topics that carry it; the rest stays, and the yes is asked only for a feeling.
    #[test]
    fn a_skill_sees_what_the_lamp_feels_only_with_the_yes() {
        let felt = json!(mood(Some(Felt::named(FeltKind::Sad, 30_000_000))));
        for (topic, whole) in [
            ("expression/state", json!({"enabled": true, "mood": felt})),
            (
                "world/state",
                json!({"self": {"mood": felt, "health": "ok"}}),
            ),
        ] {
            let whole = serde_json::to_vec(&whole).unwrap();
            let seen = Mood::for_skills(topic, &whole, || false).into_owned();
            let seen = String::from_utf8(seen).unwrap();
            assert!(seen.contains("energy"), "{seen}");
            for word in ["felt", "dials", "strength", "direction", "sad"] {
                assert!(!seen.contains(word), "{word}: {seen}");
            }
            assert_eq!(&*Mood::for_skills(topic, &whole, || true), whole);
            assert_eq!(
                &*Mood::for_skills("room/activity", &whole, || panic!("asked")),
                whole
            );
            let calm = seen.as_bytes();
            assert_eq!(&*Mood::for_skills(topic, calm, || panic!("asked")), calm);
        }
    }

    #[test]
    fn only_a_feelings_own_name_names_it() {
        for (kind, name) in FeltKind::NAMED {
            assert_eq!(FeelAsk::named(name), Some(Some(kind)));
            assert_eq!(FeelAsk::named(&name.to_uppercase()), Some(Some(kind)));
        }
        assert_eq!(FeelAsk::named("Calm"), Some(None));
        for other in ["glad", "not happy", ""] {
            assert_eq!(FeelAsk::named(other), None, "{other:?}");
        }
    }
}
