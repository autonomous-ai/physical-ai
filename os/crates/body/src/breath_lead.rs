//! The breath's lead: what the arm's own friction and weight keep back of so slow a rise, given back to its goals.
//!
//! Measured on a lamp breathing (27 Dec, `docs/body.md`): sinking, the shoulder and the elbow are within 3 counts of their
//! goals. Rising, the elbow moves only once its goal is 29 counts ahead and then follows 28 behind; the shoulder only at 61 to
//! 77, and then hops to 39 behind. So at each bottom of a breath both stood until the goal had crossed that way, the shoulder
//! nearly to the top. This lead crosses it at the turn, where the breath is slowest, and is gone again as the arm sinks.
//!
//! How far a joint has to be led depends on its seat and its load, so it is read and not assumed: a joint that stands behind
//! where it is drawn is led further, one that has broken loose no further than moving takes. It is scaled by the speed the
//! breath rises with, so there is none for an arm that rests, and it never has a goal further from its joint than the breath
//! alone already had it ([`PUSH`]).
//!
//! `crate::lead` is the same for a move, by fixed amounts; a move is quicker and never turns this slowly.
//!
//! Pure: the body lays it over the arm's goals with the breath, before the anti-tip rule and the reach map judge them as written.

/// The most a led goal is ahead of its joint, counts: the shoulder breathed at up to 77 without a lead.
pub const PUSH: f32 = 80.0;
/// How far behind its goal each joint follows once it moves, shoulder then elbow, counts.
const FOLLOWS: [f32; 2] = [39.0, 28.0];
/// How fast a lead comes and goes, counts a second, as `crate::lead::RATE`.
const RATE: f32 = 100.0;
/// How fast what breaking loose took goes once the joint is loose: six counts a step, inside the hop it shortens.
const LOOSE_RATE: f32 = 300.0;
/// Once it moves, the lead closes this share of what is left between the joint and where it is drawn, a second.
const CLOSES: f32 = 5.0;
/// The lead is whole from this speed of the breath up, counts a second: under a tenth of a second from its turn.
const WHOLE_AT: f32 = 4.0;
/// A joint moves if it came further than a held one's jitter (2 counts) over this many steps.
const STEPS: usize = 5;
const JITTER: f32 = 2.0;

/// One arm joint on this step, in counts, the larger the higher.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// How high the breath and the posture have it.
    pub breath: f32,
    /// Its whole goal without this lead.
    pub drawn: f32,
    /// Where it was last read. `None` for a read missed, or while an app's own move plays: the lead stays as it is.
    pub at: Option<f32>,
    /// How much higher its goal may go: a lead that has more eases down to it.
    pub room: f32,
    /// And how much higher at all, for its own stored limit.
    pub limit: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct One {
    amount: f32,
    breath: Option<f32>,
    /// The last places it was read at, the newest first.
    reads: [Option<f32>; STEPS],
}

impl One {
    fn step(&mut self, joint: Joint, follows: f32, leads: bool, seconds: f32) {
        let before = self.breath.replace(joint.breath).unwrap_or(joint.breath);
        let share = ((joint.breath - before) / seconds / WHOLE_AT).clamp(0.0, 1.0);
        let most = RATE * seconds;
        let gone = (self.amount - most).max(0.0);
        if let Some(at) = joint.at {
            let moves = self.reads[STEPS - 1].is_some_and(|was| at - was > JITTER);
            self.reads.rotate_right(1);
            self.reads[0] = Some(at);
            let behind = joint.drawn - at;
            if !leads || share == 0.0 {
                self.amount = gone;
            } else {
                let wanted = if moves && self.amount > follows {
                    (self.amount - LOOSE_RATE * seconds).max(follows)
                } else if moves {
                    self.amount + (CLOSES * behind * seconds).clamp(-most, most)
                } else if behind >= 0.0 {
                    (self.amount + most).min((PUSH - behind).max(gone))
                } else {
                    self.amount
                };
                self.amount = wanted.min((PUSH * share).max(gone)).max(0.0);
            }
            self.amount = self.amount.min(joint.room.max(gone));
        }
        self.amount = self.amount.min(joint.limit.max(0.0));
    }
}

/// The lead of both arm joints, shoulder then elbow.
#[derive(Clone, Copy, Debug, Default)]
pub struct BreathLead([One; 2]);

impl BreathLead {
    /// `seconds` on. Without `leads` (something else has the arm) it eases out. Over a missed read it stays as it is.
    pub fn step(&mut self, joints: [Joint; 2], leads: bool, seconds: f32) -> [f32; 2] {
        for ((one, joint), follows) in self.0.iter_mut().zip(joints).zip(FOLLOWS) {
            one.step(joint, follows, leads, seconds);
        }
        self.after(0.0)
    }

