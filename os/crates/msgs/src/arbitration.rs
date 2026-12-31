//! Who asks the lamp's body or light for something, and for how long (#940,
//! `docs/skills.md`). Every request to a part that owns an actuator carries
//! its source, a priority and a lease that lapses unless it is asked again.
//! A request gives way to any of higher priority: a person (their voice,
//! their hand), then safety, the conversation, skills, and idle life last.
//! Lasting settings, such as the person's own light on `light/command`,
//! carry no lease and are what is shown once every request has lapsed.
use crate::{Invalid, Light};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The order requests give way in, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Idle,
    Skill,
    Conversation,
    Safety,
    Person,
}

/// Who asks, how much it matters, and until when, on the asker's clock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// A part's name, or a skill's as `skill:<name>`.
    pub source: String,
    pub priority: Priority,
    /// The monotonic clock `until_us` is on: the host's boot, as parts on
    /// one lamp share it.
    pub clock_id: String,
    /// The request holds until this, unless asked again before.
    pub until_us: u64,
}

impl Claim {
    /// The longest a single request may hold: a skill renews what it keeps.
    pub const MOST_US: u64 = 30_000_000;
    /// The longest a source's name may be.
    pub const SOURCE_MOST: usize = 64;
    /// How much older than the request a reader's `now` may be: a ring reads
    /// its clock, then what has arrived, so a request for the whole
    /// [`Claim::MOST_US`] sent between the two ends further ahead than that.
    pub const READ_EARLY_US: u64 = 500_000;

    /// Shape only; whether it still holds is [`Claim::holds_at`].
    pub fn check(&self) -> Result<(), Invalid> {
        let named = |text: &str| {
            !text.is_empty()
                && text.len() <= Self::SOURCE_MOST
                && !text.chars().any(char::is_control)
        };
        if !named(&self.source) || !named(&self.clock_id) {
            return Err(Invalid(
                "a claim names its source and clock, each 1 to 64 printable characters".into(),
            ));
        }
        Ok(())
    }

    /// Whether it holds at `now_us` on `clock_id`, and has not asked for
    /// longer than [`Claim::MOST_US`] (and [`Claim::READ_EARLY_US`]) from now:
    /// a request from another boot, lapsed, or out of reach does not hold.
    pub fn holds_at(&self, clock_id: &str, now_us: u64) -> bool {
        self.clock_id == clock_id
            && now_us < self.until_us
            && self.until_us - now_us <= Self::MOST_US + Self::READ_EARLY_US
    }
}

/// A light asked for that lapses (`light/request`): a skill's glow, or
/// anything else that must not leave the person's own light changed. The
/// ring shows the highest-priority request that holds, the newest claim of
/// equal priority (a renewal keeps its place), and the person's lasting
/// light once none does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightRequest {
    pub claim: Claim,
    pub light: Light,
    /// How the light moves while it is shown, if it does (#940 item 3): a
    /// ring without patterns shows the light steady.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<LightPattern>,
    /// How long the ring takes to come into this light from what it shows,
    /// in ms, if slowly (#1677): a light going out when nobody is there
    /// fades like something falling asleep, never snapping off. Within
    /// [`LightRequest::FADE_MS`]; none, the ring's own quick ease. A ring
    /// without fades eases as quickly as ever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_ms: Option<u32>,
    /// Each of the ring's [`LightRequest::PIXELS`] pixels, red, green and
    /// blue from 0 to 255, if the asker draws them itself: a paired
    /// computer's `light` with `rgb` or `pixels` (docs/control.md). The ring
    /// draws them at rest, under its own channel ceiling, in place of
    /// `light`'s colour, and without a pattern. `light` still names the
    /// nearest colour and level, which a ring without pixels shows instead
    /// and `light/drawn` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<Vec<[u8; 3]>>,
    /// A light over time, if the asker draws one: `pai-light` plays it, and the
    /// ring is given `pixels` alone. Never with `pixels` or a pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<DrawnLight>,
    /// This ask's own id (Brain v3's contract 0.23): the ring then ends it
    /// with exactly one end on `act/progress` whose `ask` is this. Without one it
    /// is told as before, on `light/reached` and `light/outranked`. A
    /// renewal keeps the id of the ask it renews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// What it was asked for (a line's or an impulse's id), carried to the
    /// outcome. Only with an `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// Why a light goes before its time, on a request that gives it back (contract 0.477): the end of the ask that had it
    /// then says so. Without it that ask was done, as one whose time is up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<LightGone>,
}

/// What ended a light before its time ([`LightRequest::gone`]), in the words of an act's end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightGone {
    /// `stop`, or another why of an end.
    pub why: String,
    /// Who ended it, and which ask of theirs, where that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
}

/// A light over time, sent whole as a drawn move is, so that a script needn't send each picture in
/// time: the ring at each step, blended from one to the next. The last stays while the claim holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawnLight {
    /// Between two frames.
    pub step_ms: u16,
    /// Each one colour for the whole ring, or one for each of its pixels.
    pub frames: Vec<Vec<[u8; 3]>>,
}

impl DrawnLight {
    /// As a drawn move's.
    pub const LEAST_STEP_MS: u16 = 40;
    /// Ten seconds of 100 ms steps, and the first frame. With every pixel drawn this many still go
    /// in one message of the bus.
    pub const MOST_FRAMES: usize = 101;
    /// As long as a claim may hold.
    pub const MOST_MS: u64 = Claim::MOST_US / 1_000;

