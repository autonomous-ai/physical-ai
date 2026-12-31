//! The mouth of the speaking face. It sits at the foot of the ring, opens to both sides and brightens with the lamp's own
//! voice, and the rest of the ring is a dim face around it. Pure drawing: how loud the voice is goes in, light comes out.
use super::{LEVEL_RISE_US, PIXEL_COUNT, follow};
use std::f32::consts::{PI, TAU};

/// How slowly the mouth forgets how loud the voice was: a phrase. Its brightness goes with this, and its width with the
/// voice beside this, so that each syllable opens it whether the voice is loud or soft.
const FORGETS_US: f32 = 900_000.0;
/// It closes behind a syllable this fast.
const CLOSES_US: f32 = 35_000.0;
/// The shown light follows the mouth this fast, twice as fast as it does any other face: with that one's 70 ms the dip
/// between two syllables is over before it is seen.
pub(super) const EASE_US: f32 = 35_000.0;
/// How far under the loudest of the phrase a voice closes the mouth, as a share of the level's scale (about 12 dB): from a
/// vowel to the dip beside it.
const DIP: f32 = 0.33;
/// The loudness a phrase is taken to have at least: a murmur doesn't open the mouth wide.
const MURMUR: f32 = 0.5;
/// How far its edge is from the middle, in pixels, closed and wide open: up to the sides of the ring.
const HALF_WIDTH: (f32, f32) = (1.8, 7.8);
/// How many pixels an edge takes to fade.
const EDGE: f32 = 1.6;
/// The light of a wide mouth's corners, as a share of its middle's. The width then says each syllable, and the light of
/// the whole ring turns by less than a flash's swing.
const CORNERS: f32 = 0.4;
/// The light of the rest of the ring, and what the feeling's least glow adds to it: a step or more in every pixel, also
/// under a ceiling of 24, so the face around the mouth is never out.
const FACE: (f32, f32) = (0.08, 0.1);
/// How much more the ring around a closed mouth has than around a wide one: the light of the whole changes less.
const EVENS: f32 = 0.35;
/// The most light the opening gesture has around the mouth, as a share of the mouth's middle: the mouth stays the brightest
/// part from the first syllable on.
const GESTURE: f32 = 0.25;
/// How much of the feeling's motion this light has: where that is low, the mouth stays the brightest part and the face
/// around it stays lit.
const SWAYS: f32 = 0.4;

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The mouth as it is now, each from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mouth {
    /// How far it is open.
    open: f32,
    /// How loud the phrase is.
    loud: f32,
}

impl Mouth {
    pub(super) const CLOSED: Self = Self {
        open: 0.0,
        loud: 0.0,
    };

    /// One frame later, for a voice as loud as `voice`.
    pub(super) fn follows(&mut self, voice: f32, step_us: f32) {
        let ease = |shown: &mut f32, wanted: f32, falls_us: f32| {
            let pace = if wanted > *shown {
                LEVEL_RISE_US
            } else {
                falls_us
            };
            *shown += (wanted - *shown) * follow(step_us, pace);
        };
        ease(&mut self.loud, voice, FORGETS_US);
        let under = self.loud.max(MURMUR) - voice;
        ease(&mut self.open, smooth(1.0 - under / DIP), CLOSES_US);
    }

    /// How much of the pixel at `angle` from the top is the mouth's, from 0 to 1.
    fn part(self, angle: f32) -> f32 {
        let half = HALF_WIDTH.0 + (HALF_WIDTH.1 - HALF_WIDTH.0) * self.open;
        smooth((half - from_middle(angle)) / EDGE + 0.5)
    }

    /// The light of the mouth's middle. `least` is how much more a closed one has than the ring around it.
    fn middle(self, least: f32, motion: f32) -> f32 {
        let closed = face(least) + least;
        (closed + (1.0 - closed) * self.loud.powi(2)) * sways(motion)
    }

    /// The light of one pixel of the speaking face. `around` and `middle` are the feeling's motion at this pixel and in
    /// the middle of the mouth. All are shares, from 0 to 1.
    pub(super) fn glow(self, angle: f32, least: f32, around: f32, middle: f32) -> f32 {
        let corner = smooth(from_middle(angle) / HALF_WIDTH.1);
        let mouth = self.middle(least, middle) * (1.0 - (1.0 - CORNERS) * corner);
        let around = face(least) * (1.0 + EVENS * (1.0 - self.open)) * sways(around);
        around + (mouth - around).max(0.0) * self.part(angle)
    }

