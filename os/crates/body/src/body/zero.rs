//! The arm's zero set again (#13226, `docs/body.md`, "The arm's zero"), for a lamp whose servos are fine and whose stored
//! zero doesn't fit the arm any more: it reads a folded arm as bent back too far, asks for an arm that lies folded to be
//! folded, and never starts.
//!
//! The body is stopped and the lamp lies folded. [`Way::Quick`] leaves it so: one arm joint that reads a quarter turn under
//! its fold, with everything else right, is taken back by what it is off. In [`Way::ByHand`] a person moves every joint to
//! both its ends and folds the lamp again: the fold sets the shoulder and the elbow, the two ends that the factory stored in
//! their servos set the base, the wrist and the head.
//!
//! Nothing here moves a joint. Torque is only written off, never off an arm that stands, and besides it one register a servo:
//! its zero (31), between its unlock and its lock (55). What was written is read back, and the old one put back where it
//! doesn't read right.
use super::{ARM, Bus, Standing, checksum, torque_write};
use crate::{
    Joint,
    inspection::{PortIo, Runtime},
    protocol::{ReadOnlyRequest, ReadWindow},
    units::HomingOffset,
};
use serde::Serialize;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// A quarter turn, and how near one a joint has to be under its fold for the quick way (5 degrees). No arm can lie there, so
/// the zero is wrong. One that reads as much over its fold may just as well stand up: that is for a person's hands.
const QUARTER: i32 = 1_024;
const QUARTER_SLACK: i32 = 57;
/// So near its folded count an arm joint is folded, as the body finds it.
const FOLDED_SLACK: i32 = Standing::FOUND_SLACK as i32;
/// And the head this near its own: on its stop.
const HEAD_SLACK: i32 = 150;
/// Where the factory's zeros put both folded arm joints, and how far off a lamp's own numbers may be to count as those.
const FACTORY_FOLD: i32 = 2_048;
const FACTORY_SLACK: i32 = 100;

/// Let go, the lamp settles this long, and then has to be still this long: no joint further than [`STILL`] from where it was.
const SETTLES: Duration = Duration::from_millis(1_500);
const STILL_FOR: Duration = Duration::from_secs(2);
const STILL: i32 = 6;

/// From one read of all five to the next.
const PACE: Duration = Duration::from_millis(10);
/// Reads until five whole ones of each joint are there.
const READS_MOST: usize = 40;
/// A joint that says nothing this long while it is moved is gone.
const SILENT: Duration = Duration::from_secs(4);
/// A joint goes no further, at least as far as it has to go: it is at its end.
const NO_FURTHER: Duration = Duration::from_millis(1_500);
/// The longest a person has for it.
const MOST: Duration = Duration::from_secs(15 * 60);
/// What is still to do is said again after this long without a step, and, with nobody at it, ever more seldom, up to the
/// second: whoever follows it takes a longer silence for its end.
const REMIND: Duration = Duration::from_secs(25);
const REMIND_MOST: Duration = Duration::from_secs(200);
/// Moved further than this, somebody is at it.
const AT_IT: i32 = 60;
/// Higher than the lowest it ever went by more than this, an arm joint isn't all the way down. A hand presses it up to 66
/// further than it lies by itself.
const PRESSED: i32 = 120;
/// Not all the way down this many times: refused.
const MISFOLDS: u8 = 5;
/// The base and the wrist this near straight ahead: the body starts from there.
const STRAIGHT: i32 = 250;
/// So near what it should, a joint reads right behind its new zero.
const SET_SLACK: i32 = 8;
/// A servo takes a register it keeps slower than one in its memory; and how often one is written until it reads as written.
const KEEPS: Duration = Duration::from_millis(100);
const PUTS: u8 = 5;

const ZERO_REGISTER: u8 = 31;
const LOCK_REGISTER: u8 = 55;
const POSITION_REGISTER: u8 = 56;

const CANCELLED: &str = "cancelled.";
const STANDS: &str = "the arm is standing. Restart the lamp, so that it folds, and run it again.";