    pub fn check(&self) -> Result<(), Invalid> {
        if !(2..=Self::MOST_FRAMES).contains(&self.frames.len()) {
            return Err(Invalid(format!(
                "a drawn light has {} frames, not 2 to {}",
                self.frames.len(),
                Self::MOST_FRAMES
            )));
        }
        if self.step_ms < Self::LEAST_STEP_MS || self.lasts_ms() > Self::MOST_MS {
            return Err(Invalid(format!(
                "a drawn light has steps of {} ms or more, and lasts {} ms at most",
                Self::LEAST_STEP_MS,
                Self::MOST_MS
            )));
        }
        let whole = |frame: &Vec<_>| [1, LightRequest::PIXELS].contains(&frame.len());
        if !self.frames.iter().all(whole) {
            return Err(Invalid(format!(
                "a frame of a drawn light has 1 pixel or {}",
                LightRequest::PIXELS
            )));
        }
        Ok(())
    }

    /// From its first frame to its last.
    pub fn lasts_ms(&self) -> u64 {
        u64::from(self.step_ms) * self.frames.len().saturating_sub(1) as u64
    }

    /// The ring `at_ms` after its first frame.
    pub fn at(&self, at_ms: u64) -> Vec<[u8; 3]> {
        let step = u64::from(self.step_ms).max(1);
        let n = usize::try_from(at_ms / step).unwrap_or(usize::MAX);
        let last = self.frames.len().saturating_sub(1);
        let frame = |n: usize| self.frames.get(n.min(last)).map_or(&[][..], Vec::as_slice);
        let pixel = |frame: &[[u8; 3]], at: usize| {
            let own = frame.get(at).or(frame.first());
            own.copied().unwrap_or_default()
        };
        let (from, to, past) = (frame(n), frame(n.saturating_add(1)), at_ms % step);
        let blend = |a: u8, b: u8| {
            ((u64::from(a) * (step - past) + u64::from(b) * past + step / 2) / step) as u8
        };
        (0..LightRequest::PIXELS)
            .map(|at| {
                let (a, b) = (pixel(from, at), pixel(to, at));
                std::array::from_fn(|c| blend(a[c], b[c]))
            })
            .collect()
    }
}

/// The ways a skill's light may move (#940 item 3), V1's effects judged by
/// CLAUDE.md's rule 8: a lamp breathes, flickers like a candle, or sends one
/// soft pulse around for "something came". It never blinks, flashes or
/// cycles colours on its own: those read as a machine. The one exception is
/// a light show a person asked for (#1679): its colours change, each held
/// 2 s or more, under a minute in all, and it stops once someone speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternKind {
    /// The whole ring eases between `low` and the light's level on a sine.
    Breathe,
    /// Each pixel wanders gently a little under the level, at most a fifth
    /// as V1's candle did, its neighbours close; the colour never shifts.
    /// Only at level 3 and up, where the ring keeps a colour's channels.
    Candle,
    /// At the light's level, one soft brighter arc goes slowly once around
    /// the ring when the light is first drawn, then the steady light. Only
    /// at level 2 and up, where the arc can be seen.
    Pulse,
    /// A point of the light's colour goes round and round with a tail fading
    /// behind it, for as long as the light is asked: the lamp thinks
    /// (contract 0.264). No skill is offered it, so it says that and nothing else.
    Circle,
}

/// A light's movement: its kind, its time (a breath's, a candle's wander,
/// the pulse's way around), and for a breath the level it goes down to,
/// under the light's own, which is the top. A candle and a pulse do not
/// use `low`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightPattern {
    pub kind: PatternKind,
    pub period_ms: u32,
    pub low: u8,
    /// A breath that beats as often as this, for the act the head makes meanwhile (`act/now`'s `beat`): in place of its own
    /// beats, and all the while.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat_ms: Option<u32>,
    /// A moment when the head is high in that beat, on the lamp's one clock: there the light is at its brightest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_us: Option<u64>,
}

impl LightPattern {
    /// A breath under 5 s reads as anxious on a desk: allowed from 4 s, and
    /// 6 s when a skill names none (the first builder on #940).
    pub const BREATHE_MS: std::ops::RangeInclusive<u32> = 4_000..=12_000;
    pub const BREATHE_DEFAULT_MS: u32 = 6_000;
    /// How often a breath may beat with an act: at most twice a second, so always under the three flashes that trouble some
    /// people's eyes.
    pub const BEAT_MS: std::ops::RangeInclusive<u32> = 500..=4_000;
    /// A candle's wander: 1 s at the quickest (the reviewer on #1494: at
    /// 0.5 s the swing came twice a second).
    pub const CANDLE_MS: std::ops::RangeInclusive<u32> = 1_000..=4_000;
    pub const CANDLE_DEFAULT_MS: u32 = 1_500;
    /// A pulse's way around: 3 s at the quickest, as designed on #940, far
    /// slower than the thinking face's point (1.15 s a turn).
    pub const PULSE_MS: std::ops::RangeInclusive<u32> = 3_000..=6_000;
    pub const PULSE_DEFAULT_MS: u32 = 4_000;
    /// The thinking point's way around, the pace it has always had.
    pub const CIRCLE_MS: std::ops::RangeInclusive<u32> = 1_000..=2_000;
    pub const CIRCLE_DEFAULT_MS: u32 = 1_150;
    /// The lowest level a candle may flicker at: under it, a fifth of a
    /// level is less than a step of the ring's channels at the product's
    /// ceiling, and a pixel's colour changes as it rounds.
    pub const CANDLE_LEAST_LEVEL: u8 = 3;
    /// The lowest level a pulse is asked at: at level 1 its arc is under a
    /// step at the product's ceiling, and nobody would see it (the reviewer
    /// on #1494).
    pub const PULSE_LEAST_LEVEL: u8 = 2;
    /// One pulse a minute from the same asker at most: "something came"
    /// twice in a row is a nag, not a creature (the first builder on #940).
    pub const PULSE_GAP_US: u64 = 60_000_000;

