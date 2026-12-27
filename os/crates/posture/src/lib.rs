//! pai-posture: where the lamp's own body is (Brain v3, `docs/brain-v3.md`).
//!
//! A detector: it reads the joints' raw angles on `body/joint_states` and
//! the body's folded and stand poses on `body/limits`, and says on
//! `body/posture` whether the lamp is folded, rising, standing or folding,
//! how far up it is, where it aims and whether it moves. It reports, and
//! never decides; the body itself does not change.
//!
//! - **share** is how far the arm is from its folded pose toward its stand
//!   pose, 0 to 100: the mean of the shoulder's and the elbow's share of
//!   their way, each clamped to the way.
//! - **stand** follows the body's stand controller (`body/now`). A gesture
//!   on a standing lamp can move both arm joints without a rise or fold.
//!   Under a hand, or without fresh controller information, the measured
//!   share and direction still tell where the arm is going.
//! - **aim** is the base's yaw and the head's pitch, in radians from where
//!   the body found them (`home` in `body/limits`), the way their counts
//!   grow; from the middle of the turn where the body gives no home.
//! - **moving** is any joint turning faster than [`MOVING_RAD_S`], and stays
//!   true until every joint has been slower for [`SETTLE_US`].
//! - **since_us** is when the stand became what it is, on the reading's
//!   clock: folded since then, standing since then. A lamp stands until it
//!   is folded: a shift, a swing of the arm in a dance or another height
//!   keeps when it stood up. From the first reading it is that reading's
//!   time, as nothing earlier is known.
//! - **asked** is the stand a person asked (`body/stand_asked`, kept by the
//!   bus), in place of the body's own `--stand-share`: its share and when it
//!   was said. A lamp standing at 30% says why. The lamp's own lower `stand`
//!   is no person's, and leaves it (contract 0.222).
//! - **by_hand** is whether a hand left it where it is: the last time a
//!   joint turned, the body said a hand pushed it (`body/hand`, heard within
//!   [`HAND_FRESH_US`]). The body moving by itself after makes it false. An
//!   arm let go at rest isn't felt by the body as a hand, so it isn't seen.
//! - **waits_for_hand** is the body's own word that it can't get up by itself (`body/hand`'s `wanted`,
//!   heard within [`HAND_FRESH_US`]). Wherever its arm lies then, it doesn't stand: `stand` is folded and
//!   the share 0. By the joints alone an elbow thrown back past its stand counted as all the way up
//!   (#12964, 26 Dec: "standing, 51" of a lamp that lay on the table).
//!
//! Without both poses for the shoulder or the elbow (a lamp that cannot
//! stand) or without a fresh reading of the joints, nothing is said: a
//! posture is never guessed.
use pai_msgs::{AskedStand, BodyLimits, BodyNow, JointState, StandAsked, StandMotion};
use std::f64::consts::TAU;

/// The bus name pai-posture publishes under.
pub const PUBLISHER: &str = "posture";
/// The bus name it reads the body's topics under.
pub const SUBSCRIBER: &str = "posture";
/// Every name pai-posture publishes under, held to the bus's own rule by a
/// test (`tests/program.rs`).
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under, held to the same rule.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// At or under this share, settled or on the way down, the lamp is folded.
pub const FOLDED_IN: u8 = 5;
/// Over this share a folded lamp is no longer folded.
pub const FOLDED_OUT: u8 = 8;
/// A standing lamp that moves more than this many points of share from
/// where it stood is rising or folding; less is a shift.
pub const DRIFT: u8 = 10;
/// The share changing faster than this, in points a second, is a direction.
/// A one-count jitter on both arm joints between two readings 40 ms apart
/// is about 4 points a second on lamp-fc4b; a whole rise averages about 40.
pub const RATE: f64 = 10.0;
/// A joint turning faster than this, in radians a second, moves. One count
/// between two readings 40 ms apart is about 0.04.
pub const MOVING_RAD_S: f64 = 0.1;
/// Slower than [`RATE`] and [`MOVING_RAD_S`] for this long is settled.
pub const SETTLE_US: u64 = 400_000;
/// A reading of the joints older than this says nothing of where the lamp
/// is now: pai-body's own `LASTS`.
pub const STALE_US: u64 = 1_000_000;
/// `body/hand` is said at least every 100 ms: a push heard longer ago than
/// this is no hand now.
pub const HAND_FRESH_US: u64 = 1_000_000;
/// Said again this often when nothing changes.
pub const HEARTBEAT_US: u64 = 1_000_000;
/// A change is said at most this often, but for a change of stand, which is
/// said at once.
pub const LEAST_GAP_US: u64 = 100_000;
/// The aim moving this far, in radians (about 3 degrees), is a change.
pub const AIM_STEP: f64 = 0.05;
/// A joint whose folded and stand poses are closer than this many counts
/// has no way to measure a share along.
const LEAST_WAY: f64 = 20.0;
/// A servo's turn, and its middle, the angle nothing (pai-body's frame).
const COUNTS_A_TURN: f64 = 4096.0;
const MIDDLE: f64 = 2048.0;