/// Where the folded lamp reads, by its own `lamp.env`: `--home` (pitch, roll, yaw) and `--folded-arm` (shoulder, elbow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folded {
    pub home: [u16; 3],
    pub arm: [u16; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Quick,
    ByHand,
}

/// What whoever asked for it says meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// By hand: the arm lies folded again and the hands are off.
    Finish,
    Cancel,
}

/// One step of it, as the app's page reads them (`arm.calibrate.start`, `docs/cloud.md`). The joints go by their names for
/// a person: base, shoulder, elbow, wrist, head.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Said {
    /// By hand, before the joints let go: from here on the arm may be in somebody's hands. `arm` is where it lies, shoulder
    /// and elbow ([`run`]'s `lay`). For whoever keeps the body off; the app doesn't know it.
    LetsGo {
        arm: [u16; 2],
    },
    /// The arm is loose: every joint is to be moved to both its ends.
    Loose,
    Done {
        joint: &'static str,
        left: Vec<&'static str>,
    },
    Waiting {
        left: Vec<&'static str>,
    },
    /// Every joint is done, and the lamp is to be folded.
    AllDone,
    /// Finished too soon: what is to be put right first, and at which joints.
    Again {
        why: Again,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        joint: Vec<&'static str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        left: Vec<&'static str>,
    },
    Set {
        joint: &'static str,
        was: u16,
        now: u16,
    },
    /// Every number of it on one line, for support.
    Numbers {
        text: String,
    },
    NothingToDo,
    /// `loose`: the arm may be in somebody's hands, so no body is to start.
    Refused {
        why: String,
        loose: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Again {
    NotDone,
    Moving,
    NotFolded,
    NotStraight,
}

/// What became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// A zero was set and reads right.
    Set,
    /// Every joint read right before.
    Right,
    /// Nothing was changed.
    Refused,
    /// A servo didn't keep its new zero.
    NotKept,
}

const fn part(joint: Joint) -> &'static str {
    match joint {
        Joint::BaseYaw => "base",
        Joint::BasePitch => "shoulder",
        Joint::ElbowPitch => "elbow",
        Joint::WristRoll => "wrist",
        Joint::WristPitch => "head",
    }
}

fn parts(joints: &[Joint]) -> Vec<&'static str> {
    joints.iter().map(|joint| part(*joint)).collect()
}

/// The way from `b` to `a` round the 4,096 counts of a turn, the short way.
fn apart(a: i32, b: i32) -> i32 {
    (a - b + 2_048).rem_euclid(4_096) - 2_048
}

/// How near two hands find the same end of a joint again, by 48 pairs of hand calibrations of our lamps: the base within 6
/// counts nine times in ten (118 at most), the head within 19 (62), and the wrist, which has no hard stop, within 128 (163).
const ENDED: [(Joint, i32); 3] = [
    (Joint::BaseYaw, 120),
    (Joint::WristRoll, 300),
    (Joint::WristPitch, 100),
];

/// How far a hand has to take each joint from end to end: done at once at the first, and from the second on when it goes no
/// further for [`NO_FURTHER`]. From the factory calibrations of 64 lamps: the base has a stop at both ends, 2,401 to 2,450
/// apart, the head too, 1,630 to 1,655 (some were calibrated short of it), and the wrist has none (2,065 to 3,347). The
/// shoulder has its far stop 2,225 from the fold. The elbow's is 2,665 or more, but the lamp never bends it further than
/// straight, 1,240, and nobody has to.
fn spans(ends: &[(i32, i32); 5]) -> [(i32, i32); 5] {
    let wide = |joint: Joint| ends[joint.index()].1 - ends[joint.index()].0;
    let (base, wrist, head) = (
        wide(Joint::BaseYaw),
        wide(Joint::WristRoll),
        wide(Joint::WristPitch),
    );
    [
        (base.max(2_400) - 25, base - 60),
        (2_190, 1_750),
        (2_600, 1_100),
        (wrist - 40, (wrist - 330).min(2_250)),
        (head.max(1_630) - 25, head - 90),
    ]
}