    /// Since when one that beats with an act goes, taken at `now_us`: its last low moment, half a beat from the head's high one.
    /// None for one that goes by itself.
    pub fn in_the_beat_since(&self, now_us: u64) -> Option<u64> {
        let every_us = u64::from(self.beat_ms?).max(1) * 1_000;
        let low_us = self
            .high_us
            .map_or(now_us, |high_us| high_us % every_us + every_us / 2);
        let into_us = (now_us % every_us + every_us - low_us % every_us) % every_us;
        Some(now_us.saturating_sub(into_us))
    }

    /// Its time when a skill names none.
    pub fn default_ms(kind: PatternKind) -> u32 {
        match kind {
            PatternKind::Breathe => Self::BREATHE_DEFAULT_MS,
            PatternKind::Candle => Self::CANDLE_DEFAULT_MS,
            PatternKind::Pulse => Self::PULSE_DEFAULT_MS,
            PatternKind::Circle => Self::CIRCLE_DEFAULT_MS,
        }
    }

    /// A pattern for a light at `level`: its time in its kind's bounds; a
    /// breath's `low` from 1 to under the level; a candle at level 3 or up.
    pub fn check(&self, level: u8) -> Result<(), Invalid> {
        let bounds = match self.kind {
            PatternKind::Breathe => Self::BREATHE_MS,
            PatternKind::Candle => Self::CANDLE_MS,
            PatternKind::Pulse => Self::PULSE_MS,
            PatternKind::Circle => Self::CIRCLE_MS,
        };
        if (self.beat_ms)
            .is_some_and(|beat| self.kind != PatternKind::Breathe || !Self::BEAT_MS.contains(&beat))
        {
            return Err(Invalid(format!(
                "a breath alone beats, every {} to {} ms",
                Self::BEAT_MS.start(),
                Self::BEAT_MS.end()
            )));
        }
        if self.high_us.is_some() && self.beat_ms.is_none() {
            return Err(Invalid("a high moment is that of a beat".into()));
        }
        if !bounds.contains(&self.period_ms) {
            return Err(Invalid(format!(
                "a {:?} pattern takes {} to {} ms",
                self.kind,
                bounds.start(),
                bounds.end()
            )));
        }
        match self.kind {
            PatternKind::Breathe if self.low < 1 || self.low >= level => Err(Invalid(
                "a breath's low is from 1 to under the light's level".into(),
            )),
            PatternKind::Candle if level < Self::CANDLE_LEAST_LEVEL => Err(Invalid(format!(
                "a candle flickers at level {} and up",
                Self::CANDLE_LEAST_LEVEL
            ))),
            PatternKind::Pulse if level < Self::PULSE_LEAST_LEVEL => Err(Invalid(format!(
                "a pulse is seen at level {} and up",
                Self::PULSE_LEAST_LEVEL
            ))),
            _ if !(1..=5).contains(&self.low) => {
                Err(Invalid("a pattern's low is a level, 1 to 5".into()))
            }
            _ => Ok(()),
        }
    }
}

impl Light {
    /// Answer in the colour that stands. At the ceiling it dips instead
    /// of lifting. On an unlit lamp the sign alone comes on in amber.
    pub fn answering_call(&self, thinking: bool) -> Self {
        let mut sign = if self.on {
            self.clone()
        } else {
            Self {
                on: true,
                colour: "warm".into(),
                level: 1,
            }
        };
        if thinking {
            // At ceiling 24 the moving point at level 1 rounds to the
            // same single step as the tail. Only the point needs level 2.
            sign.level = sign.level.max(2);
        } else if self.on {
            sign.level = if self.level == Self::BRIGHTEST {
                Self::BRIGHTEST - 2
            } else {
                self.level + 1
            };
        }
        sign
    }
}