/// The contract's types (`docs/brain-v3-contract.md`), as pai-world reads them.
pub use pai_msgs::{Aim, BodyPosture, Stand};

fn radians(counts: u16) -> f64 {
    (f64::from(counts) - MIDDLE) * TAU / COUNTS_A_TURN
}

/// One arm joint's way from folded to stand, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    folded: f64,
    stand: f64,
}

impl Way {
    fn share(&self, position: f64) -> f64 {
        ((position - self.folded) / (self.stand - self.folded)).clamp(0.0, 1.0)
    }

    /// Points of share a second at `velocity` radians a second.
    fn rate(&self, velocity: f64) -> f64 {
        100.0 * velocity / (self.stand - self.folded)
    }
}

/// What `body/limits` tells pai-posture.
#[derive(Clone, Debug, Default, PartialEq)]
struct Frame {
    shoulder: Option<Way>,
    elbow: Option<Way>,
    yaw_home: f64,
    pitch_home: f64,
}

impl Frame {
    fn from(limits: &BodyLimits) -> Self {
        let joint = |name: &str| limits.joints.iter().find(|joint| joint.name == name);
        let way = |name: &str| {
            let joint = joint(name)?;
            let (folded, stand) = (joint.folded?, joint.stand?);
            (f64::from(folded.abs_diff(stand)) >= LEAST_WAY).then(|| Way {
                folded: radians(folded),
                stand: radians(stand),
            })
        };
        let home = |name: &str| {
            joint(name)
                .and_then(|joint| joint.home)
                .map_or(0.0, radians)
        };
        Frame {
            shoulder: way("shoulder"),
            elbow: way("elbow"),
            yaw_home: home("base_yaw"),
            pitch_home: home("head_pitch"),
        }
    }

    fn arm(&self) -> impl Iterator<Item = (&'static str, Way)> + '_ {
        [("shoulder", self.shoulder), ("elbow", self.elbow)]
            .into_iter()
            .filter_map(|(name, way)| way.map(|way| (name, way)))
    }
}

/// One reading of the joints, by name.
#[derive(Clone, Debug, PartialEq)]
struct Reading {
    at_us: u64,
    name: Vec<String>,
    position: Vec<f64>,
    /// Given by the body, or worked out from the reading before.
    velocity: Vec<f64>,
}

impl Reading {
    fn of(state: &JointState, at_us: u64, before: Option<&Reading>) -> Option<Self> {
        if state.check().is_err() || state.position.len() != state.name.len() {
            return None;
        }
        let velocity = if state.velocity.len() == state.name.len() {
            state.velocity.clone()
        } else {
            // No speed from the body: from the reading before, when there is
            // one of the same joints a little earlier.
            match before {
                Some(was)
                    if was.name == state.name
                        && at_us > was.at_us
                        && at_us - was.at_us <= STALE_US =>
                {
                    let seconds = (at_us - was.at_us) as f64 / 1e6;
                    state
                        .position
                        .iter()
                        .zip(&was.position)
                        .map(|(now, then)| (now - then) / seconds)
                        .collect()
                }
                _ => vec![0.0; state.name.len()],
            }
        };
        Some(Reading {
            at_us,
            name: state.name.clone(),
            position: state.position.clone(),
            velocity,
        })
    }