    /// What is left of it `seconds` after something else has the arm, counts upward.
    pub fn after(&self, seconds: f32) -> [f32; 2] {
        self.0.map(|one| (one.amount - RATE * seconds).max(0.0))
    }
}

/// An arm joint as it was measured breathing, for tests. A model fitted to one recording, not a lamp.
#[cfg(test)]
pub(crate) mod sticky {
    /// What wears its hold off as it breaks loose: nobody has measured which, so the tests run both.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Loose {
        Way,
        Speed,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Sticky {
        /// How far ahead a higher goal must be to start it, and how far behind it follows.
        pub starts: f32,
        pub follows: f32,
        pub loose: Loose,
        pub at: f32,
        speed: f32,
        came: f32,
    }

    impl Sticky {
        pub(crate) fn new(starts: f32, follows: f32, loose: Loose, at: f32) -> Self {
            Self {
                starts,
                follows,
                loose,
                at,
                speed: 0.0,
                came: 0.0,
            }
        }

        /// One millisecond toward `goal`, both counted upward.
        pub(crate) fn step(&mut self, goal: f32) {
            const MS: f32 = 0.001;
            let ahead = goal - self.at;
            if self.speed <= 0.0 && ahead >= self.starts {
                (self.speed, self.came) = (4.0, 0.0);
            }
            if self.speed > 0.0 {
                let holds = match self.loose {
                    Loose::Way => -self.came / 6.0,
                    Loose::Speed => -self.speed / 15.0,
                };
                let needs = self.follows + (self.starts - self.follows) * holds.exp();
                let to = (14.0 * (ahead - needs)).min(300.0);
                self.speed += (to - self.speed) * MS / 0.02;
                if self.speed <= 3.0 {
                    self.speed = 0.0;
                }
            } else {
                // Down, its weight helps: it follows within a count or two.
                let to = (14.0 * (ahead - 1.5)).max(-300.0);
                let goes = ahead < 0.0 || self.speed < 0.0;
                self.speed = if goes && to < -1.0 { to } else { 0.0 };
            }
            self.at += self.speed * MS;
            self.came += self.speed.abs() * MS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sticky::{Loose, Sticky};
    use super::*;
    use crate::breath::{Breath, CALM, Look, SWING, look};
    use pai_msgs::FeltKind;

    const DT: f32 = 0.02;
    /// Each joint's way from stand to fold on the lamp that was measured: its goals went 74 and 67 a breath.
    const WAY: [f32; 2] = [74.0 / SWING, 67.0 / SWING];
    const SHOULDER: (f32, f32) = (74.0, 39.0);
    const ELBOW: (f32, f32) = (30.0, 28.0);

    #[derive(Debug)]
    struct Seen {
        /// Share of the half seconds in which the breath moves and the joint doesn't, as the recording was read.
        stands: f32,
        travel: f32,
        /// The furthest it came in half a second, and in a tenth.
        half: f32,
        tenth: f32,
        /// The most its goal changed in one step, and was ahead of it.
        jump: f32,
        push: f32,
        /// How far ahead its goal was on average: what its motor carries.
        carries: f32,
    }

    fn breathe(
        which: usize,
        (starts, follows): (f32, f32),
        loose: Loose,
        how: Look,
        led: bool,
    ) -> Seen {
        let mut breath = Breath::default();
        let mut lead = BreathLead::default();
        let mut motor = Sticky::new(starts, follows, loose, 0.0);
        let (mut drawn, mut at, mut goals) = (vec![], vec![], vec![]);
        // Read a step late, and shaking by a count.
        let mut late = 0.0;
        for step in 0..(8.0 * how.seconds / DT) as usize {
            breath.step(Some(how), true, DT);
            let up = -breath.under() * WAY[which];
            let read = late + [0.0, 1.0, 0.0, -1.0][step % 4];
            late = motor.at.round();
            let joint = Joint {
                breath: up,
                drawn: up,
                at: Some(read),
                room: 1_000.0,
                limit: 1_000.0,
            };
            let by = lead.step([joint; 2], led, DT)[which];
            let goal = (up + by).round();
            for _ in 0..20 {
                motor.step(goal);
            }
            drawn.push(up);
            at.push(motor.at.round());
            goals.push(goal);
        }
        let from = (3.0 * how.seconds / DT) as usize;
        let (drawn, at, goals) = (&drawn[from..], &at[from..], &goals[from..]);
        let over = |all: &[f32], steps: usize| -> Vec<f32> {
            (all.windows(steps + 1).map(|w| (w[steps] - w[0]).abs())).collect()
        };
        let most = |all: &[f32]| all.iter().copied().fold(f32::MIN, f32::max);
        let going: Vec<f32> = std::iter::zip(over(drawn, 25), over(at, 25))
            .filter_map(|(asked, came)| (asked > 2.0).then_some(came))
            .collect();
        let ahead: Vec<f32> = std::iter::zip(goals, at)
            .map(|(goal, at)| (goal - at).abs())
            .collect();
        Seen {
            stands: going.iter().filter(|came| **came < 1.0).count() as f32 / going.len() as f32,
            travel: most(at) + most(&at.iter().map(|at| -at).collect::<Vec<_>>()),
            half: most(&over(at, 25)),
            tenth: most(&over(at, 5)),
            jump: most(&over(goals, 1)),
            push: most(&ahead),
            carries: ahead.iter().sum::<f32>() / ahead.len() as f32,
        }
    }

    /// On the model, unled as it was recorded (the shoulder stood 44 % and went 40 of 74, the elbow 29 % and 48 of 67);
    /// led, both breathe the whole of it. `--nocapture` prints the figures.
    #[test]
    fn a_joint_that_sticks_breathes_the_whole_breath_once_led() {
        for loose in [Loose::Way, Loose::Speed] {
            for (which, joint, asked) in [(0, SHOULDER, 74.0), (1, ELBOW, 67.0)] {
                let was = breathe(which, joint, loose, CALM, false);
                let is = breathe(which, joint, loose, CALM, true);
                println!("{loose:?} joint {which}\n  unled {was:?}\n  led   {is:?}");
                assert!(was.stands > 0.25 && was.travel < 0.7 * asked, "{was:?}");
                assert!(is.stands < 0.15, "{is:?}");
                assert!((0.9..1.25).contains(&(is.travel / asked)), "{is:?}");
                assert!(is.half <= was.half.max(24.0), "{is:?} after {was:?}");
                assert!(is.tenth <= was.tenth.max(10.0), "{is:?} after {was:?}");
                assert!(is.jump <= LOOSE_RATE * DT + 2.0, "{is:?}");
                assert!(is.push <= PUSH + 3.0, "{is:?}");
                assert!(is.carries <= 1.15 * was.carries, "{is:?} after {was:?}");
            }
        }
    }

    /// Another lamp, another seat, another feeling: no one amount is right, so it is read. A joint with no friction at all is
    /// hardly led.
    #[test]
    fn a_joint_that_sticks_more_or_less_than_measured_still_breathes() {
        for felt in [
            None,
            Some(FeltKind::Excited),
            Some(FeltKind::Sad),
            Some(FeltKind::Sleepy),
        ] {
            let how = look(felt.map(FeltKind::dials));
            for loose in [Loose::Way, Loose::Speed] {
                for joint in [
                    (60.0, 55.0),
                    (45.0, 28.0),
                    (40.0, 20.0),
                    (22.0, 20.0),
                    (1.0, 0.0),
                ] {
                    let was = breathe(0, joint, loose, how, false);
                    let is = breathe(0, joint, loose, how, true);
                    println!("{felt:?} {loose:?} {joint:?}: {was:?}\n  led {is:?}");
                    assert!(
                        is.stands <= was.stands.max(0.05),
                        "{felt:?} {joint:?} {is:?}"
                    );
                    assert!(
                        (0.7..1.35).contains(&(is.travel / 74.0)),
                        "{felt:?} {joint:?} {is:?}"
                    );
                    assert!(is.push <= PUSH + 3.0, "{felt:?} {joint:?} {is:?}");
                }
            }
        }
    }

    fn standing(breath: f32, at: Option<f32>) -> [Joint; 2] {
        [Joint {
            breath,
            drawn: breath,
            at,
            room: 1_000.0,
            limit: 1_000.0,
        }; 2]
    }

    #[test]
    fn it_is_gone_for_an_arm_that_rests_and_pushes_a_stuck_one_no_further() {
        let mut lead = BreathLead::default();
        let mut up = 0.0;
        for _ in 0..200 {
            up += 0.3;
            let by = lead.step(standing(up, Some(0.0)), true, DT)[0];
            assert!(up + by <= PUSH + RATE * DT, "{up} led by {by}");
        }
        let mut last = lead.after(0.0)[0];
        assert!(last > 10.0);
        for _ in 0..100 {
            let now = lead.step(standing(up, Some(0.0)), true, DT)[0];
            assert!(
                (0.0..=RATE * DT + 1e-3).contains(&(last - now)),
                "{last} to {now}"
            );
            last = now;
        }
        assert_eq!(last, 0.0);
    }

    #[test]
    fn a_missed_read_keeps_it_less_room_eases_it_and_the_limit_takes_it() {
        let mut lead = BreathLead::default();
        for step in 0..15 {
            lead.step(standing(step as f32 * 0.3, Some(0.0)), true, DT);
        }
        let had = lead.after(0.0);
        assert!(had[0] > 20.0);
        assert_eq!(lead.step(standing(4.5, None), true, DT), had);
        let mut joints = standing(4.8, Some(0.0));
        joints[0].room = -5.0;
        joints[1].limit = -3.0;
        assert_eq!(lead.step(joints, true, DT), [had[0] - RATE * DT, 0.0]);
    }
}