/// How far a hand has taken each joint since the start, counted on past 4,095.
struct Ways {
    start: [u16; 5],
    way: [i32; 5],
    low: [i32; 5],
    high: [i32; 5],
    last: [u16; 5],
    read_at: [Duration; 5],
    /// The widest it went from end to end, and since when it goes no further.
    widest: [(i32, Duration); 5],
}

impl Ways {
    fn new(start: [u16; 5], now: Duration) -> Self {
        Self {
            start,
            way: [0; 5],
            low: [0; 5],
            high: [0; 5],
            last: start,
            read_at: [now; 5],
            widest: [(0, now); 5],
        }
    }

    fn moved(&mut self, at: usize, to: u16, now: Duration) {
        self.way[at] += apart(to.into(), self.last[at].into());
        self.last[at] = to;
        self.read_at[at] = now;
        self.low[at] = self.low[at].min(self.way[at]);
        self.high[at] = self.high[at].max(self.way[at]);
        let wide = self.high[at] - self.low[at];
        if wide > self.widest[at].0 + 4 {
            self.widest[at] = (wide, now);
        }
    }

    fn done(&self, at: usize, (full, least): (i32, i32), now: Duration) -> bool {
        let (wide, since) = self.widest[at];
        wide >= full || wide >= least && now.saturating_sub(since) > NO_FURTHER
    }
}

/// The lamp folded again, by whoever says so.
enum Judged {
    /// It is: how far each joint that reads wrong is off.
    Off(Vec<(Joint, i32)>),
    /// It isn't: what is to be put right first, and at which joints.
    Not(Again, Vec<Joint>),
}

/// A joint's zero to be set: from which to which, what it read and what it reads behind it.
struct Change {
    joint: Joint,
    from: i32,
    to: i32,
    was: u16,
    now: i32,
}

struct Zero<'a, P, R> {
    bus: Bus<'a, P, R>,
    folded: Folded,
    lay: Option<[u16; 2]>,
    word: &'a mut dyn FnMut() -> Option<Word>,
    say: &'a mut dyn FnMut(Said),
    /// Where each joint read last and its zero, once they're known.
    found: Option<([u16; 5], [i32; 5])>,
    /// The arm may be in a person's hands.
    loose: bool,
}

/// Finds what is off and sets it, on a lamp whose body is stopped. `word` is asked again and again and must not wait.
///
/// `lay`: a calibration by hand was cut short, and this is where the arm lay before it ([`Said::LetsGo`]). It may still be in
/// somebody's hands. By a wrong zero an arm held up can read as folded, so [`Way::Quick`] takes it for folded only where it
/// lies as it lay then, or lower.
pub(crate) fn run<P: PortIo, R: Runtime>(
    io: &mut P,
    runtime: &mut R,
    folded: Folded,
    way: Way,
    lay: Option<[u16; 2]>,
    word: &mut dyn FnMut() -> Option<Word>,
    say: &mut dyn FnMut(Said),
) -> End {
    let mut zero = Zero {
        bus: Bus::new(io, runtime, None),
        folded,
        lay,
        word,
        say,
        found: None,
        loose: lay.is_some(),
    };
    let changes = match zero.off(way) {
        Ok(changes) => changes,
        Err(why) => {
            zero.numbers("");
            let loose = zero.loose;
            (zero.say)(Said::Refused { why, loose });
            return End::Refused;
        }
    };
    if changes.is_empty() {
        zero.numbers("");
        (zero.say)(Said::NothingToDo);
        return End::Right;
    }
    zero.set(&changes)
}

