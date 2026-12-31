//! The lamp's face: what its 32-pixel ring shows, as a function of what the
//! lamp is doing, how loud the voice in play is, and time. Pure arithmetic:
//! no I/O, no clock of its own and no authority. The ring worker decides
//! whether a frame may be written at all; this only says what it would show.
//!
//! Both the eye and the opening of a spoken feeling depend on the top: on lamp-4ace on 2026-10-14 pixel 0 was at the top and
//! they counted clockwise as a person facing the lamp sees them (pixels 8,
//! 16 and 24 at three, six and nine o'clock), and every angle here is
//! counted that way.
mod mouth;
mod opening;
use mouth::Mouth;
use opening::Opening;
use pai_msgs::{Comes, Dials, LightPattern, PatternKind};
use pai_ring::{PIXEL_COUNT, Rgb};
use std::f32::consts::{PI, TAU};

/// What the lamp is doing, as far as its face is concerned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mood {
    /// Nobody has the lamp's attention: a slow breath.
    Resting,
    /// Someone is speaking to it: open, and moving with their voice.
    Listening,
    /// They have finished and nothing has been said back yet.
    Thinking,
    /// The lamp is speaking: a mouth at the foot of the ring opens with its own voice.
    Speaking,
    /// Someone is speaking to it while it cannot reach the internet
    /// (#830): one slow, dim, warm breath, so they see they were heard.
    Offline,
}

/// The lamp's own light: what its face is at rest. A lasting setting,
/// asked for by name ("make your light blue") and kept until asked again.
/// The faces of listening, thinking and speaking are the lamp's
/// expression and do not change with it; when they are over the ring
/// comes back to this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    /// Off is not dark: see [`EMBER`].
    pub on: bool,
    /// The colour, each channel as a share of the brightest.
    tint: [f32; 3],
    /// How bright, from 1 to [`LEVELS`].
    level: u8,
}

/// The most flashes of a computer's pixels in any [`FLASH_WINDOW_US`]: the
/// photosensitive-epilepsy limit (three a second), kept by the ring itself
/// ([`Face::pixels`]).
pub const FLASHES_A_SECOND: u8 = 3;
const FLASH_WINDOW_US: u64 = 1_000_000;
/// A change of the ring's mean brightness this large, as a share of full,
/// is one swing of a flash: a tenth, as the guidelines count a flash. It is
/// measured from the last peak or trough, never frame to frame, so a swing
/// made of small steps is one swing all the same (Thirteen's P2 on #4943).
pub const SWING_SHARE: f32 = 0.1;

/// The ring's mean brightness, 0 to 1, as the eye weighs the channels.
fn mean_brightness(pixels: &[Rgb; PIXEL_COUNT]) -> f32 {
    let sum: f32 = pixels
        .iter()
        .map(|p| {
            0.2126 * f32::from(p.red) + 0.7152 * f32::from(p.green) + 0.0722 * f32::from(p.blue)
        })
        .sum();
    sum / (PIXEL_COUNT as f32 * 255.0)
}

/// The ring's mean brightness as a share of the frame's `ceiling`, the
/// ring's full: frames drawn under one ceiling compare as the given colours
/// would.
fn brightness_share(pixels: &[Rgb; PIXEL_COUNT], ceiling: u8) -> f32 {
    mean_brightness(pixels) * 255.0 / f32::from(ceiling.max(1))
}

/// Whether a quarter of the ring or more is a saturated red: red at least
/// four fifths of each pixel's light and at least half of `ceiling`, the
/// flash the guidelines limit at any brightness.
fn saturated_red(pixels: &[Rgb; PIXEL_COUNT], ceiling: u8) -> bool {
    let half = u16::from(ceiling.max(1)).div_ceil(2);
    let red = pixels
        .iter()
        .filter(|p| {
            let total = u16::from(p.red) + u16::from(p.green) + u16::from(p.blue);
            u16::from(p.red) >= half && u16::from(p.red) * 5 >= total * 4
        })
        .count();
    red * 4 >= PIXEL_COUNT
}

/// The ring's light at rest as the flash bound follows it
/// ([`Face::flash_safe`]): the last frame drawn, the brightness of the last
/// turn (a peak or a trough) and the furthest since, and whether it was a
/// saturated red.
#[derive(Clone, Copy, Debug)]
struct Shown {
    frame: [Rgb; PIXEL_COUNT],
    turn: f32,
    extreme: f32,
    red: bool,
}

/// How many levels a light has.
pub const LEVELS: u8 = 5;
/// The glow of each level as a share of the ceiling, and how much a slow
/// breath adds to it, so that a light that is on is never a still disc.
/// The first is the low breath the lamp rested in before it had a light
/// to set; the last reaches the ceiling at the top of a breath.
const LEVEL_GLOW: [(f32, f32); LEVELS as usize] = [
    (0.07, 0.06),
    (0.24, 0.06),
    (0.44, 0.07),
    (0.68, 0.08),
    (0.90, 0.10),
];
/// The offline breath's warm amber (#830).
pub const OFFLINE_TINT: [f32; 3] = [1.0, 0.55, 0.12];

/// A light that is off still shows an ember, in amber: the ring at rest
/// is also the sign that the lamp can hear, and that sign is not the
/// lamp's to switch off because it was asked for darkness.
///
/// An ember is one pixel in [`EMBER_EVERY`] at [`EMBER_STEPS`] of red and
/// of green, the faintest amber the ring can show, and the rest dark. It
/// is counted in steps and not as a share of the ceiling, and it cannot
/// be the whole ring glowing more faintly: under the ceiling the lamp
/// runs with, the lowest light is already two or three steps of red and
/// one or two of green, and anything fainter is less than one step of
/// each, which the ring can only show as some pixels red and others
/// green. Seen on lamp-4ace on 2026-10-14 with the whole ring at 3 to 5
/// hundredths: a patchwork of pink and green.
const EMBER_STEPS: (f32, f32) = (3.0, 1.0);
const EMBER_EVERY: usize = 4;
/// A wanted value this far over a whole step is shown as that step on
/// every pixel: less than the least a pixel's rounding can add.
const WHOLE_STEP: f32 = 0.015;
const AMBER: [f32; 3] = [1.0, 0.55, 0.0];

impl Lit {
    /// The ten colours by name, as [`pai_msgs::Light::TINTS`] has them.
    const TINTS: [(&'static str, [f32; 3]); 10] = pai_msgs::Light::TINTS;

    /// A light of this colour and level, or `None` for a colour there is
    /// not or a level outside 1 to [`LEVELS`].
    pub fn of(on: bool, colour: &str, level: u8) -> Option<Self> {
        let tint = Self::TINTS
            .iter()
            .find_map(|(name, tint)| (*name == colour).then_some(*tint))?;
        (1..=LEVELS)
            .contains(&level)
            .then_some(Self { on, tint, level })
    }

    /// The light a lamp has before anyone has asked for one: on, warm, at
    /// its lowest. Exactly the face it rested in before lights could be set.
    pub const fn first() -> Self {
        Self {
            on: true,
            tint: AMBER,
            level: 1,
        }
    }

    /// This light with a feeling's warmth, from -1 to 1: white goes toward a cool white as it is cold. A warm one is
    /// asked in amber already (`pai_expression::glow`), and a colour somebody chose stays.
    fn felt(self, warmth: f32) -> Self {
        let white = Self::TINTS
            .iter()
            .any(|(name, tint)| *name == "white" && *tint == self.tint);
        if !white || warmth >= 0.0 {
            return self;
        }
        let tint = std::array::from_fn(|channel| {
            self.tint[channel] - (SPEAKING_COOL[channel] - self.tint[channel]) * warmth
        });
        Self { tint, ..self }
    }

    /// The colours there are, in the order of [`Self::TINTS`].
    pub fn colours() -> [&'static str; 10] {
        Self::TINTS.map(|(name, _)| name)
    }

    /// One level dimmer, as a share of this light's glow: the next level
    /// down's over this one's, or half of the lowest (#1362's one dip).
    pub fn step_down_share(&self) -> f32 {
        let index = usize::from(self.level.clamp(1, LEVELS)) - 1;
        match index {
            0 => 0.5,
            _ => LEVEL_GLOW[index - 1].0 / LEVEL_GLOW[index].0,
        }
    }

    /// The share of this light a breath up to it keeps, so that it goes no higher than a light at `level` does at rest.
    fn breathes_under(&self, level: u8) -> f32 {
        let of = |level: u8| LEVEL_GLOW[usize::from(level.clamp(1, LEVELS)) - 1];
        let (glow, breathes) = of(level);
        ((glow + breathes) / of(self.level).0).min(1.0)
    }

    /// How bright, from 1 to [`LEVELS`].
    pub fn level(&self) -> u8 {
        self.level
    }

    /// Whether `more`, a share of the ceiling, would pass it at the top of this light's breath.
    fn no_room_for(&self, more: f32) -> bool {
        let (glow, breathes) = LEVEL_GLOW[usize::from(self.level.clamp(1, LEVELS)) - 1];
        self.on && glow + breathes + more > 1.0
    }

    /// What one of the brightest lights turns to when it answers: amber or white, the one farther from its own colour.
    fn answers_in(&self) -> [f32; 3] {
        let far = |other: &[f32; 3]| -> f32 {
            let apart = self.tint.iter().zip(other);
            apart.map(|(own, other)| (own - other).powi(2)).sum()
        };
        let white = [1.0; 3];
        if far(&white) > far(&OFFLINE_TINT) {
            white
        } else {
            OFFLINE_TINT
        }
    }

    /// One level brighter, as a share of this light's glow: the next level
    /// up's over this one's, or at the top only the breath's own rise
    /// (#7516's swell).
    pub fn step_up_share(&self) -> f32 {
        let index = usize::from(self.level.clamp(1, LEVELS)) - 1;
        match LEVEL_GLOW.get(index + 1) {
            Some(up) => up.0 / LEVEL_GLOW[index].0,
            None => (LEVEL_GLOW[index].0 + LEVEL_GLOW[index].1) / LEVEL_GLOW[index].0,
        }
    }
}

/// A step longer than this between two frames is treated as this long: the
/// face eases on from where it was instead of jumping after a pause.
const LONGEST_STEP_US: u64 = 100_000;
const FIRST_STEP_US: u64 = 20_000;
/// How fast the shown colours follow the wanted ones.
const EASE_US: f32 = 70_000.0;
/// The voice level rises at once and falls slowly, as a mouth would.
const LEVEL_RISE_US: f32 = 20_000.0;
const LEVEL_FALL_US: f32 = 170_000.0;
/// The foot of the ring goes with the phrases of a line, not with its syllables: people talk to each other beside the lamp for hours.
const FOOT_OPENS_US: f32 = 80_000.0;
const FOOT_CLOSES_US: f32 = 250_000.0;
/// How long the face takes to close and open again after a turn it let go.
const LET_GO_US: u64 = 900_000;

/// The eye's look follows the person this fast, so that it moves as an eye
/// does and never jumps when a face comes, goes or is found again.
const GAZE_US: f32 = 250_000.0;
/// A person this near the middle of the camera's picture (as a share of
/// it, either way) is looked at straight: the whole eye is open to them.
/// The look leans to their side from here, fully at [`GAZE_FULL`].
const GAZE_STRAIGHT: f32 = 0.06;
const GAZE_FULL: f32 = 0.22;
/// Looking to one side, the far side of the eye dims by this much at most;
/// the side toward the person keeps its light.
const LOOK_DIM: f32 = 0.75;
/// The strong eye ([`Face::eye_strong`]): it leans from a person this near
/// the middle, fully at [`GAZE_FULL_STRONG`], and its far side dims by
/// [`LOOK_DIM_STRONG`]. On lamp-4ace on 2026-10-15 the owner found the eye
/// too subtle: the head turns to a face, so the face sits near the middle
/// of the picture, inside [`GAZE_STRAIGHT`], and the eye rarely leant.
const GAZE_STRAIGHT_STRONG: f32 = 0.03;
const GAZE_FULL_STRONG: f32 = 0.14;
const LOOK_DIM_STRONG: f32 = 0.9;
/// The strong eye notices a person: when a face is seen after none for this
/// long, the eye brightens at once by [`NOTICE_GAIN`] of its light, and
/// settles back over [`NOTICE_US`], as eyes widen at someone who arrives.
const NOTICE_AFTER_US: u64 = 3_000_000;
const NOTICE_GAIN: f32 = 0.35;
const NOTICE_US: f32 = 300_000.0;
/// A blink at rest: this long, this far down, and the next one this many
/// microseconds later, from the first to the first plus the second, so
/// that blinks never come as a clock's would.
pub(crate) const BLINK_US: u64 = 150_000;
const BLINK_LOW: f32 = 0.25;
/// The countdown of a hand kept on the head (#711): from the stroke at one
/// second to sleep at three, as Controls counts them, the face dims to this
/// share of itself, slowly enough to be seen as a countdown.
const COUNTDOWN_FROM_US: f32 = 1_000_000.0;
const COUNTDOWN_TO_US: f32 = 3_000_000.0;
const COUNTDOWN_LOW: f32 = 0.15;
/// A hand on the head, from its first qualified touch (#8635): the ring
/// warms and brightens by this share of the ceiling in [`OFFLINE_TINT`]'s
/// amber, so a tap is seen at once and a kept hand glows while it stays.
/// It rises fast ([`HAND_GLOW_RISE_US`], most of the way within 150 ms of
/// the first frame that has the hand) and fades slowly once the hand is
/// gone ([`HAND_GLOW_FALL_US`]): a tap is a short warm brightening, a
/// stroke a glow that fades when the hand leaves. A share of the ceiling,
/// so it stays under every cap the frame is drawn under, the night's
/// included, and it is drawn only where the face is: the ring's guard
/// refuses it as it refuses any face while privacy is closed. The
/// countdown above dims it with the rest of the face.
const HAND_GLOW: f32 = 0.35;
const HAND_GLOW_RISE_US: f32 = 50_000.0;
const HAND_GLOW_FALL_US: f32 = 350_000.0;
/// So much of the glow is all of it to an eye: a touch shorter than it takes to come is shown up to here.
const GLOW_THERE: f32 = 0.9;
/// After a tap's listening face at rest (#711), the face settles back to its
/// own light this slowly: most of the way in about half a second, so that it
/// eases and does not snap (First, #711).
const SETTLE_EASE_US: f32 = 170_000.0;
const SETTLE_US: u64 = 600_000;
/// A light asked to fade in (#1677, a skill's light going out when nobody
/// is there) is eased toward with a time of its fade over this: 98% of the
/// way by the fade's end, its last visible step about three quarters of the
/// way through. The ease is exponential, so the light falls as a share of
/// itself, which the eye reads as an even dimming, like falling asleep.
const FADE_EASES: f32 = 4.0;
/// How long a tap on the head is listened for at rest: the attention rule's
/// own window for a tap (`attention::TAPPED_BEFORE_US` in the voice, which checks it is the same), so the
/// face is shown as long as a request may begin as a call. It runs from the
/// hum's first frame, after the voice has heard the tap and decided to hum
/// (not measured on a lamp, `docs/ring-choreography.md`). Speech that begins
/// in it is a turn, whose own listening face goes on from there.
pub const TAP_LISTENS_US: u64 = 8_000_000;
const BLINK_EVERY_US: (u64, u64) = (7_000_000, 9_000_000);

/// One face. It keeps what is on the ring now, so that a change of mood, or
/// a resting frame after a spoken one, eases from one look into the other.
#[derive(Clone, Debug)]
pub struct Face {
    /// What is shown, per pixel and channel, as a share of the ceiling.
    shown: [[f32; 3]; PIXEL_COUNT],
    last_us: Option<u64>,
    level: f32,
    mood: Option<Mood>,
    /// When the lamp last let a turn go without answering it.
    let_go_us: Option<u64>,
    /// The lamp's own light, which is its face at rest.
    lit: Lit,
    /// The eye (task 34, #712), off unless set: listening, the face looks
    /// toward the person, and at rest it blinks now and then.
    eye: bool,
    /// The strong eye, with the eye only: it leans sooner and further, and
    /// notices a person who arrives (`PAI_RING_EYE=strong`).
    strong: bool,
    /// When a face was last seen, and when the eye last noticed one.
    seen_us: Option<u64>,
    noticed_us: Option<u64>,
    /// Where the person is, as how far right and how far up of the middle
    /// of the camera's picture they are, seen from in front of the lamp,
    /// each from -0.5 to 0.5: `None` while no fresh face is seen.
    toward: Option<[f32; 2]>,
    /// The look as shown, easing toward `toward` (or straight ahead).
    gaze: [f32; 2],
    /// When the next blink at rest begins, and how many there have been.
    next_blink_us: Option<u64>,
    blinks: u64,
    /// How long a hand has been kept on the head ([`Face::hand`]).
    held_us: Option<u64>,
    /// A finger is on the button ([`Face::finger`]).
    finger: bool,
    /// The hand's warm glow as shown, from 0 to 1 ([`HAND_GLOW`]), and
    /// whether it still comes for a touch that began: a short one is shown whole.
    hand_glow: f32,
    glow_comes: bool,
    /// Until when a tap on the head is listened for at rest, and the turn
    /// of the hum that answered it ([`Face::hum_frame`]).
    tapped_until_us: Option<u64>,
    hum_turn: Option<u64>,
    /// The accent with the lamp's gesture ([`accent_code`]) and when it began.
    accent: u8,
    accent_at_us: u64,
    /// How the lamp's own light moves at rest, and since when (#940 item 3,
    /// a skill's pattern): none, and it rests in its own slow breath.
    pattern: Option<(LightPattern, u64)>,
    /// How slowly, in µs, the face rests into its own light, when the light
    /// shown was asked to fade in (#1677): none, its own quick ease.
    fade_us: Option<u64>,
    /// When a light that faded in was let go: the face then settles back
    /// into its light as after a tap ([`SETTLE_EASE_US`] for
    /// [`SETTLE_US`]), waking rather than snapping on.
    woke_us: Option<u64>,
    /// The lamp's one breath from its inner state, its phase and pace now
    /// ([`Face::breath`]): none, and it breathes on the boot clock.
    breath: Option<(f64, f32)>,
    /// What the lamp feels ([`Face::feels`]), and how deep the resting breath
    /// goes with it as shown, easing ([`BREATH_DEEP`], [`BREATH_SMALL`]).
    felt: Option<Dials>,
    /// First frame of this feeling under the voice.
    opening_us: Option<u64>,
    depth: f32,
    /// Whether the light shown is the feeling's own ([`Face::feeling`]), and its warmth and its shape as shown, easing:
    /// none, and the light is as asked.
    feeling: bool,
    /// The level the lamp chose for the light that has this feeling in it ([`Face::chosen`]).
    chosen: Option<u8>,
    /// How loud somebody is whom it listens to ([`Face::voice`]).
    voice: Option<u8>,
    /// How loud somebody is of whose line it isn't known yet whom it is for ([`Face::overhears`]), and how far the foot has opened
    /// for that, from 0 to 1.
    overhears: Option<u8>,
    foot: f32,
    warmth: f32,
    shape: Shape,
    /// The moving light shown now, as it came.
    came: Option<Came>,
    /// Its light of the last frame.
    drawn: Option<Drawn>,
    /// The speaking face's colour and least glow now, eased toward the
    /// feeling's ([`speaking`]).
    speaking: ([f32; 3], f32),
    /// The mouth as it moves with the lamp's voice ([`mouth`]), and when the last line ended.
    mouth: Mouth,
    spoke_us: Option<u64>,
    /// Whether the lamp turned its light down in its words ([`Face::dims_words`]), and the share of the speaking face's
    /// light shown for it, easing.
    dims: bool,
    dimmed: f32,
    /// A light's own pixels, drawn as given at rest ([`Face::pixels`]).
    pixels: Option<[Rgb; PIXEL_COUNT]>,
    /// The last frame under the flash bound, and when each
    /// of the last swings of it (a flash's half) began ([`Face::flash_safe`]).
    rest_shown: Option<Shown>,
    swings: std::collections::VecDeque<u64>,
}

/// A moving light as it came: the light and since when it moves, when the face first drew it, and the ring as it was
/// then, which it fades in over.
#[derive(Clone, Copy, Debug)]
struct Came {
    what: (Lit, u64),
    at_us: u64,
    over: [[f32; 3]; PIXEL_COUNT],
}

/// The light as last drawn, and what is left of the light before in it as an act's beat begins or ends: the breath and the
/// beat are at two heights then, and the light goes from one to the other in place of a jump. Another light is an answer to
/// somebody, and waits for nothing.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    mood: Mood,
    /// The light it was, and whether it was the feeling's own. The voice's face shows neither.
    of: Option<(Lit, bool)>,
    /// The act's beat, by its length and its beginning.
    act: Option<(u32, u64)>,
    light: [[f32; 3]; PIXEL_COUNT],
    left: [[f32; 3]; PIXEL_COUNT],
}

impl Default for Face {
    fn default() -> Self {
        Self::new()
    }
}

impl Face {
    pub const fn new() -> Self {
        Self {
            shown: [[0.0; 3]; PIXEL_COUNT],
            last_us: None,
            level: 0.0,
            mood: None,
            let_go_us: None,
            lit: Lit::first(),
            eye: false,
            strong: false,
            seen_us: None,
            noticed_us: None,
            toward: None,
            gaze: [0.0; 2],
            next_blink_us: None,
            blinks: 0,
            held_us: None,
            finger: false,
            hand_glow: 0.0,
            glow_comes: false,
            tapped_until_us: None,
            hum_turn: None,
            accent: 0,
            accent_at_us: 0,
            pattern: None,
            fade_us: None,
            woke_us: None,
            breath: None,
            felt: None,
            opening_us: None,
            depth: 1.0,
            feeling: false,
            chosen: None,
            voice: None,
            overhears: None,
            foot: 0.0,
            warmth: 0.0,
            shape: Shape::BREATH,
            came: None,
            drawn: None,
            speaking: (SPEAKING_TINT, SPEAKING_LEAST),
            mouth: Mouth::CLOSED,
            spoke_us: None,
            dims: false,
            dimmed: 1.0,
            pixels: None,
            rest_shown: None,
            swings: std::collections::VecDeque::new(),
        }
    }

    /// How long a hand has been kept on the head, as Controls counts it, or
    /// `None` (#711, [`crate::ring_head`]): from its first touch the face
    /// warms and brightens ([`HAND_GLOW`], #8635); from one second to three
    /// it dims, a countdown to sleep; a hand let go before then lets it
    /// brighten again, eased like any other change, and its glow fades.
    pub fn hand(&mut self, held_us: Option<u64>) {
        self.glow_comes |= held_us.is_some() && self.held_us.is_none();
        self.held_us = held_us;
    }

    /// A finger on the button (`began`: a press since the last frame, over already or not): the lamp feels it as a
    /// hand on its head, with the same glow, and without that hand's countdown. The button's own holds have their cues
    /// ([`crate::ring_worker::sleep_cue`]).
    pub fn finger(&mut self, down: bool, began: bool) {
        self.glow_comes |= began;
        self.finger = down;
    }