impl LightRequest {
    /// The lift and the travelling point passed on by pai-act for a call.
    pub const CALLED: &str = "expression-called";
    /// The source of the light that shows what the lamp feels, as `pai-act` passes it on. It says that it is one, and
    /// never which.
    pub const FEELING: &str = "expression-feeling";
    /// The source of the sign that the lamp hears somebody ([`crate::ActRequest::HEARS`]). It has no light of its own: the
    /// ring moves the foot of the light that stands ([`LightShow::hears`]).
    pub const HEARS: &str = "expression-hears";
    /// The lamp's lights by whose they are: the ring keeps one for each name, and the rank decides between names. So
    /// what one of them asks never takes the place of another's: the lower waits under the higher, and is told.
    ///
    /// A light for a while that a person asked for ("blue for ten minutes"): the talk's to hand on.
    pub const THEIRS: &str = "light-theirs";
    /// A light for a while that the lamp thought of by itself.
    pub const OWN: &str = "light";
    /// A light marked in the lamp's words.
    pub const SAID: &str = "pai-act-said";
    /// The three: no program's.
    pub const NAMES: [&str; 3] = [Self::THEIRS, Self::OWN, Self::SAID];
    pub const TYPE: &str = "pai_msgs/LightRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/request";
    /// A fade from a second, longer than any ease of the face, to a minute:
    /// longer is not seen as a fade, only as a light that is not answering.
    pub const FADE_MS: std::ops::RangeInclusive<u32> = 1_000..=60_000;
    /// The ring's pixels, as `pixels` gives them.
    pub const PIXELS: usize = 32;

    /// Each request is a message of its own: several askers share the topic.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        self.claim.check()?;
        self.light.check()?;
        if let Some(fade) = self.fade_ms
            && !Self::FADE_MS.contains(&fade)
        {
            return Err(Invalid(format!(
                "a fade of {fade} ms: from {} to {} ms",
                Self::FADE_MS.start(),
                Self::FADE_MS.end()
            )));
        }
        if let Some(pixels) = &self.pixels {
            if pixels.len() != Self::PIXELS {
                return Err(Invalid(format!(
                    "{} pixels: the ring has {}",
                    pixels.len(),
                    Self::PIXELS
                )));
            }
            if self.pattern.is_some() {
                return Err(Invalid("pixels are drawn as given, with no pattern".into()));
            }
        }
        if let Some(drawn) = &self.drawn {
            drawn.check()?;
            if self.pixels.is_some() || self.pattern.is_some() || !self.light.on {
                return Err(Invalid(
                    "a drawn light is lit, with no pixels or pattern beside it".into(),
                ));
            }
        }
        for (id, what) in [(&self.id, "id"), (&self.cause, "cause")] {
            if id.as_deref().is_some_and(|id| !crate::is_id(id)) {
                return Err(Invalid(format!(
                    "a light's {what} is 1 to 64 letters, digits or -_.:@"
                )));
            }
        }
        if let Some(gone) = &self.gone {
            let codes = [Some(&gone.why), gone.by.as_ref()];
            if codes
                .into_iter()
                .flatten()
                .any(|code| !crate::is_code(code))
                || gone.by_ask.as_deref().is_some_and(|id| !crate::is_id(id))
            {
                return Err(Invalid("what ended a light is told in codes".into()));
            }
        }
        if self.cause.is_some() && self.id.is_none() {
            return Err(Invalid("a light's cause goes with its id".into()));
        }
        match &self.pattern {
            Some(_) if !self.light.on => Err(Invalid("a light that is off has no pattern".into())),
            Some(pattern) => pattern.check(self.light.level),
            None => Ok(()),
        }
    }
}

/// What the ring of light shows at rest (`light/show`), as `pai-light` settled
/// it from `light/command` and every `light/request`: the person's own light,
/// and the one light asked for that is shown over it, while its claim holds.
/// Its reader draws it and settles nothing itself. A `light/show` past its
/// lifetime says nothing: a request in it is shown no longer, whatever its
/// claim has left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightShow {
    /// The person's own light, as last asked for on `light/command`. Absent
    /// while nobody has asked since the lamp started: the reader goes on with
    /// the one it kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Light>,
    /// When they asked for it, as the bus stamped that `light/command` (wall
    /// clock): another time is the person asking again. Always with a
    /// `person`, never without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_at_ms: Option<u64>,
    /// The request shown over the person's light while its `claim` holds.
    /// For a call it carries the sign in the colour that stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<LightRequest>,
    /// When `request` was last taken, on its claim's clock: another time is
    /// a renewal. Always with a `request`, never without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_at_us: Option<u64>,
    /// The light as the lamp chose it by itself, while `request` has what it feels breathing in it (contract 0.459):
    /// it is then drawn in the feeling's shape, as the feeling's own light is ([`LightRequest::FEELING`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Light>,
    /// When somebody last asked for the most light there is (wall clock). A limit on the light that began
    /// before it lets it go (contract 0.510).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more_at_ms: Option<u64>,
    /// While this claim holds the lamp hears somebody and doesn't know yet whom the line is for: the foot of the light
    /// that stands goes softly with their voice. Never beside the sign that it listens or thinks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hears: Option<Claim>,
    /// While `request` is a sign ([`crate::LightOwner::is_a_sign`]), the request it is shown over: the
    /// light anybody means by the lamp's, also one asked for while the sign was up (#13320). Of a drawing,
    /// only its light. Absent with nothing under it but the person's, and from an older `pai-light`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<LightRequest>,
}