    /// The most light that the opening gesture adds to this pixel of the ring around the mouth.
    pub(super) fn gesture(self, angle: f32, least: f32, middle: f32) -> f32 {
        let most = GESTURE * self.middle(least, middle) - face(least);
        most.max(0.0) * (1.0 - self.part(angle))
    }
}

/// How many pixels the one at `angle` from the top is from the middle of the mouth.
fn from_middle(angle: f32) -> f32 {
    (angle - PI).abs() * PIXEL_COUNT as f32 / TAU
}

fn face(least: f32) -> f32 {
    FACE.0 + FACE.1 * least
}

fn sways(motion: f32) -> f32 {
    1.0 - SWAYS * (1.0 - motion)
}

#[cfg(test)]
mod tests {
    use super::super::{
        FLASHES_A_SECOND, Face, Lit, Mood, Rgb, SPEAKING_LEAST, SWING_SHARE, brightness_share,
        speaking,
    };
    use super::*;
    use pai_msgs::{Dials, FeltKind};

    type Frame = [Rgb; PIXEL_COUNT];
    const CEILING: u8 = 120;
    const FOOT: usize = PIXEL_COUNT / 2;

    fn light(pixel: Rgb) -> u32 {
        u32::from(pixel.red) + u32::from(pixel.green) + u32::from(pixel.blue)
    }

    fn all(frame: &Frame) -> u32 {
        frame.iter().map(|pixel| light(*pixel)).sum()
    }

    /// How many pixels have at least twice the light of the top of the ring.
    fn width(frame: &Frame) -> usize {
        (frame.iter())
            .filter(|pixel| light(**pixel) >= light(frame[0]) * 2)
            .count()
    }

    fn feelings() -> Vec<Option<Dials>> {
        std::iter::once(None)
            .chain(FeltKind::NAMED.map(|(kind, _)| Some(kind.dials())))
            .collect()
    }

    /// The lamp says something at `level` from `from` on, at 50 frames a second.
    fn says(face: &mut Face, level: u8, from: u64, frames: u64) -> Vec<Frame> {
        (from..from + frames)
            .map(|at| face.render(Mood::Speaking, level, at * 20_000, CEILING))
            .collect()
    }