    /// A frame of the head tap's "hm?" (#711), of the turn `turn`, shown at
    /// `now_us`. The first frame of each hum starts the tap's window: until
    /// it ends ([`TAP_LISTENS_US`]) the resting face is the listening face,
    /// the one a call gets while the lamp waits for the rest, then it
    /// settles back to its own light over about half a second. Only the hum
    /// starts it, so a tap the voice does not answer gets no face (First on
    /// #705, 17 Oct 07:26). A turn's own faces are unchanged.
    pub fn hum_frame(&mut self, turn: u64, now_us: u64) {
        if self.hum_turn != Some(turn) {
            self.hum_turn = Some(turn);
            self.tapped_until_us = Some(now_us.saturating_add(TAP_LISTENS_US));
        }
    }

    /// Someone speaks: a face that closes, as after a thought with no answer,
    /// is open again.
    pub fn hears(&mut self) {
        self.let_go_us = None;
        self.mood = self.mood.filter(|mood| *mood != Mood::Thinking);
    }

    /// Whether a resting frame at `now_us` shows the lamp's own light: not
    /// while a tap's listening face, or its settle back, is over it, nor
    /// while the face closes and opens again after a turn it let go.
    pub fn rests_on_its_light(&self, now_us: u64) -> bool {
        self.tapped_until_us
            .is_none_or(|until| now_us >= until.saturating_add(SETTLE_US))
            && self
                .let_go_us
                .is_none_or(|at| now_us >= at.saturating_add(LET_GO_US))
    }

    /// Show the accent `code` ([`accent_code`]) from `at_us` for [`ACCENT_US`].
    pub fn accent(&mut self, code: u8, at_us: u64) {
        self.accent = code;
        self.accent_at_us = at_us;
    }

    /// The lamp's one breath, from its inner state (#1670,
    /// [`crate::ring_mood`]): its phase now, from 0 to 1, and its pace; or
    /// `None` for the plain breath on the boot clock, as before. The resting
    /// breath takes its phase, so it breathes with the head; with the eye,
    /// blinks come as much sooner or later as the pace says.
    pub fn breath(&mut self, breath: Option<(f64, f32)>) {
        self.breath = breath;
    }

    /// What the lamp feels, from `world/state` ([`crate::ring_mood`]), or
    /// `None`: at rest the breath of the light goes deeper when lively and
    /// smaller when low, as the head's does (`pai_expression::feeling`).
    /// The opening of a spoken feeling starts with the first speaking
    /// frame. Repeated readings of the same dials leave its phase alone.
    pub fn feels(&mut self, felt: Option<Dials>) {
        if self.felt != felt {
            self.opening_us = None;
        }
        self.felt = felt;
    }

    /// Whether the lamp turned its light down ([`crate::ring_light::RingLight::dims_words`]): its words are then drawn
    /// at [`SPEAKING_DIMMED`] of their light. The colour stays the feeling's, and it still follows the voice.
    pub fn dims_words(&mut self, dims: bool) {
        self.dims = dims;
    }

    /// A light's own pixels, red, green and blue from 0 to 255
    /// ([`crate::ring_light::RingLight::pixels`]): at rest the face draws
    /// them as given, each channel scaled to the frame's ceiling, in place
    /// of its eye, breath and the light's colour. A turn's faces and a
    /// tap's listening are drawn as ever over them. Anything but the ring's
    /// own count of pixels is none.
    pub fn pixels(&mut self, pixels: Option<&[[u8; 3]]>) {
        self.pixels = pixels.and_then(|given| {
            let given: &[[u8; 3]; PIXEL_COUNT] = given.try_into().ok()?;
            Some(given.map(|[red, green, blue]| Rgb::new(red, green, blue)))
        });
    }

    /// The given frame if drawing it now keeps the ring within the
    /// photosensitive limit, else the one already shown (the local leader's
    /// one physical bound on a computer's pixels, 2 Nov): at most
    /// [`FLASHES_A_SECOND`] flashes in any second, a flash being two swings
    /// of the ring at rest or speaking. A swing is its mean brightness turning
    /// back by [`SWING_SHARE`] of the ceiling or more from its last peak or
    /// trough, however small each step, or going into or out of a saturated
    /// red ([`saturated_red`]), whatever its brightness. Resting and speaking frames
    /// share this bound, so a computer's pixels
    /// alternating with a named light are held too (Thirteen's P2s on #4943).
    /// Of the lamp's own light only the sign that goes with a voice swings three
    /// times a second; that and a computer's blink are held. They come out at that pace at most,
    /// never faster; a change too small to be a swing is drawn at once, and
    /// so is a fade that only goes one way.
    fn flash_safe(
        &mut self,
        wanted: [Rgb; PIXEL_COUNT],
        now_us: u64,
        ceiling: u8,
    ) -> [Rgb; PIXEL_COUNT] {
        let share = brightness_share(&wanted, ceiling);
        let red = saturated_red(&wanted, ceiling);
        let Some(shown) = self.rest_shown else {
            self.rest_shown = Some(Shown {
                frame: wanted,
                turn: share,
                extreme: share,
                red,
            });
            return wanted;
        };
        if shown.frame == wanted {
            return wanted;
        }
        // Going the same way as since the last turn (or still at it): the
        // furthest so far. Turning back by a swing's share: a swing, and the
        // furthest point is the new turn.
        let rising = shown.extreme >= shown.turn;
        let onward = if rising {
            share >= shown.extreme
        } else {
            share <= shown.extreme
        };
        let turned = !onward && (share - shown.extreme).abs() >= SWING_SHARE;
        let mut next = Shown {
            frame: wanted,
            turn: shown.turn,
            extreme: if onward { share } else { shown.extreme },
            red,
        };
        if turned {
            next.turn = shown.extreme;
            next.extreme = share;
        }
        if turned || red != shown.red {
            while self
                .swings
                .front()
                .is_some_and(|at| now_us.saturating_sub(*at) >= FLASH_WINDOW_US)
            {
                self.swings.pop_front();
            }
            if self.swings.len() >= usize::from(FLASHES_A_SECOND) * 2 {
                // The cap can have fallen since the held frame was drawn.
                return shown.frame.map(|p| {
                    Rgb::new(
                        p.red.min(ceiling),
                        p.green.min(ceiling),
                        p.blue.min(ceiling),
                    )
                });
            }
            self.swings.push_back(now_us);
        }
        self.rest_shown = Some(next);
        wanted
    }

    /// Switch the eye on or off ([`Face::eye`]'s field says what it does).
    pub fn eye(&mut self, on: bool) {
        self.eye = on;
    }

    /// Switch the strong eye on or off. It changes nothing without the eye.
    pub fn eye_strong(&mut self, on: bool) {
        self.strong = on;
    }

    /// Where the person the eye looks at is, as [`toward`] gives it, or
    /// `None` when no fresh face is seen. Only the eye uses it.
    pub fn toward(&mut self, at: Option<[f32; 2]>) {
        self.toward = at;
    }

    /// How open the eye is at rest now: 1, or [`BLINK_LOW`] during a blink.
    fn blink(&mut self, mood: Mood, now_us: u64) -> f32 {
        if mood != Mood::Resting {
            self.next_blink_us = None;
            return 1.0;
        }
        let pace = self.breath.map_or(1.0, |(_, pace)| pace);
        let spacing = |count: u64| {
            let spread = (count.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40)
                % BLINK_EVERY_US.1;
            // At a pace, blinks come as much sooner or later.
            ((BLINK_EVERY_US.0 + spread) as f32 / pace) as u64
        };
        let next = *self
            .next_blink_us
            .get_or_insert_with(|| now_us + spacing(self.blinks));
        if now_us < next {
            1.0
        } else if now_us - next < BLINK_US {
            BLINK_LOW
        } else {
            self.blinks += 1;
            self.next_blink_us = Some(now_us + spacing(self.blinks));
            1.0
        }
    }

    /// Set the lamp's own light. The ring eases into it like any other
    /// change of face.
    pub fn light(&mut self, lit: Lit) {
        self.lit = lit;
    }

    pub fn lit(&self) -> Lit {
        self.lit
    }

    /// How the lamp's own light moves at rest, from when, or not at all
    /// ([`crate::ring_light::RingLight::pattern`]): between the pattern's
    /// low and the light's level, eased like any other change. A turn's
    /// faces, a tap's and an ember are unchanged.
    pub fn pattern(&mut self, pattern: Option<(LightPattern, u64)>) {
        self.pattern = pattern;
    }

    /// Whether the light shown is what the lamp feels
    /// ([`crate::ring_light::RingLight::feeling`]). It then has the feeling's colour and shape too
    /// ([`Face::feels`]): the request can't say them, as anybody may read it.
    pub fn feeling(&mut self, its: bool) {
        self.feeling = its;
    }

    /// The level the lamp chose for its light, while what it feels breathes in it ([`crate::ring_light::RingLight::chosen`]).
    /// The breath then stays under that light's own: a light turned down, beside somebody asleep perhaps, is no
    /// brighter for a feeling.
    pub fn chosen(&mut self, level: Option<u8>) {
        self.chosen = level;
    }

    /// How loud somebody is who is being listened to, while the light shown is the sign of that
    /// ([`crate::ring_light::RingLight::voice`]): the light then goes with their voice.
    pub fn voice(&mut self, level: Option<u8>) {
        self.voice = level;
    }

    /// How loud somebody is whom the lamp hears, while it isn't known whom the line is for
    /// ([`crate::ring_light::RingLight::hears`]): the foot of the light that stands goes softly with their voice.
    pub fn overhears(&mut self, level: Option<u8>) {
        self.overhears = level;
    }

    /// How slowly the face rests into the lamp's own light, from `now_us`
    /// (#1677, [`crate::ring_light::RingLight::fade`]): over `fade_ms` while
    /// the light shown asks it, as something falling asleep, and its own
    /// quick ease without. A turn's faces, a tap's and the face closing after
    /// a turn ease as ever. Once such a light is let go, the face settles
    /// back over about half a second, waking.
    pub fn fade(&mut self, fade_ms: Option<u32>, now_us: u64) {
        let fade_us = fade_ms.map(|ms| u64::from(ms) * 1_000);
        if fade_us.is_some() {
            self.woke_us = None;
        } else if self.fade_us.is_some() {
            self.woke_us = Some(now_us);
        }
        self.fade_us = fade_us;
    }

    /// The frame for `now_us`. `level` is the voice in play on the scale of
    /// [`pai_msgs::VoiceLevel`]: the person's while listening, the lamp's own while
    /// speaking. No channel of the result exceeds `ceiling`.
    pub fn render(
        &mut self,
        mood: Mood,
        level: u8,
        now_us: u64,
        ceiling: u8,
    ) -> [Rgb; PIXEL_COUNT] {
        let frame = self.render_face(mood, level, now_us, ceiling);
        if !matches!(mood, Mood::Resting | Mood::Speaking) {
            return frame;
        }
        // The mouth and a moving feeling share the flash bound across speaking and resting.
        self.flash_safe(frame, now_us, ceiling)
    }