impl LightShow {
    pub const TYPE: &str = "pai_msgs/LightShow";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/show";
    /// Said again this often when nothing changes.
    pub const EVERY_MS: u64 = 1_000;
    /// What one says holds this long after it was said.
    pub const LASTS_MS: u64 = 3_000;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.person.is_some() != self.person_at_ms.is_some() {
            return Err(Invalid(
                "the person's light goes with when they asked for it".into(),
            ));
        }
        if self.request.is_some() != self.taken_at_us.is_some() {
            return Err(Invalid(
                "a request shown goes with when it was taken".into(),
            ));
        }
        if self.chosen.is_some() && self.request.is_none() {
            return Err(Invalid("a light chosen goes with the request shown".into()));
        }
        if self.under.is_some() && self.request.is_none() {
            return Err(Invalid("a light under a sign goes with the sign".into()));
        }
        self.person.as_ref().map_or(Ok(()), Light::check)?;
        self.chosen.as_ref().map_or(Ok(()), Light::check)?;
        self.hears.as_ref().map_or(Ok(()), Claim::check)?;
        self.under.as_ref().map_or(Ok(()), LightRequest::check)?;
        self.request.as_ref().map_or(Ok(()), LightRequest::check)
    }
}

/// A light asked for on `light/request` that the ring has shown at rest long
/// enough to have eased in (`light/reached`): said then, and again after
/// each renewal while it is shown, so its asker can wait for it (a skill's
/// look over a page it lit, #1146). Nothing is said inside a turn, whose
/// face has colours of its own, nor for a light the ring never showed that
/// long: the privacy switch closed, the person's light over it, or a request
/// that lapsed first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightReached {
    /// The request's `claim.source`.
    pub source: String,
    pub light: Light,
}

impl LightReached {
    pub const TYPE: &str = "pai_msgs/LightReached";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/reached";

    /// Each is a message of its own: one asker's must not hide another's.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

/// What the ring shows over the light, why and since when (`light/sign`): said by the program that draws, after the ring took
/// the frame, as it changes and once a second. With nothing in it the ring shows the light itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightSign {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<SignWhat>,
    /// When the ring took its first frame, on the lamp's monotonic clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks: Option<SignLooks>,
    /// The ask it came of, where it came of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
}

/// Why a sign shows, by whoever chose to show it. The colour says it to nobody: one colour has several reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignWhat {
    /// It hears somebody, and doesn't know yet whom the line is for ([`crate::ActRequest::HEARS`]).
    Hears,
    /// Somebody called the lamp ([`crate::ActRequest::CALLED`]), and so on for each `cause` of a sign's request.
    Called,
    Touched,
    Notice,
    Startled,
    Thinks,
    /// Work waits for a person's answer.
    WaitsForThem,
    Speaks,
    /// A line is being said and there is no internet.
    Offline,
    Slide,
    Muted,
    Asleep,
    Updating,
    Updated,
    UpdateFailed,
    /// A hand on the head.
    Hand,
    /// A button is held, and this is what letting go does.
    WillSleep,
    WillTurnOff,
    WillOpenSetup,
    WillReset,
    /// It gets ready to be unplugged.
    Folds,
}

impl SignWhat {
    /// The sign a light is for that was asked for with `cause`, if it is one.
    pub fn asked(cause: &str) -> Option<Self> {
        Some(match cause {
            crate::ActRequest::HEARS => Self::Hears,
            crate::ActRequest::CALLED => Self::Called,
            crate::ActRequest::TOUCHED => Self::Touched,
            crate::ActRequest::NOTICED => Self::Notice,
            crate::ActRequest::STARTLED => Self::Startled,
            crate::ActRequest::THINKS => Self::Thinks,
            "waits_for_them" => Self::WaitsForThem,
            _ => return None,
        })
    }
}

/// How a sign was drawn, for somebody who asks after "that red light".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignLooks {
    /// One of [`Light::COLOURS`]. Absent: the colour of the light under it, or one with no such name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    pub moves: SignMoves,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignMoves {
    Still,
    /// The light under it, brighter or darker for a while.
    Brighter,
    Darker,
    Breathes,
    Round,
    Blinks,
    WithVoice,
    Dark,
}

impl LightSign {
    pub const TYPE: &str = "pai_msgs/LightSign";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/sign";

    /// A sign means nothing three seconds after it was said, as the ring's light does.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Duration::from_millis(LightShow::EVERY_MS))
            .lasting(Duration::from_millis(LightShow::LASTS_MS))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let there = self.what.is_some();
        if self.since_us.is_some() != there || self.looks.is_some() != there {
            return Err(Invalid(
                "a sign has its time and its looks, and no sign has neither".into(),
            ));
        }
        if (self.of.as_deref()).is_some_and(|of| !there || !crate::is_id(of)) {
            return Err(Invalid(
                "a sign's ask is 1 to 64 letters, digits or -_.:@".into(),
            ));
        }
        let colour = self
            .looks
            .as_ref()
            .and_then(|looks| looks.colour.as_deref());
        if colour.is_some_and(|colour| !Light::COLOURS.contains(&colour)) {
            return Err(Invalid("a sign's colour is one of the light's".into()));
        }
        Ok(())
    }
}

/// A light asked for on `light/request` that the ring holds but does not
/// show, because another request or the person's own light is over it
/// (`light/outranked`): said when the ring takes it so, when a request
/// shown loses its place, when what is over it changes, and again after
/// each renewal while it stays hidden, so its asker is told it lost (#940).
/// It keeps its claim, and is shown by itself once what is over it lapses
/// or is given back. Nothing is said for what hides every request alike
/// (the privacy switch, a turn's face, a self-test): that is not a loss.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightOutranked {
    /// The hidden request's `claim.source`.
    pub source: String,
    /// The `claim.source` of the request shown over it, or
    /// [`LightOutranked::PERSON`] for the person's own light.
    pub by: String,
}