impl<P: PortIo, R: Runtime> Zero<'_, P, R> {
    fn now(&self) -> Duration {
        self.bus.runtime.now()
    }

    /// The joints that read wrong, each with its new zero.
    fn off(&mut self, way: Way) -> Result<Vec<Change>, String> {
        let [shoulder, elbow] = self.folded.arm;
        if [shoulder, elbow]
            .iter()
            .any(|count| (i32::from(*count) - FACTORY_FOLD).abs() > FACTORY_SLACK)
        {
            return Err(format!(
                "the lamp's folded numbers ({shoulder}, {elbow}) are not the factory's."
            ));
        }
        let held = self.positions_now()?;
        self.found = Some((held, self.zeros()?));
        self.not_standing(held)?;
        if way == Way::ByHand {
            // Somebody may take it as soon as it gives way, before the word.
            self.loose = true;
            let arm = ARM.map(|joint| held[joint.index()]);
            (self.say)(Said::LetsGo { arm });
        }
        self.let_go()?;
        self.bus.settle(SETTLES);
        let before = self.positions_now()?;
        self.bus.settle(STILL_FOR);
        let start = self.positions_now()?;
        self.found = Some((start, self.zeros()?));
        let moving: Vec<_> = Joint::ALL
            .into_iter()
            .filter(|joint| {
                let at = joint.index();
                apart(start[at].into(), before[at].into()).abs() > STILL
            })
            .collect();
        if !moving.is_empty() {
            return Err(format!(
                "the {} was moving. Keep your hands off the lamp and run it again.",
                parts(&moving).join(" and the ")
            ));
        }
        let off = match way {
            Way::Quick => {
                if let Some(lay) = self.lay {
                    self.lies_as_it_lay(start, lay)?;
                }
                self.quarter_turn(start)?
            }
            Way::ByHand => {
                if let Err(cancelled) = self.finished() {
                    // Taken back before the word. Where it lies there still, it was in nobody's hands.
                    let lay = self.lay.unwrap_or(ARM.map(|joint| held[joint.index()]));
                    let _ = self.lies_as_it_lay(start, lay);
                    return Err(cancelled);
                }
                self.by_hand(start)?
            }
        };
        self.finished()?;
        let (read, zeros) = self.found.ok_or("the joints were not read.")?;
        Ok(off
            .into_iter()
            .map(|(joint, by)| {
                let at = joint.index();
                // 0 is what a new servo has, and -2,048 doesn't fit the register.
                let to = match apart(zeros[at] + by, 0) {
                    0 => 1,
                    to => to.max(-2_047),
                };
                Change {
                    joint,
                    from: zeros[at],
                    to,
                    was: read[at],
                    now: (i32::from(read[at]) - by).rem_euclid(4_096),
                }
            })
            .collect())
    }

    /// How far each arm joint reads over its folded count.
    fn over_fold(&self, read: [u16; 5]) -> [(Joint, i32); 2] {
        std::array::from_fn(|at| {
            let joint = ARM[at];
            let off = apart(read[joint.index()].into(), self.folded.arm[at].into());
            (joint, off)
        })
    }

    /// An arm that stands keeps its power: let go, it falls. The body folds as it is stopped, but it can end with the arm up
    /// and its motors holding it (`docs/body.md`, "A raised arm is never let go"). A limp one has nothing to lose.
    fn not_standing(&mut self, held: [u16; 5]) -> Result<(), String> {
        let torques = (self.bus.read_back(Bus::torques))
            .map_err(|why| format!("a servo does not say whether it holds: {why}."))?;
        let holds = ARM.iter().any(|joint| torques[joint.index()] != 0);
        let over = self.over_fold(held);
        if holds && over.iter().any(|(_, over)| *over > FOLDED_SLACK) {
            return Err(STANDS.into());
        }
        Ok(())
    }

    /// Nobody holds the arm any more: it lies where it lay before, or further down than that. A quarter turn at most, as a
    /// joint raised by more than half a turn reads as lower, too.
    fn lies_as_it_lay(&mut self, read: [u16; 5], lay: [u16; 2]) -> Result<(), String> {
        let up: Vec<_> = (ARM.into_iter().zip(lay))
            .filter(|(joint, lay)| {
                let over = apart(read[joint.index()].into(), i32::from(*lay));
                !(-QUARTER..=FOLDED_SLACK).contains(&over)
            })
            .map(|(joint, _)| joint)
            .collect();
        if !up.is_empty() {
            return Err(format!(
                "the {} is not all the way down. Lay the arm down, take your hands off and run it again.",
                parts(&up).join(" and the ")
            ));
        }
        self.loose = false;
        Ok(())
    }

    /// [`Way::Quick`]: one arm joint a quarter turn under its fold, everything else right.
    fn quarter_turn(&self, read: [u16; 5]) -> Result<Vec<(Joint, i32)>, String> {
        let head = apart(
            read[Joint::WristPitch.index()].into(),
            self.folded.home[0].into(),
        );
        if head.abs() > HEAD_SLACK {
            return Err(
                "the head does not lie in its folded place. Lay it down as in the photo and run it again."
                    .into(),
            );
        }
        let off = self.over_fold(read);
        let wrong: Vec<_> = (off.into_iter())
            .filter(|(_, off)| off.abs() > FOLDED_SLACK)
            .collect();
        match wrong.as_slice() {
            [] => Ok(wrong),
            [(_, by)] if (by + QUARTER).abs() <= QUARTER_SLACK => Ok(wrong),
            _ => Err("the arm does not read as one that lies folded with one joint a quarter turn off. Press it gently all the way down and run it again.".into()),
        }
    }

    /// [`Way::ByHand`]: every joint to both its ends, and the lamp folded again.
    fn by_hand(&mut self, start: [u16; 5]) -> Result<Vec<(Joint, i32)>, String> {
        let ends = self.ends()?;
        let spans = spans(&ends);
        let mut ways = Ways::new(start, self.now());
        let mut left = Joint::ALL.to_vec();
        (self.say)(Said::Loose);
        let until = self.now() + MOST;
        let (mut told, mut every, mut mark) = (self.now(), REMIND, ways.way);
        let mut spoke = told;
        let mut misfolds = 0;
        // What stands once every joint is done: what a finish found wrong, until somebody is at it again.
        let mut stands = Said::AllDone;
        loop {
            self.follow(&mut ways)?;
            let now = self.now();
            let (done, rest): (Vec<_>, Vec<_>) = (left.iter().copied())
                .partition(|joint| ways.done(joint.index(), spans[joint.index()], now));
            left = rest;
            for joint in &done {
                (told, spoke) = (now, now);
                (self.say)(Said::Done {
                    joint: part(*joint),
                    left: parts(&left),
                });
            }
            if !done.is_empty() && left.is_empty() {
                (self.say)(Said::AllDone);
            }
            if now > until {
                return Err("the time is up.".into());
            }
            if (ways.way.iter().zip(mark)).any(|(way, mark)| (way - mark).abs() > AT_IT) {
                mark = ways.way;
                every = REMIND;
                if left.is_empty() {
                    (told, stands) = (now, Said::AllDone);
                }
            }
            if now.saturating_sub(told) > every || now.saturating_sub(spoke) > REMIND_MOST {
                (told, spoke) = (now, now);
                every = (2 * every).min(REMIND_MOST);
                (self.say)(match left.is_empty() {
                    true => stands.clone(),
                    false => Said::Waiting { left: parts(&left) },
                });
            }
            if !self.finished()? {
                continue;
            }
            if !left.is_empty() {
                (self.say)(Said::Again {
                    why: Again::NotDone,
                    joint: Vec::new(),
                    left: parts(&left),
                });
                continue;
            }
            match self.folded_again(&mut ways, &ends, &mut misfolds)? {
                Judged::Off(off) => return Ok(off),
                Judged::Not(why, joints) => {
                    stands = Said::Again {
                        why,
                        joint: parts(&joints),
                        left: Vec::new(),
                    };
                    (self.say)(stands.clone());
                    (told, spoke) = (self.now(), self.now());
                }
            }
        }
    }

    fn folded_again(
        &mut self,
        ways: &mut Ways,
        ends: &[(i32, i32); 5],
        misfolds: &mut u8,
    ) -> Result<Judged, String> {
        self.follow_for(ways, SETTLES)?;
        let rest = ways.way;
        self.follow_for(ways, STILL_FOR)?;
        eprintln!(
            "pai-body-measure calibrate: finish was said: {}",
            Joint::ALL
                .map(|joint| {
                    let at = joint.index();
                    format!(
                        "{} {:+} from the start, went {:+} to {:+}",
                        part(joint),
                        ways.way[at],
                        ways.low[at],
                        ways.high[at]
                    )
                })
                .join(", ")
        );
        if (ways.way.iter().zip(rest)).any(|(way, rest)| (way - rest).abs() > STILL) {
            return Ok(Judged::Not(Again::Moving, Vec::new()));
        }
        if let Some((read, _)) = &mut self.found {
            *read = ways.last;
        }
        // All the way down is the lower of its two rests, at the start and now: of 77 factory calibrations nine in ten hands
        // found it again within 22 counts, and all but three within 73. One tooth of the shaft is 164.
        let mut down = ways.start;
        let mut up = Vec::new();
        for joint in ARM {
            let at = joint.index();
            let rest = ways.way[at].min(0);
            down[at] = (i32::from(ways.start[at]) + rest).rem_euclid(4_096) as u16;
            if ways.way[at] - rest > FOLDED_SLACK || ways.way[at] - ways.low[at] > PRESSED {
                up.push(joint);
            }
        }
        if let Some(joint) = up.first() {
            *misfolds += 1;
            if *misfolds == MISFOLDS {
                return Err(format!(
                    "the {} does not come back to its number: {} at the start, {} now.",
                    part(*joint),
                    ways.start[joint.index()],
                    ways.last[joint.index()]
                ));
            }
            return Ok(Judged::Not(Again::NotFolded, up));
        }
        let mut off: Vec<_> = (self.over_fold(down).into_iter())
            .filter(|(_, off)| off.abs() > FOLDED_SLACK)
            .collect();
        for (joint, slack) in ENDED {
            let at = joint.index();
            let start = i32::from(ways.start[at]);
            let low = apart(start + ways.low[at], ends[at].0);
            let high = apart(start + ways.high[at], ends[at].1);
            let gap = apart(high, low);
            if gap.abs() > 2 * slack {
                // One way lies inside the other: a hand stopped short of an end, here or at the factory.
                if low.min(high) <= 0 && 0 <= low.max(high) {
                    continue;
                }
                return Err(format!(
                    "the two ends of the {} are not as far apart as the factory found them.",
                    part(joint)
                ));
            }
            let middle = apart(low + gap.div_euclid(2), 0);
            if middle.abs() > slack {
                off.push((joint, middle));
            }
        }
        let [_, roll, yaw] = self.folded.home;
        let aside: Vec<_> = [(Joint::WristRoll, roll), (Joint::BaseYaw, yaw)]
            .into_iter()
            .filter(|(joint, home)| {
                let by = (off.iter())
                    .find(|(other, _)| other == joint)
                    .map_or(0, |(_, by)| *by);
                let reads = i32::from(ways.last[joint.index()]) - by;
                apart(reads, i32::from(*home)).abs() > STRAIGHT
            })
            .map(|(joint, _)| joint)
            .collect();
        if !aside.is_empty() {
            return Ok(Judged::Not(Again::NotStraight, aside));
        }
        Ok(Judged::Off(off))
    }

    fn follow_for(&mut self, ways: &mut Ways, most: Duration) -> Result<(), String> {
        let until = self.now() + most;
        while self.now() < until {
            self.follow(ways)?;
        }
        Ok(())
    }

    /// Every joint read once: a lost answer must not cost the end of a move, and a number that jumps is no hand.
    fn follow(&mut self, ways: &mut Ways) -> Result<(), String> {
        let read = self.positions();
        for joint in Joint::ALL {
            let (at, now) = (joint.index(), self.now());
            let since = now.saturating_sub(ways.read_at[at]);
            let Some(mut to) = read[at] else {
                if since > SILENT {
                    return Err(format!(
                        "the {} servo stopped answering while it was moved.",
                        part(joint)
                    ));
                }
                continue;
            };
            // A hand turns a joint by less than a turn a second.
            let most = 400 + (4_000.0 * since.as_secs_f64()) as i32;
            let jump = |to: u16| apart(to.into(), ways.last[at].into()).abs();
            if jump(to) > most {
                to = self.positions_now()?[at];
                if jump(to) > most + 400 {
                    return Err(format!(
                        "the number of the {} jumped from {} to {to} while it was moved.",
                        part(joint),
                        ways.last[at]
                    ));
                }
            }
            ways.moved(at, to, now);
        }
        Ok(())
    }

    /// Whether the person says that the lamp lies folded. Of all that was said since the last time, `cancel` counts first.
    fn finished(&mut self) -> Result<bool, String> {
        if self.bus.runtime.cancelled().unwrap_or(true) {
            return Err(CANCELLED.into());
        }
        let mut finish = false;
        while let Some(word) = (self.word)() {
            match word {
                Word::Cancel => return Err(CANCELLED.into()),
                Word::Finish => finish = true,
            }
        }
        Ok(finish)
    }

    /// Where every joint reads at one moment, `None` where no whole answer came, and then the pace.
    fn positions(&mut self) -> [Option<u16>; 5] {
        let mut read = [None; 5];
        let request = ReadWindow::new(POSITION_REGISTER, 2)
            .and_then(|window| ReadOnlyRequest::sync_read(&Joint::ALL, window));
        if let Ok(request) = request {
            // A read that ends short has still brought those that came.
            let _ = self.bus.read(&request, |reply| {
                if let [low, high] = reply.parameters() {
                    let count = u16::from_le_bytes([*low, *high]);
                    read[reply.joint().index()] = (count <= 4_095).then_some(count);
                }
                Ok(())
            });
        }
        self.bus.settle(PACE);
        read
    }

    /// Where every joint reads, each the middle of five reads.
    fn positions_now(&mut self) -> Result<[u16; 5], String> {
        let mut reads: [Vec<u16>; 5] = Default::default();
        for _ in 0..READS_MOST {
            for (reads, read) in reads.iter_mut().zip(self.positions()) {
                reads.extend(read);
            }
            if reads.iter().all(|reads| reads.len() >= 5) {
                break;
            }
        }
        for joint in Joint::ALL {
            if reads[joint.index()].len() < 5 {
                return Err(format!("the {} servo does not answer.", part(joint)));
            }
        }
        Ok(reads.map(|mut reads| {
            reads.sort_unstable();
            reads[reads.len() / 2]
        }))
    }

    fn zeros(&mut self) -> Result<[i32; 5], String> {
        self.bus
            .read_back(|bus| {
                let request = ReadOnlyRequest::sync_read(&Joint::ALL, ReadWindow::HOMING_AND_MODE)
                    .map_err(|error| error.to_string())?;
                let mut zeros = [0; 5];
                bus.read(&request, |reply| {
                    let read = reply.homing_and_mode().map_err(|error| error.to_string())?;
                    zeros[reply.joint().index()] = read.homing_offset().get().into();
                    Ok(())
                })?;
                Ok(zeros)
            })
            .map_err(|why| format!("a servo does not say its zero: {why}."))
    }

    /// Both ends of the base, the wrist and the head: the factory stored them 20 counts wider than it found them.
    fn ends(&mut self) -> Result<[(i32, i32); 5], String> {
        let mut ends = [(0, 0); 5];
        for (joint, _) in ENDED {
            let (low, high) = self
                .bus
                .read_back(|bus| bus.position_limits(joint))
                .map_err(|why| {
                    format!("the {} servo does not say its ends: {why}.", part(joint))
                })?;
            if !(1..=4_000).contains(&high.saturating_sub(low)) {
                return Err(
                    "the ends of the base, the wrist or the head are not stored in this lamp."
                        .into(),
                );
            }
            ends[joint.index()] = (i32::from(low) + 20, i32::from(high) - 20);
        }
        Ok(ends)
    }

    /// Torque off on all five, read back.
    fn let_go(&mut self) -> Result<(), String> {
        for _ in 0..3 {
            for joint in Joint::ALL {
                let _ = self
                    .bus
                    .write_acknowledged(joint, &torque_write(joint, 0), true);
            }
            if self.bus.read_back(Bus::torques) == Ok([0; 5]) {
                return Ok(());
            }
        }
        Err("a servo did not let go.".into())
    }

    /// Writes `joint`'s zero where the servo keeps it, and says whether it did. A servo that is still locked would take it for
    /// as long as it has power and read right until then, so nothing is written to one that hasn't taken the unlock.
    fn keep(&mut self, joint: Joint, zero: i32) -> bool {
        let word = HomingOffset::new(zero).map_or(0, HomingOffset::register_word);
        let kept = self.put(joint, LOCK_REGISTER, &[0], true)
            && self.put(joint, ZERO_REGISTER, &word.to_le_bytes(), false);
        self.put(joint, LOCK_REGISTER, &[1], true) && kept
    }

    /// One register, written until it reads as written; `by_answer`, that the servo has answered the write is enough.
    fn put(&mut self, joint: Joint, register: u8, value: &[u8], by_answer: bool) -> bool {
        let packet = register_write(joint, register, value);
        let Ok(window) = ReadWindow::new(register, value.len() as u8) else {
            return false;
        };
        (0..PUTS).any(|_| {
            let answered = self.bus.write_acknowledged(joint, &packet, true).is_ok();
            self.bus.settle(KEEPS);
            if answered && by_answer {
                return true;
            }
            let mut taken = false;
            let read = self.bus.read_back(|bus| {
                bus.read(&ReadOnlyRequest::read(joint, window), |reply| {
                    taken = reply.parameters() == value;
                    Ok(())
                })
            });
            read.is_ok() && taken
        })
    }

    fn set(&mut self, changes: &[Change]) -> End {
        for change in changes {
            eprintln!(
                "pai-body-measure calibrate: {}: zero {} to {}, it read {} for {}",
                part(change.joint),
                change.from,
                change.to,
                change.was,
                change.now
            );
        }
        let mut kept = true;
        for change in changes {
            kept &= self.keep(change.joint, change.to);
        }
        let read = self
            .zeros()
            .and_then(|zeros| Ok((zeros, self.positions_now()?)));
        let right = read.as_ref().is_ok_and(|(zeros, read)| {
            kept && changes.iter().all(|change| {
                let at = change.joint.index();
                zeros[at] == change.to && apart(read[at].into(), change.now).abs() <= SET_SLACK
            })
        });
        let to = |change: &Change| format!(", {} set to {}", part(change.joint), change.to);
        let to: String = changes.iter().map(to).collect();
        if let (true, Ok((_, read))) = (right, &read) {
            for change in changes {
                (self.say)(Said::Set {
                    joint: part(change.joint),
                    was: change.was,
                    now: read[change.joint.index()],
                });
            }
            self.numbers(&to);
            return End::Set;
        }
        let mut back = true;
        for change in changes {
            back &= self.keep(change.joint, change.from);
        }
        self.numbers(&format!("{to}, not kept: {read:?}"));
        let why = if back {
            "a servo did not keep its new number, and has its old one again."
        } else {
            "a servo kept neither its new number nor its old one."
        };
        let loose = self.loose;
        (self.say)(Said::Refused {
            why: why.into(),
            loose,
        });
        End::NotKept
    }

    fn numbers(&mut self, more: &str) {
        let Some((read, zeros)) = self.found else {
            return;
        };
        let folded = |joint: Joint| match joint {
            Joint::BasePitch => format!(" for {}", self.folded.arm[0]),
            Joint::ElbowPitch => format!(" for {}", self.folded.arm[1]),
            Joint::WristPitch => format!(" for {}", self.folded.home[0]),
            _ => String::new(),
        };
        let each = Joint::ALL.map(|joint| {
            let at = joint.index();
            format!(
                "{} {}{} (zero {})",
                part(joint),
                read[at],
                folded(joint),
                zeros[at]
            )
        });
        let text = format!("For support: {}{more}", each.join(", "));
        (self.say)(Said::Numbers { text });
    }
}

/// One servo's registers from `register` on.
fn register_write(joint: Joint, register: u8, value: &[u8]) -> Vec<u8> {
    let mut packet = vec![0xff, 0xff, joint.id(), value.len() as u8 + 3, 3, register];
    packet.extend(value);
    packet.push(checksum(&packet[2..]));
    packet
}
