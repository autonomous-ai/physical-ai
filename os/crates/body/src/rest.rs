//! How the lamp sits when nothing has hold of it: it settles into one of a
//! few postures and stays there (#12872, piece 4).
//!
//! Before, a lamp came back from every move and feeling to one standing pose,
//! and a clock moved it from there. Now something real is behind each change:
//! a feeling, a move of the arm or an app takes it out of its posture, and
//! when that is over it settles into another one. The lamp's own thinking can
//! ask for another too (`body/move`'s `shift`). Nothing counts time. The
//! breath (`crate::breath`) goes on in whichever it is in.
//!
//! Each posture lowers the arm a little along its own way to the fold, so
//! none is taller than the height the lamp was asked to stand at. Which one
//! follows the lamp's energy: lively, it sits taller; tired, lower. It is
//! drawn, not ranked, so that two lamps with the same day don't sit alike.
//!
//! Pure arithmetic: whether the lamp is at rest now belongs to the body.

use crate::breath::{Come, EASE_SECONDS};

/// How far each joint of the arm, the shoulder and the elbow, is down its own
/// way from the stand to the fold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posture {
    pub name: &'static str,
    pub down: [f32; 2],
}

/// The postures, tallest first. Chosen on V1's model of the lamp for two
/// things: the built-in moves pass V1's tip rule from each of them, at any
/// point of a breath (`tests` below); and the light on the desk stays within
/// seven degrees of where it was, since the shoulder and the elbow turn the
/// head opposite ways. Deeper ones look more at ease, but moves would be
/// refused in them.
pub const POSTURES: [Posture; 4] = [
    Posture {
        name: "upright",
        down: [0.0, 0.0],
    },
    Posture {
        name: "back",
        down: [0.15, 0.1],
    },
    Posture {
        name: "bent",
        down: [0.1, 0.25],
    },
    Posture {
        name: "low",
        down: [0.22, 0.27],
    },
];

/// The first of [`POSTURES`].
const TALLEST: usize = 0;

/// What of a joint's way down in its posture a move's `offset` of that joint takes over, in counts, as `down` is signed.
///
/// A move is drawn on a standing lamp. Where it goes the way the posture has gone already, it goes from the stand and not from
/// the seat: the joint is as far down as the further of the two asks, never at their sum. `laugh` begun in a low seat threw
/// the lamp 22 mm back where it is drawn to 16 (a lamp, 27 Dec). The other way they add, and the posture goes by its own time.
pub fn taken_over(down: f32, offset: f32) -> f32 {
    if down * offset > 0.0 {
        down.signum() * down.abs().min(offset.abs())
    } else {
        0.0
    }
}

/// The lamp's posture as it settles into it, sits in it and leaves it.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    /// The draws' own state (splitmix64), as the shifts at rest had it.
    draws: u64,
    /// Which of [`POSTURES`] it is in, or was in last.
    posture: usize,
    come: Come,
    /// Another posture was asked for ([`Self::leave`]), and it isn't wholly
    /// out of this one yet.
    leaving: bool,
    /// Somebody asked for a height and it stands there now: it settles into the tallest posture next.
    stood_as_asked: bool,
}

impl Rest {
    pub fn new(seed: u64) -> Self {
        Self {
            draws: seed,
            posture: 0,
            come: Come::default(),
            leaving: false,
            stood_as_asked: false,
        }
    }

    /// It shifts (`body/move`'s `shift`): out of the posture it is in, and
    /// then into another, as after a feeling. While something else has hold
    /// of it, it does so once that is over.
    pub fn leave(&mut self) {
        self.leaving = !self.come.is_out();
    }

    /// It stands at a height somebody asked for (`stand` is over). It settles into the tallest posture
    /// next: in a lower one, asked to stand up tall, it would sink again by itself.
    pub fn stood_as_asked(&mut self) {
        self.stood_as_asked = true;
        self.leave();
    }

    /// `step` seconds on. `energy` is the lamp's own, 0 to 1, while nothing
    /// has hold of it; `None` as something takes it out of its posture. Once
    /// it is wholly out, the next one is another.
    pub fn step(&mut self, energy: Option<f32>, step: f32) {
        let Some(energy) = energy.filter(|_| !self.leaving) else {
            self.come.step(-step / EASE_SECONDS);
            self.leaving &= !self.come.is_out();
            return;
        };
        if self.come.is_out() {
            self.posture = match std::mem::take(&mut self.stood_as_asked) {
                true => TALLEST,
                false => self.another(energy),
            };
        }
        // Settling is slower than reacting: twice as slow.
        self.come.step(step / (2.0 * EASE_SECONDS));
    }

    /// It goes to another height, or folds, `left` as [`Come::along`] has it.
    pub fn along(&mut self, left: f32, step: f32) {
        self.come.along(left, step);
        self.leaving &= !self.come.is_out();
    }

    /// It turned back on that way, `left` as [`Come::back`] has it.
    pub fn back(&mut self, left: f32, step: f32) {
        self.come.back(left, step);
    }

    /// How far down each joint is now.
    pub fn down(&self) -> [f32; 2] {
        self.down_after(0.0)
    }