    fn render_face(
        &mut self,
        mood: Mood,
        level: u8,
        now_us: u64,
        ceiling: u8,
    ) -> [Rgb; PIXEL_COUNT] {
        // The first frame counts as one ordinary step from dark, so that the
        // very first thing shown is already visible.
        let step_us = self.last_us.map_or(FIRST_STEP_US, |last| {
            now_us.saturating_sub(last).min(LONGEST_STEP_US)
        }) as f32;
        self.last_us = Some(now_us);
        let heard = self.voice.filter(|_| mood == Mood::Resting);
        let wanted_level = f32::from(heard.unwrap_or(level)) / 255.0;
        let pace = if wanted_level > self.level {
            LEVEL_RISE_US
        } else {
            LEVEL_FALL_US
        };
        self.level += (wanted_level - self.level) * follow(step_us, pace);
        // Another sign has the ring at once: the foot of the light is where the one that it listens stands.
        let thinks = (self.pattern).is_some_and(|(pattern, _)| pattern.kind == PatternKind::Circle);
        if mood != Mood::Resting || heard.is_some() || thinks {
            self.foot = 0.0;
        } else {
            let wanted = f32::from(self.overhears.unwrap_or(0)) / 255.0;
            let pace = if wanted > self.foot {
                FOOT_OPENS_US
            } else {
                FOOT_CLOSES_US
            };
            self.foot += (wanted - self.foot) * follow(step_us, pace);
        }
        // At rest after a tap on the head (#711): the listening face for the
        // window, then a slow settle back to rest.
        let since_tap_window = self
            .tapped_until_us
            .filter(|_| mood == Mood::Resting)
            .map(|until| now_us.checked_sub(until));
        let mood = match since_tap_window {
            Some(None) => Mood::Listening,
            _ => mood,
        };
        let settling = matches!(since_tap_window, Some(Some(since)) if since < SETTLE_US);
        // Thinking that ends in rest, with nothing said: it was not for the
        // lamp, or it had no answer. The face closes for a moment, as eyes
        // do, before it rests again.
        if self.mood == Some(Mood::Thinking) && mood == Mood::Resting {
            self.let_go_us = Some(now_us);
        }
        // The end of a line closes the mouth into the light at rest, as softly as a light wakes.
        if mood == Mood::Speaking {
            self.spoke_us = None;
        } else if self.mood == Some(Mood::Speaking) {
            self.spoke_us = Some(now_us);
        }
        self.mood = Some(mood);
        let last = self.drawn.take();
        if mood == Mood::Speaking {
            self.mouth.follows(wanted_level, step_us);
        } else {
            self.opening_us = None;
            self.mouth = Mouth::CLOSED;
        }
        if mood == Mood::Resting
            && !settling
            && let Some(pixels) = self.pixels
        {
            // What comes after them eases from them, as from any other light.
            let share = |channel: u8| f32::from(channel) / 255.0;
            self.shown = pixels.map(|p| [share(p.red), share(p.green), share(p.blue)]);
            let scale = |channel: u8| ((u16::from(channel) * u16::from(ceiling) + 127) / 255) as u8;
            return pixels
                .map(|pixel| Rgb::new(scale(pixel.red), scale(pixel.green), scale(pixel.blue)));
        }
        let since_let_go = self
            .let_go_us
            .map(|at| now_us.saturating_sub(at))
            .filter(|since| mood == Mood::Resting && *since < LET_GO_US);
        let open = since_let_go.map_or(1.0, |since| {
            // Closed by a fifth of the way through, open again by the end.
            let through = since as f32 / LET_GO_US as f32;
            if through < 0.2 {
                1.0 - through / 0.2
            } else {
                (through - 0.2) / 0.8
            }
        });
        // The eye: a look eased toward the person, as an angle around the
        // ring and how far it leans, and a blink at rest.
        let (look_to, blink) = if self.eye {
            let wanted = self.toward.unwrap_or([0.0; 2]);
            let pace = follow(step_us, GAZE_US);
            for (shown, wanted) in self.gaze.iter_mut().zip(wanted) {
                *shown += (wanted - *shown) * pace;
            }
            let [right, up] = self.gaze;
            let (straight, full, dim) = if self.strong {
                (GAZE_STRAIGHT_STRONG, GAZE_FULL_STRONG, LOOK_DIM_STRONG)
            } else {
                (GAZE_STRAIGHT, GAZE_FULL, LOOK_DIM)
            };
            let lean = ((right.hypot(up) - straight) / (full - straight)).clamp(0.0, 1.0);
            let look_to = (lean > 0.0).then(|| (right.atan2(up).rem_euclid(TAU), dim * lean));
            (look_to, self.blink(mood, now_us))
        } else {
            (None, 1.0)
        };
        // The strong eye notices a person who arrives, listening or at rest.
        let mut notice = 0.0;
        if self.eye && self.strong {
            if self.toward.is_some() {
                if self
                    .seen_us
                    .is_none_or(|seen| now_us.saturating_sub(seen) >= NOTICE_AFTER_US)
                {
                    self.noticed_us = Some(now_us);
                }
                self.seen_us = Some(now_us);
            }
            if matches!(mood, Mood::Listening | Mood::Resting) {
                notice = self.noticed_us.map_or(0.0, |at| {
                    (-(now_us.saturating_sub(at) as f32) / NOTICE_US).exp()
                });
            }
        }
        let brighten = 1.0 + NOTICE_GAIN * notice;
        // A hand kept on the head (#711): the countdown to sleep dims it.
        let countdown = self.held_us.map_or(0.0, |held| {
            ((held as f32 - COUNTDOWN_FROM_US) / (COUNTDOWN_TO_US - COUNTDOWN_FROM_US))
                .clamp(0.0, 1.0)
        });
        let open = open * blink * (1.0 - (1.0 - COUNTDOWN_LOW) * countdown);
        // A hand on the head warms the face (#8635): fast in, slow out.
        let there = self.held_us.is_some() || self.finger;
        let (wanted_glow, glow_pace) = if there || self.glow_comes {
            (1.0, HAND_GLOW_RISE_US)
        } else {
            (0.0, HAND_GLOW_FALL_US)
        };
        self.hand_glow += (wanted_glow - self.hand_glow) * follow(step_us, glow_pace);
        self.glow_comes &= self.hand_glow < GLOW_THERE;
        // One of the brightest lights has no room for more: it changes its colour, as it does for a call.
        let full = mood == Mood::Resting && self.lit.no_room_for(HAND_GLOW);
        let turns = full.then(|| self.lit.answers_in());
        let glow = OFFLINE_TINT.map(|tint| tint * HAND_GLOW * self.hand_glow);
        let glow = if full { [0.0; 3] } else { glow };
        let seconds = (now_us % 3_600_000_000) as f32 / 1_000_000.0;
        // The resting breath, from 0 to 1: the lamp's one breath where its
        // inner state keeps it, else the plain one on the boot clock.
        let breath = resting_breath(self.breath, now_us);
        let deep = self.felt.map_or(1.0, |felt| {
            Dials::along(felt.energy, [BREATH_SMALL, 1.0, BREATH_DEEP])
        });
        self.depth += (deep - self.depth) * follow(step_us, FEELS_EASE_US);
        // A moving light that comes has its shape at once: it fades in as a whole.
        let new = (self.pattern)
            .map(|(_, since)| (self.lit, since))
            .filter(|now| self.came.is_none_or(|came| came.what != *now));
        if let Some(now) = new {
            self.came = Some(Came {
                what: now,
                at_us: now_us,
                over: self.shown,
            });
        }
        let felt = self.felt.filter(|_| self.feeling);
        let step = if new.is_some() {
            1.0
        } else {
            follow(step_us, FEELS_EASE_US)
        };
        self.warmth += (felt.map_or(0.0, |felt| felt.warmth) - self.warmth) * step;
        let shape = felt.map_or(Shape::BREATH, Shape::of);
        // The act the head makes meanwhile: how often it beats in a breath, and how many breaths since it began.
        let act = self.pattern.and_then(|(pattern, since)| {
            let every_ms = pattern.beat_ms?;
            let period_us = f64::from(pattern.period_ms.max(1)) * 1_000.0;
            let cycles = (now_us.saturating_sub(since) as f64 / period_us) as f32;
            Some((pattern.period_ms as f32 / every_ms as f32, cycles))
        });
        let with_the_act = |shape: Shape| act.map_or(shape, |(many, _)| shape.with_an_act(many));
        self.shape.toward(with_the_act(shape), step);
        let shape = self.shape;
        let lit = self.lit.felt(self.warmth);
        let (tint, least) = speaking(self.felt);
        let comes = follow(step_us, FEELS_EASE_US);
        for (shown, wanted) in self.speaking.0.iter_mut().zip(tint) {
            *shown += (wanted - *shown) * comes;
        }
        self.speaking.1 += (least - self.speaking.1) * comes;
        let share = if self.dims { SPEAKING_DIMMED } else { 1.0 };
        self.dimmed += (share - self.dimmed) * comes;

        // Speech owns its light. A held feeling brings its motion even when the light
        // underneath belongs to a call. Use the lamp's breath, not the age of that request: but the time of the act the head
        // makes, where there is one. Most acts go with words.
        let voiced = self.felt.filter(|_| mood == Mood::Speaking);
        // A feeling mostly arrives after the first word: its gesture and its motion come over the plain voice with the
        // ease of a light that wakes, and never in one frame.
        let began = voiced.map(|_| *self.opening_us.get_or_insert(now_us));
        let since_us = began.map_or(0, |began| now_us.saturating_sub(began));
        let comes_in = 1.0 - (-(since_us as f32) / SETTLE_EASE_US).exp();
        let opening = voiced.map(|felt| {
            let seconds = since_us as f32 * 1e-6;
            Opening::new(felt, seconds, self.dimmed, comes_in)
        });
        let voice_shape = voiced.map(|felt| {
            let breath = self.breath.map_or_else(
                || (now_us % pai_msgs::MOOD_BREATH_US) as f32 / pai_msgs::MOOD_BREATH_US as f32,
                |(phase, _)| phase as f32,
            );
            let cycles = act.map_or(breath, |(_, cycles)| cycles);
            (with_the_act(Shape::of(felt)), cycles, comes_in)
        });
        let spoken = Spoken {
            tint: self.speaking.0.map(|c| c * self.dimmed),
            least: self.speaking.1,
            mouth: self.mouth,
            motion: voice_shape,
            opening,
        };
        let depth = self.depth;
        // At rest on its own light: slowly into a light asked to fade in
        // (#1677), and back with a tap's settle once it is let go.
        let own = mood == Mood::Resting && !settling && since_let_go.is_none();
        let waking = self
            .woke_us
            .is_some_and(|at| own && now_us.saturating_sub(at) < SETTLE_US);
        let closing = self
            .spoke_us
            .is_some_and(|at| own && now_us.saturating_sub(at) < SETTLE_US);
        let pace = match self.fade_us.filter(|_| own) {
            Some(fade_us) => fade_us as f32 / FADE_EASES,
            None if settling || waking || closing => SETTLE_EASE_US,
            None if mood == Mood::Speaking => mouth::EASE_US,
            None => EASE_US,
        };
        let ease = follow(step_us, pace);
        let accent_t = (self.accent != 0
            && now_us >= self.accent_at_us
            && now_us - self.accent_at_us < ACCENT_US)
            .then(|| (now_us - self.accent_at_us) as f32 / ACCENT_US as f32);
        // A skill's pattern: its kind, how many of its periods since it
        // began, and its low.
        let motion = self.pattern.map(|(pattern, since)| {
            let period_us = f64::from(pattern.period_ms.max(1)) * 1_000.0;
            let cycles = (now_us.saturating_sub(since) as f64 / period_us) as f32;
            (pattern.kind, cycles, pattern.low)
        });
        // A light that moves fades in over the ring as it was. Its own motion isn't slowed by it.
        let faded = (self.came.filter(|_| motion.is_some()))
            .zip(self.fade_us.filter(|_| own))
            .map(|(came, fade_us)| {
                let gone =
                    now_us.saturating_sub(came.at_us) as f32 * FADE_EASES / fade_us.max(1) as f32;
                (1.0 - (-gone).exp(), came.over)
            });
        let ease = if faded.is_some() {
            follow(step_us, EASE_US)
        } else {
            ease
        };
        let under = self.chosen.map_or(1.0, |level| lit.breathes_under(level));
        let mut frame = [Rgb::BLACK; PIXEL_COUNT];
        let beat = self
            .pattern
            .and_then(|(pattern, since)| Some((pattern.beat_ms?, since)));
        let of = (mood != Mood::Speaking).then_some((self.lit, self.feeling));
        let before = last.filter(|drawn| drawn.mood == mood && drawn.of == of);
        let turned = before.is_some_and(|drawn| drawn.act != beat);
        let stays = 1.0 - follow(step_us, FEELS_EASE_US);
        let mut drawn = Drawn {
            mood,
            of,
            act: beat,
            light: [[0.0; 3]; PIXEL_COUNT],
            left: [[0.0; 3]; PIXEL_COUNT],
        };
        for (pixel, (shown, out)) in self.shown.iter_mut().zip(&mut frame).enumerate() {
            let angle = TAU * pixel as f32 / PIXEL_COUNT as f32;
            // A pulse that has gone around is the light as it rests, with
            // its own slow breath, not a still disc (the reviewer on #1494).
            let moves = |(kind, cycles, _): &(PatternKind, f32, u8)| {
                mood == Mood::Resting
                    && self.lit.on
                    && !(*kind == PatternKind::Pulse && *cycles >= 1.0)
            };
            let wanted = match motion.filter(moves) {
                Some(motion) => {
                    let moves = moving(lit, motion, shape, pixel).map(|channel| channel * under);
                    faded.map_or(moves, |(share, from)| {
                        let mut mixed = moves;
                        for (mixed, from) in mixed.iter_mut().zip(from[pixel]) {
                            *mixed = from + (*mixed - from) * share;
                        }
                        mixed
                    })
                }
                None => look(
                    mood, self.level, seconds, breath, depth, angle, lit, spoken, ceiling, look_to,
                ),
            };
            let voice =
                heard.map_or_else(|| hears(angle, self.foot), |_| listens(angle, self.level));
            let wanted = wanted.map(|channel| channel * voice);
            let wanted: [f32; 3] = std::array::from_fn(|channel| {
                let left = before.map_or(0.0, |drawn| {
                    if turned {
                        drawn.light[pixel][channel] - wanted[channel]
                    } else {
                        drawn.left[pixel][channel]
                    }
                });
                drawn.left[pixel][channel] = left * stays;
                (wanted[channel] + left * stays).max(0.0)
            });
            drawn.light[pixel] = wanted;
            let wanted = turns.map_or(wanted, |tint| {
                let most = wanted.into_iter().fold(0.0, f32::max);
                let mut channels = wanted.into_iter().zip(tint);
                std::array::from_fn(|_| {
                    let (wanted, tint) = channels.next().unwrap_or_default();
                    wanted + (tint * most - wanted) * self.hand_glow
                })
            });
            let scale = accent_t.map_or([1.0; 3], |t| accent_scale(self.accent, t, angle));
            let mut target = wanted;
            for ((target, scale), glow) in target.iter_mut().zip(scale).zip(glow) {
                *target = (*target + glow) * brighten * open * scale;
            }
            let comes = room(*shown, target);
            for (channel, target) in shown.iter_mut().zip(target) {
                *channel += (target * comes - *channel) * ease;
            }
            // A share of the ceiling rarely lands on a whole step. Each pixel
            // rounds at its own fixed point, so a level between two steps is
            // shown as some pixels on the higher one: a dim breath stays
            // smooth instead of stepping, and nothing flickers in time.
            // Each colour rounds at a different pixel, so that a pixel is
            // not one step up in every colour at once.
            let step = |share: f32, shift: usize| {
                let order = pixel_order((pixel + shift) % PIXEL_COUNT);
                let dither = f32::from(order) / PIXEL_COUNT as f32;
                let value = (share.clamp(0.0, 1.0) * f32::from(ceiling) + dither).floor();
                value.min(f32::from(ceiling)) as u8
            };
            // The dim ring around the mouth is two or three steps: there one step of one colour is another colour, so its
            // colours round together.
            let [red, green, blue] = if mood == Mood::Speaking {
                [0; 3]
            } else {
                [0, 11, 21]
            };
            *out = Rgb::new(
                step(shown[0], red),
                step(shown[1], green),
                step(shown[2], blue),
            );
        }
        self.drawn = Some(drawn);
        frame
    }
}

/// How far in the resting breath is at `now_us`, from 0 (out) to 1 (in):
/// at the lamp's one breath's phase where Mood keeps it (#1670,
/// [`Face::breath`]), else the boot clock's seconds within the hour over
/// 5.2 s, as it always was. Expression's head takes the same
/// (`pai_expression::Breath::share_at`), so the two breathe as one.
pub fn resting_breath(breath: Option<(f64, f32)>, now_us: u64) -> f32 {
    match breath {
        Some((phase, _)) => 0.5 - 0.5 * (TAU * phase as f32).cos(),
        None => wave((now_us % 3_600_000_000) as f32 / 1_000_000.0, 5.2, 0.0, 0.0),
    }
}

/// How deep the resting breath of a light goes when the lamp is lively and
/// when it is low, as a share of its own, and how slowly it gets there: about
/// as the head comes into a feeling.
pub const BREATH_DEEP: f32 = 1.6;
pub const BREATH_SMALL: f32 = 0.4;
const FEELS_EASE_US: f32 = 600_000.0;

/// The glow of a light resting at `level` (1 to 5), `breath` of the way in:
/// a deep breath goes further down and a small one less far up, so neither is
/// brighter than the light's own. None goes under the lowest light's glow,
/// where the ring has too few steps left to show one colour.
fn breathing(level: u8, breath: f32, depth: f32) -> f32 {
    let (glow, breathes) = LEVEL_GLOW[usize::from(level.clamp(1, LEVELS)) - 1];
    if depth > 1.0 {
        (glow + breathes - breathes * depth * (1.0 - breath)).max(LEVEL_GLOW[0].0)
    } else {
        glow + breathes * depth * breath
    }
}

/// How long an accent with a gesture lasts.
pub const ACCENT_US: u64 = 1_600_000;

/// The face's accent for one of the body's gestures (#940, the V1 emotions
/// kept on 2026-10-16): 0 for a gesture without one.
pub fn accent_code(gesture: &str) -> u8 {
    match gesture {
        "happy" => 1,
        "caring" => 2,
        "surprised" => 3,
        "confused" => 4,
        "curious" => 5,
        "acknowledge" => 6,
        "sleepy" => 7,
        _ => 0,
    }
}

/// How much each colour of a pixel at `angle` (0 at the top, clockwise) is
/// scaled, `t` of the way (0 to 1) through the accent `code`. V1's
/// coloured blinks per emotion are left out: these stay in the lamp's own
/// light and only brighten, warm, dim or move it a little.
fn accent_scale(code: u8, t: f32, angle: f32) -> [f32; 3] {
    let swell = (std::f32::consts::PI * t).sin();
    match code {
        // Happy: a warm sparkle round the ring.
        1 => {
            let twinkle = 0.5 + 0.5 * (6.0 * angle + 20.0 * t).cos();
            let lift = 1.0 + 0.35 * swell * (0.6 + 0.4 * twinkle);
            [lift * 1.08, lift, lift * 0.85]
        }
        // Caring: a little dimmer and warmer, slowly.
        2 => {
            let dim = 1.0 - 0.15 * swell;
            [dim, dim * (1.0 - 0.1 * swell), dim * (1.0 - 0.3 * swell)]
        }
        // Surprised: one quick brightening that falls away.
        3 => [1.0 + 0.6 * (-6.0 * t).exp(); 3],
        // Confused: a dim spot that swings once along the lower ring.
        4 => {
            let at = std::f32::consts::PI + (TAU * t).sin() * std::f32::consts::FRAC_PI_2;
            let distance =
                (angle - at + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
            [1.0 - 0.5 * swell * (-(distance * distance) / 0.3).exp(); 3]
        }
        // Curious: the top of the ring brightens, as if looking up.
        5 => [1.0 + 0.3 * swell * angle.cos().max(0.0); 3],
        // Acknowledge: one short brighter blink at the start.
        6 => [1.0 + 0.4 * (std::f32::consts::PI * (t * 4.0).min(1.0)).sin(); 3],
        // Sleepy: a slow dimming.
        7 => [1.0 - 0.4 * swell; 3],
        _ => [1.0; 3],
    }
}

/// How much of the way to go in one step for a given pace.
fn follow(step_us: f32, pace_us: f32) -> f32 {
    1.0 - (-step_us / pace_us).exp()
}

/// How much an old light keeps the new one back, for as much as the two of them mixed are paler than either. Two that are
/// nearly the same, as when a feeling turns the voice's light slowly, hardly keep each other back.
const OLD_IN_THE_WAY: f32 = 6.0;

/// How much of the light `to` there is room for in a pixel that still shows `from`, from 0 to 1. Two colours that make each
/// other pale take turns: halfway from blue to amber both are lit, which is white, and the ring seemed to blink. So the
/// old one goes first, and the new one comes as that is gone. Where their mix is no paler than one of them, as with white or
/// one light in two brightnesses, all of it comes at once.
fn room(from: [f32; 3], to: [f32; 3]) -> f32 {
    let most = |light: [f32; 3]| light.into_iter().fold(0.0, f32::max);
    let (old, new) = (most(from), most(to));
    if old <= f32::EPSILON || new <= f32::EPSILON {
        return 1.0;
    }
    // How much of a light is colour: none of white, all of red.
    let colour =
        |light: [f32; 3]| 1.0 - light.into_iter().fold(f32::INFINITY, f32::min) / most(light);
    let mixed = std::array::from_fn(|channel| from[channel] / old + to[channel] / new);
    let paler = (colour(from).min(colour(to)) - colour(mixed)).max(0.0);
    (1.0 - OLD_IN_THE_WAY * paler * old / new).max(0.0)
}

/// The pixel's place in a bit-reversed order of the ring, so that pixels
/// that round up first are spread evenly around it.
fn pixel_order(pixel: usize) -> u8 {
    ((pixel as u8) << 3).reverse_bits()
}

/// A wave between 0 and 1 with the given period, at an angle on the ring.
fn wave(seconds: f32, period: f32, lobes: f32, angle: f32) -> f32 {
    0.5 - 0.5 * (TAU * seconds / period - lobes * angle).cos()
}

/// Where the person is for the eye ([`Face::toward`]): the middle of a face
/// in the camera's picture, its edges as fractions of the picture with
/// (0, 0) at the top left, as how far right and up of the middle it is seen
/// from in front of the lamp. The camera sits in the middle of the ring
/// looking out, so a person on the left of its picture is on the lamp's
/// left, which someone facing the lamp sees on their right.
pub fn toward(xmin: f32, ymin: f32, xmax: f32, ymax: f32) -> [f32; 2] {
    let (across, down) = ((xmin + xmax) / 2.0, (ymin + ymax) / 2.0);
    [
        (0.5 - across).clamp(-0.5, 0.5),
        (0.5 - down).clamp(-0.5, 0.5),
    ]
}

/// A pixel of the lamp's own light moving in a skill's pattern (#940 item
/// 3): `cycles` of its period since it was first drawn, its colour never
/// shifting.
/// - Breathe: the whole ring on a sine between the glow of `low` and the
///   light's level, from its low. A feeling's own ([`Face::feeling`]) has a
///   [`Shape`] too.
/// - Candle: each pixel wanders at most a fifth under the level (V1's
///   candle, `CANDLE_FLICKER_MIN` 0.8), on two slow waves of two and three
///   lobes, so neighbours stay close and the shimmer has no beat.
/// - Pulse: at the level, one soft arc a sixth of the ring wide, up to a
///   third brighter, goes once around over the period; then the light as
///   it rests ([`look`]), drawn by [`Face::render`].
/// - Circle: a point at the level goes round, its tail fading behind it: the
///   lamp thinks.
fn moving(
    lit: Lit,
    (kind, cycles, low): (PatternKind, f32, u8),
    shape: Shape,
    pixel: usize,
) -> [f32; 3] {
    let glow = |level: u8| LEVEL_GLOW[usize::from(level.clamp(1, LEVELS)) - 1].0;
    let top = glow(lit.level);
    let angle = TAU * pixel as f32 / PIXEL_COUNT as f32;
    let shown = match kind {
        PatternKind::Breathe => {
            let bottom = glow(low);
            let up = shape.rise(cycles, angle);
            bottom + (top - bottom) * up
        }
        PatternKind::Candle => {
            let wander = 0.5
                + 0.3 * (TAU * cycles + 2.0 * angle).sin()
                + 0.2 * (TAU * cycles / 1.618 - 3.0 * angle + 1.1).sin();
            top * (1.0 - CANDLE_DIP * wander.clamp(0.0, 1.0))
        }
        PatternKind::Pulse if cycles < 1.0 => {
            let apart = (angle - TAU * cycles).rem_euclid(TAU);
            let apart = apart.min(TAU - apart);
            let width = TAU / 6.0;
            let near = if apart < width {
                0.5 + 0.5 * (PI * apart / width).cos()
            } else {
                0.0
            };
            top + ((top * PULSE_RISE).min(1.0) - top) * near
        }
        PatternKind::Pulse => top,
        PatternKind::Circle => {
            let behind = (TAU * cycles - angle).rem_euclid(TAU);
            top * (0.15 + 0.85 * (-behind / 0.75).exp())
        }
    };
    lit.tint.map(|channel| channel * shown)
}

/// How the breath of a feeling's own light moves, made of its dials: each a share from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    /// It pulls away: the breath draws in to the foot of the ring.
    away: f32,
    /// A lively retreat opens wide at the peak unless cold keeps it drawn in.
    opens: f32,
    /// How much the foot shakes from side to side in a cold, lively retreat.
    shiver: f32,
    /// It goes around: a wide bright side goes round, once a breath.
    around: f32,
    /// It beats in the breath's place, the more the livelier it is ([`Dials::beats`]).
    beats: f32,
    /// The beats come in bursts: over half a breath, and then it rests.
    bursts: f32,
    /// How many beats a breath has.
    many: f32,
}

impl Shape {
    /// A plain breath of the whole ring.
    const BREATH: Self = Self {
        away: 0.0,
        opens: 0.0,
        shiver: 0.0,
        around: 0.0,
        beats: 0.0,
        bursts: 0.0,
        many: 0.0,
    };

    fn of(felt: Dials) -> Self {
        let share = |yes: bool| f32::from(u8::from(yes));
        let bursts = share(felt.comes == Comes::InBursts);
        let quicker = ((felt.energy - QUICKER) / (1.0 - QUICKER)).max(0.0);
        Self {
            away: (-felt.direction).max(0.0),
            opens: felt.energy * (1.0 - felt.warmth.abs()),
            shiver: felt.energy * (-felt.warmth).max(0.0),
            around: share(felt.comes == Comes::Around),
            beats: felt.beats(),
            bursts,
            // A burst has them in half the time already.
            many: (BEATS * (1.0 + quicker * (1.0 - bursts))).round(),
        }
    }

    /// The same with an act that the head makes meanwhile: where it beats at all, it does so as the body, `many` times a breath,
    /// and doesn't rest while that goes on. How much it beats stays the feeling's: a sad light with a shaken head only breathes.
    fn with_an_act(self, many: f32) -> Self {
        Self {
            bursts: 0.0,
            many: many.round(),
            ..self
        }
    }

    /// `step` of the way to another. The beats' number is a count, and changes at once.
    fn toward(&mut self, to: Self, step: f32) {
        let ease = |shown: &mut f32, wanted: f32| *shown += (wanted - *shown) * step;
        ease(&mut self.away, to.away);
        ease(&mut self.opens, to.opens);
        ease(&mut self.shiver, to.shiver);
        ease(&mut self.around, to.around);
        ease(&mut self.beats, to.beats);
        self.bursts = to.bursts;
        self.many = to.many;
    }

    /// One motion for words and for the light at rest. A cold recoil stays at
    /// the foot. A start at neutral warmth opens out almost to the whole rim.
    fn rise(self, cycles: f32, angle: f32) -> f32 {
        let breath = 0.5 - 0.5 * (TAU * cycles).cos();
        let beat = self.beat(cycles);
        let whole = breath + (beat - breath) * self.beats;
        let side = (0.5 + 0.5 * (angle - TAU * cycles).cos()) * (1.0 - self.beats * (1.0 - beat));
        // The bright edge trembles about the foot, without flashing the whole
        // ring. At neutral warmth the same beat opens out instead.
        let swing = self.shiver * std::f32::consts::FRAC_PI_4 * (TAU * self.many * cycles).sin();
        let foot = whole * (0.5 - 0.5 * (angle - swing).cos()).powi(2);
        let inward = foot + (whole - foot) * self.opens * beat;
        let spreading = whole + (side - whole) * self.around;
        spreading + (inward - spreading) * self.away
    }