impl LightOutranked {
    pub const TYPE: &str = "pai_msgs/LightOutranked";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/outranked";
    /// `by` for the person's own light (`light/command`), over every
    /// request below a person's that began before they asked.
    pub const PERSON: &str = "person";

    /// Each is a message of its own: one asker's must not hide another's.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

/// The requests to actuators beside the first topics (#940).
pub fn arbitration_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (LightRequest::TOPIC, LightRequest::declaration()),
        (LightShow::TOPIC, LightShow::declaration()),
        (LightReached::TOPIC, LightReached::declaration()),
        (LightSign::TOPIC, LightSign::declaration()),
        (LightOutranked::TOPIC, LightOutranked::declaration()),
        (RingMark::TOPIC, RingMark::declaration()),
        (RingMarkDrawn::TOPIC, RingMarkDrawn::declaration()),
    ]
}

/// What a computer is taking through the lamp, for [`RingMark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    Camera,
    Microphone,
    /// A computer's sound is playing through the lamp's speaker
    /// (`speaker.stream`): not the lamp's own voice.
    Speaker,
}

/// The ring's mark while a computer sees or hears through the lamp
/// (`light/mark`, pai-control's camera and microphone, docs/control.md
/// "The camera"): one small steady dot over whatever the ring shows, a
/// turn's face included, so a person can always tell. The asker renews it
/// while a stream runs; it lapses at its claim's `until_us`, at most
/// [`RingMark::MOST_US`] ahead, so a stalled asker can't leave it lit. A
/// snapshot asks for a `blink`: the dot for a moment, once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingMark {
    pub claim: Claim,
    pub kind: MarkKind,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blink: bool,
}

impl RingMark {
    pub const TYPE: &str = "pai_msgs/RingMark";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/mark";
    /// The furthest ahead a mark may be asked to hold.
    pub const MOST_US: u64 = 3_000_000;

    /// Each is a message of its own: one asker's must not hide another's.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// Shape only: the claim's, and no further ahead than [`Self::MOST_US`]
    /// at `now_us`.
    pub fn check(&self, now_us: u64) -> Result<(), Invalid> {
        self.claim.check()?;
        if self.claim.until_us > now_us.saturating_add(Self::MOST_US) {
            return Err(Invalid("a mark holds 3 s ahead at most".to_owned()));
        }
        Ok(())
    }
}

/// The ring drew a computer's mark (`light/mark_drawn`): said by the ring
/// for each asker whose mark ([`RingMark`]) was in a frame it showed, at
/// most every [`RingMarkDrawn::EVERY_US`] each. `pai-seen` passes a frame only
/// within a second of one for its mark, so a mark asked but not drawn (the
/// ring's authority lapsed, its ceiling at 0, the shutdown's warning, its
/// marks never started) stops its frames (Thirteen's P2 on #4521).
/// `pai-control` does not wait for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingMarkDrawn {
    /// The asker, as its mark's claim named it (`control:<client>`).
    pub source: String,
    /// The boot's monotonic clock `at_us` is on.
    pub clock_id: String,
    pub at_us: u64,
}

impl RingMarkDrawn {
    pub const TYPE: &str = "pai_msgs/RingMarkDrawn";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "light/mark_drawn";
    /// The ring's name as its publisher: pai-control hears no other's. A
    /// bus source is the publisher's own word, not the kernel's, so this
    /// keeps out a stray or mistaken publisher, not one that lies.
    pub const SOURCE: &str = "voice_ring_mark";
    /// One asker's said at most this often.
    pub const EVERY_US: u64 = 250_000;

    /// Each is a message of its own: one asker's must not hide another's.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Colours blend from frame to frame, a frame of one colour is the whole ring, and the largest
    /// one goes in a message of the bus.
    #[test]
    fn a_drawn_light_blends_its_frames_and_fits_a_message() {
        let whole = vec![[255; 3]; LightRequest::PIXELS];
        let two = DrawnLight {
            step_ms: 100,
            frames: vec![vec![[0, 10, 255]], whole.clone()],
        };
        two.check().unwrap();
        assert_eq!(two.at(0)[31], [0, 10, 255]);
        assert_eq!(two.at(50)[0], [128, 133, 255]);
        assert_eq!(
            (two.at(100), two.at(u64::MAX)),
            (whole.clone(), whole.clone())
        );
        let of = |step_ms, frames| DrawnLight { step_ms, frames };
        let most = of(100, vec![whole.clone(); DrawnLight::MOST_FRAMES]);
        most.check().unwrap();
        let bytes = serde_json::to_vec(&most).unwrap().len();
        assert!(bytes < 50_000, "{bytes}: room for the ask round it");
        for wrong in [
            of(100, vec![whole.clone()]),
            of(39, vec![whole.clone(); 2]),
            of(301, most.frames.clone()),
            of(100, vec![vec![[1; 3]; 2]; 2]),
        ] {
            wrong.check().unwrap_err();
        }
    }

    fn claim(priority: Priority, until_us: u64) -> Claim {
        Claim {
            source: "skill:welcome-back".into(),
            priority,
            clock_id: "boot-one".into(),
            until_us,
        }
    }

