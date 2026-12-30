//! A lamp that reads as alive (task 36, #714): an idle layer that breathes
//! with the ring and now and then drifts a little, none of it while someone
//! works under the light; a sleep that noise does not break; and a small
//! stretch on waking. All of it is optional: a catalogue without `alive`
//! plans exactly what it planned before.
//!
//! Everything here is a function of the injected boot clock and the inputs
//! the engine was given. Nothing is random: a drift's size and timing come
//! from a fixed hash of how many drifts came before, so a replay is the same
//! every time.

use crate::Error;
use crate::catalogue::{Keyframe, add, blend, ease};
use pai_msgs::{
    BodyOffsets, ControlGesture, Faces, Gesture, HandHeld, ScheduleDue, ScheduleNotice, TouchEvent,
    TouchGesture, TouchSource, TouchState, Voice, VoiceMute,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::PI;

/// The ring's own resting breath (`crates/ring-loop/src/ring_face.rs`): its
/// phase is the boot clock's seconds within the hour over 5.2 s. The body,
/// reading the same clock, breathes with it and not against it.
pub const RING_BREATH_US: u64 = 5_200_000;
const RING_HOUR_US: u64 = 3_600_000_000;
/// Woken by a reflex the sleep rule does not wake for (a reminder said to an empty
/// room), the head stays up this long after the voice last did anything
/// before it bows again: up for the moment, not a nod between two words.
pub const UP_FOR_US: u64 = 30_000_000;
/// The idle layer's own bounds, the same as a rest clip's: small and slow.
const IDLE_REACH: f64 = 0.06;
const IDLE_SPEED: f64 = 0.06;
const IDLE_ACCELERATION: f64 = 0.12;
/// A stretch is a deliberate move and may be quicker, never a snap.
const WAKE_SPEED: f64 = 0.35;
const WAKE_ACCELERATION: f64 = 2.0;
/// Source observations, on either side of the beginning of the name.
const NAME_SPEECH_US: u64 = 2_000_000;
const MAX_PENDING_NAMES: usize = 16;
const MAX_SPEECH_OBSERVATIONS: usize = 128;

fn is_false(value: &bool) -> bool {
    !value
}

/// More energy, the same move larger; less, smaller (creature.md: "mood
/// changes the style of the same move, never adds randomness").
pub fn size(energy: f32) -> f64 {
    0.7 + 0.6 * f64::from(energy)
}

/// More energy, the same move quicker; less, slower. A factor on durations.
pub fn pace(energy: f32) -> f64 {
    1.25 - 0.5 * f64::from(energy)
}

/// The largest `size` and the quickest `pace` any energy can give, against
/// which every bound is checked, so that no energy can exceed one.
const SIZE_MOST: f64 = 1.3;
const PACE_QUICKEST: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Breath {
    /// One breath, in and out. The ring's is [`RING_BREATH_US`].
    pub period_us: u64,
    /// The offsets at the top of a breath in; nothing at the bottom.
    pub inhale: BodyOffsets,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drift {
    /// The shortest and the longest wait between one drift and the next.
    pub every_us: [u64; 2],
    /// How long one drift takes, eased at both ends.
    pub move_us: u64,
    /// Where a drift may end: each axis somewhere from `low` to `high`,
    /// which must hold zero between them.
    pub low: BodyOffsets,
    pub high: BodyOffsets,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkLight {
    /// A face taking at least this share of the picture is close.
    pub face_area: f32,
    /// A face whose middle stays within this share of the picture is still.
    pub still: f32,
    /// Close and still for this long is someone working under the light.
    pub still_us: u64,
    /// Still taken as working this long after the face was last close and
    /// still: a head bent over work is often no face at all.
    pub hold_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sleep {
    /// A sleeping name needs the voice owner's person-speech evidence.
    /// Omission preserves the original immediate name wake.
    #[serde(default, skip_serializing_if = "is_false")]
    pub name_requires_speech: bool,
    /// Into the sleeping pose over this long, eased.
    pub settle_us: u64,
    /// The sleeping pose, laid where the voice's resting posture would be.
    pub pose: BodyOffsets,
    /// The only movement while asleep.
    pub breath: Breath,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wake {
    /// The stretch, from and back to nothing, played as the sleeping pose
    /// lets go. Brightness is not used.
    pub keyframes: Vec<Keyframe>,
}

impl Wake {
    fn duration_us(&self) -> u64 {
        self.keyframes.last().map_or(0, |frame| frame.at_us)
    }

    fn sample(&self, elapsed_us: u64) -> BodyOffsets {
        let after = self
            .keyframes
            .partition_point(|frame| frame.at_us < elapsed_us);
        if after == 0 {
            return self.keyframes[0].offsets;
        }
        let Some(b) = self.keyframes.get(after) else {
            return self.keyframes[self.keyframes.len() - 1].offsets;
        };
        let a = self.keyframes[after - 1];
        blend(
            a.offsets,
            b.offsets,
            ease((elapsed_us - a.at_us) as f64 / (b.at_us - a.at_us) as f64),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alive {
    /// The voice's states in which the idle layer runs. Never speaking: the
    /// lamp keeps its head still while it talks (body.md, "A glance first").
    pub states: Vec<Voice>,
    /// How long the idle layer takes to come in and to go out.
    pub blend_us: u64,
    /// The energy the style of every move here is drawn from, 0 to 1. Where
    /// Mood runs, its liveliness moves it by up to a half either way (#1670,
    /// `Life::energy`).
    pub energy: f32,
    pub breath: Breath,
    pub drift: Drift,
    /// Someone close and still under the light stills the idle layer while
    /// they work. Absent: no work gate, the breath and drift go on with a
    /// person close and still (#5955, the lead, 10 Nov; the product has
    /// none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<WorkLight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep: Option<Sleep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake: Option<Wake>,
}

/// PARKED (#5955): the work light's gate, off on every lamp whatever its
/// catalogue says. An updated lamp keeps the `alive.work` its install wrote
/// in /etc/pai/expression/expression.json (install only writes the
/// product settings), so taking it out of the product's file (#5959) did not
/// reach it (lamp-52e6 on 11264, 10 Nov). With it off, someone close and
/// still under the light keeps the breath and drift going. To turn the gate
/// back on: set this to `true`; a catalogue's `alive.work` then works as
/// before, and `alive_engine.rs`'s PARKED (#5955) test comes back.
const WORK_GATE: bool = false;

/// PARKED (#12872, piece 4): the drift is off on every lamp whatever its
/// catalogue says, since an updated lamp keeps the `alive.drift` its install
/// wrote. It moved the head by a clock, and nothing the lamp saw, felt or
/// thought was behind it. The breath goes on. The first idle film decides:
/// then the drift's code goes, or this is `true` again and the PARKED
/// (#12872) tests with it.
const DRIFTS: bool = false;

fn wrong(why: impl Into<String>) -> Error {
    Error(format!("alive: {}", why.into()))
}

/// Only the head moves: the arm carries the light, and the body does not
/// take it from Expression.
fn head_only(offsets: BodyOffsets) -> bool {
    offsets.shoulder == 0.0 && offsets.elbow == 0.0
}

/// Smoothstep from rest to rest over `seconds`: its fastest speed is
/// 1.5 * delta / seconds and its largest acceleration 6 * delta / seconds².
fn smooth_within(delta: f64, seconds: f64, speed: f64, acceleration: f64) -> bool {
    1.5 * delta / seconds <= speed && 6.0 * delta / (seconds * seconds) <= acceleration
}

impl Breath {
    fn check(&self, name: &str) -> Result<(), Error> {
        self.inhale.check()?;
        if !(2_000_000..=20_000_000).contains(&self.period_us) {
            return Err(wrong(format!("{name} period must be 2..20 seconds")));
        }
        let seconds = self.period_us as f64 / 1e6;
        // A breath of `a` peaks at speed pi * a / T and acceleration
        // 2 * pi² * a / T²; checked at the largest size any energy gives
        // and the quickest pace.
        let seconds = seconds / f64::from(pai_msgs::MOOD_PACE_QUICKEST);
        if !head_only(self.inhale)
            || self.inhale.base_yaw != 0.0
            || self.inhale.values().iter().any(|value| {
                let most = value.abs() * SIZE_MOST;
                most > IDLE_REACH
                    || PI * most / seconds > IDLE_SPEED
                    || 2.0 * PI * PI * most / (seconds * seconds) > IDLE_ACCELERATION
            })
        {
            return Err(wrong(format!(
                "{name} moves the head only, at most 0.06 radians, slowly"
            )));
        }
        Ok(())
    }

    /// How far in the breath is at `now_us`, from 0 (out) to 1 (in), as the
    /// ring's: at the lamp's one breath's phase where Mood keeps it (#1670,
    /// `mood`), else the boot clock's seconds within the hour, over the period.
    pub fn share_at(&self, now_us: u64, mood: Option<f64>) -> f64 {
        let turns = mood.unwrap_or_else(|| {
            let seconds = (now_us % RING_HOUR_US) as f64 / 1e6;
            seconds / (self.period_us as f64 / 1e6)
        });
        0.5 - 0.5 * (2.0 * PI * turns).cos()
    }

    /// Where the breath is at `now_us`, as [`Self::share_at`] says.
    fn at(&self, now_us: u64, size: f64, mood: Option<f64>) -> BodyOffsets {
        add(
            BodyOffsets::ZERO,
            self.inhale,
            self.share_at(now_us, mood) * size,
        )
    }

    /// The fastest the breath moves on any axis, radians a second.
    fn speed(&self, size: f64) -> f64 {
        let largest = self
            .inhale
            .values()
            .iter()
            .fold(0.0_f64, |most, value| most.max(value.abs()));
        PI * largest * size / (self.period_us as f64 / 1e6)
    }
}

impl Alive {
    pub fn check(&self, limits: BodyOffsets) -> Result<(), Error> {
        if self.states.is_empty()
            || self.states.len() > 3
            || self.states.contains(&Voice::Speaking)
            || self
                .states
                .iter()
                .enumerate()
                .any(|(index, state)| self.states[..index].contains(state))
        {
            return Err(wrong(
                "states are 1..3 distinct voice states, never speaking",
            ));
        }
        if !(100_000..=350_000).contains(&self.blend_us) {
            return Err(wrong("blend_us must be 100000..350000"));
        }
        if !(0.0..=1.0).contains(&self.energy) {
            return Err(wrong("energy must be finite in 0..1"));
        }
        self.breath.check("breath")?;
        let drift = self.drift;
        drift.low.check()?;
        drift.high.check()?;
        let [soonest, latest] = drift.every_us;
        if !(5_000_000..=600_000_000).contains(&soonest)
            || !(soonest..=600_000_000).contains(&latest)
            || !(1_000_000..=10_000_000).contains(&drift.move_us)
        {
            return Err(wrong(
                "a drift waits 5..600 seconds, shortest first, and takes 1..10 seconds",
            ));
        }
        let seconds = drift.move_us as f64 / 1e6 * PACE_QUICKEST;
        if !head_only(drift.low)
            || !head_only(drift.high)
            || drift.low.base_yaw != 0.0
            || drift.high.base_yaw != 0.0
            || drift
                .low
                .values()
                .iter()
                .zip(drift.high.values())
                .any(|(low, high)| {
                    let reach = (high - low) * SIZE_MOST;
                    *low > 0.0
                        || high < 0.0
                        || low.abs() * SIZE_MOST > IDLE_REACH
                        || high * SIZE_MOST > IDLE_REACH
                        || !smooth_within(reach, seconds, IDLE_SPEED, IDLE_ACCELERATION)
                })
        {
            return Err(wrong(
                "a drift moves the head only, within 0.06 radians of rest either way with zero between, slowly",
            ));
        }
        // A share above nothing and at most `most` (never NaN).
        let share = |value: f32, most: f32| value > 0.0 && value <= most;
        let sound = self.work.is_none_or(|work| {
            share(work.face_area, 1.0)
                && share(work.still, 0.5)
                && (1_000_000..=60_000_000).contains(&work.still_us)
                && work.hold_us <= 600_000_000
        });
        if !sound {
            return Err(wrong(
                "work light needs a face area in 0..1, stillness in 0..0.5, 1..60 s still and at most 600 s held",
            ));
        }
        if let Some(sleep) = &self.sleep {
            sleep.pose.check()?;
            sleep.breath.check("sleep breath")?;
            let settle = sleep.settle_us as f64 / 1e6;
            if !(1_000_000..=10_000_000).contains(&sleep.settle_us)
                || !head_only(sleep.pose)
                || sleep.pose.base_yaw != 0.0
                || sleep.pose.values().iter().any(|value| {
                    value.abs() > IDLE_REACH
                        || !smooth_within(value.abs(), settle, IDLE_SPEED, IDLE_ACCELERATION)
                })
            {
                return Err(wrong(
                    "sleep needs 1..10 s to settle and a slow head pose within 0.06 radians",
                ));
            }
        }
        if let Some(wake) = &self.wake {
            if self.sleep.is_none() {
                return Err(wrong("a waking stretch needs a sleep to wake from"));
            }
            let frames = &wake.keyframes;
            if frames.len() < 2
                || frames.len() > crate::MAX_KEYFRAMES
                || frames[0].at_us != 0
                || frames.windows(2).any(|pair| pair[0].at_us >= pair[1].at_us)
                || !(1_000_000..=5_000_000).contains(&wake.duration_us())
                || frames[0].offsets != BodyOffsets::ZERO
                || frames[frames.len() - 1].offsets != BodyOffsets::ZERO
            {
                return Err(wrong(
                    "a stretch begins at zero, rises in time, lasts 1..5 seconds and ends where it began",
                ));
            }
            for frame in frames {
                frame.offsets.check()?;
                if !head_only(frame.offsets)
                    || frame.brightness != 0.0
                    || frame
                        .offsets
                        .values()
                        .iter()
                        .zip(limits.values())
                        .any(|(value, limit)| value.abs() * SIZE_MOST > limit)
                {
                    return Err(wrong(
                        "a stretch moves the head and the base only, without light, within the catalogue's limits",
                    ));
                }
            }
            if frames.windows(2).any(|pair| {
                let seconds = (pair[1].at_us - pair[0].at_us) as f64 / 1e6 * PACE_QUICKEST;
                pair[0]
                    .offsets
                    .values()
                    .iter()
                    .zip(pair[1].offsets.values())
                    .any(|(a, b)| {
                        !smooth_within(
                            (b - a).abs() * SIZE_MOST,
                            seconds,
                            WAKE_SPEED,
                            WAKE_ACCELERATION,
                        )
                    })
            }) {
                return Err(wrong(
                    "a stretch moves at most 0.35 radians a second and 2 a second squared",
                ));
            }
        }
        Ok(())
    }
}

/// What the rest of the engine knows on this tick.
pub(crate) struct Context {
    /// The voice's state, if it is fresh.
    pub voice: Option<Voice>,
    /// Nothing holds the body: no hold for someone, no concentration, and
    /// fresh joints.
    pub free: bool,
}

pub(crate) struct Planned {
    /// Laid over the rest of the plan once that is weighed by `keep`.
    pub offsets: BodyOffsets,
    /// How much of the rest of the plan (the voice's posture and every clip)
    /// is kept: all of it awake, none of it asleep, crossed over while it
    /// falls asleep and while it wakes, so that nothing leaps.
    pub keep: f64,
    /// Asleep or falling asleep: no clip may begin.
    pub asleep: bool,
    pub names: Vec<&'static str>,
}

impl Default for Planned {
    fn default() -> Self {
        Self {
            offsets: BodyOffsets::ZERO,
            keep: 1.0,
            asleep: false,
            names: Vec::new(),
        }
    }
}

/// Leaning into a hand kept on the head (#711, `docs/creature.md` "Touch"):
/// the head lifts a hair into the hand and tilts toward it, the opposite of
/// the sleeping bow. Authored, to be looked at on a lamp.
pub const LEAN: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.02,
    head_pitch: -0.015,
};
/// The lean comes in over this, and goes over [`LEAN_OUT_US`].
pub const LEAN_IN_US: u64 = 500_000;
pub const LEAN_OUT_US: u64 = 600_000;
/// The hand is gone if the head's state has not said it is there for this
/// long: a Controls that stopped does not leave the lamp leaning.
pub const HAND_FRESH_US: u64 = 500_000;

/// Looking up at a tap on the head (#711, First on #711 at 05:05): "are you
/// there?" answered with all of itself at once, beside the voice's "hm?" and
/// the ring's listening face. A lift of the head, more toward a face seen
/// high in the picture and less toward one low; no face, the lift alone.
/// Only the head: never a turn of the body. Made plain by #8635 (0.035 was
/// not noticed), under the wake's 0.065. Authored, to be looked at on a
/// lamp.
pub const LOOK_UP: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.0,
    head_pitch: -0.06,
};
/// A face at the top of the picture adds this much lift, one at the bottom
/// takes it away (the face's centre, -1 top to 1 bottom).
pub const LOOK_UP_TOWARD: f64 = 0.025;
/// In within the moment of the hum, held as long as a call waits for the
/// rest on lamp-4ace (#891), longer while someone speaks, out slowly.
pub const LOOK_UP_IN_US: u64 = 150_000;
pub const LOOK_UP_FOR_US: u64 = 2_000_000;
pub const LOOK_UP_OUT_US: u64 = 500_000;
/// A face counts for the look only if the eyes saw it this recently.
pub const LOOK_UP_FACE_US: u64 = 1_000_000;
/// Each look up at a touch a little unlike the last (the Dec 22 design: the
/// first second "never the same twice"; #11876, piece 11): its lift scaled
/// by the first, the head tipped to one side by the second, in radians. The
/// first is the authored look itself. A new look takes the next but two, so
/// no two in a row are the same and all five come round. Nothing random, as
/// everything here: a replay is the same every time.
pub const LOOK_UP_VARIANTS: [(f64, f64); 5] = [
    (1.0, 0.0),
    (0.85, 0.015),
    (1.15, -0.012),
    (0.92, -0.018),
    (1.08, 0.01),
];

/// A stir at its name in the night's sleep (`PAI_REST_THROUGH_SOUNDS=on`,
/// the first builder on #4285: "stir at the name, wake on the answer"): the
/// head rises a few degrees from its bow, as a sleeper lifts its head at a
/// voice, and settles again if no answer follows. Under the wake's 0.065.
/// Authored, to be looked at on a lamp.
pub const STIR: BodyOffsets = BodyOffsets {
    base_yaw: 0.0,
    shoulder: 0.0,
    elbow: 0.0,
    head_roll: 0.0,
    head_pitch: -0.04,
};
/// The stir comes in over this from the next tick after the counted name,
/// eased, so it has risen within half a second of it.
pub const STIR_IN_US: u64 = 400_000;
/// Held this long after the last counted name; with no answer by then (a
/// name held back, nobody going on, a TV) it settles back over
/// [`STIR_OUT_US`], and the night's sleep is unbroken.
pub const STIR_HOLD_US: u64 = 5_000_000;
pub const STIR_OUT_US: u64 = 2_000_000;
/// What `expression/state` names, beside `asleep`, while the night's sleep
/// rests through sounds (`PAI_REST_THROUGH_SOUNDS=on`): the voice reads it
/// to hold back its answer to the lamp's name alone, which would otherwise
/// wake it ("Lamp." at 03:20 on lamp-06c1, 4 Nov), so a bare name stirs it
/// and only a line that goes on from the name wakes it.
pub const RESTING_THROUGH_SOUNDS: &str = "resting_through_sounds";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Awake,
    Asleep {
        since: u64,
    },
    Waking {
        since: u64,
        from: BodyOffsets,
        kept: f64,
    },
    Releasing {
        since: u64,
        from: BodyOffsets,
        kept: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestOwner {
    /// The one sleep rule says it sleeps.
    Rule,
    Routine,
    Manual,
}

/// A small history of already validated source observations. No transcript,
/// audio, wall-clock wait or worker belongs to this layer. Counters coalesce
/// notices between service ticks rather than allowing an unbounded log queue.
struct NameWake {
    speech: VecDeque<u64>,
    pending: VecDeque<(u64, u64)>,
    notices: [u64; 4],
    name_age_us: u64,
    delivery_us: u64,
    speech_since: u64,
}

impl NameWake {
    fn new(name_age_us: u64, delivery_us: u64) -> Self {
        Self {
            speech: VecDeque::new(),
            pending: VecDeque::new(),
            notices: [0; 4],
            name_age_us,
            delivery_us,
            speech_since: 0,
        }
    }

    fn notice(&mut self, kind: usize, count: u64) {
        self.notices[kind] = self.notices[kind].saturating_add(count);
    }

    fn advance(&mut self, now_us: u64) {
        self.speech.retain(|at| {
            now_us.saturating_sub(*at) <= self.name_age_us.saturating_add(NAME_SPEECH_US)
        });
        let before = self.pending.len();
        self.pending.retain(|(_, until)| now_us < *until);
        self.notice(0, (before - self.pending.len()) as u64);
    }

    fn name(&mut self, now_us: u64, stamp_us: u64, ago_ms: u32) -> bool {
        let Some(at) = stamp_us.checked_sub(u64::from(ago_ms) * 1_000) else {
            self.notice(1, 1);
            return false;
        };
        if at > now_us || now_us - at >= self.name_age_us {
            self.notice(1, 1);
            return false;
        }
        if self
            .speech
            .iter()
            .any(|speech| speech.abs_diff(at) <= NAME_SPEECH_US)
        {
            self.pending.clear();
            return true;
        }
        // An accepted activity can arrive just under its existing age limit
        // after the source window closes. This grace never widens that window.
        let until = at
            .saturating_add(NAME_SPEECH_US)
            .saturating_add(self.delivery_us);
        if now_us >= until {
            self.notice(0, 1);
        } else if self.pending.len() == MAX_PENDING_NAMES {
            self.notice(3, 1);
        } else {
            self.pending.push_back((at, until));
        }
        false
    }

    fn speech(&mut self, stamp_us: u64) -> bool {
        if stamp_us < self.speech_since {
            return false;
        }
        if self.speech.len() == MAX_SPEECH_OBSERVATIONS {
            self.speech.pop_front();
        }
        self.speech.push_back(stamp_us);
        let matched = self
            .pending
            .iter()
            .any(|(at, _)| stamp_us.abs_diff(*at) <= NAME_SPEECH_US);
        if matched {
            self.pending.clear();
        }
        matched
    }

    fn clear(&mut self, report: bool) {
        if report {
            self.notice(2, self.pending.len() as u64);
        }
        self.pending.clear();
        self.speech.clear();
    }

    fn take_notices(&mut self) -> Vec<String> {
        let reasons = [
            "no validated person speech within +/-2 s",
            "invalid or stale name onset",
            "voice ownership, input readiness or freshness was lost",
            "pending name limit reached without person speech",
        ];
        std::mem::take(&mut self.notices)
            .into_iter()
            .zip(reasons)
            .filter(|(count, _)| *count != 0)
            .map(|(count, reason)| format!("ignored sleeping name ({count}): {reason}"))
            .collect()
    }
}

pub(crate) struct Life {
    alive: Alive,
    weight: f64,
    last_us: Option<u64>,
    breath: Option<BodyOffsets>,
    drift_from: BodyOffsets,
    drift_to: BodyOffsets,
    drift_started: Option<u64>,
    drift_next: Option<u64>,
    drifts: u64,
    anchor: Option<([f32; 2], u64)>,
    worked: Option<u64>,
    /// What the one sleep rule says (`world/state`'s `asleep`).
    /// `None` while it says nothing: the head stays as it is.
    rule_asleep: Option<bool>,
    /// When a reflex last had it up: see [`UP_FOR_US`].
    up_since: Option<u64>,
    phase: Phase,
    /// Retained through a routine's wake so a lost lease can end its clip.
    /// A reflex or manual sleep takes this ownership away immediately.
    rest_owner: Option<RestOwner>,
    /// `PAI_REST_THROUGH_SOUNDS=on` (#1672): asleep at night, the voice
    /// thinking does not wake it, only the voice speaking does. A line's
    /// end puts the voice in thinking while its words are written down,
    /// with no words or with words not said to the lamp too, and on
    /// lamp-06c1 that woke the night's sleep three times in one night.
    sleep_through_thinking: bool,
    /// With that switch, a counted name in the night's sleep stirs it
    /// rather than waking it: until when the stir is held, and how far it
    /// has come in (0 to 1).
    stir_until: Option<u64>,
    stir: f64,
    called: bool,
    name_called: bool,
    name_wake: NameWake,
    last_due: Option<(u64, u64)>,
    /// The head (#711): the contact of a hand kept there long enough to lean
    /// into, when its state last said it was there, how far the lean has
    /// come in, and a hold's request for sleep.
    hand: Option<u64>,
    hand_seen_us: Option<u64>,
    /// The contact it last leaned into, there or not: a hand told apart as a pet is for a moment neither held nor
    /// petting, and is the same hand when the next word names it.
    leaned: Option<u64>,
    lean: f64,
    sleep_asked: bool,
    /// A tap on the head of a lamp awake (#711): until when it looks up,
    /// how far the look has come in, and where the face seen highest in the
    /// picture was last (its stamp and its centre, -1 top to 1 bottom).
    looking_until_us: Option<u64>,
    look_up: f64,
    face_y: Option<(u64, f64)>,
    /// How many looks up have begun, and the one shown now
    /// ([`LOOK_UP_VARIANTS`]).
    look_ups: usize,
    look_variant: (f64, f64),
    /// The voice's last word on sleep (`gate/muted`, #711): when, and
    /// whether its mute says the lamp was put to sleep; and the last it said
    /// while that word was fresh.
    voice_said: Option<(u64, bool)>,
    voice_slept: bool,
    /// Muted for privacy (#711, First on #711, 17 Oct 10:18): whether the
    /// voice last said its own mute, not its sleep, and whether the privacy
    /// switch was last said closed. Each holds until a word replaces it,
    /// however late, so a sender that stops never reads as open (the
    /// reviewer on #1282). And when a tap came while the voice's own mute
    /// held: the tap that clears it (`PAI_RESTORED_MUTE`) gets its look up
    /// once the voice says it is open (the seventh on #1282).
    voice_muted: bool,
    privacy_muted: bool,
    /// The gate holds the lamp's own acts (`gate/hold`'s `own`): no drift
    /// begins. The breath goes on, as a sleeping creature's does.
    own_held: bool,
    /// The lamp's one breath's phase now, where Mood keeps it (#1670).
    mood_breath: Option<f64>,
    /// How lively the moves are from the lamp's inner state (#1670).
    mood_liveliness: Option<f32>,
    tapped_muted_us: Option<u64>,
    /// The body seen moving (its own shift at rest, #933, a gesture, or
    /// this layer's look up at a tap falling back): the goals it last said
    /// for its joints and when, since when they have gone fast, and when it
    /// was last seen moving so.
    body_goals: Option<(u64, Vec<f64>)>,
    body_fast_since: Option<u64>,
    body_moved_us: Option<u64>,
}

/// How long the voice's word on its mute counts: it says it every second
/// and keeps it three (#711).
pub const VOICE_MUTE_KEPT_US: u64 = 3_000_000;
/// A tap whose mute the voice says open within this is the tap that cleared
/// it (the restart guard's mute, `PAI_RESTORED_MUTE`): it says so when it
/// changes, a bus hop and a pass after the tap (the seventh on #1282).
pub const TAP_OPENS_US: u64 = 1_500_000;

/// A shift the body makes by itself at rest and a drift are one layer: no
/// drift begins this soon after the body was seen moving (the body keeps
/// the same window after a drift, #933). Any move counts, not only the
/// body's own shift: a gesture, or this layer's look up at a tap falling
/// back, holds a drift off too, as a living thing does not drift right
/// after it moved for someone.
pub const BODY_QUIET_US: u64 = 30_000_000;
/// The body is seen moving when the goal it says for a joint on
/// `body/joint_states` goes this fast, in radians a second, for
/// `BODY_MOVING_US` running. This layer's own breath and drift go under
/// 0.02; a shift at rest goes 0.06 to 0.09; a goal that jumps once (a
/// head led as it lifts) is not a move.
const BODY_FAST: f64 = 0.04;
const BODY_MOVING_US: u64 = 300_000;

/// A fraction in 0..1 from a counter and a salt: splitmix64, fixed, so that
/// a drift's timing and size are the same in every replay.
fn fraction(count: u64, salt: u64) -> f64 {
    let mut z = count
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1_u64 << 53) as f64
}

impl Life {
    pub(crate) fn new(alive: Alive, name_age_us: u64, delivery_us: u64) -> Self {
        Self {
            alive,
            weight: 0.0,
            last_us: None,
            breath: None,
            drift_from: BodyOffsets::ZERO,
            drift_to: BodyOffsets::ZERO,
            drift_started: None,
            drift_next: None,
            drifts: 0,
            anchor: None,
            worked: None,
            rule_asleep: None,
            up_since: None,
            phase: Phase::Awake,
            rest_owner: None,
            sleep_through_thinking: false,
            stir_until: None,
            stir: 0.0,
            called: false,
            name_called: false,
            name_wake: NameWake::new(name_age_us, delivery_us),
            last_due: None,
            hand: None,
            hand_seen_us: None,
            leaned: None,
            lean: 0.0,
            sleep_asked: false,
            looking_until_us: None,
            look_up: 0.0,
            face_y: None,
            look_ups: 0,
            look_variant: LOOK_UP_VARIANTS[0],
            voice_said: None,
            voice_slept: false,
            voice_muted: false,
            privacy_muted: false,
            own_held: false,
            mood_breath: None,
            mood_liveliness: None,
            tapped_muted_us: None,
            body_goals: None,
            body_fast_since: None,
            body_moved_us: None,
        }
    }

    fn asleep(&self) -> bool {
        matches!(self.phase, Phase::Asleep { .. })
    }

    /// The caller owns request identity, freshness, lease and cancellation
    /// fences. These checks only admit an already validated routine intent
    /// against the planner's current posture and Voice context.
    pub(crate) fn routine_allowed(&self, now_us: u64, context: &Context) -> bool {
        !self.muted()
            && self.alive.sleep.is_some()
            && context.free
            && context.voice == Some(Voice::Resting)
            && self.voice_asleep(now_us) != Some(true)
            && self.hand.is_none()
            && self.lean == 0.0
            && !self.looking_up()
            && !self.called
            && !self.name_called
            && !self.sleep_asked
    }

    /// Begin routine rest, or renew the same rest without restarting its
    /// settling. No request can take over an existing manual/automatic sleep
    /// or a wake/release already in progress.
    pub(crate) fn request_routine_rest(&mut self, now_us: u64, context: &Context) -> bool {
        if !self.routine_allowed(now_us, context) {
            return false;
        }
        if self.routine_owned() && self.asleep() {
            return true;
        }
        if self.phase != Phase::Awake {
            return false;
        }
        self.phase = Phase::Asleep { since: now_us };
        self.rest_owner = Some(RestOwner::Routine);
        self.name_wake.clear(false);
        true
    }

    /// Start one stretch from routine-owned rest. A repeated wake cannot
    /// restart it; manual/privacy sleep and a pending reflex remain stronger.
    pub(crate) fn wake_routine(&mut self, now_us: u64, context: &Context) -> bool {
        if !self.routine_owned() || !self.routine_allowed(now_us, context) {
            return false;
        }
        let Phase::Asleep { since } = self.phase else {
            return false;
        };
        self.begin_wake(now_us, since);
        true
    }

    /// Release only this routine's rest or stretch, preserving the pose at
    /// cancellation and easing it away without sampling any more wake frames.
    /// This never changes the Voice's mute or a physical privacy setting.
    pub(crate) fn release_routine(&mut self, now_us: u64) -> bool {
        self.routine_owned() && self.release_rest(now_us)
    }

    /// The engine can spend an episode as soon as a reflex takes it over,
    /// even before the next planner tick starts that reflex's wake.
    pub(crate) fn routine_owned(&self) -> bool {
        self.rest_owner == Some(RestOwner::Routine)
    }

    fn supersede_routine(&mut self) {
        if self.routine_owned() {
            self.rest_owner = None;
        }
    }

    fn called(&mut self) {
        self.supersede_routine();
        self.called |= self.asleep();
    }

    /// Observe the stronger conversation before a routine lease is cancelled,
    /// so that cancellation cannot take the normal conversational wake away.
    /// With `PAI_REST_THROUGH_SOUNDS=on`, the night's sleep wakes on the
    /// lamp's own answer (speaking), not on thinking (#1672).
    pub(crate) fn observe_routine_voice(&mut self, voice: Option<Voice>) {
        match voice {
            Some(Voice::Speaking) => self.called(),
            Some(Voice::Thinking) if !self.sleeps_through_thinking() => self.called(),
            _ => {}
        }
    }

    /// Sleep through the voice thinking (`PAI_REST_THROUGH_SOUNDS=on`,
    /// #1672): the night's sleep, built in or the skill's, is woken by the
    /// voice only when it speaks.
    pub(crate) fn sleep_through_thinking(&mut self) {
        self.sleep_through_thinking = true;
    }

    /// Asleep for the night with the switch on: the built-in sleep, or the
    /// rest of the skill that claims the night. Not manual sleep, nor another
    /// skill's rest, nor waking.
    fn sleeps_through_thinking(&self) -> bool {
        self.sleep_through_thinking && self.asleep() && self.rest_owner == Some(RestOwner::Rule)
    }

    /// A counted name (corroborated where the catalogue asks for speech):
    /// with `PAI_REST_THROUGH_SOUNDS=on`, in the night's sleep, it stirs
    /// and waits for its answer, which wakes it (the voice speaking); else
    /// it wakes, as before.
    fn counted_name(&mut self, now_us: u64) {
        if self.sleeps_through_thinking() {
            self.stir_until = Some(now_us.saturating_add(STIR_HOLD_US));
        } else if self.name_requires_speech() {
            self.name_called = true;
            self.supersede_routine();
        } else {
            self.called();
        }
    }

    /// The stir's offsets now, laid over the sleeping pose.
    fn stirred(&self) -> BodyOffsets {
        add(BodyOffsets::ZERO, STIR, ease(self.stir))
    }

    pub(crate) fn voice_asleep(&self, now_us: u64) -> Option<bool> {
        self.voice_said
            .filter(|(at, _)| now_us.saturating_sub(*at) < VOICE_MUTE_KEPT_US)
            .map(|(_, asleep)| asleep)
    }

    fn begin_wake(&mut self, now_us: u64, since: u64) {
        let (from, settled) = self.sleeping(now_us, since);
        // A stir's lift is where the wake rises from: no drop first.
        let from = add(from, self.stirred(), 1.0);
        self.stir_until = None;
        self.stir = 0.0;
        self.phase = Phase::Waking {
            since: now_us,
            from,
            kept: 1.0 - settled,
        };
        self.up_since = Some(now_us);
        self.name_wake.clear(false);
    }

    fn release_rest(&mut self, now_us: u64) -> bool {
        // The rule says it sleeps too: the head stays down, now by its word,
        // rather than lifting only to bow again.
        if self.asleep() && self.rule_asleep == Some(true) {
            self.rest_owner = Some(RestOwner::Rule);
            return true;
        }
        let (from, kept) = match self.phase {
            Phase::Asleep { since } => {
                let (from, settled) = self.sleeping(now_us, since);
                (add(from, self.stirred(), 1.0), 1.0 - settled)
            }
            Phase::Waking { since, from, kept } => {
                let (from, kept, _) = self.waking(now_us, since, from, kept);
                (from, kept)
            }
            Phase::Awake | Phase::Releasing { .. } => return false,
        };
        self.stir_until = None;
        self.stir = 0.0;
        self.phase = Phase::Releasing {
            since: now_us,
            from,
            kept,
        };
        self.rest_owner = None;
        self.name_wake.clear(false);
        true
    }

    /// What the one sleep rule says now (Brain v3, "one
    /// sleep rule"), so the head and the stream sleep and wake together. Said
    /// awake, the sleep it put the head in ends; a person's own (a hand held
    /// on the head, the voice's mute to sleep) and a skill's leased rest do
    /// not. Said nothing (`pai-thought` down), the head stays as it is until a reflex.
    pub(crate) fn set_rule_asleep(&mut self, asleep: Option<bool>) {
        self.rule_asleep = asleep;
        if asleep == Some(false) && self.rest_owner == Some(RestOwner::Rule) {
            self.called |= self.asleep();
        }
    }

    /// The goals the body said for its joints (`body/joint_states`) at
    /// `stamp_us`: whether it is seen moving ([`BODY_FAST`]).
    pub(crate) fn joints(&mut self, stamp_us: u64, goals: &[f64]) {
        let fast = match &self.body_goals {
            Some((was_us, was)) if stamp_us > *was_us && was.len() == goals.len() => {
                let seconds = (stamp_us - was_us) as f64 / 1e6;
                was.iter()
                    .zip(goals)
                    .any(|(was, goal)| (goal - was).abs() / seconds >= BODY_FAST)
            }
            _ => false,
        };
        self.body_fast_since = if fast {
            Some(self.body_fast_since.unwrap_or(stamp_us))
        } else {
            None
        };
        if self
            .body_fast_since
            .is_some_and(|since| stamp_us - since >= BODY_MOVING_US)
        {
            self.body_moved_us = Some(stamp_us);
        }
        self.body_goals = (!goals.is_empty()).then(|| (stamp_us, goals.to_vec()));
    }

    /// The eyes' newest look: whom they see, how close and how still.
    pub(crate) fn faces(&mut self, stamp_us: u64, faces: &Faces, confidence: f32) {
        let seen: Vec<_> = faces
            .faces
            .iter()
            .filter(|face| face.confidence >= confidence)
            .collect();
        // The face looked up at after a tap: the largest one seen.
        self.face_y = seen
            .iter()
            .max_by(|a, b| {
                let area = |f: &&&pai_msgs::Face| (f.xmax - f.xmin) * (f.ymax - f.ymin);
                area(a).total_cmp(&area(b))
            })
            .map(|face| {
                (
                    stamp_us,
                    f64::from(face.ymin + face.ymax - 1.0).clamp(-1.0, 1.0),
                )
            });
        if seen.is_empty() {
            self.anchor = None;
            return;
        }
        // No work light: nobody close and still is ever working (#5955).
        let Some(work) = self.alive.work else {
            self.anchor = None;
            return;
        };
        let area = |face: &&pai_msgs::Face| (face.xmax - face.xmin) * (face.ymax - face.ymin);
        let close = seen
            .iter()
            .filter(|face| area(face) >= work.face_area)
            .max_by(|a, b| area(a).total_cmp(&area(b)));
        let Some(face) = close else {
            self.anchor = None;
            return;
        };
        let middle = [(face.xmin + face.xmax) / 2.0, (face.ymin + face.ymax) / 2.0];
        match self.anchor {
            Some((from, since))
                if (middle[0] - from[0]).abs() <= work.still
                    && (middle[1] - from[1]).abs() <= work.still =>
            {
                if stamp_us.saturating_sub(since) >= work.still_us {
                    self.worked = Some(stamp_us);
                }
            }
            _ => self.anchor = Some((middle, stamp_us)),
        }
    }

    fn name_requires_speech(&self) -> bool {
        self.alive
            .sleep
            .is_some_and(|sleep| sleep.name_requires_speech)
    }

    /// Its name was heard. The source onset is not the bus receipt time.
    pub(crate) fn name(&mut self, now_us: u64, stamp_us: u64, ago_ms: u32) {
        if !self.asleep() {
            return;
        }
        if !self.name_requires_speech() || self.name_wake.name(now_us, stamp_us, ago_ms) {
            self.counted_name(now_us);
        }
    }

    /// Called only after Engine accepts the voice owner's speaking evidence.
    pub(crate) fn person_speech(&mut self, now_us: u64, stamp_us: u64) {
        if self.asleep() && self.name_requires_speech() && self.name_wake.speech(stamp_us) {
            self.counted_name(now_us);
        }
    }

    /// This runs even when a planner tick cannot issue an actuator request.
    pub(crate) fn advance_name(&mut self, now_us: u64) {
        self.name_wake.advance(now_us);
    }

    pub(crate) fn fence_name(&mut self, stamp_us: u64) {
        self.name_called = false;
        self.name_wake.clear(true);
        self.name_speech_since(stamp_us);
    }

    /// A delayed detector heartbeat from before input was retained again
    /// must not corroborate a new name in the same voice phase and turn.
    pub(crate) fn name_speech_since(&mut self, stamp_us: u64) {
        self.name_wake.speech_since = self.name_wake.speech_since.max(stamp_us);
    }

    pub(crate) fn take_name_notices(&mut self) -> Vec<String> {
        self.name_wake.take_notices()
    }

    /// A touch: a tap or a stroke wakes it. A long hold of the base is the
    /// mute today (`controls`), and Sleep once #711 makes it so; it does
    /// not wake it.
    pub(crate) fn touch(&mut self, gesture: &ControlGesture) {
        if gesture.enabled && gesture.gesture != Gesture::LongPress {
            self.called();
        }
    }

    /// A request from the head (#711), from `--touch` Controls. A tap wakes
    /// it; a hand is leaned into from its first qualified touch while it
    /// stays (awake and open; muted, from the stroke's second); a hold of
    /// three seconds puts it to sleep, unless the voice's fresh word says it
    /// is awake (as while onboarding is under way, #3747). Asleep, a tap or
    /// a hand kept a second wakes it (#3747, the lead's table), so a person
    /// who holds it longer to bring it back still does.
    pub(crate) fn head_touch(&mut self, stamp_us: u64, event: &TouchEvent) {
        if !event.enabled || event.source != TouchSource::Head {
            return;
        }
        if event.gesture == TouchGesture::Touch {
            // Another hand, whatever its number: a Controls that began again counts them from the start.
            (self.hand, self.leaned) = (None, None);
        }
        match event.gesture {
            // Muted for privacy, a tap gets no look up: looking up says
            // "I'm listening", which a muted lamp must not seem to do
            // (First on #711, 17 Oct 10:18). Nor does it wake it. A tap may
            // be what clears the voice's own mute: then it gets its answer
            // when the voice says it is open ([`Life::voice_mute`]).
            TouchGesture::Tap if self.muted() => {
                if !self.privacy_muted {
                    self.tapped_muted_us = Some(stamp_us);
                }
            }
            // Muted and asleep, a stroke doesn't wake it either: the voice's
            // own opening does ([`Life::voice_mute`]). Awake, it leans in.
            TouchGesture::Stroke if self.muted() && self.asleep() => {}
            // Asleep, a tap or a stroke wakes it; awake, it looks up at a tap.
            TouchGesture::Tap | TouchGesture::Stroke if self.asleep() => self.called(),
            // The first qualified touch of an awake, open lamp (#8635): it
            // looks up at once, not only when the tap is let go, so a tap
            // held half a second is seen within 300 ms of the touch. A tap
            // that follows holds the look from its own release. It leans
            // into the hand from this touch too (E18), on the lean's own
            // ramp: the stroke only goes on with it, and a hand let go,
            // a ghost beat under the shortest tap among them, eases it back.
            TouchGesture::Touch if !self.muted() && !self.asleep() => {
                self.supersede_routine();
                self.look_up_until(stamp_us);
                self.lean_into(stamp_us, event.contact_id);
            }
            TouchGesture::Tap => {
                self.supersede_routine();
                self.look_up_until(stamp_us);
            }
            TouchGesture::Stroke if !self.asleep() => {
                self.supersede_routine();
                // The touch's look up gives way to the lean (#8635).
                self.looking_until_us = None;
                self.lean_into(stamp_us, event.contact_id);
            }
            TouchGesture::Hold if !self.asleep() => {
                self.supersede_routine();
                self.sleep_asked = true;
                (self.hand, self.leaned) = (None, None);
            }
            _ => {}
        }
    }

    /// Leans into the hand `contact` from `stamp_us`, or goes on with the
    /// lean already under way for it: [`Self::step`] eases it in while the
    /// hand stays.
    fn lean_into(&mut self, stamp_us: u64, contact: u64) {
        self.hand = Some(contact);
        self.leaned = self.hand;
        self.hand_seen_us = Some(stamp_us);
    }

    /// Looks up from `stamp_us` for [`LOOK_UP_FOR_US`]. A look that begins
    /// (none under way, the last one all the way down) takes the next of
    /// [`LOOK_UP_VARIANTS`]; a tap that follows its touch keeps the touch's.
    fn look_up_until(&mut self, stamp_us: u64) {
        let under_way =
            self.look_up > 0.0 || self.looking_until_us.is_some_and(|until| stamp_us < until);
        if !under_way {
            self.look_variant = LOOK_UP_VARIANTS[self.look_ups * 3 % LOOK_UP_VARIANTS.len()];
            self.look_ups = (self.look_ups + 1) % LOOK_UP_VARIANTS.len();
        }
        self.looking_until_us = Some(stamp_us + LOOK_UP_FOR_US);
    }

    /// The voice's mute (#711). Sleep from the head is the voice's mute with
    /// the reason `sleep`: microphones off. While the voice says so, the lamp
    /// sleeps, and nothing but the voice opening again wakes it.
    pub(crate) fn voice_mute(&mut self, stamp_us: u64, mute: &VoiceMute) {
        self.voice_said = Some((stamp_us, mute.asleep()));
        if mute.asleep() && self.phase != Phase::Awake {
            // Transfer ownership when the authoritative word arrives, not
            // on the next tick: cancellation between them cannot undo it.
            self.rest_owner = Some(RestOwner::Manual);
        }
        let muted = mute.muted && !mute.asleep();
        let recent = |at: u64| stamp_us.saturating_sub(at) < TAP_OPENS_US;
        if muted {
            // Still muted, said every second: the mark waits for the word
            // that opens, and only ages out (the reviewer on #1282).
            self.tapped_muted_us = self.tapped_muted_us.filter(|at| recent(*at));
        } else {
            // Opened just after a tap: that tap cleared the mute (the
            // restart guard's, `PAI_RESTORED_MUTE`), and it is answered
            // now, as any tap on an open lamp is.
            let tapped = self.tapped_muted_us.take();
            if self.voice_muted && !self.privacy_muted && tapped.is_some_and(recent) {
                if self.asleep() {
                    self.called();
                } else {
                    self.look_up_until(stamp_us);
                }
            }
        }
        self.voice_muted = muted;
    }

    /// Whether the privacy switch was closed at the last request from the
    /// head (`gate/senses`, read then).
    pub(crate) fn set_privacy_muted(&mut self, muted: bool) {
        self.privacy_muted = muted;
    }

    /// The lamp's one breath's phase now, where Mood keeps it (#1670).
    pub(crate) fn set_own_held(&mut self, held: bool) {
        self.own_held = held;
    }

    pub(crate) fn set_mood_breath(&mut self, phase: Option<f64>) {
        self.mood_breath = phase;
    }

    /// How lively the moves are from the lamp's inner state (#1670).
    pub(crate) fn set_mood_liveliness(&mut self, liveliness: Option<f32>) {
        self.mood_liveliness = liveliness;
    }

    /// The energy the style of every move is drawn from: the catalogue's,
    /// moved by the lamp's inner state where Mood says it, within 0 to 1, so
    /// no move passes the bounds checked at energy 1.
    fn energy(&self) -> f32 {
        (self.alive.energy + self.mood_liveliness.unwrap_or(0.0)).clamp(0.0, 1.0)
    }

    /// Muted for privacy: the switch last said closed, or the voice's own
    /// mute last said (not its sleep, which a tap wakes).
    fn muted(&self) -> bool {
        self.privacy_muted || self.voice_muted
    }

    /// Whether it is looking up at a tap: while so, the runtime reads the
    /// privacy switch at each step, so a switch closed mid-look ends it.
    pub(crate) fn looking_up(&self) -> bool {
        self.looking_until_us.is_some() || self.look_up > 0.0
    }

    /// The head's state at `stamp_us`: the hand leaned into is there only
    /// while its contact lasts and counts (`held_us`; none once a push from
    /// the body spoiled it).
    pub(crate) fn head_hand(&mut self, stamp_us: u64, state: &TouchState) {
        let head = state
            .sources
            .iter()
            .find(|source| source.source == TouchSource::Head);
        let there = head.is_some_and(|head| {
            head.held_us.is_some() && head.contact_id.is_some() && head.contact_id == self.hand
        });
        if there {
            self.hand_seen_us = Some(stamp_us);
        } else if head.is_some_and(|head| head.contact_id != self.hand || head.held_us.is_none()) {
            self.hand = None;
        }
    }

    /// The hands on the lamp now (`world/state`): the hand leaned into is
    /// there while its contact is among them.
    pub(crate) fn held(&mut self, stamp_us: u64, held: &[HandHeld]) {
        let there = held.iter().any(|hand| {
            hand.source == TouchSource::Head
                && hand.contact_id.is_some()
                && hand.contact_id == self.leaned
        });
        if there {
            self.hand = self.leaned;
            self.hand_seen_us = Some(stamp_us);
        } else {
            self.hand = None;
        }
    }

    /// A reminder that has come due wakes it, once for each delivery.
    pub(crate) fn due(&mut self, due: &ScheduleDue) {
        if let Some(notice) = due.oldest.as_ref().filter(|_| due.enabled && due.ready) {
            self.due_notice(notice);
        }
    }

    /// As [`Self::due`], the notice that is due now.
    pub(crate) fn due_notice(&mut self, notice: &ScheduleNotice) {
        let key = (notice.id, notice.delivery);
        if self.last_due != Some(key) {
            self.last_due = Some(key);
            self.called();
        }
    }

    fn working(&self, now_us: u64) -> bool {
        WORK_GATE
            && self.alive.work.is_some_and(|work| {
                self.worked
                    .is_some_and(|at| now_us.saturating_sub(at) <= work.hold_us)
            })
    }

    fn drift_now(&self, now_us: u64, pace: f64) -> BodyOffsets {
        match self.drift_started {
            Some(started) => {
                let length = self.alive.drift.move_us as f64 * pace;
                blend(
                    self.drift_from,
                    self.drift_to,
                    ease(now_us.saturating_sub(started) as f64 / length),
                )
            }
            None => self.drift_to,
        }
    }

    fn drift_wait(&self, pace: f64) -> u64 {
        let [soonest, latest] = self.alive.drift.every_us;
        let wait = soonest as f64 + fraction(self.drifts, 1) * (latest - soonest) as f64;
        (wait * pace) as u64
    }

    fn drift_target(&self, size: f64) -> BodyOffsets {
        let low = self.alive.drift.low.values();
        let high = self.alive.drift.high.values();
        BodyOffsets::from_values(std::array::from_fn(|axis| {
            (low[axis] + fraction(self.drifts, axis as u64 + 2) * (high[axis] - low[axis])) * size
        }))
    }

    fn forget_drift(&mut self) {
        self.drift_from = BodyOffsets::ZERO;
        self.drift_to = BodyOffsets::ZERO;
        self.drift_started = None;
        self.drift_next = None;
    }

    /// The layer's offsets at `now_us`. Asleep, they stand in for everything
    /// else Expression would ask of the body; waking, they cross back over to
    /// it; awake, they are laid under it.
    pub(crate) fn step(&mut self, now_us: u64, context: &Context) -> Planned {
        let step = self
            .last_us
            .map_or(0, |last| now_us.saturating_sub(last))
            .min(200_000);
        self.last_us = Some(now_us);
        let size = size(self.energy());
        let pace = pace(self.energy());
        let mut planned = Planned::default();
        // Thinking or speaking, it has been spoken to: it is awake. With
        // `PAI_REST_THROUGH_SOUNDS=on`, asleep for the night, only speaking,
        // which also ends a stir at its name in a full wake.
        self.observe_routine_voice(context.voice);
        // Where the voice says its mute (#711), sleep from the head is the
        // voice's: asleep while it says so, whatever calls; awake when it
        // opens. A hold it did not take as sleep is not one here either.
        let voice_asleep = self.voice_asleep(now_us);
        match voice_asleep {
            Some(true) => {
                self.rest_owner = Some(RestOwner::Manual);
                self.called = false;
                self.name_called = false;
                self.sleep_asked = false;
            }
            Some(false) => {
                self.sleep_asked = false;
                if self.voice_slept {
                    self.called();
                }
            }
            None => {}
        }
        if let Some(asleep) = voice_asleep {
            self.voice_slept = asleep;
        }
        if let (Phase::Asleep { since }, true) = (self.phase, self.called || self.name_called) {
            self.begin_wake(now_us, since);
        }
        self.called = false;
        self.name_called = false;
        // A hand held three seconds on its head: it goes to sleep now,
        // whatever the hour (#711), and so it does when the voice says so,
        // from waking too.
        if ((std::mem::take(&mut self.sleep_asked) && self.phase == Phase::Awake)
            || (voice_asleep == Some(true) && !self.asleep()))
            && self.alive.sleep.is_some()
        {
            self.phase = Phase::Asleep { since: now_us };
            self.rest_owner = Some(RestOwner::Manual);
            self.name_wake.clear(false);
        }
        if self.up_since.is_some() && context.voice != Some(Voice::Resting) {
            self.up_since = Some(now_us);
        }
        if self.phase == Phase::Awake
            && self.alive.sleep.is_some()
            && self.rule_asleep == Some(true)
            && context.free
            && context.voice == Some(Voice::Resting)
            // A hand on it, or the look up a tap gets, is finished first.
            && self.hand.is_none()
            && !self.looking_up()
            && self
                .up_since
                .is_none_or(|since| now_us.saturating_sub(since) >= UP_FOR_US)
        {
            self.up_since = None;
            self.phase = Phase::Asleep { since: now_us };
            self.rest_owner = Some(RestOwner::Rule);
            self.name_wake.clear(false);
        }
        // A stir at a counted name (`PAI_REST_THROUGH_SOUNDS=on`): in,
        // held while its answer is awaited, and out again, eased both ways.
        let stirring = self.asleep() && self.stir_until.is_some_and(|until| now_us < until);
        if !stirring {
            self.stir_until = None;
        }
        self.stir = if stirring {
            (self.stir + step as f64 / STIR_IN_US as f64).min(1.0)
        } else {
            let left = self.stir - step as f64 / STIR_OUT_US as f64;
            if left < 1e-9 { 0.0 } else { left }
        };
        match self.phase {
            Phase::Awake => {}
            Phase::Asleep { since } => {
                let (offsets, settled) = self.sleeping(now_us, since);
                planned.offsets = add(offsets, self.stirred(), 1.0);
                if self.stir > 0.0 {
                    planned.names.push("stirring");
                }
                if self.sleeps_through_thinking() {
                    planned.names.push(RESTING_THROUGH_SOUNDS);
                }
                planned.keep = 1.0 - settled;
                planned.asleep = true;
                let settle = self.alive.sleep.map_or(0, |sleep| sleep.settle_us);
                planned
                    .names
                    .push(if now_us.saturating_sub(since) < settle {
                        "falling asleep"
                    } else {
                        "asleep"
                    });
            }
            Phase::Waking { since, from, kept } => {
                let (offsets, keep, finished) = self.waking(now_us, since, from, kept);
                planned.offsets = offsets;
                planned.keep = keep;
                planned.names.push("waking");
                if finished {
                    self.phase = Phase::Awake;
                    self.rest_owner = None;
                }
            }
            Phase::Releasing { since, from, kept } => {
                let length = self
                    .alive
                    .sleep
                    .map_or(self.alive.blend_us, |sleep| sleep.settle_us);
                let share = now_us.saturating_sub(since) as f64 / length as f64;
                planned.offsets = add(BodyOffsets::ZERO, from, 1.0 - ease(share));
                planned.keep = kept + (1.0 - kept) * ease(share);
                planned.names.push("releasing rest");
                if share >= 1.0 {
                    self.phase = Phase::Awake;
                    self.rest_owner = None;
                }
            }
        }
        // The idle layer comes in where it may and goes out where it may
        // not, over `blend_us` either way.
        let allowed = self.phase == Phase::Awake
            && context.free
            && context
                .voice
                .is_some_and(|voice| self.alive.states.contains(&voice))
            && !self.working(now_us);
        // Falling asleep, it lets go as slowly as it settles: a creature
        // nodding off does not drop its head in a third of a second.
        let over = match (self.phase, self.alive.sleep) {
            (Phase::Asleep { .. }, Some(sleep)) => sleep.settle_us,
            _ => self.alive.blend_us,
        };
        let change = step as f64 / over as f64;
        self.weight = if allowed {
            (self.weight + change).min(1.0)
        } else {
            (self.weight - change).max(0.0)
        };
        if self.phase == Phase::Awake
            && context.free
            && self.working(now_us)
            && context
                .voice
                .is_some_and(|voice| self.alive.states.contains(&voice))
        {
            planned.names.push("still for work");
        }
        // Leaning into a hand kept on its head, only awake and with the body
        // free; it eases in and out, never leaps.
        if self
            .hand_seen_us
            .is_none_or(|seen| now_us.saturating_sub(seen) >= HAND_FRESH_US)
        {
            self.hand = None;
        }
        let leaning = self.hand.is_some() && self.phase == Phase::Awake && context.free;
        self.lean = if leaning {
            (self.lean + step as f64 / LEAN_IN_US as f64).min(1.0)
        } else {
            // Rounding must not leave it leaning by a hair forever.
            let left = self.lean - step as f64 / LEAN_OUT_US as f64;
            if left < 1e-9 { 0.0 } else { left }
        };
        if self.lean > 0.0 {
            planned.offsets = add(planned.offsets, LEAN, ease(self.lean));
            planned.names.push("leaning into a hand");
        }
        // Looking up at a tap on its head, awake and with the body free, as
        // long as a call waits, and on while someone is speaking; never while
        // the lamp thinks or speaks. It eases in fast and out slowly.
        if context.voice == Some(Voice::Listening)
            && let Some(until) = self.looking_until_us.as_mut()
            && now_us < *until
        {
            // A fifth of a second on from each step heard: the longest step.
            *until = (*until).max(now_us + 200_000);
        }
        let may_look = self.looking_until_us.is_some_and(|until| now_us < until)
            && self.phase == Phase::Awake
            && context.free
            && !self.muted();
        let looking = may_look && !matches!(context.voice, Some(Voice::Thinking | Voice::Speaking));
        // A touch that stops the lamp's speech keeps its look (#8635): it is
        // shown once the voice has stopped, within the look's time.
        if !(looking || may_look && context.voice == Some(Voice::Speaking)) {
            self.looking_until_us = None;
        }
        self.look_up = if looking {
            (self.look_up + step as f64 / LOOK_UP_IN_US as f64).min(1.0)
        } else {
            let left = self.look_up - step as f64 / LOOK_UP_OUT_US as f64;
            if left < 1e-9 { 0.0 } else { left }
        };
        if self.look_up > 0.0 {
            let toward = self
                .face_y
                .filter(|(at, _)| now_us.saturating_sub(*at) < LOOK_UP_FACE_US)
                .map_or(0.0, |(_, y)| -y * LOOK_UP_TOWARD);
            let (lift, tip) = self.look_variant;
            let look = BodyOffsets {
                head_pitch: LOOK_UP.head_pitch * lift - toward,
                head_roll: tip,
                ..LOOK_UP
            };
            planned.offsets = add(planned.offsets, look, ease(self.look_up));
            planned.names.push("looking up at a tap");
        }
        if self.weight == 0.0 {
            self.forget_drift();
            self.breath = None;
            return planned;
        }
        // The breath, as the ring's. Its phase jumps once an hour where the
        // ring's does; the body's breath is let catch up at twice its own
        // fastest speed rather than leap.
        let wanted = self.alive.breath.at(now_us, size, self.mood_breath);
        let most = 2.0 * self.alive.breath.speed(size) * step as f64 / 1e6;
        let breath = match self.breath {
            Some(last) => {
                let last = last.values();
                BodyOffsets::from_values(std::array::from_fn(|axis| {
                    let wanted = wanted.values()[axis];
                    last[axis] + (wanted - last[axis]).clamp(-most, most)
                }))
            }
            None => wanted,
        };
        self.breath = Some(breath);
        // Now and then a small drift, eased, held until the next. None
        // begins while the layer is going out: a lamp nodding off or turning
        // to someone does not shift its weight on the way.
        if self.drift_next.is_none() && self.drift_started.is_none() {
            self.drift_next = Some(now_us.saturating_add(self.drift_wait(pace)));
        }
        let body_quiet = self
            .body_moved_us
            .is_none_or(|at| now_us.saturating_sub(at) >= BODY_QUIET_US);
        if DRIFTS
            && allowed
            && body_quiet
            && !self.own_held
            && self.drift_started.is_none()
            && self.drift_next.is_some_and(|at| now_us >= at)
        {
            self.drift_from = self.drift_to;
            self.drift_to = self.drift_target(size);
            self.drift_started = Some(now_us);
            self.drift_next = None;
            self.drifts += 1;
        }
        let drift = self.drift_now(now_us, pace);
        if let Some(started) = self.drift_started {
            planned.names.push("drifting");
            if now_us.saturating_sub(started) as f64 >= self.alive.drift.move_us as f64 * pace {
                self.drift_from = self.drift_to;
                self.drift_started = None;
                self.drift_next = Some(now_us.saturating_add(self.drift_wait(pace)));
            }
        }
        planned.names.push("breathing");
        let layer = add(breath, drift, 1.0);
        planned.offsets = add(planned.offsets, layer, ease(self.weight));
        planned
    }

    /// The sleeping pose and its breath at `now_us`, as far as it has
    /// settled into them, and how far that is.
    fn sleeping(&self, now_us: u64, since: u64) -> (BodyOffsets, f64) {
        let Some(sleep) = self.alive.sleep else {
            return (BodyOffsets::ZERO, 0.0);
        };
        let settled = ease(now_us.saturating_sub(since) as f64 / sleep.settle_us as f64);
        // The sleeping breath is its own (9 s in the catalogue), never the
        // ring's: it keeps the boot clock.
        let pose = add(sleep.pose, sleep.breath.at(now_us, 1.0, None), 1.0);
        (add(BodyOffsets::ZERO, pose, settled), settled)
    }

    /// The current stretch and its contribution, shared with cancellation so
    /// switching to release preserves both the pose and the other layer's weight. It stretches by as much
    /// as it had fallen asleep: `kept` is what was awake still as it woke.
    fn waking(
        &self,
        now_us: u64,
        since: u64,
        from: BodyOffsets,
        kept: f64,
    ) -> (BodyOffsets, f64, bool) {
        let elapsed = now_us.saturating_sub(since);
        let pace = pace(self.alive.energy);
        let length = match &self.alive.wake {
            Some(wake) => wake.duration_us() as f64 * pace,
            None => self.alive.sleep.map_or(1.0, |sleep| sleep.settle_us as f64),
        };
        let share = elapsed as f64 / length;
        let stretch = self.alive.wake.as_ref().map_or(BodyOffsets::ZERO, |wake| {
            let at = (elapsed as f64 / pace) as u64;
            let whole = size(self.alive.energy);
            add(BodyOffsets::ZERO, wake.sample(at), whole * (1.0 - kept))
        });
        (
            add(stretch, from, 1.0 - ease(share)),
            kept + (1.0 - kept) * ease(share),
            share >= 1.0,
        )
    }
}

#[cfg(test)]
mod routine_tests {
    use super::*;
    use pai_msgs::{
        ClockStamp, ControlIntent, ControlSource, Face, MuteReason, ScheduleNotice, TouchIntent,
    };

    const SECOND: u64 = 1_000_000;
    const START: u64 = 100 * SECOND;

    fn life() -> Life {
        let catalogue =
            crate::Catalogue::from_json(include_str!("../alive-behaviours.json")).unwrap();
        Life::new(catalogue.alive.unwrap(), 2 * SECOND, SECOND)
    }

    fn resting() -> Context {
        Context {
            voice: Some(Voice::Resting),
            free: true,
        }
    }

    fn routine() -> Life {
        let mut life = life();
        assert!(life.request_routine_rest(START, &resting()));
        life.step(START, &resting());
        life
    }

    fn stamp(now_us: u64) -> ClockStamp {
        ClockStamp {
            clock_id: "routine-test".into(),
            at_us: now_us,
            sequence: 1,
        }
    }

    fn faces(present: bool) -> Faces {
        Faces {
            faces: if present {
                vec![Face {
                    pitch: None,
                    looking: None,
                    id: "face".into(),
                    xmin: 0.1,
                    ymin: 0.1,
                    xmax: 0.2,
                    ymax: 0.2,
                    confidence: 0.9,
                    yaw: None,
                    facing: None,
                    speaking: None,
                    follows: None,
                }]
            } else {
                vec![]
            },
        }
    }

    /// Asleep by the one sleep rule (`world/state`'s `asleep`).
    fn night(life: &mut Life) -> u64 {
        life.set_rule_asleep(Some(true));
        assert!(life.step(START, &resting()).asleep);
        START
    }

    fn head(gesture: TouchGesture, now_us: u64) -> TouchEvent {
        let tap = gesture == TouchGesture::Tap;
        // Each gesture as Controls says it: a touch at 20 ms, a stroke at a
        // second, which wakes a sleeping lamp (#3747), and a hold at three.
        let (intent, quiet, asleep, held) = match gesture {
            TouchGesture::Tap => (
                TouchIntent::Attend,
                TouchIntent::Attend,
                Some(TouchIntent::Wake),
                200_000,
            ),
            TouchGesture::Touch => (TouchIntent::Stop, TouchIntent::Notice, None, 20_000),
            TouchGesture::Stroke => (
                TouchIntent::Stroke,
                TouchIntent::Stroke,
                Some(TouchIntent::Wake),
                SECOND,
            ),
            _ => (TouchIntent::Sleep, TouchIntent::Sleep, None, 3 * SECOND),
        };
        let event = TouchEvent {
            stamp: stamp(now_us),
            session_id: "controls".into(),
            reader_session_id: "reader".into(),
            enabled: true,
            source: TouchSource::Head,
            name: "head".into(),
            contact_id: 1,
            gesture,
            when_speaking: intent,
            when_quiet: quiet,
            when_asleep: asleep,
            began_us: now_us - held,
            observed_us: now_us,
            released_us: tap.then_some(now_us),
            active_mask: u16::from(!tap),
            active_names: if tap { vec![] } else { vec!["head-1".into()] },
            position: None,
            toward_pad: None,
            distance: 0.0,
            speed: 0.0,
        };
        event.check().unwrap();
        event
    }

    /// The one sleep rule: the head bows when it says the lamp sleeps and
    /// lifts when it says awake, at any hour. No face and no hour decide it.
    #[test]
    fn the_head_sleeps_and_wakes_by_moods_word_alone() {
        let mut life = life();
        life.faces(START, &faces(false), 0.5);
        for minute in 0..60 {
            let at = START + minute * 60 * SECOND;
            assert!(!life.step(at, &resting()).asleep, "nobody for {minute} min");
        }
        let now = START + 3_600 * SECOND;
        life.set_rule_asleep(Some(true));
        assert!(life.step(now, &resting()).asleep);
        // The rule wakes at an arrival; the face by itself does nothing here.
        life.faces(now + SECOND, &faces(true), 0.5);
        assert!(life.step(now + SECOND, &resting()).asleep);
        life.set_rule_asleep(Some(false));
        let woken = life.step(now + SECOND + 20_000, &resting());
        assert!(!woken.asleep && woken.names.contains(&"waking"));
    }

    /// A rule that is down says nothing: the head neither bows nor lifts by that.
    #[test]
    fn no_word_from_mood_leaves_the_head_as_it_is() {
        let mut life = life();
        life.set_rule_asleep(None);
        assert!(!life.step(START, &resting()).asleep);
        let now = night(&mut life);
        life.set_rule_asleep(None);
        assert!(life.step(now + 60 * SECOND, &resting()).asleep);
    }

    /// Asleep for a moment, as by a privacy slide that is only brushed, it doesn't stretch as after a night.
    #[test]
    fn it_stretches_by_as_much_as_it_slept() {
        let life = life();
        // How far its head lifts while it wakes.
        let lifts = |slept_us: u64| {
            let (from, settled) = life.sleeping(START + slept_us, START);
            let at = |tick: u64| life.waking(START + tick * 20_000, START, from, 1.0 - settled);
            let lifted = (0..250).map(|tick| -at(tick).0.head_pitch);
            lifted.fold(0.0, f64::max)
        };
        let (night, moment) = (lifts(60 * SECOND), lifts(SECOND / 5));
        assert!(night > 0.03, "{night}");
        assert!(moment < night / 5.0, "{moment} of {night}");
    }

    /// The rule says awake every second: a person's own sleep (a hand held on
    /// the head) and a skill's leased rest are not its to end.
    #[test]
    fn moods_word_wakes_neither_a_persons_sleep_nor_a_skills_rest() {
        let mut manual = life();
        manual.head_touch(START, &head(TouchGesture::Hold, START));
        assert!(manual.step(START, &resting()).asleep);
        let mut rest = routine();
        for life in [&mut manual, &mut rest] {
            life.set_rule_asleep(Some(false));
            assert!(life.step(START + SECOND, &resting()).asleep);
        }
    }

    /// The rule asleep, it bows only with the body free and the voice resting,
    /// and once a hand is off it.
    #[test]
    fn it_does_not_bow_in_a_hand_or_a_turn() {
        for context in [
            Context {
                voice: Some(Voice::Resting),
                free: false,
            },
            Context {
                voice: Some(Voice::Listening),
                free: true,
            },
            Context {
                voice: None,
                free: true,
            },
        ] {
            let mut life = life();
            life.set_rule_asleep(Some(true));
            assert!(!life.step(START, &context).asleep);
            assert!(life.step(START + 20_000, &resting()).asleep);
        }
        let mut held = life();
        held.head_touch(START, &head(TouchGesture::Stroke, START));
        held.set_rule_asleep(Some(true));
        assert!(!held.step(START, &resting()).asleep);
    }

    /// A reminder said to an empty room wakes the head and not the rule: it
    /// stays up [`UP_FOR_US`] past the lamp's last word, then bows again.
    #[test]
    fn woken_by_what_mood_sleeps_through_it_bows_again_after_its_last_word() {
        let mut life = life();
        let now = night(&mut life);
        let speaking = Context {
            voice: Some(Voice::Speaking),
            free: true,
        };
        let spoke = now + 10 * SECOND;
        assert!(!life.step(spoke, &speaking).asleep);
        let mut bowed = None;
        for at in (spoke..spoke + 2 * UP_FOR_US).step_by(100_000).skip(1) {
            if life.step(at, &resting()).asleep {
                bowed.get_or_insert(at);
            }
        }
        assert_eq!(bowed, Some(spoke + UP_FOR_US));
    }

    /// A skill's rest let go while the rule says asleep stays down, by its
    /// word: no lift only to bow again.
    #[test]
    fn a_rest_let_go_while_mood_sleeps_stays_down() {
        let mut life = routine();
        life.set_rule_asleep(Some(true));
        assert!(life.release_routine(START + SECOND));
        assert!(!life.routine_owned());
        assert!(life.step(START + SECOND, &resting()).asleep);
        life.set_rule_asleep(Some(false));
        assert!(!life.step(START + 2 * SECOND, &resting()).asleep);
    }

    #[test]
    fn routine_rest_and_wake_require_the_current_free_resting_context() {
        let mut life = life();
        for context in [
            Context {
                voice: None,
                free: true,
            },
            Context {
                voice: Some(Voice::Resting),
                free: false,
            },
            Context {
                voice: Some(Voice::Listening),
                free: true,
            },
            Context {
                voice: Some(Voice::Speaking),
                free: true,
            },
        ] {
            assert!(!life.request_routine_rest(START, &context));
        }
        life.set_privacy_muted(true);
        assert!(!life.request_routine_rest(START, &resting()));
        life.set_privacy_muted(false);
        assert!(life.request_routine_rest(START, &resting()));
        life.set_privacy_muted(true);
        assert!(!life.wake_routine(START + SECOND, &resting()));
        life.set_privacy_muted(false);
        assert!(!life.wake_routine(
            START + SECOND,
            &Context {
                voice: None,
                free: true
            }
        ));
        assert!(!life.wake_routine(
            START + SECOND,
            &Context {
                voice: Some(Voice::Resting),
                free: false
            }
        ));
        life.voice_mute(
            START + SECOND,
            &VoiceMute {
                muted: true,
                reason: None,
                muted_by: None,
                control: false,
                hears_name: false,
            },
        );
        assert!(!life.wake_routine(START + SECOND, &resting()));
        assert!(life.asleep());
    }

    #[test]
    fn renewing_rest_does_not_restart_it_and_wake_is_once() {
        let mut life = routine();
        assert!(life.request_routine_rest(START + SECOND, &resting()));
        assert_eq!(life.phase, Phase::Asleep { since: START });
        let now = START + 5 * SECOND;
        assert!(life.wake_routine(now, &resting()));
        assert!(life.routine_owned());
        assert!(!life.wake_routine(now + SECOND, &resting()));
        assert!(!life.request_routine_rest(now + SECOND, &resting()));
        assert!(
            life.step(now + SECOND, &resting())
                .names
                .contains(&"waking")
        );
        life.step(now + 4 * SECOND, &resting());
        assert_eq!(life.phase, Phase::Awake);
        assert!(!life.routine_owned());
    }

    /// Each look up at a touch is a little unlike the last (#11876, piece
    /// 11): the first the authored one, no two in a row the same, all five
    /// in turn. A tap that follows while it looks keeps the look it has.
    #[test]
    fn each_look_up_at_a_touch_is_a_little_unlike_the_last() {
        let mut life = life();
        life.step(START, &resting());
        let mut shown = Vec::new();
        let mut now = START;
        for _ in 0..=LOOK_UP_VARIANTS.len() {
            life.head_touch(now, &head(TouchGesture::Tap, now));
            let first = life.look_variant;
            let again = now + 100_000;
            life.head_touch(again, &head(TouchGesture::Tap, again));
            assert_eq!(life.look_variant, first);
            shown.push(first);
            let mut at = now;
            while at < now + 4 * SECOND {
                at += 20_000;
                life.step(at, &resting());
            }
            assert!(!life.looking_up());
            now = at + SECOND;
        }
        assert_eq!(shown[0], LOOK_UP_VARIANTS[0]);
        assert!(shown.windows(2).all(|pair| pair[0] != pair[1]), "{shown:?}");
        assert!(
            LOOK_UP_VARIANTS
                .iter()
                .all(|variant| shown[..LOOK_UP_VARIANTS.len()].contains(variant))
        );
        assert_eq!(shown[LOOK_UP_VARIANTS.len()], shown[0]);
        // Each a small change: the lift within a sixth of the authored one,
        // the tip under two degrees.
        for (lift, tip) in LOOK_UP_VARIANTS {
            assert!((lift - 1.0).abs() <= 0.16 && tip.abs() < 0.035);
        }
    }

    #[test]
    fn a_new_routine_does_not_replace_feedback_to_a_hand() {
        let mut life = life();
        life.step(START, &resting());
        life.head_touch(START, &head(TouchGesture::Tap, START));
        assert!(life.looking_up());
        assert!(!life.request_routine_rest(START, &resting()));
        assert!(
            life.step(START + 20_000, &resting())
                .names
                .contains(&"looking up at a tap")
        );
    }

    #[test]
    fn releasing_rest_or_a_stretch_is_continuous_and_never_runs_more_wake_frames() {
        for stretching in [false, true] {
            let mut life = routine();
            let mut now = START + 5 * SECOND;
            if stretching {
                assert!(life.wake_routine(now, &resting()));
                now += SECOND;
            }
            let before = life.step(now, &resting());
            assert!(life.release_routine(now));
            let after = life.step(now, &resting());
            assert_eq!(after.offsets, before.offsets);
            assert_eq!(after.keep, before.keep);
            assert!(!life.routine_owned());
            assert!(!life.release_routine(now));
            assert!(!life.request_routine_rest(now, &resting()));
            let mut previous = after.offsets;
            for elapsed in (20_000..=4 * SECOND).step_by(20_000) {
                let next = life.step(now + elapsed, &resting());
                assert!(!next.names.contains(&"waking"));
                assert!(
                    next.offsets
                        .values()
                        .iter()
                        .zip(previous.values())
                        .all(|(a, b)| (a - b).abs() < 0.01)
                );
                previous = next.offsets;
            }
            assert_eq!(life.phase, Phase::Awake);
        }
    }

    #[test]
    fn voice_sleep_takes_ownership_before_the_next_tick_and_keeps_it_after_staleness() {
        for stretching in [false, true] {
            let mut life = routine();
            let now = START + 5 * SECOND;
            if stretching {
                assert!(life.wake_routine(now, &resting()));
            }
            life.voice_mute(
                now,
                &VoiceMute {
                    muted: true,
                    reason: Some(MuteReason::Sleep),
                    muted_by: None,
                    control: false,
                    hears_name: false,
                },
            );
            assert!(!life.routine_owned());
            assert!(!life.wake_routine(now, &resting()));
            assert!(!life.release_routine(now));
            assert!(life.step(now, &resting()).asleep);
            let stale = now + VOICE_MUTE_KEPT_US + SECOND;
            assert!(!life.wake_routine(stale, &resting()));
            assert!(!life.release_routine(stale));
            assert!(life.step(stale, &resting()).asleep);
        }
    }

    /// Put to sleep, it is the gate that says when its name woke it: something like the name, too unsure for that, doesn't
    /// lift the head of a lamp that sleeps on (Quiet 2, 28 Dec).
    #[test]
    fn a_name_lifts_no_head_before_the_gate_says_that_it_is_awake() {
        let mut life = life();
        let mute = |muted: bool| VoiceMute {
            muted,
            reason: muted.then_some(MuteReason::Sleep),
            muted_by: None,
            control: false,
            hears_name: muted,
        };
        life.voice_mute(START, &mute(true));
        assert!(life.step(START, &resting()).asleep);
        let now = START + SECOND;
        life.voice_mute(now, &mute(true));
        life.name(now, now, 0);
        let planned = life.step(now + FRAME, &resting());
        assert!(
            planned.asleep && !planned.names.contains(&"waking"),
            "{:?}",
            planned.names
        );
        life.voice_mute(now + SECOND, &mute(false));
        let planned = life.step(now + SECOND, &resting());
        assert!(planned.names.contains(&"waking"), "{:?}", planned.names);
    }

    #[test]
    fn a_manual_head_sleep_cannot_be_taken_or_released_by_the_routine() {
        let mut life = life();
        life.head_touch(START, &head(TouchGesture::Hold, START));
        assert!(!life.request_routine_rest(START, &resting()));
        assert!(life.step(START, &resting()).asleep);
        assert!(!life.request_routine_rest(START + SECOND, &resting()));
        assert!(!life.wake_routine(START + SECOND, &resting()));
        assert!(!life.release_routine(START + SECOND));
        life.head_touch(START + SECOND, &head(TouchGesture::Tap, START + SECOND));
        assert!(
            life.step(START + SECOND, &resting())
                .names
                .contains(&"waking")
        );
    }

    #[test]
    fn name_touch_reminder_and_conversation_wakes_supersede_routine_ownership() {
        for reflex in 0..5 {
            let mut life = routine();
            let now = START + 5 * SECOND;
            let mut context = resting();
            match reflex {
                0 => life.name(now, now, 0),
                1 => life.head_touch(now, &head(TouchGesture::Tap, now)),
                2 => life.touch(&ControlGesture {
                    stamp: stamp(now),
                    session_id: "controls".into(),
                    source: ControlSource::Base,
                    name: "base".into(),
                    gesture: Gesture::Tap,
                    intent: ControlIntent::Stop,
                    duration_us: 100_000,
                    released_us: now,
                    enabled: true,
                }),
                3 => life.due(&ScheduleDue {
                    told: Vec::new(),
                    stamp: stamp(now),
                    store_id: "0123456789abcdef0123456789abcdef".into(),
                    revision: 1,
                    enabled: true,
                    ready: true,
                    pending: 1,
                    waiting_for_clock: 0,
                    skill: None,
                    yours: Vec::new(),
                    missed_skill: false,
                    oldest: Some(ScheduleNotice {
                        words: None,
                        rang: false,
                        id: 1,
                        delivery: 1,
                        due_unix_ms: 1_000,
                        late_by_ms: None,
                        late: false,
                        wake: false,
                    }),
                }),
                _ => context.voice = Some(Voice::Thinking),
            }
            assert!(
                life.step(now, &context).names.contains(&"waking"),
                "reflex {reflex}"
            );
            assert!(!life.routine_owned(), "reflex {reflex}");
            assert!(!life.release_routine(now), "reflex {reflex}");
            assert!(!life.wake_routine(now, &resting()), "reflex {reflex}");
        }
    }

    /// #3747: asleep, a hand that stays on the head wakes it at the stroke,
    /// not only a short tap; its first touch alone doesn't (a lone edge is
    /// noise).
    #[test]
    fn a_hand_kept_on_the_head_wakes_a_sleeping_lamp() {
        let mut life = routine();
        let now = START + 5 * SECOND;
        assert!(life.step(now, &resting()).asleep);
        let mut touch = head(TouchGesture::Touch, now);
        touch.began_us = now - 20_000;
        life.head_touch(now, &touch);
        assert!(life.step(now, &resting()).asleep, "a touch alone");
        let later = now + SECOND;
        let mut stroke = head(TouchGesture::Stroke, later);
        stroke.began_us = later - SECOND;
        stroke.when_asleep = None;
        life.head_touch(later, &stroke);
        assert!(life.step(later, &resting()).names.contains(&"waking"));
        assert!(!life.routine_owned());
    }

    /// A hand told apart as a pet is for a moment neither held nor petting: it is leaned into again as the next word
    /// names it, and a new hand of the same number is leaned into from its own touch (E18).
    #[test]
    fn a_hand_that_begins_to_pet_is_still_the_hand_it_leans_into() {
        let mut life = life();
        let now = START + SECOND;
        let stroke = head(TouchGesture::Stroke, now);
        let there = [HandHeld {
            source: TouchSource::Head,
            name: "head".into(),
            contact_id: Some(stroke.contact_id),
            began_us: Some(stroke.began_us),
        }];
        life.head_touch(now, &stroke);
        let leans = |life: &Life| life.hand == Some(stroke.contact_id);
        assert!(leans(&life));
        life.held(now + 1_000, &[]);
        assert!(!leans(&life));
        life.held(now + 26_000, &there);
        assert!(leans(&life));
        life.held(now + 2 * SECOND, &[]);
        life.head_touch(
            now + 3 * SECOND,
            &head(TouchGesture::Touch, now + 3 * SECOND),
        );
        life.held(now + 3 * SECOND, &there);
        assert!(leans(&life), "another hand, leaned into from its own touch");
    }

    const LEANING: &str = "leaning into a hand";

    /// E18 "You touch it, and it reacts": an awake, open lamp leans into the
    /// head's qualified touch (Controls' `Touch`, at 20 ms) within 200 ms, not
    /// only at the stroke's second.
    #[test]
    fn a_touch_on_the_head_is_leaned_into_within_200_ms() {
        let mut life = life();
        let now = START + SECOND;
        life.step(now, &resting());
        life.head_touch(now, &head(TouchGesture::Touch, now));
        let first = (1..=10).find(|tick| {
            let at = now + tick * 20_000;
            life.step(at, &resting()).names.contains(&LEANING)
        });
        assert!(first.is_some(), "no lean within 200 ms of the touch");
    }

    /// A ghost beat, a touch let go 46 ms after it (under `HEAD_TAP_MIN_US`):
    /// the lean that began at the touch eases back, and nothing is left of it.
    #[test]
    fn a_46_ms_ghost_beat_on_the_head_leaves_it_unleaned() {
        let mut life = life();
        let now = START + SECOND;
        life.step(now, &resting());
        life.head_touch(now, &head(TouchGesture::Touch, now));
        let began = life.step(now + 20_000, &resting());
        assert!(
            began.names.contains(&LEANING),
            "the lean began at the touch"
        );
        life.step(now + 40_000, &resting());
        life.held(now + 46_000, &[]);
        let mut last = Planned::default();
        for tick in 3..=100 {
            last = life.step(now + tick * 20_000, &resting());
        }
        assert!(!last.names.contains(&LEANING), "{:?}", last.names);
        assert_eq!(life.lean, 0.0);
    }

    #[test]
    fn an_uncorroborated_name_does_not_take_the_routine_but_confirmed_speech_does() {
        let mut life = routine();
        life.alive.sleep.as_mut().unwrap().name_requires_speech = true;
        let now = START + SECOND;
        life.name(now, now, 0);
        assert!(life.routine_owned());
        assert!(life.step(now, &resting()).asleep);
        life.person_speech(now, now);
        assert!(!life.routine_owned());
        assert!(!life.release_routine(now));
        assert!(life.step(now, &resting()).names.contains(&"waking"));
    }

    /// The night's sleep with `PAI_REST_THROUGH_SOUNDS=on`, settled, at
    /// 20 ms ticks from `now`; the head's pitch at each tick and its names.
    fn stir_night(through: bool, speech: bool) -> (Life, u64) {
        let mut life = life();
        if through {
            life.sleep_through_thinking();
        }
        life.alive.sleep.as_mut().unwrap().name_requires_speech = speech;
        // Settled: the idle layer let go over the 4 s of settling.
        let asleep_at = night(&mut life);
        let now = asleep_at + 10 * SECOND;
        for at in (asleep_at..=now).step_by(100_000) {
            life.step(at, &resting());
        }
        assert!(life.asleep() && life.sleeps_through_thinking() == through);
        (life, now)
    }

    const FRAME: u64 = 20_000;

    /// Steps from `from` (exclusive) to `until` (inclusive), each frame's
    /// time, the head's pitch and its names.
    fn frames(
        life: &mut Life,
        from: u64,
        until: u64,
        context: &Context,
    ) -> Vec<(u64, f64, Vec<&'static str>)> {
        ((from + FRAME)..=until)
            .step_by(FRAME as usize)
            .map(|now| {
                let planned = life.step(now, context);
                (now, planned.offsets.head_pitch, planned.names)
            })
            .collect()
    }

    /// The sleeping pose alone (its 9 s breath included) at `now`.
    fn bowed(life: &Life, now: u64) -> f64 {
        let Phase::Asleep { since } = life.phase else {
            panic!("not asleep: {:?}", life.phase);
        };
        life.sleeping(now, since).0.head_pitch
    }

    /// The first builder on #4285 (03:5x): at a counted name the night's
    /// sleep stirs, the head rising a few degrees within half a second, and
    /// it does not wake. Off, the name wakes it at once, as before.
    #[test]
    fn with_the_switch_a_counted_name_stirs_within_half_a_second_and_does_not_wake() {
        let (mut life, now) = stir_night(true, false);
        life.name(now, now, 0);
        let seen = frames(&mut life, now, now + SECOND, &listening_free());
        let first = seen
            .iter()
            .find(|(_, _, names)| names.contains(&"stirring"))
            .expect("no stir");
        assert!(
            first.0 - now <= 2 * FRAME,
            "stirred at +{} us",
            first.0 - now
        );
        let (at, pitch, _) = seen.iter().find(|(at, _, _)| *at == now + 500_000).unwrap();
        let lift = bowed(&life, *at) - pitch;
        assert!(
            (STIR.head_pitch.abs() - 1e-6..=STIR.head_pitch.abs() + 1e-6).contains(&lift),
            "lifted {lift} by +0.5 s"
        );
        // Eased: no frame moves the head more than a hair.
        for pair in seen.windows(2) {
            let moved = (pair[1].1 - pair[0].1).abs();
            assert!(moved < 0.004, "jumped {moved} at {}", pair[1].0);
        }
        assert!(seen.iter().all(|(_, _, names)| !names.contains(&"waking")));
        assert!(life.asleep());
        assert_eq!(life.rest_owner, Some(RestOwner::Rule));

        let (mut life, now) = stir_night(false, false);
        life.name(now, now, 0);
        let names = life.step(now + FRAME, &listening_free()).names;
        assert!(names.contains(&"waking") && !names.contains(&"stirring"));
    }

    /// No answer within 5 s: it settles back to its bow, eased, and the
    /// night's sleep is unbroken (still asleep, still the night's owner,
    /// no wake). The voice thinking meanwhile does not wake it.
    #[test]
    fn with_the_switch_a_name_with_no_answer_settles_back_and_the_sleep_is_unbroken() {
        let (mut life, now) = stir_night(true, false);
        life.name(now, now, 0);
        let thinking = Context {
            voice: Some(Voice::Thinking),
            free: true,
        };
        let mut seen = frames(&mut life, now, now + 2 * SECOND, &listening_free());
        seen.extend(frames(
            &mut life,
            now + 2 * SECOND,
            now + 4 * SECOND,
            &thinking,
        ));
        seen.extend(frames(
            &mut life,
            now + 4 * SECOND,
            now + 10 * SECOND,
            &resting(),
        ));
        let held = seen
            .iter()
            .find(|(at, _, _)| *at == now + 4_900_000)
            .unwrap();
        assert!(bowed(&life, held.0) - held.1 > 0.039, "not held: {held:?}");
        let last = seen.last().unwrap();
        assert!(!last.2.contains(&"stirring"), "{last:?}");
        assert!((last.1 - bowed(&life, last.0)).abs() < 1e-9, "{last:?}");
        for pair in seen.windows(2) {
            assert!(
                (pair[1].1 - pair[0].1).abs() < 0.004,
                "jumped at {}",
                pair[1].0
            );
        }
        assert!(seen.iter().all(|(_, _, names)| !names.contains(&"waking")));
        assert!(life.asleep());
        assert_eq!(life.rest_owner, Some(RestOwner::Rule));
    }

    /// Its answer within the 5 s wakes it fully as it begins, the stretch
    /// rising from where the stir held the head, never dropping first.
    #[test]
    fn with_the_switch_the_answer_after_a_stir_wakes_it_from_the_stir() {
        let (mut life, now) = stir_night(true, false);
        life.name(now, now, 0);
        let mut seen = frames(&mut life, now, now + 3 * SECOND, &listening_free());
        let speaking = Context {
            voice: Some(Voice::Speaking),
            free: true,
        };
        seen.extend(frames(
            &mut life,
            now + 3 * SECOND,
            now + 4 * SECOND,
            &speaking,
        ));
        let woke = seen
            .iter()
            .position(|(_, _, names)| names.contains(&"waking"))
            .expect("not woken");
        assert_eq!(seen[woke].0, now + 3 * SECOND + FRAME);
        assert!(
            seen[woke].1 <= seen[woke - 1].1 + 0.004,
            "dropped from {} to {}",
            seen[woke - 1].1,
            seen[woke].1
        );
        assert!(!life.asleep());
    }

    /// A name not counted (`name_requires_speech` and no person speech:
    /// an ignored sleeping name) does not stir it; one corroborated by
    /// speech after it does.
    #[test]
    fn with_the_switch_an_ignored_sleeping_name_does_not_stir() {
        let (mut life, now) = stir_night(true, true);
        life.name(now, now, 0);
        let seen = frames(&mut life, now, now + 4 * SECOND, &listening_free());
        assert!(
            seen.iter()
                .all(|(_, _, names)| !names.contains(&"stirring")),
            "stirred at an ignored name"
        );
        assert!(!take_notices_empty(&mut life));
        let at = now + 4 * SECOND;
        life.name(at, at, 0);
        life.person_speech(at, at);
        let names = life.step(at + FRAME, &listening_free()).names;
        assert!(names.contains(&"stirring") && !names.contains(&"waking"));
    }

    /// The night's sleep with the switch says it rests through sounds, for
    /// the voice to hold back its answer to a bare name (B at 03:20 on
    /// lamp-06c1, 4 Nov: "Lamp." answered as a call woke it); stirring
    /// too. Off, or awake once its answer wakes it, it is not said.
    #[test]
    fn with_the_switch_the_nights_sleep_says_it_rests_through_sounds() {
        let (mut life, now) = stir_night(true, false);
        let names = life.step(now + FRAME, &resting()).names;
        assert!(names.contains(&RESTING_THROUGH_SOUNDS), "{names:?}");
        life.name(now + FRAME, now + FRAME, 0);
        let names = life.step(now + 2 * FRAME, &listening_free()).names;
        assert!(
            names.contains(&"stirring") && names.contains(&RESTING_THROUGH_SOUNDS),
            "{names:?}"
        );
        let speaking = Context {
            voice: Some(Voice::Speaking),
            free: true,
        };
        let names = life.step(now + 3 * FRAME, &speaking).names;
        assert!(
            names.contains(&"waking") && !names.contains(&RESTING_THROUGH_SOUNDS),
            "{names:?}"
        );

        let (mut life, now) = stir_night(false, false);
        let names = life.step(now + FRAME, &resting()).names;
        assert!(
            names.contains(&"asleep") && !names.contains(&RESTING_THROUGH_SOUNDS),
            "{names:?}"
        );
    }

    fn take_notices_empty(life: &mut Life) -> bool {
        life.advance_name(u64::MAX / 2);
        life.take_name_notices().is_empty()
    }

    fn listening_free() -> Context {
        Context {
            voice: Some(Voice::Listening),
            free: true,
        }
    }
}