    /// Up quickly, a moment at the top, and down to spring again, as a ball does.
    fn beat(&self, cycles: f32) -> f32 {
        let run = 1.0 - 0.5 * self.bursts;
        let part = cycles.rem_euclid(1.0) / run;
        if part < 1.0 {
            (PI * self.many * part).sin().abs()
        } else {
            0.0
        }
    }
}

/// From this energy on a feeling beats quicker, up to twice as quick with all the energy there is: joy stays apart from excitement.
const QUICKER: f32 = 0.9;
/// The beats in one breath of a lively feeling: about one a second, as a body bounces with joy. With all the energy
/// there is they are two a second: under the three from which flashes trouble some people's eyes ([`Face::flash_safe`]).
const BEATS: f32 = 4.0;

/// How far under its level a candle dips at most: V1's 0.8 of its colour.
const CANDLE_DIP: f32 = 0.2;
/// How much brighter than the level a pulse's arc is at its middle.
const PULSE_RISE: f32 = 1.35;

/// The Speaking face's own warm, and its least glow, with the voice quiet.
const SPEAKING_TINT: [f32; 3] = [1.0, 0.72, 0.30];
const SPEAKING_LEAST: f32 = 0.26;
/// The share of its light the Speaking face keeps once the lamp said it turns its light down (the PM's 04:46 on #12464,
/// 24 Dec: it said so and the light stayed full).
const SPEAKING_DIMMED: f32 = 0.4;

/// Its colour with a feeling that is wholly cold: a cool white. Wholly warm: an amber.
const SPEAKING_COOL: [f32; 3] = [0.58, 0.74, 1.0];
const SPEAKING_WARM: [f32; 3] = [1.0, 0.55, 0.05];
/// A wide white start stays within the listening face's total light.
const SPEAKING_OPEN: [f32; 3] = [0.78; 3];
const SPEAKING_BLUSH: [f32; 3] = [1.0, 0.30, 0.52];
/// Its least glow with a feeling wholly sunk, and with one at its tallest.
const SPEAKING_LEAST_LOW: f32 = 0.12;
const SPEAKING_LEAST_HIGH: f32 = 0.50;

/// The Speaking face with what the lamp feels: its colour goes with the
/// feeling's warmth and its least glow with its height, as the light at rest
/// does (`pai_expression::glow`). Joy keeps more light between the words and sorrow less; the
/// voice sets the peak of the feeling's motion.
fn speaking(felt: Option<Dials>) -> ([f32; 3], f32) {
    let Some(felt) = felt else {
        return (SPEAKING_TINT, SPEAKING_LEAST);
    };
    let warm = f32::midpoint(felt.warmth, 1.0);
    // A quick intake at neutral warmth opens white. A retreat into
    // warmth blushes. The same cool light keeps its colour as it shivers.
    let start = (-felt.direction).max(0.0) * felt.energy * (1.0 - felt.warmth.abs());
    let blush = (-felt.direction).max(0.0) * felt.warmth.max(0.0);
    let tint = std::array::from_fn(|channel| {
        let colour = Dials::along(
            warm,
            [
                SPEAKING_COOL[channel],
                SPEAKING_TINT[channel],
                SPEAKING_WARM[channel],
            ],
        );
        colour
            + (SPEAKING_OPEN[channel] - colour) * start
            + (SPEAKING_BLUSH[channel] - colour) * blush
    });
    let least = Dials::along(
        felt.height(),
        [SPEAKING_LEAST_LOW, SPEAKING_LEAST, SPEAKING_LEAST_HIGH],
    );
    (tint, least)
}

#[derive(Clone, Copy)]
struct Spoken {
    tint: [f32; 3],
    least: f32,
    mouth: Mouth,
    /// The feeling's shape, where the breath is, and how far it has come over the plain voice.
    motion: Option<(Shape, f32, f32)>,
    /// The gesture a feeling's words begin with.
    opening: Option<Opening>,
}

/// How much of its light the pixel at `angle` from the top gives for somebody the ring listens to, by how loud they are,
/// from 0 to 1. The light stands at the bottom and goes up both sides with the voice, to the whole ring at its loudest.
/// How much of the ring is lit is seen over any light, where more light than a bright one is not.
/// The rest of the ring is out: on the real ring a tenth of a light looks as lit as the whole of it.
fn listens(angle: f32, level: f32) -> f32 {
    let from_bottom = (angle - PI).abs() / PI;
    let edge = 0.2 + 1.0 * level - from_bottom;
    (edge / 0.12 + 0.5).clamp(0.0, 1.0)
}

/// How much of its light the pixel at `angle` from the top gives while the lamp hears somebody and doesn't know yet whom
/// their line is for: at the very foot of the ring one pixel goes out as they speak, and one on each side goes down with it, further
/// as they are louder. Somebody may read by this light, so the whole ring gives nearly what it gave, and no pixel ever gives more. In
/// silence it is the light as it stands: the sign comes and goes by itself. The foot goes out and is not only dimmed for
/// the reason [`listens`] gives.
fn hears(angle: f32, foot: f32) -> f32 {
    let from_bottom = (angle - PI).abs() / TAU * PIXEL_COUNT as f32;
    1.0 - ((1.6 * foot - from_bottom) / 1.1).clamp(0.0, 1.0)
}

/// The wanted colour of one pixel, each channel as a share of the ceiling.
/// `look_to`: the eye's look, as the angle around the ring toward the
/// person and how much the far side dims, from 0 to 1. `breath`: where the
/// resting breath is, from 0 to 1 ([`Face::breath`]); `depth`, how deep it
/// goes ([`breathing`]).
#[allow(clippy::too_many_arguments)]
fn look(
    mood: Mood,
    level: f32,
    seconds: f32,
    breath: f32,
    depth: f32,
    angle: f32,
    lit: Lit,
    spoken: Spoken,
    ceiling: u8,
    look_to: Option<(f32, f32)>,
) -> [f32; 3] {
    let (tint, glow) = match mood {
        Mood::Resting => {
            // The lamp's own light, in a slow breath, with a soft brighter
            // patch that wanders around the ring so that two breaths never
            // look the same. Its lowest level is low on purpose: on this
            // ring a few steps of 255 are already a clear glow, and V1
            // rested at one. A light that is off is an ember of the same.
            let patch = wave(seconds, 23.0, 1.0, angle).powi(4);
            if lit.on {
                // The patch is for the dim levels: a bright ring needs
                // nothing to show that it is alive.
                let patches = if lit.level == 1 { 0.03 } else { 0.0 };
                (
                    lit.tint,
                    breathing(lit.level, breath, depth) + patches * patch,
                )
            } else {
                let pixel = (angle * PIXEL_COUNT as f32 / TAU).round() as usize;
                if !pixel.is_multiple_of(EMBER_EVERY) {
                    return [0.0; 3];
                }
                let share =
                    |steps: f32| ((steps + WHOLE_STEP) / f32::from(ceiling.max(1))).min(1.0);
                return [share(EMBER_STEPS.0), share(EMBER_STEPS.1), 0.0];
            }
        }
        Mood::Listening => {
            // Cool and open at once, brighter with the person's voice, with
            // a slow three-lobed shimmer so it is alive when they pause.
            let shimmer = wave(seconds, 1.7, 3.0, angle);
            let glow = 0.42 + 0.40 * level + 0.07 * shimmer;
            // The eye looks toward the person: the side toward them keeps
            // its light and the far side dims, as much as the look leans.
            let looking = look_to.map_or(1.0, |(toward, dim)| {
                let near = (0.5 + 0.5 * (angle - toward).cos()).powi(2);
                1.0 - dim * (1.0 - near)
            });
            ([0.50, 0.85, 1.0], glow * looking)
        }
        Mood::Offline => {
            // One slow, dim breath in warm amber, about 2.5 s a breath and
            // never more than a third of listening's least: no red, no
            // flashing, the same all round (#830).
            let breath = wave(seconds, 2.5, 0.0, 0.0);
            (OFFLINE_TINT, 0.04 + 0.10 * breath)
        }
        Mood::Thinking => {
            // An amber point circling the ring with a fading tail behind it.
            let head = TAU * (seconds / 1.15).fract();
            let behind = (head - angle).rem_euclid(TAU);
            ([1.0, 0.52, 0.04], 0.14 + 0.80 * (-behind / 0.75).exp())
        }
        Mood::Speaking => {
            // Keep the slow two-lobed turn unchanged when no feeling is held.
            let motion = |angle: f32| {
                let plain = 0.90 + 0.10 * wave(seconds, 3.1, 2.0, angle);
                spoken.motion.map_or(plain, |(shape, cycles, comes)| {
                    let rise = shape.rise(cycles, angle);
                    plain + (spoken.least + (1.0 - spoken.least) * rise - plain) * comes
                })
            };
            // The face around the mouth has the feeling's motion; the mouth has that of its middle, whole.
            let Spoken { mouth, least, .. } = spoken;
            let glow = mouth.glow(angle, least, motion(angle), motion(PI));
            // A feeling's gesture tints the mouth, and plays on the ring around it.
            let Some(gesture) = spoken.opening else {
                return spoken.tint.map(|channel| channel * glow);
            };
            let mut light = gesture.at(angle, mouth.gesture(angle, least, motion(PI)));
            for (light, tint) in light.iter_mut().zip(gesture.tints(spoken.tint)) {
                *light += tint * glow;
            }
            return light;
        }
    };
    tint.map(|channel| channel * glow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

    fn brightness(frame: &[Rgb; PIXEL_COUNT]) -> u32 {
        frame
            .iter()
            .map(|pixel| u32::from(pixel.red) + u32::from(pixel.green) + u32::from(pixel.blue))
            .sum()
    }

    /// Run a mood for a while at 50 frames a second and return the frames.
    fn play(
        face: &mut Face,
        mood: Mood,
        level: u8,
        from_us: u64,
        frames: u64,
    ) -> Vec<[Rgb; PIXEL_COUNT]> {
        (0..frames)
            .map(|frame| face.render(mood, level, from_us + frame * 20_000, 48))
            .collect()
    }

    /// #711: a hand kept on the head dims the face from one second to three,
    /// a countdown to sleep, and letting go brightens it again. The face
    /// with the hand kept is compared frame by frame with one whose hand has
    /// been there under a second, so both have the hand's glow (#8635) and
    /// only the countdown differs.
    #[test]
    fn a_hand_kept_on_the_head_dims_the_face_from_one_second_to_three() {
        let at = |seconds: f32| 4_000_000_000 + (seconds * 1e6) as u64;
        let mut touched = Face::new();
        touched.light(Lit::of(true, "warm", 3).unwrap());
        let mut held = touched.clone();
        let mut ratio = |hand: Option<u64>, from: f32| {
            touched.hand(hand.map(|hand| hand.min(800_000)));
            held.hand(hand);
            let plain = play(&mut touched, Mood::Resting, 0, at(from), 50);
            let dimmed = play(&mut held, Mood::Resting, 0, at(from), 50);
            brightness(dimmed.last().unwrap()) as f32 / brightness(plain.last().unwrap()) as f32
        };
        // Under a second it is only a touch: no countdown.
        assert!((ratio(Some(800_000), 0.0) - 1.0).abs() < 0.02);
        // Half way, about half way down; at three seconds, the low glow.
        let half = ratio(Some(2_000_000), 1.0);
        assert!((0.5..0.65).contains(&half), "{half}");
        let low = ratio(Some(3_000_000), 2.0);
        assert!((0.10..0.22).contains(&low), "{low}");
        assert!(low > 0.0, "never dark: the face still shows it hears");
        // Let go: back to the light.
        assert!((ratio(None, 3.0) - 1.0).abs() < 0.02);
    }

    fn reds_and_blues(frame: &[Rgb; PIXEL_COUNT]) -> (u32, u32) {
        frame.iter().fold((0, 0), |(red, blue), pixel| {
            (red + u32::from(pixel.red), blue + u32::from(pixel.blue))
        })
    }

    /// #8635: a hand on the head, from its first qualified touch, warms and
    /// brightens the resting face at once: plainly brighter within 100 ms
    /// of the first frame that has it (the face's share of the 300 ms from
    /// the touch, after Controls, the bus and the head's 50 ms look), and
    /// warmer, more red than blue added. A tap let go fades back slowly,
    /// not at once: a short warm brightening. A hand that stays keeps its
    /// glow, which fades once it leaves. On the lamp's first light, as
    /// most people leave it.
    #[test]
    fn a_hand_on_the_head_warms_the_face_at_once_and_fades_when_it_leaves() {
        let at = |ms: u64| 4_000_000_000 + ms * 1_000;
        let mut plain = Face::new();
        plain.light(Lit::first());
        play(&mut plain, Mood::Resting, 0, at(0), 100);
        let mut touched = plain.clone();
        let start = at(2_000);
        // A tap: there for 200 ms, from its touch at 20 ms.
        touched.hand(Some(20_000));
        let tap = play(&mut touched, Mood::Resting, 0, start, 10);
        let calm = play(&mut plain, Mood::Resting, 0, start, 10);
        let lift = |frame: usize, of: &[[Rgb; PIXEL_COUNT]]| {
            brightness(&of[frame]) as f32 / brightness(&calm[frame]).max(1) as f32
        };
        // Visible in the first frame, plainly so by the fifth (100 ms).
        assert!(lift(0, &tap) > 1.05, "{}", lift(0, &tap));
        assert!(lift(5, &tap) > 1.5, "{}", lift(5, &tap));
        let (red, blue) = reds_and_blues(&tap[9]);
        let (calm_red, calm_blue) = reds_and_blues(&calm[9]);
        assert!(
            red.saturating_sub(calm_red) > 2 * blue.saturating_sub(calm_blue),
            "warm"
        );
        // Let go: still brighter 100 ms on, back within two seconds.
        touched.hand(None);
        let after = play(&mut touched, Mood::Resting, 0, start + 200_000, 100);
        let calm = play(&mut plain, Mood::Resting, 0, start + 200_000, 100);
        let lift = |frame: usize| {
            brightness(&after[frame]) as f32 / brightness(&calm[frame]).max(1) as f32
        };
        assert!(lift(5) > 1.2, "a fade, not a snap: {}", lift(5));
        assert!((lift(99) - 1.0).abs() < 0.05, "{}", lift(99));
        // A hand that stays (under the countdown's second): its glow holds.
        let mut kept = plain.clone();
        kept.hand(Some(20_000));
        play(&mut kept, Mood::Resting, 0, at(10_000), 20);
        kept.hand(Some(900_000));
        let staying = play(&mut kept, Mood::Resting, 0, at(10_400), 25);
        let calm = play(&mut plain, Mood::Resting, 0, at(10_400), 25);
        assert!(
            staying
                .iter()
                .zip(&calm)
                .all(|(kept, calm)| brightness(kept) as f32 > 1.5 * brightness(calm) as f32)
        );
    }

    /// How far apart two pictures are to somebody in the room, 1 and more is seen: an eighth more or less light, or a
    /// colour moved by twice what an eye can tell (0.01 in CIE 1976 u'v'), over the whole ring.
    fn seen(one: &[Rgb; PIXEL_COUNT], other: &[Rgb; PIXEL_COUNT]) -> f32 {
        let of = |frame: &[Rgb; PIXEL_COUNT]| {
            let sum = |of: fn(&Rgb) -> u8| frame.iter().map(|one| f32::from(of(one))).sum::<f32>();
            let [r, g, b] = [
                sum(|one| one.red),
                sum(|one| one.green),
                sum(|one| one.blue),
            ];
            let x = 0.4124 * r + 0.3576 * g + 0.1805 * b;
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let z = 0.0193 * r + 0.1192 * g + 0.9505 * b;
            let all = (x + 15.0 * y + 3.0 * z).max(1e-3);
            (y.max(1e-3), 4.0 * x / all, 9.0 * y / all)
        };
        let ((y, u, v), (other_y, other_u, other_v)) = (of(one), of(other));
        let light = (y.max(other_y) / y.min(other_y) - 1.0) / 0.125;
        light.max((u - other_u).hypot(v - other_v) / 0.01)
    }

    /// The button pressed for 40 ms, over each light there is and over one put out: within 200 ms anybody sees that the
    /// lamp felt it, and two seconds later its light is as it was.
    #[test]
    fn a_short_press_on_the_button_is_seen_within_200_ms_over_every_light() {
        let at = |ms: u64| 4_000_000_000 + ms * 1_000;
        let mut lights = vec![Lit::of(false, "warm", 1).unwrap()];
        for colour in Lit::colours() {
            lights.extend((1..=LEVELS).map(|level| Lit::of(true, colour, level).unwrap()));
        }
        let mut unseen = Vec::new();
        for light in lights {
            let mut calm = Face::new();
            calm.light(light);
            play(&mut calm, Mood::Resting, 0, at(0), 100);
            let mut pressed = calm.clone();
            pressed.finger(true, true);
            let mut most = 0.0_f32;
            for frame in 0..100 {
                if frame == 2 {
                    pressed.finger(false, false);
                }
                let now = at(2_000 + frame * 20);
                let (one, other) = (
                    pressed.render(Mood::Resting, 0, now, 30),
                    calm.render(Mood::Resting, 0, now, 30),
                );
                if frame < 9 {
                    most = most.max(seen(&one, &other));
                } else if frame == 99 {
                    assert!(seen(&one, &other) < 1.0, "{light:?}: it stays");
                }
            }
            if most < 2.0 {
                unseen.push((light, most));
            }
        }
        assert!(unseen.is_empty(), "{} unseen: {unseen:?}", unseen.len());
    }

    /// #8635, the First builder's addition: the hand's glow stays within the
    /// ring's caps. Under a night cap of 24 and the day's 60, at the
    /// brightest light and in every mood, with a hand on the head, no
    /// channel of any frame passes the ceiling it is drawn under.
    #[test]
    fn the_hands_glow_never_passes_the_ceiling_by_day_or_at_night() {
        for ceiling in [24, 60] {
            for light in [Lit::of(true, "warm", 5).unwrap(), Lit::first()] {
                for mood in [Mood::Resting, Mood::Listening, Mood::Speaking] {
                    let mut face = Face::new();
                    face.light(light);
                    face.hand(Some(500_000));
                    for frame in 0..100u64 {
                        for pixel in face.render(mood, 255, frame * 20_000, ceiling) {
                            let most = pixel.red.max(pixel.green).max(pixel.blue);
                            assert!(most <= ceiling, "{mood:?} at {ceiling}: {pixel:?}");
                        }
                    }
                }
            }
        }
    }

    /// #711: a tap the voice answers with its hum shows the listening face
    /// at rest for the window, then settles back to rest over about half a
    /// second, never snapping. A turn's own faces are unchanged.
    #[test]
    fn a_hummed_tap_listens_at_rest_for_its_window_and_settles_back_slowly() {
        let at = |seconds: f32| 4_000_000_000 + (seconds * 1e6) as u64;
        let apart = |a: &[Rgb; PIXEL_COUNT], b: &[Rgb; PIXEL_COUNT]| -> u32 {
            a.iter()
                .zip(b)
                .map(|(a, b)| {
                    u32::from(a.red.abs_diff(b.red))
                        + u32::from(a.green.abs_diff(b.green))
                        + u32::from(a.blue.abs_diff(b.blue))
                })
                .sum()
        };
        let mut resting = Face::new();
        resting.light(Lit::of(true, "warm", 5).unwrap());
        let (mut tapped, mut listening) = (resting.clone(), resting.clone());
        for face in [&mut resting, &mut tapped, &mut listening] {
            play(face, Mood::Resting, 0, at(0.0), 50);
        }
        // The window from the hum's first frame: the resting face is the
        // listening face. More frames of the same hum don't stretch it.
        tapped.hum_frame(7, at(3.0) - TAP_LISTENS_US);
        tapped.hum_frame(7, at(2.5));
        let during = play(&mut tapped, Mood::Resting, 0, at(1.0), 100);
        let heard = play(&mut listening, Mood::Listening, 0, at(1.0), 100);
        let rest = play(&mut resting, Mood::Resting, 0, at(1.0), 100);
        assert_eq!(during.last(), heard.last());
        let wide = apart(heard.last().unwrap(), rest.last().unwrap());
        assert!(wide > 0, "the listening face is not the resting one");
        // A turn's face is its own, tapped or not.
        let mut turn = tapped.clone();
        let mut plain = listening.clone();
        assert_eq!(
            play(&mut turn, Mood::Speaking, 100, at(3.0) - 100_000, 3),
            play(&mut plain, Mood::Speaking, 100, at(3.0) - 100_000, 3)
        );
        // After it: back to rest, slowly. A tenth of a second in, well short
        // of rest; by 0.6 s, there.
        let after = play(&mut tapped, Mood::Resting, 0, at(3.0), 30);
        let rest = play(&mut resting, Mood::Resting, 0, at(3.0), 30);
        let left = |frame: usize| apart(&after[frame], &rest[frame]) as f32 / wide as f32;
        assert!(left(5) > 0.45, "{}", left(5));
        assert!(left(29) < 0.06, "{}", left(29));
        assert!((1..30).all(|frame| left(frame) <= left(frame - 1) + 0.01));
    }

    /// Somebody calls the lamp whose own light is `level`, and is as loud as `says`: each pixel's light then.
    fn heard(level: u8, says: Option<u8>) -> Vec<u32> {
        let light = pai_msgs::Light::new(true, "warm", level).unwrap();
        let sign = light.answering_call(false);
        let mut face = Face::new();
        face.light(Lit::of(true, &sign.colour, sign.level).unwrap());
        face.voice(says);
        let drawn = play(&mut face, Mood::Resting, 0, 4_000_000_000, 50);
        let last = drawn.last().unwrap();
        (last.iter())
            .map(|pixel| u32::from(pixel.red) + u32::from(pixel.green) + u32::from(pixel.blue))
            .collect()
    }

    #[test]
    fn the_sign_of_a_call_goes_up_the_ring_with_the_voice_over_every_light() {
        for level in 1..=5 {
            let still = heard(level, None);
            let lit = |says| {
                let ring = heard(level, Some(says));
                (ring.iter().zip(&still))
                    .filter(|(now, still)| *now * 2 > **still)
                    .count()
            };
            let [quiet, half, loud] = [0, 110, 255].map(lit);
            assert!(quiet > 0 && quiet * 3 < PIXEL_COUNT, "{level}: {quiet}");
            assert!(
                half * 2 > PIXEL_COUNT && half * 4 < PIXEL_COUNT * 3 + 4,
                "{level}: {half}"
            );
            assert_eq!(loud, PIXEL_COUNT, "{level}");
            // The loudest is the sign as it is with nobody's voice, and no pixel gives more than that.
            let most = heard(level, Some(255));
            assert!((most.iter().zip(&still)).all(|(now, still)| now.abs_diff(*still) <= 3));
            // It stands at the bottom: pixel 0 is at the top.
            let ring = heard(level, Some(0));
            assert!(
                ring[PIXEL_COUNT / 2] > 0 && ring[0] == 0,
                "{level}: {ring:?}"
            );
        }
    }

    /// How loud people are who talk on, as on a television: about four syllables a second, in phrases with a breath between.
    fn talk(at_us: u64) -> u8 {
        let seconds = at_us as f32 / 1e6;
        if seconds % 3.0 > 2.4 {
            return 0;
        }
        (30.0 + 170.0 * (TAU * 2.0 * seconds).sin().abs()) as u8
    }

    /// Somebody talks and nobody knows to whom: only the foot of the ring goes with it, no pixel gives more than the light
    /// that stands, and the ring as a whole gives more than nine tenths of it, also at their loudest: somebody may read by
    /// it. It is seen within 300 ms, never flashes, and is back at the light when they are done. While nobody says how loud
    /// they are, as with the microphone muted or the ears shut, the ring is quite still.
    #[test]
    fn only_the_foot_of_the_ring_goes_softly_with_a_voice_it_hears() {
        const FRAME: u64 = 25_000;
        let of = |p: &Rgb| i32::from(p.red) + i32::from(p.green) + i32::from(p.blue);
        for (colour, level) in
            (1..=5).flat_map(|level| [("warm", level), ("white", level), ("blue", level)])
        {
            for loudest in [false, true] {
                let lit = Lit::of(true, colour, level).unwrap();
                let [mut stands, mut hears] = [Face::new(), Face::new()];
                stands.light(lit);
                hears.light(lit);
                let mut moved = [false; PIXEL_COUNT];
                let (mut half_us, mut out_us, mut least, mut whole) = (None, None, 1.0f32, 0.0f32);
                let mut feet: Vec<f32> = Vec::new();
                let mut swings = 0;
                for at_us in (0..70_000_000).step_by(FRAME as usize) {
                    // A second in which nobody says how loud, a minute of talk, and nine seconds after it.
                    let said = (1_000_000..61_000_000).contains(&at_us);
                    let loud = if loudest { 255 } else { talk(at_us) };
                    hears.overhears(Some(if said { loud } else { 0 }));
                    let now = 4_000_000_000 + at_us;
                    let [was, is] = [&mut stands, &mut hears]
                        .map(|face| face.render(Mood::Resting, 0, now, 30));
                    for pixel in 0..PIXEL_COUNT {
                        assert!(
                            of(&is[pixel]) <= of(&was[pixel]),
                            "{colour} {level}: {pixel} is brighter"
                        );
                        moved[pixel] |= is[pixel] != was[pixel];
                    }
                    let share = is.iter().map(of).sum::<i32>() as f32
                        / was.iter().map(of).sum::<i32>() as f32;
                    least = least.min(share);
                    whole += if said { share / 2_400.0 } else { 0.0 };
                    let foot = of(&is[PIXEL_COUNT / 2]) as f32 / of(&was[PIXEL_COUNT / 2]) as f32;
                    feet.push(foot);
                    swings = swings.max(hears.swings.len());
                    let since = at_us.saturating_sub(1_000_000);
                    if foot <= 0.5 {
                        half_us.get_or_insert(since);
                    }
                    if foot <= 0.1 {
                        out_us.get_or_insert(since);
                    }
                    let still = !(1_000_000..69_500_000).contains(&at_us);
                    assert!(
                        !still || was == is,
                        "{colour} {level}, {at_us}: nobody speaks"
                    );
                }
                let many = moved.iter().filter(|moved| **moved).count();
                let fastest = (feet.windows(5).map(|w| (w[4] - w[0]).abs())).fold(0.0, f32::max);
                // How often the foot turns back by half of its light, in the minute.
                let (mut turns, mut extreme, mut falls) = (0, 1.0f32, true);
                for foot in &feet {
                    if (falls && foot - extreme >= 0.5) || (!falls && extreme - foot >= 0.5) {
                        (turns, falls, extreme) = (turns + 1, !falls, *foot);
                    } else {
                        extreme = if falls {
                            extreme.min(*foot)
                        } else {
                            extreme.max(*foot)
                        };
                    }
                }
                println!(
                    "{colour} {level}, loudest {loudest}: {many} of 32 pixels; the ring gives {least:.3} at least, \
                     {whole:.3} on average; the foot at half after {half_us:?} us, out after {out_us:?}; at most \
                     {fastest:.2} of a pixel in 0.1 s; {turns} turns in a minute"
                );
                assert!(moved[PIXEL_COUNT / 2] && !moved[0] && many <= 5, "{many}");
                assert!(least > 0.9, "{colour} {level}: {least}");
                assert!(half_us.is_some_and(|us| us <= 200_000), "{half_us:?}");
                assert!(
                    swings < 2,
                    "{colour} {level}: a flash is two swings in a second"
                );
            }
        }
    }

    /// The line turns out to be the lamp's: from the foot that goes with a voice to the sign that it listens and on to the
    /// point that goes round, something is lit in every frame, the ring is never whole, and each frame is a step of the ease.
    #[test]
    fn hearing_turns_into_listening_without_a_jump() {
        for level in 1..=5 {
            for turns_at in (1_000_000..1_500_000).step_by(50_000) {
                let own = pai_msgs::Light::new(true, "warm", level).unwrap();
                let sign = own.answering_call(false);
                let mut face = Face::new();
                let mut last: Option<[Rgb; PIXEL_COUNT]> = None;
                for at_us in (0..3_000_000).step_by(25_000) {
                    let listens = at_us >= turns_at;
                    let light = if listens { &sign } else { &own };
                    let loud = talk(at_us);
                    face.light(Lit::of(true, &light.colour, light.level).unwrap());
                    face.voice(listens.then_some(loud));
                    face.overhears((!listens).then_some(loud));
                    let is = face.render(Mood::Resting, 0, 4_000_000_000 + at_us, 30);
                    let lit = is.iter().filter(|p| p.red > 0).count();
                    assert!(lit > 0, "level {level}, {at_us}: dark");
                    if let Some(last) = last.filter(|_| at_us > 200_000) {
                        let most = (is.iter().zip(&last))
                            .map(|(is, was)| is.red.abs_diff(was.red))
                            .max();
                        // A frame goes at most as far as the ease of any change of face: 0.3 of the way.
                        assert!(
                            most.unwrap() <= 30 * 3 / 10 + 2,
                            "level {level}, {at_us}: {most:?}"
                        );
                    }
                    last = Some(is);
                }
            }
        }
    }

    /// Somebody's syllables, from two to eight a second and as loud as can be: the ring goes with them and never flashes
    /// more than three times in a second, two swings to a flash.
    #[test]
    fn a_voice_never_makes_the_sign_of_a_call_flash_faster_than_the_bound() {
        for (level, a_second) in (1..=5).flat_map(|level| (2..=8).map(move |hz| (level, hz))) {
            let sign = (pai_msgs::Light::new(true, "warm", level).unwrap()).answering_call(false);
            let mut face = Face::new();
            face.light(Lit::of(true, &sign.colour, sign.level).unwrap());
            let (mut turn, mut extreme) = (None, 0.0f32);
            let mut swings = Vec::new();
            for frame in 0..200u64 {
                face.voice(Some(if frame * a_second / 25 % 2 == 0 {
                    255
                } else {
                    0
                }));
                let drawn = face.render(Mood::Resting, 0, 4_000_000_000 + frame * 20_000, 48);
                let share = brightness_share(&drawn, 48);
                let from = *turn.get_or_insert(share);
                let onward = if extreme >= from {
                    share >= extreme
                } else {
                    share <= extreme
                };
                if frame == 0 || onward {
                    extreme = share;
                } else if (share - extreme).abs() >= SWING_SHARE {
                    (turn, extreme) = (Some(extreme), share);
                    swings.push(frame);
                }
            }
            let most = (swings.iter())
                .map(|at| {
                    swings
                        .iter()
                        .filter(|other| (*at..at + 50).contains(*other))
                        .count()
                })
                .max();
            assert!(
                most.unwrap_or(0) <= usize::from(FLASHES_A_SECOND) * 2,
                "light {level}, {a_second} a second: {most:?}"
            );
        }
    }

    /// First on #705, 17 Oct 07:26: the face only with the hum (that a
    /// refused tap sends no hum frame is the coordinator's test,
    /// `only_the_hums_own_ring_frames_are_marked_listening`). A hum keeps
    /// the face until its window and settle are over; each hum that plays
    /// gets its own window.
    #[test]
    fn each_hum_opens_its_own_window_at_rest_until_its_settle() {
        let at = |seconds: f32| 4_000_000_000 + (seconds * 1e6) as u64;
        let mut hummed = Face::new();
        hummed.light(Lit::of(true, "warm", 5).unwrap());
        assert!(hummed.rests_on_its_light(at(2.0)));
        hummed.hum_frame(7, at(3.0));
        assert!(!hummed.rests_on_its_light(at(3.0)));
        let end = at(3.0) + TAP_LISTENS_US + SETTLE_US;
        assert!(!hummed.rests_on_its_light(end - 1));
        assert!(hummed.rests_on_its_light(end));
        // The next hum, 30 s on, is a new window.
        hummed.hum_frame(9, at(33.0));
        assert!(!hummed.rests_on_its_light(at(33.0) + TAP_LISTENS_US));
    }

    #[test]
    fn offline_is_a_slow_dim_warm_breath_far_under_listening() {
        let mut face = Face::new();
        // Past the change of mood's easing.
        let offline = play(&mut face, Mood::Offline, 255, 1, 250);
        let mut listening_face = Face::new();
        let listening = play(&mut listening_face, Mood::Listening, 0, 1, 250);
        let brightest =
            |frames: &[[Rgb; PIXEL_COUNT]]| frames[50..].iter().map(brightness).max().unwrap();
        let dimmest =
            |frames: &[[Rgb; PIXEL_COUNT]]| frames[50..].iter().map(brightness).min().unwrap();
        // At most a third of listening's least, even with a loud voice.
        assert!(
            3 * brightest(&offline) <= dimmest(&listening) + 3 * 32,
            "{} {}",
            brightest(&offline),
            dimmest(&listening)
        );
        // Warm: red over green over blue, never blue-led; and alive.
        for frame in &offline[50..] {
            for pixel in frame {
                assert!(
                    pixel.red >= pixel.green && pixel.green >= pixel.blue,
                    "{pixel:?}"
                );
            }
        }
        assert!(brightest(&offline) > dimmest(&offline));
        // Slow: from one 20 ms frame to the next it never jumps.
        for pair in offline[50..].windows(2) {
            assert!(brightness(&pair[0]).abs_diff(brightness(&pair[1])) <= 32);
        }
    }

    /// The total light of a frame, every channel of every pixel.
    fn total(pixels: &[Rgb; PIXEL_COUNT]) -> u32 {
        pixels
            .iter()
            .map(|p| u32::from(p.red) + u32::from(p.green) + u32::from(p.blue))
            .sum()
    }

    #[test]
    fn an_accent_changes_the_speaking_face_for_its_moment_and_then_is_gone() {
        // Speaking at a steady level, the same frame with and without an
        // accent, sampled at the accent's middle and well after it.
        let speak = |accent: Option<(u8, u64)>, at_us: u64| {
            let mut face = Face::new();
            if let Some((code, from)) = accent {
                face.accent(code, from);
            }
            let mut last = [Rgb::BLACK; PIXEL_COUNT];
            for step in 0..=(at_us / 20_000) {
                last = face.render(Mood::Speaking, 160, 1 + step * 20_000, 120);
            }
            total(&last)
        };
        let from = 2_000_000;
        let middle = from + ACCENT_US / 2;
        let plain = speak(None, middle);
        assert!(speak(Some((accent_code("happy"), from)), middle) > plain * 11 / 10);
        assert!(speak(Some((accent_code("sleepy"), from)), middle) < plain * 9 / 10);
        assert!(speak(Some((accent_code("caring"), from)), middle) < plain);
        // Over: as if there had been none.
        let after = from + ACCENT_US * 3;
        let plain_after = speak(None, after);
        let happy_after = speak(Some((accent_code("happy"), from)), after);
        assert!(happy_after.abs_diff(plain_after) <= plain_after / 50);
        // A gesture without an accent changes nothing.
        assert_eq!(accent_code("nod"), 0);
        assert_eq!(speak(Some((0, from)), middle), plain);
    }

    #[test]
    fn an_accent_never_exceeds_the_ceiling() {
        for code in 1..=7 {
            let mut face = Face::new();
            face.accent(code, 0);
            for frame in 0..100u64 {
                let pixels = face.render(Mood::Speaking, 255, 1 + frame * 20_000, 48);
                assert!(
                    pixels
                        .iter()
                        .all(|pixel| pixel.red <= 48 && pixel.green <= 48 && pixel.blue <= 48)
                );
            }
        }
    }

    #[test]
    fn no_channel_ever_exceeds_the_ceiling() {
        for ceiling in [0, 1, 12, 48, 120] {
            let mut face = Face::new();
            for mood in [
                Mood::Resting,
                Mood::Listening,
                Mood::Thinking,
                Mood::Speaking,
                Mood::Offline,
            ] {
                for frame in 0..200u64 {
                    let pixels = face.render(mood, 255, 1 + frame * 20_000, ceiling);
                    assert!(pixels.iter().all(|pixel| pixel.red <= ceiling
                        && pixel.green <= ceiling
                        && pixel.blue <= ceiling));
                }
            }
        }
    }

    #[test]
    fn a_first_frame_is_already_visible_and_eases_in() {
        let mut face = Face::new();
        let frames = play(&mut face, Mood::Listening, 0, 1_000, 30);
        assert!(brightness(&frames[0]) > 32);
        assert!(brightness(&frames[0]) < brightness(&frames[29]) / 2);
        assert!(
            frames
                .windows(2)
                .take(10)
                .all(|pair| brightness(&pair[1]) >= brightness(&pair[0]))
        );
        assert!(brightness(&frames[29]) > 32 * 30);
    }

    #[test]
    fn the_resting_breath_is_dim_and_moves_in_small_steps() {
        let mut face = Face::new();
        play(&mut face, Mood::Resting, 0, 1_000, 100);
        let frames = play(&mut face, Mood::Resting, 0, 2_001_000, 600);
        let levels: Vec<u32> = frames.iter().map(brightness).collect();
        let (low, high) = (levels.iter().min().unwrap(), levels.iter().max().unwrap());
        // It breathes: a clear difference between its lowest and highest.
        assert!(*high as f32 > *low as f32 * 1.4, "{low} {high}");
        // And never bright: well under a third of the ceiling on every pixel.
        assert!(*high < 32 * 3 * 16, "{high}");
        // From one frame to the next the whole ring changes by a few steps
        // at most, of the 4,608 it has: no visible jump.
        assert!(
            levels
                .windows(2)
                .all(|pair| pair[0].abs_diff(pair[1]) <= 12)
        );
    }

    /// The whole ring's red, green and blue over a few seconds of rest.
    fn rested(face: &mut Face) -> [u32; 3] {
        play(face, Mood::Resting, 0, 1_000, 100);
        let mut sums = [0u32; 3];
        for frame in play(face, Mood::Resting, 0, 2_001_000, 300) {
            for pixel in frame {
                sums[0] += u32::from(pixel.red);
                sums[1] += u32::from(pixel.green);
                sums[2] += u32::from(pixel.blue);
            }
        }
        sums
    }

    /// A face resting in `colour` at `level`, moving in `kind` from 0 µs.
    fn moving_face(colour: &str, level: u8, kind: PatternKind, period_ms: u32, low: u8) -> Face {
        let mut face = Face::new();
        face.light(Lit::of(true, colour, level).unwrap());
        face.pattern(Some((
            LightPattern {
                kind,
                period_ms,
                low,
                beat_ms: None,
                high_us: None,
            },
            0,
        )));
        face
    }

    /// With an act the feeling's light beats as the head does, and doesn't rest: a laugh's bursts and a joy's quicker beats give
    /// way to it, and it never flashes.
    #[test]
    fn a_feelings_light_beats_with_the_act_the_head_makes() {
        for kind in [FeltKind::Happy, FeltKind::Amused, FeltKind::Excited] {
            for (every_ms, period_ms) in [(1_300_u32, 5_200), (900, 4_500), (500, 4_000)] {
                let mut face = Face::new();
                face.light(Lit::of(true, "warm", 3).unwrap());
                face.feels(Some(kind.dials()));
                face.feeling(true);
                let pattern = LightPattern {
                    kind: PatternKind::Breathe,
                    period_ms,
                    low: 1,
                    beat_ms: Some(every_ms),
                    high_us: None,
                };
                pattern.check(3).unwrap();
                face.pattern(Some((pattern, 0)));
                let light: Vec<u32> = play(&mut face, Mood::Resting, 0, 0, 500)
                    .iter()
                    .map(brightness)
                    .collect();
                let (low, high) = (*light.iter().min().unwrap(), *light.iter().max().unwrap());
                let middle = u32::midpoint(low, high);
                let ups: Vec<usize> = (1..light.len())
                    .filter(|n| light[n - 1] < middle && light[*n] >= middle)
                    .collect();
                for two in ups.windows(2) {
                    let apart_ms = (two[1] - two[0]) as u32 * 20;
                    assert!(
                        apart_ms.abs_diff(every_ms) <= 60,
                        "{kind:?}: {apart_ms} for {every_ms}"
                    );
                }
                assert!(
                    ups.len() as u32 >= 10_000 / every_ms - 1,
                    "{kind:?} {ups:?}"
                );
            }
        }
    }

    /// Under its words too, where most acts are made: once the opening's gesture is over, the light's beats are the head's.
    /// A sad one with the same act looks as without.
    #[test]
    fn a_feelings_light_beats_with_the_act_while_it_speaks() {
        let film = |kind: FeltKind, every_ms: Option<u32>| {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", 3).unwrap());
            face.feels(Some(kind.dials()));
            face.feeling(true);
            let pattern = LightPattern {
                kind: PatternKind::Breathe,
                period_ms: 5_200,
                low: 1,
                beat_ms: every_ms,
                high_us: None,
            };
            face.pattern(Some((pattern, 0)));
            play(&mut face, Mood::Speaking, 128, 0, 700).split_off(200)
        };
        for kind in [FeltKind::Happy, FeltKind::Amused, FeltKind::Excited] {
            for every_ms in [1_300, 800] {
                let light: Vec<u32> = film(kind, Some(every_ms)).iter().map(brightness).collect();
                let (low, high) = (*light.iter().min().unwrap(), *light.iter().max().unwrap());
                let middle = u32::midpoint(low, high);
                let ups: Vec<usize> = (1..light.len())
                    .filter(|n| light[n - 1] < middle && light[*n] >= middle)
                    .collect();
                let wanted = 10_000 / every_ms as usize;
                assert!(
                    ups.len().abs_diff(wanted) <= 1,
                    "{kind:?} {every_ms}: {ups:?}"
                );
                for two in ups.windows(2) {
                    let apart_ms = (two[1] - two[0]) as u32 * 20;
                    assert!(
                        apart_ms.abs_diff(every_ms) <= 60,
                        "{kind:?}: {apart_ms} for {every_ms}"
                    );
                }
            }
        }
        let turns = |film: &[[Rgb; PIXEL_COUNT]]| {
            let light: Vec<u32> = film.iter().map(brightness).collect();
            let middle = u32::midpoint(*light.iter().min().unwrap(), *light.iter().max().unwrap());
            (1..light.len())
                .filter(|n| light[n - 1] < middle && light[*n] >= middle)
                .count()
        };
        assert!(turns(&film(FeltKind::Sad, Some(800))) <= turns(&film(FeltKind::Sad, None)) + 1);
    }

    /// As an act begins, and as it ends, the light goes over to the other time in no quicker steps than the beat has itself, at
    /// whatever moment of the breath that is (Stage's find, 28 Dec: up to four times the beat's own).
    #[test]
    fn the_light_goes_over_to_the_beat_without_a_jump() {
        // Beside the mouth the beat's own steps are small: under the full ceiling the ring's rounding is smaller still.
        let play = |face: &mut Face, mood: Mood, from_us: u64, frames: u64| {
            let ceiling = if mood == Mood::Speaking { 255 } else { 48 };
            (0..frames)
                .map(|frame| face.render(mood, 128, from_us + frame * 20_000, ceiling))
                .collect::<Vec<_>>()
        };
        for mood in [Mood::Speaking, Mood::Resting] {
            for kind in [FeltKind::Happy, FeltKind::Surprised, FeltKind::Scared] {
                let (mut in_the_beat, mut over) = (0, 0);
                for moment in 0..40_u64 {
                    let mut face = Face::new();
                    face.light(Lit::of(true, "warm", 3).unwrap());
                    face.feels(Some(kind.dials()));
                    face.feeling(true);
                    let pattern = |beat_ms| LightPattern {
                        kind: PatternKind::Breathe,
                        period_ms: 5_200,
                        low: 1,
                        beat_ms,
                        high_us: None,
                    };
                    let begins = 200 + moment * 6;
                    face.pattern(Some((pattern(None), 0)));
                    let mut film = play(&mut face, mood, 0, begins);
                    let at = |frame: u64| frame * 20_000;
                    face.pattern(Some((pattern(Some(1_300)), at(begins))));
                    film.extend(play(&mut face, mood, at(begins), 150));
                    let ends = begins + 150;
                    face.pattern(Some((pattern(None), at(ends))));
                    film.extend(play(&mut face, mood, at(ends), 50));
                    let light: Vec<u32> = film.iter().map(brightness).collect();
                    let most = |from: u64, to: u64| {
                        let steps = light[from as usize - 1..to as usize].windows(2);
                        steps.map(|two| two[0].abs_diff(two[1])).max().unwrap()
                    };
                    in_the_beat = in_the_beat.max(most(begins + 60, ends));
                    over = over
                        .max(most(begins, begins + 60))
                        .max(most(ends, ends + 50));
                }
                assert!(
                    over * 10 <= in_the_beat * 11,
                    "{mood:?} {kind:?}: {over}, {in_the_beat}"
                );
            }
        }
    }

    /// Somebody calls it or asks for another light in the middle of a beating act, or as the light goes over to it: the new light
    /// comes as soon as with no act at all (Light's find, 28 Dec: 0.6 s later).
    #[test]
    fn an_answer_to_somebody_does_not_wait_for_the_beat() {
        for (colour, level) in [("warm", 5), ("blue", 3), ("green", 5)] {
            for moment in 0..40_u64 {
                let half = |beat_ms: Option<u32>| {
                    let mut face = Face::new();
                    face.light(Lit::of(true, "warm", 3).unwrap());
                    face.feels(Some(FeltKind::Happy.dials()));
                    face.feeling(true);
                    let pattern = |beat_ms| LightPattern {
                        kind: PatternKind::Breathe,
                        period_ms: 5_200,
                        low: 1,
                        beat_ms,
                        high_us: None,
                    };
                    face.pattern(Some((pattern(None), 0)));
                    play(&mut face, Mood::Resting, 0, 0, 200);
                    face.pattern(Some((pattern(beat_ms), 0)));
                    let asked = 200 + moment * 4;
                    let film = play(&mut face, Mood::Resting, 0, 4_000_000, asked - 200);
                    let sums = |pixels: &[Rgb; PIXEL_COUNT]| {
                        let sum = |of: fn(&Rgb) -> u8| {
                            pixels.iter().map(|p| i64::from(of(p))).sum::<i64>()
                        };
                        [sum(|p| p.red), sum(|p| p.green), sum(|p| p.blue)]
                    };
                    let from = film.last().map(sums);
                    face.light(Lit::of(true, colour, level).unwrap());
                    face.feeling(false);
                    face.pattern(None);
                    let film = play(&mut face, Mood::Resting, 0, asked * 20_000, 100);
                    let from = from.unwrap_or_else(|| sums(&film[0]));
                    let to = sums(&film[99]);
                    let away = |now: [i64; 3]| (0..3).map(|c| (now[c] - to[c]).abs()).sum::<i64>();
                    film.iter()
                        .position(|frame| away(sums(frame)) * 2 <= away(from))
                };
                let (with, without) = (half(Some(1_300)).unwrap(), half(None).unwrap());
                assert!(
                    with <= without + 3 && with <= 10,
                    "{colour} {moment}: {with}, {without}"
                );
            }
        }
    }

    /// A feeling that only breathes does so with a head that goes to and fro as well: a sad light with "no", shaken, is no joy.
    #[test]
    fn a_quiet_feeling_keeps_its_breath_under_an_act() {
        for kind in [
            FeltKind::Sad,
            FeltKind::Sleepy,
            FeltKind::Shy,
            FeltKind::Confused,
            FeltKind::Curious,
        ] {
            let lit = |beat_ms| {
                let mut face = Face::new();
                face.light(Lit::of(true, "warm", 3).unwrap());
                face.feels(Some(kind.dials()));
                face.feeling(true);
                let pattern = LightPattern {
                    kind: PatternKind::Breathe,
                    period_ms: 10_000,
                    low: 1,
                    beat_ms,
                    high_us: None,
                };
                face.pattern(Some((pattern, 0)));
                play(&mut face, Mood::Resting, 0, 0, 650)
            };
            assert!(lit(None) == lit(Some(1_760)), "{kind:?}");
        }
    }

    /// #940 item 3: a breath goes smoothly from the low level to the light's
    /// level and back, once a period, starting low.
    #[test]
    fn a_breathing_light_eases_between_its_low_and_its_level_once_a_period() {
        let mut face = moving_face("white", 4, PatternKind::Breathe, 6_000, 1);
        let frames: Vec<u32> = play(&mut face, Mood::Resting, 0, 0, 600)
            .iter()
            .map(brightness)
            .collect();
        let mean = |level: u8| {
            let mut steady = Face::new();
            steady.light(Lit::of(true, "white", level).unwrap());
            let frames = play(&mut steady, Mood::Resting, 0, 0, 300);
            frames[100..].iter().map(brightness).sum::<u32>() / 200
        };
        let (low, high) = (mean(1), mean(4));
        let second = &frames[300..];
        let (least, most) = (*second.iter().min().unwrap(), *second.iter().max().unwrap());
        assert!(least * 10 <= low * 13, "{least} against level 1's {low}");
        assert!(
            most * 10 >= high * 9 && most * 10 <= high * 11,
            "{most} against {high}"
        );
        // Low at the start of each period, at its level half way.
        assert!(frames[300] * 10 <= low * 13 + 10, "{}", frames[300]);
        assert!(frames[450] * 10 >= high * 9, "{}", frames[450]);
        // Smooth: no frame moves more than 3% of the way.
        let range = most - least;
        for pair in frames[20..].windows(2) {
            assert!(
                pair[0].abs_diff(pair[1]) * 100 <= range * 3,
                "{pair:?} of {range}"
            );
        }
    }

    /// A candle at the product's ceiling (24) and the ring's 25 ms frames:
    /// each pixel stays within a fifth under its level, as V1's did, its
    /// colour that of the light, its neighbours close, and it still moves
    /// (the reviewer on #1494: a swing from the lowest level broke dim
    /// pixels' colour about five times a second).
    #[test]
    fn a_candle_flickers_shallow_with_close_neighbours_and_keeps_its_colour() {
        for level in 3..=LEVELS {
            let mut face = moving_face("orange", level, PatternKind::Candle, 1_000, 1);
            let frames: Vec<[Rgb; PIXEL_COUNT]> = (0..120)
                .map(|frame| face.render(Mood::Resting, 0, frame * 25_000, 24))
                .collect();
            let top = LEVEL_GLOW[usize::from(level) - 1].0 * 24.0;
            let (floor, ceil) = ((top * 0.8).floor() - 1.0, top.ceil() + 1.0);
            let mut apart = 0.0;
            let mut pairs = 0.0;
            for frame in &frames[20..] {
                for (pixel, shown) in frame.iter().enumerate() {
                    let red = f32::from(shown.red);
                    assert!((floor..=ceil).contains(&red), "{level}: {shown:?}");
                    // Orange's green is a third of its red, within the step
                    // each of the two channels may round by.
                    let green = f32::from(shown.green);
                    assert!((green - red * 0.34).abs() <= 1.4, "{level}: {shown:?}");
                    let next = frame[(pixel + 1) % PIXEL_COUNT];
                    apart += (red - f32::from(next.red)).abs();
                    pairs += 1.0;
                }
            }
            assert!(
                apart / pairs <= 2.0,
                "{level}: neighbours {}",
                apart / pairs
            );
            let one: Vec<u8> = frames[20..].iter().map(|frame| frame[0].red).collect();
            assert!(
                one.iter().max().unwrap() > one.iter().min().unwrap(),
                "{level}: {one:?}"
            );
        }
    }

    /// A pulse: at the light's level, one soft brighter arc goes once
    /// around the ring, never under the level; then the steady light.
    #[test]
    fn a_pulse_goes_once_around_over_its_level_and_then_is_steady() {
        let mut face = moving_face("blue", 3, PatternKind::Pulse, 4_000, 1);
        let frames = play(&mut face, Mood::Resting, 0, 0, 260);
        let mut plain = Face::new();
        plain.light(Lit::of(true, "blue", 3).unwrap());
        let resting = play(&mut plain, Mood::Resting, 0, 0, 260);
        let steady = (LEVEL_GLOW[2].0 * 48.0) as u8;
        let brightest = |frame: &[Rgb; PIXEL_COUNT]| {
            (0..PIXEL_COUNT)
                .max_by_key(|&pixel| frame[pixel].blue)
                .unwrap()
        };
        // Its head moves on around the ring through the period.
        let heads: Vec<usize> = [20, 60, 100, 140, 180]
            .iter()
            .map(|&at| brightest(&frames[at]))
            .collect();
        for pair in heads.windows(2) {
            let ahead = (pair[1] + PIXEL_COUNT - pair[0]) % PIXEL_COUNT;
            assert!((1..PIXEL_COUNT / 2).contains(&ahead), "{heads:?}");
        }
        let peak = frames[20..190]
            .iter()
            .flat_map(|frame| frame.iter().map(|pixel| pixel.blue))
            .max()
            .unwrap();
        assert!(peak >= steady + 5, "{peak} over {steady}");
        for frame in &frames[20..] {
            assert!(
                frame.iter().all(|pixel| pixel.blue + 1 >= steady),
                "{frame:?}"
            );
        }
        // Done: the light as it rests with no pattern, its own slow breath
        // and all, frame for frame once the face has eased back.
        assert_eq!(frames[230..], resting[230..]);
    }

    /// A turn's faces and an ember never move with a pattern.
    #[test]
    fn a_pattern_moves_only_the_lamps_own_light_at_rest() {
        let mut plain = Face::new();
        plain.light(Lit::of(true, "white", 4).unwrap());
        let mut breathing = moving_face("white", 4, PatternKind::Breathe, 6_000, 1);
        for mood in [Mood::Listening, Mood::Thinking, Mood::Speaking] {
            assert_eq!(
                play(&mut plain, mood, 120, 0, 50),
                play(&mut breathing, mood, 120, 0, 50),
                "{mood:?}"
            );
        }
        let mut ember = Face::new();
        ember.light(Lit::of(false, "white", 4).unwrap());
        let mut off = moving_face("white", 4, PatternKind::Candle, 1_500, 1);
        off.light(Lit::of(false, "white", 4).unwrap());
        assert_eq!(
            play(&mut ember, Mood::Resting, 0, 0, 50),
            play(&mut off, Mood::Resting, 0, 0, 50)
        );
    }

    #[test]
    fn the_lamps_own_light_is_its_face_at_rest_in_the_colour_and_at_the_level_asked_for() {
        // Before anyone asks, and asked for the first light, it rests as
        // it always did: amber, with no blue at all.
        let mut plain = Face::new();
        let mut first = Face::new();
        first.light(Lit::of(true, "warm", 1).unwrap());
        assert_eq!(Lit::of(true, "warm", 1), Some(Lit::first()));
        let was = rested(&mut plain);
        assert_eq!(rested(&mut first), was);
        assert!(was[0] > was[1] && was[1] > 0 && was[2] == 0, "{was:?}");
        // Blue is blue, and each level is brighter than the one below.
        let mut before = 0;
        for level in 1..=LEVELS {
            let mut face = Face::new();
            face.light(Lit::of(true, "blue", level).unwrap());
            assert_eq!(face.lit(), Lit::of(true, "blue", level).unwrap());
            let [red, green, blue] = rested(&mut face);
            assert!(
                red == 0 && blue > green * 3,
                "{level}: {red} {green} {blue}"
            );
            assert!(blue > before, "{level}: {blue} after {before}");
            before = blue;
        }
        // The brightest reaches the ceiling and never passes it.
        let mut bright = Face::new();
        bright.light(Lit::of(true, "white", LEVELS).unwrap());
        let frames = play(&mut bright, Mood::Resting, 0, 1_000, 600);
        let peak = frames
            .iter()
            .flat_map(|frame| frame.iter().map(|pixel| pixel.red))
            .max()
            .unwrap();
        assert!((44..=48).contains(&peak), "{peak}");
        // Every colour there is has a look of its own.
        let mut looks = Vec::new();
        for colour in Lit::colours() {
            let mut face = Face::new();
            face.light(Lit::of(true, colour, 3).unwrap());
            let look = rested(&mut face);
            assert!(look.iter().sum::<u32>() > 0, "{colour}");
            assert!(!looks.contains(&look), "{colour}");
            looks.push(look);
        }
        // And they are the ten the message can name.
        let mut named = Lit::colours();
        let mut messaged = pai_msgs::Light::COLOURS;
        named.sort_unstable();
        messaged.sort_unstable();
        assert_eq!(named, messaged);
        // A colour or a level there is not is no light.
        assert_eq!(Lit::of(true, "mauve", 3), None);
        assert_eq!(Lit::of(true, "blue", 0), None);
        assert_eq!(Lit::of(true, "blue", LEVELS + 1), None);
    }

    /// #1677: a light asked to fade in is rested into over its fade, as
    /// something falling asleep, never in one step; a turn over it is as
    /// quick as ever; let go, the face wakes back into its light in about
    /// half a second, not at once.
    #[test]
    fn a_light_asked_to_fade_in_is_rested_into_slowly_and_woken_from_in_half_a_second() {
        let (warm, out) = (
            Lit::of(true, "warm", 3).unwrap(),
            Lit::of(false, "warm", 3).unwrap(),
        );
        // Each frame beside a face resting at warm 3 and one at the ember,
        // drawn at the same times, so the breath is the same in all three.
        let mut lit = Face::new();
        lit.light(warm);
        let mut ember = Face::new();
        ember.light(out);
        let mut face = Face::new();
        face.light(warm);
        let frame = |face: &mut Face, at_us: u64| total(&face.render(Mood::Resting, 0, at_us, 48));
        for step in 0..100u64 {
            for face in [&mut lit, &mut ember, &mut face] {
                frame(face, step * 20_000);
            }
        }
        // It goes out over 30 s from 2 s.
        face.light(out);
        face.fade(Some(30_000), 2_000_000);
        let mut fell = Vec::new();
        for step in 0..1_500u64 {
            let at = 2_000_000 + step * 20_000;
            fell.push((
                frame(&mut lit, at),
                frame(&mut ember, at),
                frame(&mut face, at),
            ));
        }
        let share = |(lit, ember, face): (u32, u32, u32)| {
            (face as f32 - ember as f32) / (lit as f32 - ember as f32)
        };
        // Most of the light is there after a second, about a quarter after
        // ten, nearly none by the end: an exponential over a quarter of the
        // fade.
        assert!(share(fell[50]) > 0.8, "{:?}", fell[50]);
        assert!((0.15..0.4).contains(&share(fell[500])), "{:?}", fell[500]);
        assert!(share(fell[1_499]) < 0.05, "{:?}", fell[1_499]);
        // Never a step: no frame falls by a tenth of the light from the one
        // before. Its own quick ease takes a quarter in the first frame.
        let most = fell
            .windows(2)
            .map(|pair| share(pair[0]) - share(pair[1]))
            .fold(0.0f32, f32::max);
        assert!(most < 0.1, "{most}");
        // A turn's face over it comes as quickly as ever.
        let mut plain = Face::new();
        assert_eq!(
            play(&mut face, Mood::Listening, 120, 32_000_000, 80).last(),
            play(&mut plain, Mood::Listening, 120, 32_000_000, 80).last(),
        );
        // Back to rest, out still, and let go at 60 s: it wakes into its
        // light, more slowly than a snap, and is there within the second.
        for step in 0..1_320u64 {
            frame(&mut face, 33_600_000 + step * 20_000);
        }
        face.light(warm);
        face.fade(None, 60_000_000);
        let mut woke = Vec::new();
        for step in 0..50u64 {
            let at = 60_000_000 + step * 20_000;
            woke.push((
                frame(&mut lit, at),
                frame(&mut ember, at),
                frame(&mut face, at),
            ));
        }
        assert!(share(woke[0]) < 0.2, "{:?}", woke[0]);
        assert!(share(woke[5]) < 0.6, "{:?}", woke[5]);
        assert!(share(woke[49]) > 0.9, "{:?}", woke[49]);
        // Once woken, a change eases as quickly as ever: a quarter of the
        // way in its first frame.
        face.light(out);
        let at = 61_020_000;
        let next = (
            frame(&mut lit, at),
            frame(&mut ember, at),
            frame(&mut face, at),
        );
        assert!(share(next) < 0.85, "{next:?}");
    }

    #[test]
    fn a_light_that_is_off_is_an_ember_and_the_faces_of_a_turn_do_not_change_with_it() {
        let mut off = Face::new();
        off.light(Lit::of(false, "blue", 5).unwrap());
        let ember = rested(&mut off);
        let mut lowest = Face::new();
        let low = rested(&mut lowest);
        // Dimmer than the lowest light, amber whatever colour it would be,
        // and not dark: the ring at rest is also the sign the lamp hears.
        let total = |sums: [u32; 3]| sums.iter().sum::<u32>();
        assert!(
            total(ember) > 0 && total(ember) * 2 < total(low),
            "{ember:?} {low:?}"
        );
        assert!(ember[0] > ember[1] && ember[2] == 0, "{ember:?}");
        // A few pixels that are each amber, not a whole ring too faint to
        // have a colour: one in four is lit, with red and green both in
        // it, and the others are dark. Under the ceiling the lamp runs with.
        let mut dark = Face::new();
        dark.light(Lit::of(false, "blue", 5).unwrap());
        let settled = (0..200u64)
            .map(|frame| dark.render(Mood::Resting, 0, 1_000 + frame * 25_000, 24))
            .last()
            .unwrap();
        for (pixel, shown) in settled.iter().enumerate() {
            if pixel % 4 == 0 {
                assert_eq!(*shown, Rgb::new(3, 1, 0), "{pixel}");
            } else {
                assert_eq!(*shown, Rgb::BLACK, "{pixel}");
            }
        }
        // Listening, thinking and speaking are the lamp's expression: the
        // same whatever its light.
        for mood in [Mood::Listening, Mood::Thinking, Mood::Speaking] {
            let mut plain = Face::new();
            let mut blue = Face::new();
            blue.light(Lit::of(true, "blue", 5).unwrap());
            assert_eq!(
                play(&mut plain, mood, 120, 1_000, 80).last(),
                play(&mut blue, mood, 120, 1_000, 80).last(),
                "{mood:?}"
            );
        }
        // Coming back to rest, the ring eases into its light and does not
        // jump there.
        let mut face = Face::new();
        face.light(Lit::of(true, "blue", 5).unwrap());
        let spoke = play(&mut face, Mood::Speaking, 200, 1_000, 60);
        let rest = play(&mut face, Mood::Resting, 0, 1_201_000, 3);
        let reds = |frame: &[Rgb; PIXEL_COUNT]| frame.iter().map(|p| u32::from(p.red)).sum::<u32>();
        assert!(
            reds(&rest[0]) > reds(spoke.last().unwrap()) / 2,
            "it jumped"
        );
        let later = play(&mut face, Mood::Resting, 0, 1_261_000, 60);
        assert_eq!(reds(later.last().unwrap()), 0);
    }

    #[test]
    fn listening_and_speaking_follow_the_voice() {
        for mood in [Mood::Listening, Mood::Speaking] {
            let mut face = Face::new();
            let quiet = play(&mut face, mood, 0, 1_000, 60);
            let loud = play(&mut face, mood, 255, 1_201_000, 60);
            let after = play(&mut face, mood, 0, 2_401_000, 60);
            let (quiet, loud, after) = (
                brightness(quiet.last().unwrap()),
                brightness(loud.last().unwrap()),
                brightness(after.last().unwrap()),
            );
            assert!(loud as f32 > quiet as f32 * 1.5, "{mood:?} {quiet} {loud}");
            assert!(
                (after as f32) < loud as f32 * 0.75,
                "{mood:?} {after} {loud}"
            );
        }
    }

    #[test]
    fn the_voice_shows_within_two_frames_and_fades_over_several() {
        let mut face = Face::new();
        play(&mut face, Mood::Speaking, 0, 1_000, 60);
        let before = brightness(&face.render(Mood::Speaking, 0, 1_201_000, 48));
        face.render(Mood::Speaking, 255, 1_221_000, 48);
        let risen = brightness(&face.render(Mood::Speaking, 255, 1_241_000, 48));
        assert!(risen as f32 > before as f32 * 1.25, "{before} {risen}");
        let peak = brightness(
            play(&mut face, Mood::Speaking, 255, 1_261_000, 30)
                .last()
                .unwrap(),
        );
        let one_later = brightness(&face.render(Mood::Speaking, 0, 1_881_000, 48));
        assert!(one_later as f32 > peak as f32 * 0.8, "{peak} {one_later}");
    }

    #[test]
    fn thinking_is_a_point_that_travels_around_the_ring() {
        let mut face = Face::new();
        let frames = play(&mut face, Mood::Thinking, 0, 1_000, 120);
        let brightest = |frame: &[Rgb; PIXEL_COUNT]| {
            (0..PIXEL_COUNT)
                .max_by_key(|pixel| frame[*pixel].red)
                .unwrap()
        };
        let places: std::collections::BTreeSet<usize> =
            frames[20..].iter().map(brightest).collect();
        // Over two seconds the bright point has been on most of the ring.
        assert!(places.len() > 24, "{}", places.len());
        // At any moment most of the ring is much dimmer than the point.
        let frame = frames[60];
        let peak = frame[brightest(&frame)].red;
        let dim = frame.iter().filter(|pixel| pixel.red < peak / 2).count();
        assert!(dim >= 20, "{dim}");
    }

    #[test]
    fn a_change_of_mood_eases_instead_of_jumping() {
        let mut face = Face::new();
        let speaking = play(&mut face, Mood::Speaking, 255, 1_000, 60);
        let resting = play(&mut face, Mood::Resting, 0, 1_201_000, 60);
        let from = brightness(speaking.last().unwrap());
        let first = brightness(&resting[0]);
        let last = brightness(resting.last().unwrap());
        // The first resting frame is still close to the spoken one.
        assert!(first as f32 > from as f32 * 0.6, "{from} {first}");
        assert!(last < first / 2, "{first} {last}");
    }

    #[test]
    fn a_turn_let_go_without_an_answer_closes_the_face_for_a_moment() {
        let rest = |face: &mut Face, from_us: u64| {
            play(face, Mood::Resting, 0, from_us, 60)
                .iter()
                .map(brightness)
                .collect::<Vec<u32>>()
        };
        // Thinking, then rest with nothing said in between.
        let mut face = Face::new();
        play(&mut face, Mood::Thinking, 0, 1_000, 100);
        let let_go = rest(&mut face, 2_001_000);
        // The same moments, but it spoke before it rested: no such closing.
        let mut face = Face::new();
        play(&mut face, Mood::Thinking, 0, 1_000, 50);
        play(&mut face, Mood::Speaking, 120, 1_001_000, 50);
        let answered = rest(&mut face, 2_001_000);
        let darkest = *let_go[..25].iter().min().unwrap();
        // Nearly dark within half a second, which an answered turn never is.
        assert!(
            darkest * 4 < *answered[..25].iter().min().unwrap(),
            "{let_go:?} {answered:?}"
        );
        // And back to the ordinary resting level a second later.
        let (after, ordinary) = (let_go[59], answered[59]);
        assert!(
            after.abs_diff(ordinary) * 4 <= ordinary,
            "{after} {ordinary}"
        );
    }

    #[test]
    fn a_long_gap_between_frames_does_not_jump() {
        let mut face = Face::new();
        play(&mut face, Mood::Speaking, 255, 1_000, 60);
        let before = brightness(&face.render(Mood::Speaking, 255, 1_201_000, 48));
        // Ten seconds with no frame, then a resting one.
        let after = brightness(&face.render(Mood::Resting, 0, 11_201_000, 48));
        assert!(after as f32 > before as f32 * 0.2, "{before} {after}");
    }

    #[test]
    fn a_level_between_two_steps_lights_some_pixels_one_step_higher() {
        let orders: std::collections::BTreeSet<u8> = (0..PIXEL_COUNT).map(pixel_order).collect();
        assert_eq!(orders.len(), PIXEL_COUNT);
        assert_eq!(*orders.iter().max().unwrap() as usize, PIXEL_COUNT - 1);
        // Neighbours on the ring round at points far apart.
        assert!(
            (0..PIXEL_COUNT - 1)
                .all(|pixel| pixel_order(pixel).abs_diff(pixel_order(pixel + 1)) >= 8)
        );
    }

    fn glow(pixel: &Rgb) -> u32 {
        u32::from(pixel.red) + u32::from(pixel.green) + u32::from(pixel.blue)
    }

    /// The light on a quarter of the ring around one pixel.
    fn around(frame: &[Rgb; PIXEL_COUNT], middle: usize) -> u32 {
        (0..9)
            .map(|offset| glow(&frame[(middle + PIXEL_COUNT + offset - 4) % PIXEL_COUNT]))
            .sum()
    }

    /// A person on the left of the camera's picture, one in its middle, and
    /// one on its right, as the eyes would see them.
    const ON_THE_LEFT: [f32; 4] = [0.05, 0.40, 0.25, 0.60];
    const IN_THE_MIDDLE: [f32; 4] = [0.42, 0.40, 0.58, 0.60];
    const ON_THE_RIGHT: [f32; 4] = [0.75, 0.40, 0.95, 0.60];

    fn at(face: [f32; 4]) -> Option<[f32; 2]> {
        Some(toward(face[0], face[1], face[2], face[3]))
    }

    #[test]
    fn without_the_eye_every_frame_is_as_before_whatever_is_seen() {
        let (mut before, mut now) = (Face::new(), Face::new());
        now.toward(at(ON_THE_LEFT));
        now.eye(false);
        for (mood, from) in [
            (Mood::Resting, 1_000),
            (Mood::Listening, 21_000_000),
            (Mood::Thinking, 23_000_000),
            (Mood::Speaking, 25_000_000),
            (Mood::Resting, 27_000_000),
        ] {
            assert_eq!(
                play(&mut before, mood, 140, from, 100),
                play(&mut now, mood, 140, from, 100),
                "{mood:?}"
            );
        }
    }

    #[test]
    fn listening_the_eye_looks_toward_the_person_and_leaves_them_the_light() {
        let mut face = Face::new();
        face.eye(true);
        face.toward(at(ON_THE_LEFT));
        let frames = play(&mut face, Mood::Listening, 120, 1_000, 100);
        let last = frames.last().unwrap();
        // On the lamp's left, which is three o'clock seen from in front: pixel
        // 8. The far side, nine o'clock, is dimmer; top and bottom between.
        let (near, far) = (around(last, 8), around(last, 24));
        assert!(near > far * 2, "{near} {far}");
        assert!(around(last, 0) < near && around(last, 0) > far);
        // The side toward the person is as bright as without the eye.
        let mut plain = Face::new();
        let plain = play(&mut plain, Mood::Listening, 120, 1_000, 100);
        let plain = around(plain.last().unwrap(), 8);
        assert!(near * 10 >= plain * 9, "{near} {plain}");
        // A person on the right of the picture is looked at the other way.
        face.toward(at(ON_THE_RIGHT));
        let frames = play(&mut face, Mood::Listening, 120, 2_001_000, 100);
        let last = frames.last().unwrap();
        assert!(around(last, 24) > around(last, 8) * 2);
    }

    #[test]
    fn a_person_straight_ahead_or_none_has_the_whole_eye() {
        let mut plain = Face::new();
        let plain = play(&mut plain, Mood::Listening, 120, 1_000, 100);
        for seen in [at(IN_THE_MIDDLE), None] {
            let mut face = Face::new();
            face.eye(true);
            face.toward(seen);
            assert_eq!(play(&mut face, Mood::Listening, 120, 1_000, 100), plain);
        }
    }

    #[test]
    fn the_look_eases_from_one_side_to_the_other_and_never_jumps() {
        let mut face = Face::new();
        face.eye(true);
        face.toward(at(ON_THE_LEFT));
        play(&mut face, Mood::Listening, 120, 1_000, 100);
        face.toward(at(ON_THE_RIGHT));
        let frames = play(&mut face, Mood::Listening, 120, 2_001_000, 100);
        // A tenth of a second on, it still leans the old way.
        assert!(around(&frames[5], 8) > around(&frames[5], 24));
        // From frame to frame no pixel changes by much.
        for pair in frames.windows(2) {
            for (before, after) in pair[0].iter().zip(&pair[1]) {
                assert!(
                    glow(before).abs_diff(glow(after)) <= 12,
                    "{before:?} {after:?}"
                );
            }
        }
        assert!(around(&frames[99], 24) > around(&frames[99], 8) * 2);
    }

    #[test]
    fn at_rest_the_eye_blinks_now_and_then_and_briefly() {
        let mut face = Face::new();
        face.light(Lit::of(true, "white", 3).unwrap());
        face.eye(true);
        // Forty seconds at fifty frames a second, after the first, in which
        // the face eases in from dark.
        let frames = play(&mut face, Mood::Resting, 0, 1_000, 2_050);
        let lights: Vec<u32> = frames[50..].iter().map(brightness).collect();
        let mut sorted = lights.clone();
        sorted.sort_unstable();
        let usual = sorted[sorted.len() / 2];
        let dim: Vec<bool> = lights.iter().map(|light| *light * 10 < usual * 7).collect();
        let blinks = dim.windows(2).filter(|pair| !pair[0] && pair[1]).count();
        // Every 7 to 16 s: between two and five in forty seconds.
        assert!((2..=5).contains(&blinks), "{blinks}");
        // Each under a third of a second, eased in and out.
        let longest = dim.split(|dim| !dim).map(<[bool]>::len).max().unwrap_or(0);
        assert!(longest <= 16, "{longest}");
        // Without the eye, no blink.
        let mut plain = Face::new();
        plain.light(Lit::of(true, "white", 3).unwrap());
        let plain: Vec<u32> = play(&mut plain, Mood::Resting, 0, 1_000, 2_050)[50..]
            .iter()
            .map(brightness)
            .collect();
        assert!(plain.iter().all(|light| *light * 10 >= usual * 7));
    }

    /// A person a little to the lamp's left of the middle of the picture,
    /// where the head has turned toward them and stopped short.
    const NEAR_THE_MIDDLE: [f32; 4] = [0.40, 0.40, 0.50, 0.60];

    fn strong() -> Face {
        let mut face = Face::new();
        face.eye(true);
        face.eye_strong(true);
        face
    }

    #[test]
    fn the_strong_eye_leans_toward_a_person_the_plain_eye_looks_straight_at() {
        let run = |strong: bool, seen: Option<[f32; 2]>| {
            let mut face = Face::new();
            face.eye(true);
            face.eye_strong(strong);
            face.toward(seen);
            *play(&mut face, Mood::Listening, 120, 1_000, 100)
                .last()
                .unwrap()
        };
        // Near the middle the plain eye is the whole eye, as with nobody.
        assert_eq!(run(false, at(NEAR_THE_MIDDLE)), run(false, None));
        // The strong eye leans: its far side dims, its near side keeps its
        // light.
        let (leaning, whole) = (run(true, at(NEAR_THE_MIDDLE)), run(true, None));
        assert!(around(&leaning, 24) * 10 < around(&whole, 24) * 9);
        assert!(around(&leaning, 8) * 10 >= around(&whole, 8) * 9);
        // Further off, its far side is dimmer than the plain eye's.
        assert!(around(&run(true, at(ON_THE_LEFT)), 24) < around(&run(false, at(ON_THE_LEFT)), 24));
    }

    #[test]
    fn the_strong_eye_notices_a_person_who_arrives_once_and_settles() {
        // The strong eye beside the plain one, frame for frame, so that the
        // resting breath is the same in both.
        let mut face = strong();
        let mut plain = Face::new();
        plain.eye(true);
        for each in [&mut face, &mut plain] {
            each.light(Lit::of(true, "white", 3).unwrap());
        }
        let mut both = |seen: Option<[f32; 2]>, from: u64, frames: u64| {
            face.toward(seen);
            plain.toward(seen);
            let strong = play(&mut face, Mood::Resting, 0, from, frames);
            let plain = play(&mut plain, Mood::Resting, 0, from, frames);
            strong
                .iter()
                .zip(&plain)
                .map(|(strong, plain)| brightness(strong) as f32 / brightness(plain).max(1) as f32)
                .collect::<Vec<f32>>()
        };
        // Nobody for five seconds: the two are the same.
        let settled = both(None, 1_000, 250);
        assert!(
            settled[200..]
                .iter()
                .all(|ratio| (ratio - 1.0).abs() < 0.02)
        );
        // Someone arrives: brighter at once, the same again within two seconds.
        let arrived = both(at(IN_THE_MIDDLE), 5_001_000, 100);
        let peak = arrived[..15].iter().cloned().fold(0.0, f32::max);
        assert!(peak > 1.2, "{peak}");
        assert!((arrived[99] - 1.0).abs() < 0.03, "{}", arrived[99]);
        // Gone for a moment and back: no second notice.
        both(None, 7_001_000, 50);
        let again = both(at(IN_THE_MIDDLE), 8_001_000, 30);
        assert!(again.iter().all(|ratio| *ratio < 1.05), "{again:?}");
        // Gone for longer than three seconds, then back: noticed again.
        both(None, 8_601_000, 200);
        let back = both(at(IN_THE_MIDDLE), 12_601_000, 15);
        assert!(back.iter().cloned().fold(0.0, f32::max) > 1.2);
    }

    #[test]
    fn the_strong_eye_without_the_eye_changes_nothing() {
        let (mut before, mut now) = (Face::new(), Face::new());
        now.eye_strong(true);
        now.toward(at(NEAR_THE_MIDDLE));
        for (mood, from) in [
            (Mood::Resting, 1_000),
            (Mood::Listening, 21_000_000),
            (Mood::Speaking, 25_000_000),
        ] {
            assert_eq!(
                play(&mut before, mood, 140, from, 100),
                play(&mut now, mood, 140, from, 100),
                "{mood:?}"
            );
        }
    }

    #[test]
    fn a_face_is_placed_as_seen_from_in_front() {
        let [right, up] = toward(
            ON_THE_LEFT[0],
            ON_THE_LEFT[1],
            ON_THE_LEFT[2],
            ON_THE_LEFT[3],
        );
        assert!(right > 0.3 && up.abs() < 0.01);
        let [right, up] = toward(0.4, 0.0, 0.6, 0.2);
        assert!(right.abs() < 0.01 && up > 0.3);
    }

    /// #1670: with no breath from Mood the resting breath is the old code's,
    /// `wave(seconds, 5.2, 0.0, 0.0)` on the boot clock's seconds within the
    /// hour, at every moment of an hour and across its turn; and a face never
    /// told is the face told `None`, frame for frame, at rest and with the
    /// eye.
    #[test]
    fn with_no_breath_from_mood_the_face_is_as_before() {
        for step in 0..200_000u64 {
            let now_us = 3_500_000_000 + step * 1_013;
            let old = {
                let seconds = (now_us % 3_600_000_000) as f32 / 1_000_000.0;
                0.5 - 0.5 * (TAU * seconds / 5.2).cos()
            };
            assert_eq!(resting_breath(None, now_us), old, "{now_us}");
        }
        let mut before = Face::new();
        let mut now = Face::new();
        for face in [&mut before, &mut now] {
            face.light(Lit::of(true, "white", 3).unwrap());
            face.eye(true);
        }
        for frame in 0..1_500u64 {
            let at = 1_000 + frame * 20_000;
            now.breath(None);
            assert_eq!(
                before.render(Mood::Resting, 0, at, 48),
                now.render(Mood::Resting, 0, at, 48),
                "{frame}"
            );
        }
    }

    /// Breaths in `frames` resting frames of a face given the lamp's one
    /// breath at `pace` from phase 0 (none: no breath given), each a rise
    /// through the middle of its light, counted once.
    fn breaths(pace: Option<f32>, frames: u64) -> usize {
        let mut face = Face::new();
        face.light(Lit::of(true, "white", 3).unwrap());
        let lights: Vec<u32> = (0..frames)
            .map(|frame| {
                let at = 1_000 + frame * 20_000;
                face.breath(pace.map(|pace| {
                    let turns = at as f64 / pai_msgs::MOOD_BREATH_US as f64 * f64::from(pace);
                    (turns.fract(), pace)
                }));
                brightness(&face.render(Mood::Resting, 0, at, 48))
            })
            .skip(50)
            .collect();
        let (low, high) = (*lights.iter().min().unwrap(), *lights.iter().max().unwrap());
        let (under, over) = (low + (high - low) / 3, high - (high - low) / 3);
        let mut below = false;
        let mut rises = 0;
        for light in lights {
            if light <= under {
                below = true;
            } else if light >= over && below {
                below = false;
                rises += 1;
            }
        }
        rises
    }

    /// #1670: at rest the ring breathes the lamp's one breath: about one in
    /// 5.2 s at the plain pace, the same as with none given, about one in
    /// 4.2 s at the quickest and one in 7.4 s at the slowest.
    #[test]
    fn at_rest_the_ring_breathes_the_lamps_one_breath() {
        // A minute at fifty frames a second, after the first second.
        let frames = 3_050;
        let unset = breaths(None, frames);
        assert!((11..=12).contains(&unset), "{unset}");
        assert_eq!(breaths(Some(1.0), frames), unset);
        let quick = breaths(Some(pai_msgs::MOOD_PACE_QUICKEST), frames);
        assert!((14..=15).contains(&quick), "{quick}");
        let slow = breaths(Some(0.7), frames);
        assert!((8..=9).contains(&slow), "{slow}");
    }

    /// #1670: the resting breath is where the given phase says: out at 0,
    /// in at a half, whatever the clock.
    #[test]
    fn the_resting_breath_is_at_the_phase_it_is_given() {
        let held = |phase: f64| {
            let mut face = Face::new();
            face.light(Lit::of(true, "white", 3).unwrap());
            face.breath(Some((phase, 1.0)));
            // Long enough to ease in; the clock goes on, the phase stays.
            let frames = play(&mut face, Mood::Resting, 0, 1_000, 200);
            brightness(frames.last().unwrap())
        };
        let (out, half_in, full_in) = (held(0.0), held(0.25), held(0.5));
        assert!(
            out < half_in && half_in < full_in,
            "{out} {half_in} {full_in}"
        );
        assert_eq!(held(1.0 - 1e-9), out);
    }

    /// Blinks in a minute and a half at rest with the eye, at `pace`.
    fn blinks(pace: f32) -> usize {
        let mut face = Face::new();
        face.light(Lit::of(true, "white", 3).unwrap());
        face.eye(true);
        face.breath(Some((0.0, pace)));
        let lights: Vec<u32> = play(&mut face, Mood::Resting, 0, 1_000, 4_550)[50..]
            .iter()
            .map(brightness)
            .collect();
        let mut sorted = lights.clone();
        sorted.sort_unstable();
        let usual = sorted[sorted.len() / 2];
        let dim: Vec<bool> = lights.iter().map(|light| *light * 10 < usual * 7).collect();
        dim.windows(2).filter(|pair| !pair[0] && pair[1]).count()
    }

    /// #1670: the eye's blinks at rest come sooner at a quicker pace and
    /// later at a slower one, and stay brief: a blink is not slowed.
    #[test]
    fn at_rest_the_eye_blinks_at_the_lamps_pace() {
        let (slow, plain, quick) = (
            blinks(0.7),
            blinks(1.0),
            blinks(pai_msgs::MOOD_PACE_QUICKEST),
        );
        assert!(slow < plain && plain < quick, "{slow} {plain} {quick}");
    }

    /// The ring refuses a speaking frame after the privacy switch closes.
    #[test]
    fn a_speaking_frame_is_refused_once_the_privacy_switch_closes() {
        use pai_ipc::monotonic_us;
        use pai_ring::{ChannelCeiling, FrameSink, GuardedRing};
        use pai_turn_owner::{
            AdmissionState, CaptureState, Controller, MonoTime, OutputKind, Permission,
        };
        let now = || MonoTime::from_micros(monotonic_us());
        let boot = crate::test_rig::new_boot().unwrap();
        let mut controller = Controller::new(boot, now());
        controller
            .set_microphone_permission(now(), Permission::Allowed)
            .unwrap();
        let until = MonoTime::from_micros(now().as_micros() + 500_000);
        controller
            .set_capture(now(), CaptureState::RetainingUntil(until))
            .unwrap();
        controller
            .set_admission(now(), AdmissionState::OpenUntil(until))
            .unwrap();
        let owner = controller
            .admit(now(), pai_turn_owner::AdmittedInput::NewTurn)
            .unwrap();
        controller.input_ended(now(), owner).unwrap();
        let plan = controller
            .plan_output(now(), owner, OutputKind::Light, None)
            .unwrap();
        let permit = controller.issue_output(now(), plan, 100_000).unwrap();
        struct Counted(std::sync::Arc<std::sync::atomic::AtomicUsize>);
        impl FrameSink for Counted {
            fn write_frame(&mut self, _: &pai_ring::EncodedFrame) -> std::io::Result<()> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            }
        }
        let writes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut ring = GuardedRing::new(Counted(writes.clone()), boot).unwrap();
        ring.install_authority(controller.snapshot(now()).unwrap())
            .unwrap();
        let mut face = Face::new();
        let pixels = face.render(Mood::Speaking, 120, monotonic_us(), 40);
        let ceiling = ChannelCeiling::new(40).unwrap();
        // Permitted: the speaking face is written.
        assert!(ring.show(&pixels, ceiling, permit).is_ok());
        // The switch closes: the same frame is refused.
        controller
            .set_microphone_permission(now(), Permission::Denied)
            .unwrap();
        ring.install_authority(controller.snapshot(now()).unwrap())
            .unwrap();
        let written = writes.load(std::sync::atomic::Ordering::SeqCst);
        assert!(ring.show(&pixels, ceiling, permit).is_err());
        // Refused: no speaking frame is written (only the guard's own black,
        // if it blanks the ring as the switch closes).
        let tinted = pixels.map(|pixel| pixel != pai_ring::Rgb::BLACK);
        assert!(tinted.iter().any(|lit| *lit));
        assert!(
            writes.load(std::sync::atomic::Ordering::SeqCst) <= written + 1,
            "nothing written under privacy but black"
        );
    }

    /// #1362's one dip: a level lower, as a share of the light's own glow.
    #[test]
    fn one_step_down_is_the_next_level_or_half_the_lowest() {
        let share = |level| Lit::of(true, "white", level).unwrap().step_down_share();
        assert_eq!(share(1), 0.5);
        for level in 2..=LEVELS {
            let index = usize::from(level) - 1;
            assert_eq!(share(level), LEVEL_GLOW[index - 1].0 / LEVEL_GLOW[index].0);
            assert!((0.2..1.0).contains(&share(level)), "{level}");
        }
    }

    /// A paired computer's own pixels (docs/control.md, `light` with `rgb`
    /// or `pixels`) are drawn as given at rest, each channel scaled to the
    /// frame's ceiling; a turn's face draws over them, and they come back
    /// at rest; none, the face as before.
    #[test]
    fn a_lights_own_pixels_are_drawn_at_rest_under_the_ceiling() {
        let mut face = Face::default();
        let mut given = [[0u8; 3]; PIXEL_COUNT];
        given[0] = [255, 0, 0];
        given[5] = [0, 255, 128];
        given[31] = [255, 255, 255];
        face.pixels(Some(&given));
        let drawn = face.render(Mood::Resting, 0, 1_000_000, 120);
        // Every pixel as the light gave it, pixel 0 too: no camera mark
        // keeps it apart any more.
        assert_eq!(drawn[0], Rgb::new(120, 0, 0));
        assert_eq!(drawn[5], Rgb::new(0, 120, 60));
        assert_eq!(drawn[31], Rgb::new(120, 120, 120));
        assert_eq!(drawn[1], Rgb::BLACK);
        // At night's ceiling, the same pixels dimmer, never over it.
        let night = face.render(Mood::Resting, 0, 1_100_000, 40);
        assert_eq!(night[31], Rgb::new(40, 40, 40));
        // A turn's face is its own.
        let listening = face.render(Mood::Listening, 0, 1_200_000, 120);
        assert_ne!(listening, drawn);
        assert_eq!(face.render(Mood::Resting, 0, 1_300_000, 120), drawn);
        // Not the ring's count: none.
        face.pixels(Some(&given[..31]));
        assert_ne!(face.render(Mood::Resting, 0, 1_400_000, 120), drawn);
        face.pixels(None);
        assert_ne!(face.render(Mood::Resting, 0, 1_500_000, 120), drawn);
    }

    /// A tap's listening face goes over a light's pixels for its window and the settle back, and
    /// then they are drawn again: one tap doesn't end them for as long as the ring runs.
    /// An act that drew its own light gives the ring back, and a feeling shows: its light comes over the act's, and the
    /// person's light under both isn't seen in between (Mood 2 on #12964, 26 Dec).
    #[test]
    fn a_feeling_after_a_lights_own_pixels_comes_over_them() {
        let mut face = Face::new();
        face.light(Lit::of(true, "white", 2).unwrap());
        for frame in 0..100_u64 {
            face.render(Mood::Resting, 0, frame * 20_000, 120);
        }
        face.pixels(Some(&[[0, 0, 160]; PIXEL_COUNT]));
        for frame in 100..150_u64 {
            face.render(Mood::Resting, 0, frame * 20_000, 120);
        }
        let kind = PatternKind::Breathe;
        let pattern = LightPattern {
            kind,
            period_ms: 5_000,
            low: 1,
            beat_ms: None,
            high_us: None,
        };
        face.pixels(None);
        face.light(Lit::of(true, "warm", 2).unwrap());
        face.pattern(Some((pattern, 3_000_000)));
        face.fade(Some(1_600), 3_000_000);
        face.feels(Some(FeltKind::Amused.dials()));
        face.feeling(true);
        let blue = |frame: [Rgb; PIXEL_COUNT]| frame[0].blue;
        let film: Vec<u8> = (150..200_u64)
            .map(|frame| blue(face.render(Mood::Resting, 0, frame * 20_000, 120)))
            .collect();
        // Blue from the act's pixels down to a warm light's, with no jump: 5 % of its way at most in a frame of 20 ms.
        assert!(film[0] >= 65, "{film:?}");
        let falls = |two: &[u8]| two[1] <= two[0] && two[0] - two[1] <= 8;
        assert!(film.windows(2).all(falls), "{film:?}");
        assert!(film[49] < 12, "{film:?}");
    }

    #[test]
    fn a_lights_own_pixels_come_back_after_a_tap() {
        let mut face = Face::default();
        let mut given = [[0u8; 3]; PIXEL_COUNT];
        given[5] = [0, 255, 128];
        face.pixels(Some(&given));
        let drawn = face.render(Mood::Resting, 0, 1_000_000, 120);
        face.hum_frame(1, 1_100_000);
        let over = 1_100_000 + TAP_LISTENS_US;
        assert_ne!(face.render(Mood::Resting, 0, 1_200_000, 120), drawn);
        assert_ne!(face.render(Mood::Resting, 0, over + 1, 120), drawn);
        assert_eq!(face.render(Mood::Resting, 0, over + SETTLE_US, 120), drawn);
    }

    /// The one physical bound on a computer's pixels: a blink faster than
    /// three flashes a second is held to that pace by the ring; a slow one,
    /// a small change and a single pixel's blink are drawn as asked.
    #[test]
    fn a_computers_blink_is_held_to_three_flashes_a_second() {
        let white = [[255u8; 3]; PIXEL_COUNT];
        let dark = [[0u8; 3]; PIXEL_COUNT];
        let mut face = Face::default();
        // Ten frames a second, white and dark in turn, for two seconds.
        let mut swings = 0;
        let mut last = None;
        for step in 0..20u64 {
            face.pixels(Some(if step % 2 == 0 { &white } else { &dark }));
            let drawn = face.render(Mood::Resting, 0, 1_000_000 + step * 100_000, 120);
            if last.is_some_and(|last| last != drawn) {
                swings += 1;
            }
            last = Some(drawn);
        }
        // At most six swings (three flashes) in each second.
        assert!(swings <= 12, "{swings} swings in 2 s");
        assert!(swings >= 6, "{swings}: it still blinks, at the limit");
        // A blink at two a second (four swings a second) is drawn as asked.
        let mut face = Face::default();
        let mut swings = 0;
        let mut last = None;
        for step in 0..8u64 {
            face.pixels(Some(if step % 2 == 0 { &white } else { &dark }));
            let drawn = face.render(Mood::Resting, 0, 1_000_000 + step * 250_000, 120);
            if last.is_some_and(|last| last != drawn) {
                swings += 1;
            }
            last = Some(drawn);
        }
        assert_eq!(swings, 7);
        // One pixel blinking fast is not a flash of the ring.
        let mut one = dark;
        one[3] = [255, 255, 255];
        let mut face = Face::default();
        let mut changes = 0;
        let mut last = None;
        for step in 0..20u64 {
            face.pixels(Some(if step % 2 == 0 { &one } else { &dark }));
            let drawn = face.render(Mood::Resting, 0, 1_000_000 + step * 50_000, 120);
            if last.is_some_and(|last| last != drawn) {
                changes += 1;
            }
            last = Some(drawn);
        }
        assert_eq!(changes, 19);
    }

    #[test]
    fn a_saturated_red_flash_counts_however_dim() {
        let mut dim_red = [[0u8; 3]; PIXEL_COUNT];
        for pixel in dim_red.iter_mut().take(16) {
            *pixel = [140, 0, 0];
        }
        let dark = [[0u8; 3]; PIXEL_COUNT];
        assert!(saturated_red(&wrap(&dim_red), 255) && !saturated_red(&wrap(&dark), 255));
        // Under a tenth of the ring's brightness, but red: still limited.
        assert!(mean_brightness(&wrap(&dim_red)) < SWING_SHARE);
        let mut face = Face::default();
        let mut swings = 0;
        let mut last = None;
        for step in 0..20u64 {
            face.pixels(Some(if step % 2 == 0 { &dim_red } else { &dark }));
            let drawn = face.render(Mood::Resting, 0, 1_000_000 + step * 100_000, 120);
            if last.is_some_and(|last| last != drawn) {
                swings += 1;
            }
            last = Some(drawn);
        }
        assert!(swings <= 12, "{swings}");
    }

    /// The swings of the ring's light drawn at rest, as the flash bound
    /// counts them: its brightness turning back by a swing's share or more
    /// from the last peak or trough.
    fn turns(frames: &[[Rgb; PIXEL_COUNT]], ceiling: u8) -> usize {
        let mut count = 0;
        let mut turn = None::<(f32, f32)>;
        for frame in frames {
            let share = brightness_share(frame, ceiling);
            let (at, extreme) = *turn.get_or_insert((share, share));
            let rising = extreme >= at;
            if (rising && share >= extreme) || (!rising && share <= extreme) {
                turn = Some((at, share));
            } else if (share - extreme).abs() >= SWING_SHARE {
                count += 1;
                turn = Some((extreme, share));
            }
        }
        count
    }

    /// Thirteen's first P2 on #4943: a computer's pixels alternating with a
    /// named light, each frame a new request, are held to three flashes a
    /// second like a blink of pixels alone; the bound follows the frame
    /// drawn, whatever drew it.
    #[test]
    fn pixels_alternating_with_a_named_light_are_held_too() {
        let white = [[255u8; 3]; PIXEL_COUNT];
        let mut face = Face::default();
        let mut drawn = Vec::new();
        for step in 0..40u64 {
            face.pixels((step % 2 == 0).then_some(&white[..]));
            drawn.push(face.render(Mood::Resting, 0, 1_000_000 + step * 50_000, 120));
        }
        let swings = turns(&drawn, 120);
        assert!(swings <= 12, "{swings} swings in 2 s");
        assert!(swings >= 6, "{swings}: it still blinks, at the limit");
    }

    /// Thirteen's second P2 on #4943: a ramp of small steps up and down,
    /// each under a swing's share, is a flash all the same: held to three a
    /// second. A fade one way only is drawn as asked.
    #[test]
    fn a_ramp_of_small_steps_is_held_and_a_fade_one_way_is_not() {
        let grey = |level: u8| [[level; 3]; PIXEL_COUNT];
        let ramp = [0u8, 0x18, 0x30, 0x48, 0x30, 0x18];
        let mut face = Face::default();
        let mut drawn = Vec::new();
        for step in 0..80u64 {
            face.pixels(Some(&grey(ramp[step as usize % ramp.len()])[..]));
            drawn.push(face.render(Mood::Resting, 0, 1_000_000 + step * 25_000, 120));
        }
        let swings = turns(&drawn, 120);
        assert!(swings <= 12, "{swings} swings in 2 s");
        // Dark to full white in a quarter of a second: every step drawn.
        let mut face = Face::default();
        let mut last = None;
        let mut changes = 0;
        for step in 0..=10u64 {
            let level = (step * 25) as u8;
            face.pixels(Some(&grey(level)[..]));
            let frame = face.render(Mood::Resting, 0, 1_000_000 + step * 25_000, 120);
            if last.is_some_and(|last| last != frame) {
                changes += 1;
            }
            last = Some(frame);
        }
        assert_eq!(changes, 10);
    }

    fn wrap(given: &[[u8; 3]; PIXEL_COUNT]) -> [Rgb; PIXEL_COUNT] {
        given.map(|[r, g, b]| Rgb::new(r, g, b))
    }

    /// The resting light with each feeling (the PM's 13:35 on #12464): lively
    /// breathes deeper than calm and low smaller, at every level a person may
    /// set but the lowest, where lively has no room under it; and none ever
    /// shows a pixel brighter than calm's brightest.
    #[test]
    fn a_feeling_changes_how_deep_the_resting_light_breathes_and_never_brightens_it() {
        let swing = |level: u8, felt: Option<Dials>| {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", level).unwrap());
            face.feels(felt);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for frame in 0..1_300_u64 {
                let phase = (frame as f64 * 0.02 / 5.2).fract();
                face.breath(Some((phase, 1.0)));
                let shown = face.render(Mood::Resting, 0, 1_000_000 + frame * 20_000, 120);
                if frame > 300 {
                    let red = shown.iter().map(|pixel| f32::from(pixel.red)).sum::<f32>()
                        / PIXEL_COUNT as f32;
                    (low, high) = (low.min(red), high.max(red));
                }
            }
            (low, high)
        };
        for level in 1..=LEVELS {
            let calm = swing(level, None);
            let lively = swing(level, Some(FeltKind::Excited.dials()));
            let low = swing(level, Some(FeltKind::Sad.dials()));
            println!("{level}: calm {calm:.1?} lively {lively:.1?} low {low:.1?}");
            let deep = |(low, high): (f32, f32)| high - low;
            assert!(lively.1 <= calm.1 + 0.5 && low.1 <= calm.1, "{level}");
            assert!(deep(low) < 0.6 * deep(calm), "{level}");
            if level > 1 {
                assert!(deep(lively) > 1.3 * deep(calm), "{level}");
            } else {
                assert!((deep(lively) - deep(calm)).abs() < 1.0);
            }
            // One with the energy of rest breathes as calm does.
            assert_eq!(
                swing(level, Some(FeltKind::Curious.dials())),
                calm,
                "{level}"
            );
        }
    }

    /// While the lamp speaks (the PM's 23:49 on #12464, 23 Dec: joy couldn't
    /// be seen in its light): a warm feeling is warmer than the plain face and
    /// a cold one cooler, none asks for more light than the listening face's colour
    /// does, it still follows the voice, and a feeling that comes in the
    /// middle of an answer eases in over it.
    #[test]
    fn the_speaking_light_takes_the_colour_of_what_the_lamp_feels() {
        let kinds: Vec<Option<Dials>> = std::iter::once(None)
            .chain(FeltKind::NAMED.map(|(kind, _)| Some(kind.dials())))
            .collect();
        let sum = |tint: [f32; 3]| tint.iter().sum::<f32>();
        let blue_to_red = |felt: Option<Dials>| speaking(felt).0[2] / speaking(felt).0[0];
        let plain = blue_to_red(None);
        assert!(blue_to_red(Some(FeltKind::Happy.dials())) < plain / 2.0);
        assert!(blue_to_red(Some(FeltKind::Sad.dials())) > plain * 2.0);
        for one in &kinds {
            let (tint, least) = speaking(*one);
            assert!(sum(tint) <= 0.50 + 0.85 + 1.0 + 0.001, "{one:?}");
            assert!((0.1..=0.5).contains(&least), "{one:?}");
            let mut face = Face::new();
            face.feels(*one);
            play(&mut face, Mood::Speaking, 0, 1_000, 200);
            let quiet = brightness(&face.render(Mood::Speaking, 0, 4_080_000, 48));
            play(&mut face, Mood::Speaking, 255, 4_100_000, 60);
            let loud = brightness(&face.render(Mood::Speaking, 255, 5_320_000, 48));
            assert!(loud > quiet * 3 / 2, "{one:?}: {quiet} to {loud}");
        }
        let mut face = Face::new();
        play(&mut face, Mood::Speaking, 200, 1_000, 200);
        face.feels(Some(FeltKind::Sad.dials()));
        let blue = |face: &mut Face, at_us: u64| {
            let shown = face.render(Mood::Speaking, 200, at_us, 120);
            shown.iter().map(|pixel| u32::from(pixel.blue)).sum::<u32>()
        };
        let mut last = blue(&mut face, 4_021_000);
        let first = last;
        for step in 1..=150_u64 {
            let now = blue(&mut face, 4_021_000 + step * 20_000);
            // It turns over, and is never cut: the gesture in one frame was a sixth of the strip's whole range.
            assert!(now.abs_diff(last) <= 120 * PIXEL_COUNT as u32 / 8, "{step}");
            last = now;
        }
        assert!(last > first * 2, "{first} to {last}");
    }

    /// "I'll turn my light down for you" (the PM's 04:46 on #12464, 24 Dec): the words themselves are drawn dimmer, with
    /// no jump, still following the voice, and come back once the light is given back. No other face changes.
    #[test]
    fn the_speaking_light_goes_down_when_the_lamp_turned_it_down() {
        let mut face = Face::new();
        play(&mut face, Mood::Speaking, 255, 1_000, 200);
        let full = brightness(&face.render(Mood::Speaking, 255, 4_001_000, 48));
        face.dims_words(true);
        let mut last = full;
        for step in 1..=300_u64 {
            let at_us = 4_001_000 + step * 20_000;
            let now = brightness(&face.render(Mood::Speaking, 255, at_us, 48));
            assert!(now.abs_diff(last) <= full / 10, "{step}: {last} to {now}");
            last = now;
        }
        assert!(last * 2 < full && last * 4 > full, "{full} to {last}");
        play(&mut face, Mood::Speaking, 0, 10_021_000, 60);
        let quiet = brightness(&face.render(Mood::Speaking, 0, 11_221_000, 48));
        assert!(quiet > 0 && quiet < last, "{quiet} to {last}");
        face.dims_words(false);
        play(&mut face, Mood::Speaking, 255, 11_241_000, 300);
        let back = brightness(&face.render(Mood::Speaking, 255, 17_241_000, 48));
        assert!(back * 10 > full * 8, "{full} to {back}");
        for mood in [Mood::Resting, Mood::Listening, Mood::Thinking] {
            let (mut plain, mut dims) = (Face::new(), Face::new());
            dims.dims_words(true);
            assert_eq!(
                play(&mut plain, mood, 120, 1_000, 60),
                play(&mut dims, mood, 120, 1_000, 60)
            );
        }
    }

    /// One breath of a light shown as what the lamp feels, or as anybody's: each frame's pixels, settled.
    fn breath_of(colour: &str, kind: FeltKind, feeling: bool) -> Vec<[Rgb; PIXEL_COUNT]> {
        let mut face = Face::new();
        face.light(Lit::of(true, colour, 2).unwrap());
        let pattern = LightPattern {
            kind: PatternKind::Breathe,
            period_ms: 5_200,
            low: 1,
            beat_ms: None,
            high_us: None,
        };
        face.pattern(Some((pattern, 1_000_000)));
        face.feels(Some(kind.dials()));
        face.feeling(feeling);
        (0..520_u64)
            .map(|frame| face.render(Mood::Resting, 0, 1_000_000 + frame * 20_000, 120))
            .skip(260)
            .collect()
    }

    /// The frames at which the ring's light begins a rise of more than a sixth of all it does in the film, and of a step
    /// in each pixel.
    fn beats(film: &[[Rgb; PIXEL_COUNT]]) -> Vec<usize> {
        let light = |frame: &[Rgb; PIXEL_COUNT]| frame.iter().map(|p| f32::from(p.green)).sum();
        let all: Vec<f32> = film.iter().map(light).collect();
        let (least, most) = all.iter().fold((f32::MAX, 0.0_f32), |(least, most), now| {
            (least.min(*now), most.max(*now))
        });
        let deep = ((most - least) / 6.0).max(PIXEL_COUNT as f32);
        let (mut rises, mut low, mut high, mut up) = (Vec::new(), all[0], all[0], false);
        for (at, now) in all.into_iter().enumerate() {
            (low, high) = (low.min(now), high.max(now));
            if !up && now > low + deep {
                rises.push(at);
                (up, high) = (true, now);
            } else if up && now < high - deep {
                (up, low) = (false, now);
            }
        }
        rises
    }

    #[test]
    fn a_start_opens_and_a_cold_recoil_stays_low_even_on_orange() {
        for colour in ["orange", "warm"] {
            let start = breath_of(colour, FeltKind::Surprised, true);
            let recoil = breath_of(colour, FeltKind::Scared, true);
            let ceiling = |film: &[[Rgb; PIXEL_COUNT]], pixel: usize| {
                film.iter().map(|frame| frame[pixel].green).max().unwrap()
            };
            assert!(ceiling(&start, 0) > ceiling(&recoil, 0), "{colour}");
            assert!(ceiling(&recoil, PIXEL_COUNT / 2) > ceiling(&recoil, 0));
        }
    }

    #[test]
    fn the_voice_lifts_the_feelings_shape_without_a_light_request() {
        let film = |kind: FeltKind| {
            let mut face = Face::new();
            face.feels(Some(kind.dials()));
            (0..260_u64)
                .map(|i| {
                    face.breath(Some((i as f64 / 260.0, 1.0)));
                    face.render(Mood::Speaking, 180, i * 20_000, 120)
                })
                .collect::<Vec<_>>()
        };
        // Both pull the light down. One folds toward the foot, the other stays even.
        let shy = film(FeltKind::Shy);
        let sleepy = film(FeltKind::Sleepy);
        let bottom = PIXEL_COUNT / 2;
        assert!(shy[180][bottom].red > shy[180][0].red);
        assert!(sleepy[180][0].red > shy[180][0].red);
        // The mouth is at the foot of both ([`mouth`]). Under it the one's motion is even all around, the other's is not.
        let uneven = |kind: FeltKind| {
            let shape = Shape::of(kind.dials());
            (shape.rise(0.5, 0.0) - shape.rise(0.5, PI)).abs()
        };
        assert!(uneven(FeltKind::Sleepy) < 0.01 && uneven(FeltKind::Shy) > 0.2);
        let curious = film(FeltKind::Curious);
        // Just above the corners of a wide mouth.
        let (right, left) = (PIXEL_COUNT / 4 - 2, PIXEL_COUNT * 3 / 4 + 2);
        // The mint point crosses the crown, then the breath carries on.
        assert!(curious[6][left].green > curious[6][right].green);
        assert!(curious[45][right].green > curious[45][left].green);
        assert!(curious[195][right].red < curious[195][left].red);
        // A start opens evenly, a cold recoil moves across the lower half.
        let start = film(FeltKind::Surprised);
        let cold = film(FeltKind::Scared);
        let sides = |p: &[Rgb; PIXEL_COUNT]| i16::from(p[right].blue) - i16::from(p[left].blue);
        assert!(start.iter().all(|p| sides(p).abs() <= 1));
        assert!(cold.iter().any(|p| sides(p) > 1));
        assert!(cold.iter().any(|p| sides(p) < -1));
    }

    /// A feeling mostly comes after the first word. It turns the light over, and never cuts it.
    #[test]
    fn a_feeling_that_comes_in_mid_sentence_brings_its_gesture_without_a_jump() {
        for (kind, name) in FeltKind::NAMED {
            let mut face = Face::new();
            play(&mut face, Mood::Speaking, 200, 0, 200);
            face.feels(Some(kind.dials()));
            let channels = |face: &mut Face, at_us: u64| {
                let shown = face.render(Mood::Speaking, 200, at_us, 120);
                let sum = |of: fn(&Rgb) -> u8| shown.iter().map(|p| u32::from(of(p))).sum::<u32>();
                [sum(|p| p.red), sum(|p| p.green), sum(|p| p.blue)]
            };
            let mut last = channels(&mut face, 4_000_000);
            for step in 1..=150_u64 {
                let now = channels(&mut face, 4_000_000 + step * 20_000);
                for (now, last) in now.iter().zip(last) {
                    assert!(
                        now.abs_diff(last) <= 120 * PIXEL_COUNT as u32 / 8,
                        "{name}: {step}"
                    );
                }
                last = now;
            }
        }
    }

    #[test]
    fn the_opening_is_as_bright_as_its_words_at_any_level() {
        let film = |level: u8, kind: FeltKind| {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", level).unwrap());
            (0..100)
                .map(|i| {
                    // The worker refreshes the dials every pass.
                    face.feels(Some(kind.dials()));
                    face.render(Mood::Speaking, 180, i * 20_000, 30)
                })
                .collect::<Vec<_>>()
        };
        for (kind, name) in FeltKind::NAMED {
            let low = film(1, kind);
            // Its first frames still come out of the light at rest.
            assert!(low[50..] == film(5, kind)[50..], "{name}");
            assert!(low.iter().all(|p| !saturated_red(p, 30)), "{name}");
        }
        // The four lively warm ones share the smile. Their mouths are each their own.
        let smile = |kind: FeltKind| {
            (0..100).flat_map(move |i| {
                let gesture = Opening::new(kind.dials(), i as f32 * 0.02, 1.0, 1.0);
                (0..PIXEL_COUNT)
                    .flat_map(move |p| gesture.at(TAU * p as f32 / PIXEL_COUNT as f32, 1.0))
            })
        };
        for other in [FeltKind::Excited, FeltKind::Amused, FeltKind::Playful] {
            assert!(
                { smile(FeltKind::Happy).zip(smile(other)) }.all(|(a, b)| (a - b).abs() < 0.03)
            );
        }
    }

    #[test]
    fn the_gesture_begins_when_the_voice_and_feeling_meet() {
        // One reply changes its mind mid-sentence. The other only just
        // acquired the same feeling. Neither waits for a resting light.
        let mut changing = Face::new();
        let mut fresh = Face::new();
        let shy = Some(FeltKind::Shy.dials());
        for i in 0..200 {
            changing.feels(Some(FeltKind::Curious.dials()));
            changing.render(Mood::Speaking, 160, i * 20_000, 30);
            fresh.render(Mood::Speaking, 160, i * 20_000, 30);
        }
        for face in [&mut changing, &mut fresh] {
            face.feels(shy);
            face.render(Mood::Speaking, 160, 4_000_000, 30);
            face.feels(shy);
            face.render(Mood::Speaking, 160, 4_020_000, 30);
            assert_eq!(face.opening_us, Some(4_000_000));
            face.render(Mood::Listening, 160, 4_040_000, 30);
            assert_eq!(face.opening_us, None);
            face.render(Mood::Speaking, 160, 4_060_000, 30);
            assert_eq!(face.opening_us, Some(4_060_000));
            face.feels(None);
            assert_eq!(face.opening_us, None);
        }
    }

    #[test]
    fn words_with_a_feeling_keep_the_flash_bound_and_a_falling_cap() {
        for (kind, name) in FeltKind::NAMED {
            let mut face = Face::new();
            face.feels(Some(kind.dials()));
            let mut draw = |i: u64, ceiling: u8| {
                let level = if i % 10 < 5 { 255 } else { 0 };
                face.render(Mood::Speaking, level, i * 20_000, ceiling)
            };
            let frames = (0..150).map(|i| draw(i, 120)).collect::<Vec<_>>();
            assert!(
                frames
                    .windows(50)
                    .all(|w| turns(w, 120) <= usize::from(FLASHES_A_SECOND) * 2),
                "{name}"
            );
            for i in 150..200 {
                for p in draw(i, 20) {
                    assert!(p.red.max(p.green).max(p.blue) <= 20, "{name}");
                }
            }
        }
    }

    /// A lively feeling beats, about once a second, and twice with all the energy there is; one no livelier than at
    /// rest goes up and down once. So scared and sad, both cold and low, or surprised and confused, both white, don't
    /// move alike. In one breath, of 5.2 s.
    #[test]
    fn a_lively_feeling_beats_and_a_quiet_one_breathes() {
        for (kind, many) in [
            (FeltKind::Excited, 8),
            (FeltKind::Happy, 4),
            (FeltKind::Surprised, 4),
            (FeltKind::Scared, 4),
            (FeltKind::Playful, 4),
            (FeltKind::Amused, 4),
            (FeltKind::Curious, 0),
            (FeltKind::Confused, 1),
            (FeltKind::Sad, 1),
            (FeltKind::Shy, 1),
        ] {
            let film = breath_of("white", kind, true);
            let seen = beats(&film).len();
            assert!(
                seen.abs_diff(many) <= usize::from(many > 1),
                "{kind:?}: {seen} of {many}"
            );
        }
    }

    /// A laugh comes in bursts: from its first moment four quick beats over half a breath, and then it rests, also while
    /// its light fades in. The beats are nearly as deep as with no fade: a fade is over the ring as it was, and no brake on
    /// the light's own motion.
    #[test]
    fn a_laugh_begins_with_its_beats_and_then_rests() {
        let film = |fade_ms: Option<u32>| -> Vec<[Rgb; PIXEL_COUNT]> {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", 1).unwrap());
            for frame in 0..100_u64 {
                face.render(Mood::Resting, 0, frame * 20_000, 120);
            }
            let kind = PatternKind::Breathe;
            let pattern = LightPattern {
                kind,
                period_ms: 5_000,
                low: 1,
                beat_ms: None,
                high_us: None,
            };
            face.light(Lit::of(true, "warm", 2).unwrap());
            face.pattern(Some((pattern, 2_000_000)));
            face.fade(fade_ms, 2_000_000);
            face.feels(Some(FeltKind::Amused.dials()));
            face.feeling(true);
            (100..350_u64)
                .map(|frame| face.render(Mood::Resting, 0, frame * 20_000, 120))
                .collect()
        };
        let swing = |film: &[[Rgb; PIXEL_COUNT]]| {
            let light =
                |frame: &[Rgb; PIXEL_COUNT]| frame.iter().map(|p| u32::from(p.green)).sum::<u32>();
            let all: Vec<u32> = film.iter().map(light).collect();
            all.iter().max().unwrap() - all.iter().min().unwrap()
        };
        let (plain, faded) = (film(None), film(Some(1_600)));
        for film in [&plain, &faded] {
            // 2.5 s of beats, then 2.5 s of rest.
            assert_eq!(beats(&film[..125]).len(), 4);
            assert!(swing(&film[150..]) * 8 < swing(&film[..125]), "it rests");
        }
        assert!(
            swing(&faded[60..125]) * 10 >= swing(&plain[60..125]) * 9,
            "{} {}",
            swing(&faded[60..125]),
            swing(&plain[60..125])
        );
    }

    /// A light the lamp turned to its lowest breathes with a feeling, and at no moment is the ring brighter than that light
    /// is at rest: also beside somebody asleep. One chosen at 2 or more needs no such care.
    #[test]
    fn a_feeling_makes_a_light_turned_down_no_brighter() {
        let sum = |film: &[[Rgb; PIXEL_COUNT]]| -> Vec<u32> {
            let light = |p: &Rgb| u32::from(p.red) + u32::from(p.green) + u32::from(p.blue);
            film.iter().map(|f| f.iter().map(light).sum()).collect()
        };
        let film = |kind: FeltKind, feels: bool| -> Vec<[Rgb; PIXEL_COUNT]> {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", if feels { 2 } else { 1 }).unwrap());
            if feels {
                let pattern = LightPattern {
                    kind: PatternKind::Breathe,
                    period_ms: 5_200,
                    low: 1,
                    beat_ms: None,
                    high_us: None,
                };
                face.pattern(Some((pattern, 1_000_000)));
                face.feels(Some(kind.dials()));
            }
            face.feeling(feels);
            face.chosen(feels.then_some(1));
            (0..780_u64)
                .map(|frame| face.render(Mood::Resting, 0, 1_000_000 + frame * 20_000, 30))
                .skip(260)
                .collect()
        };
        let rest = sum(&film(FeltKind::Happy, false));
        let most = *rest.iter().max().unwrap();
        for (kind, name) in FeltKind::NAMED {
            let seen = sum(&film(kind, true));
            assert!(*seen.iter().max().unwrap() <= most, "{name}");
            assert!(seen.iter().min() < seen.iter().max(), "{name} is still");
        }
        assert!((Lit::of(true, "warm", 4).unwrap().breathes_under(4) - 1.0).abs() < 1e-6);
    }

    /// From one colour to another the ring is never pale and bright in between: it goes down in the old one and up in the new
    /// one, which is there within a third of a second. Where nothing gets pale nothing waits.
    #[test]
    fn one_colour_goes_before_another_comes() {
        let most = |light: [f32; 3]| light.into_iter().fold(0.0, f32::max);
        let share = |light: [f32; 3]| {
            1.0 - light.into_iter().fold(f32::INFINITY, f32::min) / most(light).max(f32::EPSILON)
        };
        let lit = |colour: &str| Lit::of(true, colour, 4).unwrap();
        for (from, to) in [
            ("blue", "warm"),
            ("warm", "blue"),
            ("cyan", "red"),
            ("red", "cyan"),
            ("purple", "green"),
            ("green", "purple"),
            ("green", "pink"),
        ] {
            let mut face = Face::new();
            // The first pixel's shares, a frame each 20 ms.
            let mut shows = |light: &str, frames: std::ops::Range<u64>| -> Vec<[f32; 3]> {
                face.light(lit(light));
                let frame = |n| {
                    face.render(Mood::Resting, 0, n * 20_000, 30);
                    face.shown[0]
                };
                frames.map(frame).collect()
            };
            shows(from, 0..100);
            let film = shows(to, 100..150);
            let full = most(film[49]);
            let least = share(lit(from).tint).min(share(lit(to).tint));
            let pale = film.iter().filter(|shown| share(**shown) < 0.7 * least);
            let bright = pale.map(|shown| most(*shown) / full).fold(0.0, f32::max);
            assert!(bright < 0.4, "{from} {to}: pale at {bright}");
            assert!(
                film[17..].iter().all(|shown| most(*shown) > 0.85 * full),
                "{from} {to}"
            );
        }
        for (from, to) in [
            ("white", "warm"),
            ("warm", "white"),
            ("blue", "white"),
            ("white", "green"),
        ] {
            let room = room(lit(from).tint, lit(to).tint);
            assert!(room > 0.999, "{from} {to}: {room}");
        }
        let dim = lit("green").tint.map(|channel| channel * 0.1);
        assert!(
            room(lit("green").tint, dim) > 0.999,
            "one light in two brightnesses"
        );
        assert!(room([0.0; 3], dim) > 0.999, "from the dark");
    }

    /// Whatever a feeling is made of, it beats at most twice a second, also in its quickest breath.
    #[test]
    fn no_feeling_beats_more_than_twice_a_second() {
        let quickest_s = *LightPattern::BREATHE_MS.start() as f32 / 1_000.0;
        for comes in [Comes::Steady, Comes::Around, Comes::InBursts] {
            for energy in (0..=100_u8).map(|energy| f32::from(energy) / 100.0) {
                let felt = Dials {
                    comes,
                    ..Dials::new(energy, 0.0, 0.0)
                };
                let shape = Shape::of(felt);
                let run_s = quickest_s * (1.0 - 0.5 * shape.bursts);
                assert!(
                    shape.many / run_s <= 2.0,
                    "{felt:?}: {}",
                    shape.many / run_s
                );
            }
        }
    }

    /// Looking about and playing go round; joy, though it is toward somebody, moves as one.
    #[test]
    fn only_what_comes_around_goes_round() {
        for (kind, round) in [
            (FeltKind::Curious, true),
            (FeltKind::Playful, true),
            (FeltKind::Happy, false),
            (FeltKind::Excited, false),
            (FeltKind::Amused, false),
        ] {
            let film = breath_of("white", kind, true);
            let uneven = |frame: &[Rgb; PIXEL_COUNT]| {
                let all = frame.iter().map(|pixel| pixel.green);
                all.clone().max().unwrap() - all.min().unwrap() > 4
            };
            assert_eq!(film.iter().any(uneven), round, "{kind:?}");
        }
    }

    /// The light of a feeling says all it is made of: cold makes white cool; one that comes around has a bright side going round,
    /// away the breath draws in to the foot, and with neither the whole ring breathes as one. A colour somebody chose
    /// stays, and so does every light that isn't the feeling's own.
    #[test]
    fn a_feelings_own_light_has_its_warmth_and_its_direction() {
        let glow = |pixels: &[Rgb]| {
            let sum =
                |of: fn(&Rgb) -> u8| pixels.iter().map(|pixel| f32::from(of(pixel))).sum::<f32>();
            [
                sum(|pixel| pixel.red),
                sum(|pixel| pixel.green),
                sum(|pixel| pixel.blue),
            ]
        };
        // How much of the light is in the ring's lower half, over the breath and at its most in one frame.
        let foot = |film: &[[Rgb; PIXEL_COUNT]]| {
            let half = PIXEL_COUNT / 4..PIXEL_COUNT * 3 / 4;
            let share = |frame: &[Rgb; PIXEL_COUNT]| glow(&frame[half.clone()])[0] / glow(frame)[0];
            let all: Vec<f32> = film.iter().map(share).collect();
            (
                all.iter().sum::<f32>() / all.len() as f32,
                all.iter().copied().fold(0.0, f32::max),
            )
        };
        let blue_to_red = |film: &[[Rgb; PIXEL_COUNT]]| {
            let [red, _, blue] = glow(&film.concat());
            blue / red
        };
        let [curious, scared, confused] = [FeltKind::Curious, FeltKind::Scared, FeltKind::Confused]
            .map(|kind| breath_of("white", kind, true));
        let plain = breath_of("white", FeltKind::Scared, false);
        assert!(foot(&scared).0 > 0.58, "drawn in: {:?}", foot(&scared));
        let (mean, most) = foot(&curious);
        assert!(
            (mean - 0.5).abs() < 0.03 && most > 0.62,
            "goes round: {mean} {most}"
        );
        assert!(foot(&confused).1 < 0.55, "as one: {:?}", foot(&confused));
        assert!(blue_to_red(&scared) > 1.3 && blue_to_red(&confused) < 0.9);
        assert_eq!(
            plain,
            breath_of("white", FeltKind::Confused, false),
            "a skill's light"
        );
        assert_eq!(
            glow(&breath_of("red", FeltKind::Scared, true).concat())[1..],
            [0.0; 2]
        );
    }
}