    #[test]
    fn a_person_comes_before_safety_the_conversation_skills_and_idle_life() {
        use Priority::*;
        let mut order = [Skill, Person, Idle, Safety, Conversation];
        order.sort();
        assert_eq!(order, [Idle, Skill, Conversation, Safety, Person]);
        assert_eq!(
            serde_json::to_string(&Conversation).unwrap(),
            "\"conversation\""
        );
    }

    #[test]
    fn a_claim_holds_on_its_own_clock_until_its_time_and_never_too_far_ahead() {
        let held = claim(Priority::Skill, 10_000_000);
        assert!(held.check().is_ok());
        assert!(held.holds_at("boot-one", 9_999_999));
        assert!(!held.holds_at("boot-one", 10_000_000));
        assert!(!held.holds_at("boot-two", 5_000_000));
        // The whole 30 s, read with a clock taken just before it was sent: held.
        assert!(claim(Priority::Skill, 40_000_000).holds_at("boot-one", 9_998_000));
        // Further ahead than that: out of reach, not held.
        let far = claim(Priority::Skill, 40_500_001);
        assert!(!far.holds_at("boot-one", 10_000_000));
        assert!(far.holds_at("boot-one", 10_000_001));
        for wrong in ["", "x\u{7}", &"y".repeat(65)] {
            let mut bad = claim(Priority::Idle, 1);
            bad.source = wrong.into();
            assert!(bad.check().is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_light_request_is_a_claim_and_a_light_there_is() {
        let request = LightRequest {
            claim: claim(Priority::Skill, 10_000_000),
            light: Light::new(true, "warm", 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        };
        let text = serde_json::to_string(&request).unwrap();
        assert_eq!(
            text,
            "{\"claim\":{\"source\":\"skill:welcome-back\",\"priority\":\"skill\",\
             \"clock_id\":\"boot-one\",\"until_us\":10000000},\
             \"light\":{\"on\":true,\"colour\":\"warm\",\"level\":3}}"
        );
        assert_eq!(
            serde_json::from_str::<LightRequest>(&text).unwrap(),
            request
        );
        assert!(request.check().is_ok());
        let mut dark = request.clone();
        dark.light.level = 9;
        assert!(dark.check().is_err());
        let declared = crate::declaration_of(LightRequest::TOPIC).unwrap();
        assert_eq!(
            (declared.type_name.as_str(), declared.kind),
            (LightRequest::TYPE, Kind::Event)
        );
    }

    /// #940 item 3: a pattern rides on the request, inside its kind's
    /// bounds and under the light's level; without one the message is as
    /// before.
    #[test]
    fn a_light_request_may_carry_a_pattern_within_its_bounds() {
        let breath = LightPattern {
            kind: PatternKind::Breathe,
            period_ms: LightPattern::BREATHE_DEFAULT_MS,
            low: 1,
            beat_ms: None,
            high_us: None,
        };
        let request = LightRequest {
            claim: claim(Priority::Skill, 10_000_000),
            light: Light::new(true, "warm", 3).unwrap(),
            pattern: Some(breath),
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        };
        let text = serde_json::to_string(&request).unwrap();
        assert!(
            text.ends_with(",\"pattern\":{\"kind\":\"breathe\",\"period_ms\":6000,\"low\":1}}"),
            "{text}"
        );
        assert_eq!(
            serde_json::from_str::<LightRequest>(&text).unwrap(),
            request
        );
        assert!(request.check().is_ok());
        let wrong = |pattern: LightPattern, on: bool| {
            let mut request = request.clone();
            request.pattern = Some(pattern);
            request.light.on = on;
            request.check().is_err()
        };
        for (kind, ms) in [
            (PatternKind::Breathe, 3_999),
            (PatternKind::Breathe, 12_001),
            (PatternKind::Candle, 999),
            (PatternKind::Pulse, 2_999),
            (PatternKind::Pulse, 6_001),
            (PatternKind::Circle, 999),
            (PatternKind::Circle, 2_001),
        ] {
            let pattern = LightPattern {
                kind,
                period_ms: ms,
                low: 1,
                beat_ms: None,
                high_us: None,
            };
            assert!(wrong(pattern, true), "{kind:?} {ms}");
        }
        assert!(wrong(LightPattern { low: 0, ..breath }, true));
        assert!(
            wrong(LightPattern { low: 3, ..breath }, true),
            "low under the level"
        );
        assert!(wrong(breath, false), "a light off has no pattern");
        for kind in [
            PatternKind::Breathe,
            PatternKind::Candle,
            PatternKind::Pulse,
        ] {
            let pattern = LightPattern {
                kind,
                period_ms: LightPattern::default_ms(kind),
                low: 2,
                beat_ms: None,
                high_us: None,
            };
            assert!(pattern.check(3).is_ok(), "{kind:?}'s default");
        }
        // A candle only from level 3; a pulse at any level, its low unused.
        let candle = LightPattern {
            kind: PatternKind::Candle,
            period_ms: LightPattern::CANDLE_DEFAULT_MS,
            low: 1,
            beat_ms: None,
            high_us: None,
        };
        assert!(candle.check(2).is_err());
        assert!(candle.check(3).is_ok());
        let pulse = LightPattern {
            kind: PatternKind::Pulse,
            period_ms: LightPattern::PULSE_DEFAULT_MS,
            low: 1,
            beat_ms: None,
            high_us: None,
        };
        assert!(pulse.check(1).is_err(), "unseen at level 1");
        assert!(pulse.check(2).is_ok());
    }

    /// Contract 0.23: an ask with an id ends with one outcome, and its cause
    /// goes with it; without them the message is written as before.
    #[test]
    fn a_light_request_may_carry_its_id_and_cause() {
        let plain = LightRequest {
            claim: claim(Priority::Skill, 10_000_000),
            light: Light::new(true, "warm", 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        };
        assert!(!serde_json::to_string(&plain).unwrap().contains("cause"));
        let asked = LightRequest {
            id: Some("light-7f:12".into()),
            cause: Some("line-88".into()),
            ..plain.clone()
        };
        let text = serde_json::to_string(&asked).unwrap();
        assert!(
            text.ends_with(",\"id\":\"light-7f:12\",\"cause\":\"line-88\"}"),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<LightRequest>(&text).unwrap(), asked);
        assert!(asked.check().is_ok());
        let only = |id: Option<&str>, cause: Option<&str>| LightRequest {
            id: id.map(Into::into),
            cause: cause.map(Into::into),
            ..plain.clone()
        };
        assert!(only(Some("light-7f:12"), None).check().is_ok());
        assert!(only(None, Some("line-88")).check().is_err());
        // Never a person's words: an id has no space.
        assert!(only(Some("turn it blue"), None).check().is_err());
        assert!(only(Some("light-7f:12"), Some("")).check().is_err());
    }

    /// #1677: a light going out asks the ring to fade into it, from a
    /// second to a minute; a request without one is written as before.
    #[test]
    fn a_light_request_may_ask_to_fade_in_from_a_second_to_a_minute() {
        let out = LightRequest {
            claim: claim(Priority::Skill, 10_000_000),
            light: Light::new(false, "warm", 3).unwrap(),
            pattern: None,
            fade_ms: Some(30_000),
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        };
        let text = serde_json::to_string(&out).unwrap();
        assert!(text.ends_with(",\"fade_ms\":30000}"), "{text}");
        assert_eq!(serde_json::from_str::<LightRequest>(&text).unwrap(), out);
        assert!(out.check().is_ok());
        for (fade, holds) in [(999, false), (1_000, true), (60_000, true), (60_001, false)] {
            let asked = LightRequest {
                fade_ms: Some(fade),
                ..out.clone()
            };
            assert_eq!(asked.check().is_ok(), holds, "{fade} ms");
        }
        // An older asker's request reads as one with no fade.
        let older = text.replace(",\"fade_ms\":30000", "");
        let read: LightRequest = serde_json::from_str(&older).unwrap();
        assert_eq!(read.fade_ms, None);
        assert!(!serde_json::to_string(&read).unwrap().contains("fade"));
    }

    #[test]
    fn a_light_reached_names_its_asker_and_the_light() {
        let reached = LightReached {
            source: "skill:desk-tutor".into(),
            light: Light::new(true, "white", 5).unwrap(),
        };
        let text = serde_json::to_string(&reached).unwrap();
        assert_eq!(
            text,
            "{\"source\":\"skill:desk-tutor\",\
             \"light\":{\"on\":true,\"colour\":\"white\",\"level\":5}}"
        );
        assert_eq!(
            serde_json::from_str::<LightReached>(&text).unwrap(),
            reached
        );
        let declared = crate::declaration_of(LightReached::TOPIC).unwrap();
        assert_eq!(
            (declared.type_name.as_str(), declared.kind),
            (LightReached::TYPE, Kind::Event)
        );
    }

    #[test]
    fn a_light_outranked_names_its_asker_and_what_is_over_it() {
        let outranked = LightOutranked {
            source: "skill:stretch-break".into(),
            by: "skill:desk-tutor".into(),
        };
        let text = serde_json::to_string(&outranked).unwrap();
        assert_eq!(
            text,
            "{\"source\":\"skill:stretch-break\",\"by\":\"skill:desk-tutor\"}"
        );
        assert_eq!(
            serde_json::from_str::<LightOutranked>(&text).unwrap(),
            outranked
        );
        let declared = crate::declaration_of(LightOutranked::TOPIC).unwrap();
        assert_eq!(
            (declared.type_name.as_str(), declared.kind),
            (LightOutranked::TYPE, Kind::Event)
        );
    }

    /// docs/control.schema.json's colours and patterns are the lamp's own.
    #[test]
    fn the_control_schemas_colours_and_patterns_are_the_lamps() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../docs/control.schema.json")).unwrap();
        let names = |def: &str| -> Vec<String> {
            schema["$defs"][def]["enum"]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| name.as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(names("colour"), crate::Light::COLOURS);
        // A new kind does not build here until it is listed below and in the schema, or is the
        // lamp's own sign, which no program is offered.
        let _listed = |kind: PatternKind| match kind {
            PatternKind::Breathe | PatternKind::Candle | PatternKind::Pulse => (),
            PatternKind::Circle => (),
        };
        let patterns: Vec<String> = [
            PatternKind::Breathe,
            PatternKind::Candle,
            PatternKind::Pulse,
        ]
        .iter()
        .map(|kind| {
            serde_json::to_value(kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
        assert_eq!(names("pattern"), patterns);
    }
}