    fn index(&self, joint: &str) -> Option<usize> {
        self.name.iter().position(|name| name == joint)
    }

    fn position(&self, joint: &str) -> Option<f64> {
        self.index(joint).map(|index| self.position[index])
    }

    fn velocity(&self, joint: &str) -> Option<f64> {
        self.index(joint).map(|index| self.velocity[index])
    }
}

/// Which way the share goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Still,
}

/// The posture's state between readings.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Folded,
    Rising,
    /// Up and settled at this share.
    Standing(u8),
    Folding,
}

impl State {
    fn stand(self) -> Stand {
        match self {
            State::Folded => Stand::Folded,
            State::Rising => Stand::Rising,
            State::Standing(_) => Stand::Standing,
            State::Folding => Stand::Folding,
        }
    }

    /// The next state from a reading's share and direction. `settled` is the
    /// share having been still for [`SETTLE_US`].
    fn next(self, share: u8, way: Direction, settled: bool) -> State {
        let still = way == Direction::Still;
        match self {
            State::Folded if share <= FOLDED_OUT => State::Folded,
            State::Folded => match way {
                Direction::Up => State::Rising,
                Direction::Down => State::Folding,
                Direction::Still if settled => State::Standing(share),
                Direction::Still => State::Folded,
            },
            State::Rising => match way {
                Direction::Down => State::Folding,
                Direction::Still if settled => settle(share),
                _ => State::Rising,
            },
            State::Folding if share <= FOLDED_IN && !matches!(way, Direction::Up) => State::Folded,
            State::Folding => match way {
                Direction::Up => State::Rising,
                Direction::Still if settled => settle(share),
                _ => State::Folding,
            },
            State::Standing(_) if share <= FOLDED_IN => State::Folded,
            State::Standing(stood) => match way {
                Direction::Down if share.saturating_add(DRIFT) < stood => State::Folding,
                Direction::Up if share > stood.saturating_add(DRIFT) => State::Rising,
                // A settled shift moves where it stands.
                _ if still && settled => State::Standing(share),
                _ => State::Standing(stood),
            },
        }
    }

    /// The first state, from nothing known before.
    fn first(share: u8, way: Direction) -> State {
        match way {
            _ if share <= FOLDED_IN => State::Folded,
            Direction::Up => State::Rising,
            Direction::Down => State::Folding,
            Direction::Still => State::Standing(share),
        }
    }
}

/// A settled arm: folded at the bottom, standing anywhere above.
fn settle(share: u8) -> State {
    if share <= FOLDED_IN {
        State::Folded
    } else {
        State::Standing(share)
    }
}

/// The detector: fed the body's topics, it says the posture when it is due.
#[derive(Debug, Default)]
pub struct Posture {
    frame: Option<Frame>,
    reading: Option<Reading>,
    state: Option<State>,
    stand_motion: Option<(StandMotion, u64)>,
    /// When the share last moved, and when a joint last moved.
    share_moved_us: Option<u64>,
    /// When the stand became what it is.
    since_us: Option<u64>,
    /// When it stood up, until it is folded.
    stood_us: Option<u64>,
    /// The stand a person asked, as the bus keeps it.
    asked: Option<AskedStand>,
    /// The body's last `body/hand`: pushed, and when it was heard.
    hand: Option<(bool, u64)>,
    /// The last joint turn came under a hand.
    by_hand: bool,
    /// When the body last said that it waits for a hand.
    wanted_us: Option<u64>,
    joint_moved_us: Option<u64>,
    /// The posture as of the newest reading.
    now: Option<BodyPosture>,
    /// The last one said, and when.
    said: Option<(BodyPosture, u64)>,
}

/// Why nothing is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silent {
    /// No `body/limits` yet.
    NoLimits,
    /// `body/limits` has no folded and stand poses for the arm.
    NoPoses,
    /// No reading of the joints yet, or none with the arm's joints.
    NoJoints,
    /// The newest reading is older than [`STALE_US`].
    Stale,
}