    /// How far down each joint is `seconds` after something took it out of
    /// its posture now.
    pub fn down_after(&self, seconds: f32) -> [f32; 2] {
        let there = self.come.share_after(seconds);
        POSTURES[self.posture].down.map(|share| share * there)
    }

    /// It stands as asked at once: folded, or let go.
    pub fn forget(&mut self) {
        self.come = Come::default();
        self.leaving = false;
        self.stood_as_asked = false;
    }

    /// The posture it is in, once it has settled.
    pub fn posture(&self) -> Option<&'static str> {
        (self.come.is_in() && !self.leaving).then(|| POSTURES[self.posture].name)
    }

    /// Another posture than the last, each as likely as it is close to how
    /// tall a lamp of this energy sits.
    fn another(&mut self, energy: f32) -> usize {
        let energy = if energy.is_finite() {
            energy.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let lowest = (POSTURES.len() - 1) as f32;
        let weight = |index: usize| {
            if index == self.posture {
                0.0
            } else {
                // The tallest is 1, the lowest 0.
                let tall = 1.0 - index as f32 / lowest;
                1.0 - (tall - energy).abs()
            }
        };
        let total: f32 = (0..POSTURES.len()).map(weight).sum();
        let mut left = self.draw() * total;
        let mut chosen = self.posture;
        for index in 0..POSTURES.len() {
            let share = weight(index);
            if share <= 0.0 {
                continue;
            }
            chosen = index;
            if left < share {
                break;
            }
            left -= share;
        }
        self.draws = next(self.draws).0;
        chosen
    }

    /// A share from 0 up to 1.
    fn draw(&self) -> f32 {
        ((next(self.draws).1 >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// splitmix64: any seed, zero too, gives a full-period stream.
fn next(state: u64) -> (u64, u64) {
    let state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (state, z ^ (z >> 31))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breath::{Breath, CALM};
    use crate::{clips, cog, energy};

    const STEP: f32 = 0.02;
    /// Head pitch, head roll, base yaw, shoulder, elbow: a product lamp's
    /// stand (`crate::poses`), and its folded arm.
    const STAND: [f32; 5] = [1_772.0, 2_035.0, 2_035.0, 2_657.0, 2_602.0];
    const FOLDED: [f32; 2] = [2_053.0, 2_069.0];

    fn settle(rest: &mut Rest, energy: f32) -> &'static str {
        for _ in 0..400 {
            rest.step(Some(energy), STEP);
        }
        rest.posture().expect("it has settled")
    }

    fn leave(rest: &mut Rest) {
        for _ in 0..200 {
            rest.step(None, STEP);
        }
        assert_eq!(rest.down(), [0.0; 2], "it stands as asked");
    }

    /// The further of the two where they go the same way, their sum where they don't, and no step between the cases.
    #[test]
    fn a_move_goes_from_the_stand_where_the_posture_has_gone_its_way() {
        let at = |down: f32, offset: f32| down + offset - taken_over(down, offset);
        assert_eq!(at(-130.0, -250.0), -250.0, "drawn further than it sits");
        assert_eq!(at(-130.0, -40.0), -130.0, "it sits further already");
        assert_eq!(at(-130.0, 90.0), -40.0);
        assert_eq!(at(130.0, 250.0), 250.0, "a joint mounted the other way");
        assert_eq!((at(0.0, -40.0), at(-130.0, 0.0)), (-40.0, -130.0));
        let mut last = at(-130.0, 200.0);
        for offset in (-300..200).rev() {
            let now = at(-130.0, offset as f32);
            assert!((last - now).abs() <= 1.0, "at {offset}");
            last = now;
        }
    }

    #[test]
    fn it_stays_in_a_posture_until_something_takes_it_out_and_then_takes_another() {
        let mut rest = Rest::new(7);
        let mut last = settle(&mut rest, 0.5);
        for _ in 0..200 {
            let down = rest.down();
            // An hour with nothing happening moves nothing.
            for _ in 0..1_000 {
                rest.step(Some(0.5), 3.6);
                assert_eq!(rest.down(), down);
            }
            leave(&mut rest);
            let now = settle(&mut rest, 0.5);
            assert_ne!(now, last, "it came back to the one it left");
            last = now;
        }
    }

    #[test]
    fn a_shift_takes_it_out_of_its_posture_and_into_another_once() {
        let mut rest = Rest::new(11);
        let mut last = settle(&mut rest, 0.5);
        for _ in 0..100 {
            rest.leave();
            assert_eq!(rest.posture(), None);
            let now = settle(&mut rest, 0.5);
            assert_ne!(now, last, "it came back to the one it left");
            let down = rest.down();
            settle(&mut rest, 0.5);
            assert_eq!(rest.down(), down, "it shifted again by itself");
            last = now;
        }
        // Asked under a feeling, which had already taken it out: one shift, not two.
        leave(&mut rest);
        rest.leave();
        let now = settle(&mut rest, 0.5);
        settle(&mut rest, 0.5);
        assert_eq!(rest.posture(), Some(now));
    }

    #[test]
    fn stood_up_as_asked_it_settles_tall_and_takes_another_posture_once_something_took_it_out() {
        let mut rest = Rest::new(11);
        for _ in 0..50 {
            settle(&mut rest, 0.0);
            rest.stood_as_asked();
            assert_eq!(settle(&mut rest, 0.0), "upright", "tired, it sank again");
            // Asked again while it stands so, it stays so.
            rest.stood_as_asked();
            assert_eq!(settle(&mut rest, 0.0), "upright");
            leave(&mut rest);
            assert_ne!(settle(&mut rest, 0.0), "upright", "it was asked once");
        }
        // Asked while a feeling has it out of its posture: tall once that is over.
        leave(&mut rest);
        rest.stood_as_asked();
        leave(&mut rest);
        assert_eq!(settle(&mut rest, 0.0), "upright");
    }

    #[test]
    fn a_lively_lamp_sits_taller_than_a_tired_one_and_every_posture_comes() {
        let sits = |energy: f32| {
            let mut rest = Rest::new(3);
            let mut counts = [0; POSTURES.len()];
            for _ in 0..600 {
                settle(&mut rest, energy);
                counts[rest.posture] += 1;
                leave(&mut rest);
            }
            let low: usize = (0..POSTURES.len()).map(|index| index * counts[index]).sum();
            (counts, low)
        };
        let (lively, high) = sits(1.0);
        let (tired, low) = sits(0.0);
        let (between, _) = sits(0.5);
        assert!(low > high, "tired {tired:?}, lively {lively:?}");
        assert!(between.iter().all(|count| *count > 60), "{between:?}");
    }

    /// Nobody can tell the next one from the last: with the same energy, two
    /// lamps don't sit alike, and no two postures take turns.
    #[test]
    fn postures_do_not_take_turns() {
        let order = |seed| {
            let mut rest = Rest::new(seed);
            (0..60)
                .map(|_| {
                    let name = settle(&mut rest, 0.5);
                    leave(&mut rest);
                    name
                })
                .collect::<Vec<_>>()
        };
        let names = order(1);
        assert_ne!(names, order(2));
        let back_and_forth = names.windows(3).filter(|three| three[0] == three[2]);
        assert!(back_and_forth.count() < 45, "{names:?}");
    }

    #[test]
    fn it_settles_slowly_and_never_jumps_whenever_it_is_taken_out() {
        let way: [f32; 2] = std::array::from_fn(|joint| STAND[3 + joint] - FOLDED[joint]);
        let mut rest = Rest::new(5);
        let mut last = [0.0; 2];
        for step in 0..20_000 {
            // Taken out for 0.5 s every 3.1 s: halfway in as often as not.
            let energy = (step % 155 >= 25).then_some(0.2);
            rest.step(energy, STEP);
            let down = rest.down();
            for ((now, was), way) in down.iter().zip(last).zip(way) {
                let moved = (now - was).abs() * way;
                assert!(moved <= 3.2, "step {step}: {moved} counts");
            }
            last = down;
        }
    }

    /// Through a breath in every posture: V1's tip rule refuses a move any
    /// frame of which is over its bound. As a move of the arm begins the lamp
    /// leaves its posture and its breath, so each frame is judged from where
    /// the arm is by then, as the body judges it.
    #[test]
    fn the_built_in_moves_pass_the_tip_rule_from_every_posture() {
        let mut refused = Vec::new();
        for (index, posture) in POSTURES.iter().enumerate() {
            let rest = Rest {
                draws: 0,
                posture: index,
                come: Come::WHOLE,
                leaving: false,
                stood_as_asked: false,
            };
            let mut breath = Breath::default();
            for step in 0..500 {
                breath.step(Some(CALM), true, STEP);
                if step < 200 || step % 25 != 0 {
                    continue;
                }
                for level in 1..=5 {
                    for clip in clips::ALL.into_iter().chain(clips::V1_ONLY) {
                        let clip = if level == 1 {
                            clip
                        } else {
                            energy::livelier(clip, level)
                        };
                        let every = f32::from(clip.step_ms) / 1_000.0;
                        let (frame, mm) = cog::worst_frame_from(clip.frames, |frame| {
                            let after = frame as f32 * every;
                            let sunk = breath.under_after(after);
                            let down = rest.down_after(after);
                            let mut pose = STAND;
                            for ((count, folded), down) in
                                pose[3..].iter_mut().zip(FOLDED).zip(down)
                            {
                                *count += (folded - *count) * (down + sunk);
                            }
                            for joint in 3..5 {
                                let offset = f32::from(clip.frames[frame][joint]);
                                pose[joint] -= taken_over(pose[joint] - STAND[joint], offset);
                            }
                            pose
                        });
                        if mm > cog::CLIP_MM {
                            refused.push((level, clip.name, posture.name, frame, mm));
                        }
                    }
                }
            }
        }
        for (level, clip, posture, frame, mm) in &refused {
            println!("level {level} {clip} from {posture}: {mm:.1} mm at frame {frame}");
        }
        assert!(
            refused.iter().all(|(level, ..)| *level == 5),
            "refused under the liveliest level"
        );
    }
}