    /// The most swings of the ring's light, as the flash bound counts them, in any second.
    fn swings(film: &[Frame]) -> usize {
        let first = brightness_share(&film[0], CEILING);
        let (mut turn, mut extreme, mut at) = (first, first, Vec::new());
        for (n, frame) in film.iter().enumerate() {
            let share = brightness_share(frame, CEILING);
            let onward = (share - extreme) * (extreme - turn) >= 0.0;
            if onward {
                extreme = share;
            } else if (share - extreme).abs() >= SWING_SHARE {
                (turn, extreme) = (extreme, share);
                at.push(n);
            }
        }
        (at.iter())
            .map(|from| at.iter().filter(|n| (*from..from + 50).contains(n)).count())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn a_loud_voice_opens_it_wide_and_bright_and_silence_closes_it() {
        for felt in feelings() {
            let mut face = Face::new();
            face.feels(felt);
            // Past the opening gesture.
            let quiet = *says(&mut face, 0, 0, 200).last().unwrap();
            let loud = *says(&mut face, 255, 200, 60).last().unwrap();
            let after = *says(&mut face, 0, 260, 100).last().unwrap();
            assert!(width(&quiet) <= 5, "{felt:?}: {}", width(&quiet));
            assert!(light(quiet[FOOT]) > light(quiet[0]), "{felt:?}");
            assert!(
                (13..=17).contains(&width(&loud)),
                "{felt:?}: {}",
                width(&loud)
            );
            // The tallest feeling's closed mouth has over half the light there is.
            assert!(light(loud[FOOT]) * 4 >= light(quiet[FOOT]) * 5, "{felt:?}");
            assert!(all(&loud) * 2 >= all(&quiet) * 3, "{felt:?}");
            assert!(width(&after) <= 5, "{felt:?}: {}", width(&after));
            assert!(all(&after) * 3 < all(&loud) * 2, "{felt:?}");
        }
    }

    /// Four and a half syllables a second, of a loud voice and of a soft one: each opens it wide, and it is narrow in the
    /// dip after it. The light of the whole ring stays under the flash bound without being held.
    #[test]
    fn each_syllable_opens_it_and_each_dip_closes_it() {
        for (vowel, dip) in [(245, 110), (160, 40)] {
            let mut face = Face::new();
            let film: Vec<Frame> = (0..440u64)
                .map(|at| {
                    let level = if at % 11 < 6 { vowel } else { dip };
                    face.render(Mood::Speaking, level, at * 20_000, CEILING)
                })
                .collect();
            for syllable in film[110..].chunks_exact(11) {
                let widths: Vec<usize> = syllable.iter().map(width).collect();
                let (least, most) = (widths.iter().min(), widths.iter().max());
                assert!(
                    least <= Some(&7) && most >= Some(&13),
                    "{vowel}: {widths:?}"
                );
            }
            assert!(swings(&film) <= usize::from(FLASHES_A_SECOND) * 2);
            assert!(film.windows(2).all(|two| two[0] != two[1]), "{vowel}: held");
        }
    }

    /// A feeling's gesture leaves the foot of the ring to the voice: with every feeling, from any light at rest, the mouth
    /// is there within 100 ms of the first loud frame, and all through the gesture.
    #[test]
    fn it_is_seen_from_the_first_syllable_under_every_gesture() {
        for (kind, name) in FeltKind::NAMED {
            for level in [1, 2, 5] {
                let mut face = Face::new();
                face.light(Lit::of(true, "warm", level).unwrap());
                for at in 0..100u64 {
                    face.render(Mood::Resting, 0, at * 20_000, CEILING);
                }
                face.feels(Some(kind.dials()));
                // The first loud frame is the first of these, so the sixth is 100 ms after it.
                for (at, frame) in says(&mut face, 230, 100, 200).iter().enumerate().skip(5) {
                    for pixel in (0..PIXEL_COUNT).filter(|pixel| pixel.abs_diff(FOOT) > 8) {
                        let (mouth, around) = (light(frame[FOOT]), light(frame[pixel]));
                        assert!(
                            around > 0 && around * 3 <= mouth,
                            "{name} on {level}, frame {at}, pixel {pixel}: {around} {mouth}"
                        );
                    }
                }
            }
        }
    }

    /// Of a loud mouth the rest of the ring has a third at the very most, and is never out.
    #[test]
    fn a_loud_mouth_has_three_times_the_light_of_the_lit_ring_around_it() {
        for felt in feelings() {
            let mut face = Face::new();
            face.feels(felt);
            says(&mut face, 255, 0, 200);
            // A whole breath, in which the feeling's own motion goes everywhere.
            for frame in says(&mut face, 255, 200, 260) {
                let rest = (0..PIXEL_COUNT).filter(|pixel| pixel.abs_diff(FOOT) > 8);
                for pixel in rest {
                    let (mouth, around) = (light(frame[FOOT]), light(frame[pixel]));
                    assert!(
                        around > 0 && around * 3 <= mouth,
                        "{felt:?} {pixel}: {around} {mouth}"
                    );
                }
            }
        }
    }

    /// Under the low ceiling of a lamp the dim ring is two or three steps. It is lit all around, and in the mouth's warm
    /// colour: no pixel of it is greener than it is red.
    #[test]
    fn the_ring_around_it_is_lit_in_one_colour_under_a_low_ceiling() {
        let mut face = Face::new();
        for at in 0..200u64 {
            let frame = face.render(Mood::Speaking, 200, at * 20_000, 24);
            for pixel in frame.iter().filter(|_| at > 50) {
                assert!(
                    pixel.red > 0 && pixel.red >= pixel.green && pixel.green >= pixel.blue,
                    "{pixel:?}"
                );
            }
        }
    }

    #[test]
    fn it_is_the_same_on_both_sides() {
        for step in 0..=20 {
            let open = step as f32 / 20.0;
            for off in 0..FOOT {
                let at = |pixel: usize| {
                    let angle = TAU * pixel as f32 / PIXEL_COUNT as f32;
                    Mouth { open, loud: open }.glow(angle, SPEAKING_LEAST, 1.0, 1.0)
                };
                assert!((at(FOOT - off) - at(FOOT + off)).abs() < 1e-4);
            }
        }
    }

    /// The hardest a voice can be: silence and full loudness by turns. One frame moves a pixel by no more than its
    /// ease gives of the whole range (under half in 20 ms, which a syllable needs), and never the ring by a flash's swing.
    #[test]
    fn it_never_jumps_from_frame_to_frame() {
        let most = (f32::from(CEILING) * follow(20_000.0, EASE_US)).ceil() as u8 + 1;
        let mut face = Face::new();
        let film: Vec<Frame> = (0..300u64)
            .map(|at| {
                let level = if at / 25 % 2 == 0 { 0 } else { 255 };
                face.render(Mood::Speaking, level, at * 20_000, CEILING)
            })
            .collect();
        for two in film.windows(2) {
            for (one, other) in two[0].iter().zip(&two[1]) {
                assert!(one.red.abs_diff(other.red) <= most);
            }
            let [one, other] = [0, 1].map(|n| brightness_share(&two[n], CEILING));
            assert!((one - other).abs() < SWING_SHARE, "{one} {other}");
        }
    }

    /// Syllables as loud as can be with silence between them, from two to eight a second.
    #[test]
    fn it_never_flashes_more_than_three_times_a_second() {
        for felt in feelings() {
            for a_second in 2..=8 {
                let mut face = Face::new();
                face.feels(felt);
                let film: Vec<Frame> = (0..400u64)
                    .map(|at| {
                        let level = if at * a_second / 25 % 2 == 0 { 255 } else { 0 };
                        face.render(Mood::Speaking, level, at * 20_000, CEILING)
                    })
                    .collect();
                let most = swings(&film);
                assert!(
                    most <= usize::from(FLASHES_A_SECOND) * 2,
                    "{felt:?} {a_second}: {most}"
                );
            }
        }
    }

    /// No feeling's mouth has more light in a channel than the speaking face had at its brightest: its colour, whole.
    #[test]
    fn its_brightest_pixel_is_no_brighter_than_the_feelings_colour() {
        for felt in feelings() {
            let (tint, least) = speaking(felt);
            for step in 0..=20 {
                for pixel in 0..PIXEL_COUNT {
                    let angle = TAU * pixel as f32 / PIXEL_COUNT as f32;
                    let open = step as f32 / 20.0;
                    let mouth = Mouth { open, loud: 1.0 };
                    assert!(mouth.glow(angle, least, 1.0, 1.0) <= 1.0);
                }
            }
            let mut face = Face::new();
            face.feels(felt);
            says(&mut face, 255, 0, 250);
            for pixel in says(&mut face, 255, 250, 260).into_iter().flatten() {
                for (channel, tint) in [pixel.red, pixel.green, pixel.blue].into_iter().zip(tint) {
                    assert!(f32::from(channel) <= tint * f32::from(CEILING) + 1.0);
                }
            }
        }
    }

    /// The feeling's gesture gives way to the mouth, and the end of a line to the light at rest, with no jump.
    #[test]
    fn the_opening_passes_into_it_and_it_closes_into_the_light_at_rest() {
        for (kind, name) in FeltKind::NAMED {
            let mut face = Face::new();
            face.light(Lit::of(true, "warm", 2).unwrap());
            face.feels(Some(kind.dials()));
            let film = says(&mut face, 200, 0, 200);
            for two in film[100..].windows(2) {
                let apart = all(&two[0]).abs_diff(all(&two[1]));
                assert!(
                    apart <= u32::from(CEILING) * PIXEL_COUNT as u32 / 20,
                    "{name}: {apart}"
                );
            }
            assert!(light(film[199][FOOT]) >= light(film[199][0]) * 3, "{name}");
            let rests: Vec<Frame> = (200..260u64)
                .map(|at| face.render(Mood::Resting, 0, at * 20_000, CEILING))
                .collect();
            let first = light(rests[0][FOOT]);
            assert!(first * 10 >= light(film[199][FOOT]) * 8, "{name}");
            // Closed: the ring is one even light again.
            let (foot, top) = (light(rests[59][FOOT]), light(rests[59][0]));
            assert!(
                foot * 5 <= top * 6 && top * 5 <= foot * 6,
                "{name}: {foot} {top}"
            );
        }
    }
}