impl Posture {
    pub fn new() -> Self {
        Self::default()
    }

    /// The direction of the stand, separate from gestures over it. Older
    /// writers clear any direction left by an earlier body.
    pub fn stand_motion(&mut self, motion: Option<StandMotion>, at_us: u64) {
        self.stand_motion = motion.map(|motion| (motion, at_us));
    }

    /// The body's newest limits.
    pub fn limits(&mut self, limits: &BodyLimits) {
        let frame = Frame::from(limits);
        if self.frame.as_ref() != Some(&frame) {
            // Another frame: the share and the aim are measured anew.
            self.frame = Some(frame);
            self.state = None;
            if let Some(reading) = self.reading.clone() {
                self.feel(reading);
            }
        }
    }

    /// The joints, read at `at_us` on the host's monotonic clock (when the
    /// program took the message). A reading not later than the one before
    /// is passed over.
    pub fn joints(&mut self, state: &JointState, at_us: u64) {
        if self.reading.as_ref().is_some_and(|was| at_us <= was.at_us) {
            return;
        }
        if let Some(reading) = Reading::of(state, at_us, self.reading.as_ref()) {
            self.feel(reading);
        }
    }

    fn feel(&mut self, reading: Reading) {
        let at = reading.at_us;
        self.reading = Some(reading);
        let Some(frame) = self.frame.as_ref() else {
            self.now = None;
            return;
        };
        let reading = self.reading.as_ref().expect("just set");
        let arm: Vec<(f64, f64)> = frame
            .arm()
            .filter_map(|(name, way)| {
                Some((
                    way.share(reading.position(name)?),
                    way.rate(reading.velocity(name)?),
                ))
            })
            .collect();
        if arm.is_empty() {
            self.now = None;
            return;
        }
        let count = arm.len() as f64;
        let waits = (self.wanted_us).is_some_and(|heard| at.saturating_sub(heard) <= HAND_FRESH_US);
        let share = match waits {
            true => 0,
            false => {
                (100.0 * arm.iter().map(|(share, _)| share).sum::<f64>() / count).round() as u8
            }
        };
        let rate = arm.iter().map(|(_, rate)| rate).sum::<f64>() / count;
        let way = if rate > RATE {
            Direction::Up
        } else if rate < -RATE {
            Direction::Down
        } else {
            Direction::Still
        };
        if way != Direction::Still || self.share_moved_us.is_none() {
            self.share_moved_us = Some(at);
        }
        let settled = way == Direction::Still
            && self
                .share_moved_us
                .is_some_and(|moved| at.saturating_sub(moved) >= SETTLE_US);
        let pushed = self
            .hand
            .is_some_and(|(pushed, heard)| pushed && at.saturating_sub(heard) <= HAND_FRESH_US);
        let motion = self
            .stand_motion
            .filter(|&(_, heard)| {
                !pushed
                    && std::time::Duration::from_micros(at.saturating_sub(heard)) <= BodyNow::LASTS
            })
            .map(|(motion, _)| motion);
        let state = match motion {
            _ if waits => State::Folded,
            Some(StandMotion::Rising) => State::Rising,
            Some(StandMotion::Folding) if share > FOLDED_IN => State::Folding,
            Some(_) => settle(share),
            None => match self.state {
                None => State::first(share, way),
                Some(state) => state.next(share, way, settled),
            },
        };
        if self.state.map(State::stand) != Some(state.stand()) || self.since_us.is_none() {
            self.since_us = Some(match state {
                State::Folded => {
                    self.stood_us = None;
                    at
                }
                State::Standing(_) => *self.stood_us.get_or_insert(at),
                State::Rising | State::Folding => at,
            });
        }
        self.state = Some(state);
        let turning = reading.velocity.iter().any(|v| v.abs() > MOVING_RAD_S);
        if turning {
            self.joint_moved_us = Some(at);
            self.by_hand = pushed;
        }
        let moving = self
            .joint_moved_us
            .is_some_and(|moved| at.saturating_sub(moved) < SETTLE_US);
        let from_home =
            |joint: &str, home: f64| reading.position(joint).map_or(0.0, |at| at - home);
        self.now = Some(BodyPosture {
            stand: state.stand(),
            share,
            aim: Aim {
                yaw_rad: from_home("base_yaw", frame.yaw_home),
                pitch_rad: from_home("head_pitch", frame.pitch_home),
            },
            moving,
            at_us: at,
            since_us: self.since_us.unwrap_or(at),
            asked: self.asked,
            by_hand: self.by_hand,
            waits_for_hand: waits,
        });
    }

    /// Whether the body says at `at_us` that it waits for a hand.
    pub fn wanted(&mut self, wanted: bool, at_us: u64) {
        self.wanted_us = wanted.then_some(at_us);
    }

    /// The body's `body/hand`, heard at `at_us` on the clock of the joints'
    /// readings: whether a hand pushes it now.
    pub fn hand(&mut self, pushed: bool, at_us: u64) {
        self.hand = Some((pushed, at_us));
    }

    /// The stand a person asked, as the bus now keeps it on
    /// `body/stand_asked`, with the Unix milliseconds it was said; `None`
    /// when none is kept. A share `pai-body` would not take (0, over 100) is
    /// no ask, as the body reads it, and 100 is the stand as made (the pose
    /// skill's "normal"), which lowers nothing, so it is no ask either. Said
    /// with the next posture.
    pub fn asked(&mut self, asked: Option<(StandAsked, u64)>) {
        let asked = asked
            .filter(|(asked, _)| asked.check().is_ok() && asked.persons() < StandAsked::MOST)
            .map(|(asked, at_unix_ms)| AskedStand {
                share: asked.persons(),
                at_unix_ms,
            })
            // Still that height, from when it was asked: a `stand` of the lamp's own is kept too.
            .map(|asked| {
                self.asked
                    .filter(|was| was.share == asked.share)
                    .unwrap_or(asked)
            });
        if asked != self.asked {
            self.asked = asked;
            if let Some(now) = self.now.as_mut() {
                now.asked = asked;
            }
        }
    }

    /// Why nothing would be said at `now_us`, if so.
    pub fn silent(&self, now_us: u64) -> Option<Silent> {
        let Some(frame) = self.frame.as_ref() else {
            return Some(Silent::NoLimits);
        };
        if frame.arm().next().is_none() {
            return Some(Silent::NoPoses);
        }
        let Some(posture) = self.now.as_ref() else {
            return Some(Silent::NoJoints);
        };
        (now_us.saturating_sub(posture.at_us) > STALE_US).then_some(Silent::Stale)
    }

    /// The posture, if it is to be said at `now_us`: at once when the stand
    /// changes, within [`LEAST_GAP_US`] when anything else does, and each
    /// [`HEARTBEAT_US`] when nothing does.
    pub fn take(&mut self, now_us: u64) -> Option<BodyPosture> {
        if self.silent(now_us).is_some() {
            return None;
        }
        let posture = self.now?;
        let due = match self.said.as_ref() {
            None => true,
            Some((last, at)) => {
                let since = now_us.saturating_sub(*at);
                last.stand != posture.stand
                    || (changed(last, &posture) && since >= LEAST_GAP_US)
                    || since >= HEARTBEAT_US
            }
        };
        if !due {
            return None;
        }
        self.said = Some((posture, now_us));
        Some(posture)
    }
}

/// Anything but the time changed, the aim by more than [`AIM_STEP`].
fn changed(last: &BodyPosture, now: &BodyPosture) -> bool {
    last.stand != now.stand
        || last.share != now.share
        || last.moving != now.moving
        || last.asked != now.asked
        || last.by_hand != now.by_hand
        || last.waits_for_hand != now.waits_for_hand
        || (last.aim.yaw_rad - now.aim.yaw_rad).abs() > AIM_STEP
        || (last.aim.pitch_rad - now.aim.pitch_rad).abs() > AIM_STEP
}

#[cfg(test)]
mod tests;
