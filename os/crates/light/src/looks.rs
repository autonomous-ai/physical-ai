//! The lights somebody asks for by a scene and not by a colour: "candlelight, please", "something like a sunset". Each
//! moves slowly in several colours for as long as it stays, and is never quite the same twice. `pai-light` draws it as
//! it draws any light over time, one [`DrawnLight`] after another, and the ring is given pixels alone.
//!
//! The head looks down, so whoever sits there sees the ring's upper half: what a look is known by is up there.
use pai_msgs::{DrawnLight, Light, LightRequest};
use std::f64::consts::TAU;

type Colour = [f64; 3];

/// One of [`Light::LOOKS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Candlelight,
    Sunset,
    Sea,
    Party,
    Festive,
}

/// Between two frames of a look.
const STEP_MS: u16 = 100;
/// How much of a look is drawn at once: as many frames as a drawn light may have.
const STEPS: usize = DrawnLight::MOST_FRAMES - 1;
/// The lowest level a look is drawn at, as a candle's: under it the ring has too few steps to keep two colours apart.
const LEAST_LEVEL: u8 = 3;
/// The brightest channel of the colours below.
const FULL: f64 = 120.0;

impl Look {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "candlelight" => Self::Candlelight,
            "sunset" => Self::Sunset,
            "sea" => Self::Sea,
            "party" => Self::Party,
            "festive" => Self::Festive,
            _ => return None,
        })
    }

    /// The light nearest to it, for a ring without pixels and for what is told of it: one colour, at the level the lamp
    /// has now, raised where a look needs more.
    pub fn nearest(self, now: &Light) -> Light {
        let colour = match self {
            Self::Candlelight => "warm",
            Self::Sunset => "orange",
            Self::Sea => "cyan",
            Self::Party => "pink",
            // Not red, which on a steady ring says that the slide is shut.
            Self::Festive => "green",
        };
        Light {
            on: true,
            colour: colour.to_owned(),
            level: now.level.clamp(LEAST_LEVEL, Light::BRIGHTEST),
        }
    }

    /// What it is called in an answer: "My light will be a sunset".
    pub fn spoken(self) -> &'static str {
        match self {
            Self::Candlelight => "candlelight",
            Self::Sunset => "a sunset",
            Self::Sea => "the sea",
            Self::Party => "party lights",
            Self::Festive => "festive lights",
        }
    }

    /// The next [`STEPS`] steps of it from `from_ms` into it, at `level`. The one from where this ends begins with this
    /// one's last frame.
    pub fn drawn(self, from_ms: u64, level: u8) -> DrawnLight {
        let share = f64::from(level) / f64::from(Light::BRIGHTEST) * 255.0 / FULL;
        let frame = |step: usize| {
            let seconds = (from_ms + step as u64 * u64::from(STEP_MS)) as f64 / 1_000.0;
            (0..LightRequest::PIXELS)
                .map(|pixel| {
                    (self.at(pixel as f64, seconds))
                        .map(|channel| (channel * share).round().clamp(0.0, 255.0) as u8)
                })
                .collect()
        };
        DrawnLight {
            step_ms: STEP_MS,
            frames: (0..=STEPS).map(frame).collect(),
        }
    }

    /// How long one [`Look::drawn`] lasts.
    pub const DRAWN_MS: u64 = STEPS as u64 * STEP_MS as u64;

    /// `pixel`, counted from twelve o'clock, `t` seconds into it.
    fn at(self, pixel: f64, t: f64) -> Colour {
        let turn = TAU * pixel / RING;
        match self {
            // A flame stands at the top, leans, and comes up again over a dark amber foot. A draught ducks it now and then.
            Self::Candlelight => {
                let away = apart(pixel, 3.2 * sway(t, &[5.3, 4.1, 8.9]));
                let ducks = (sway(t, &[7.3, 11.9, 6.7]) - 0.4).max(0.0) * 0.8;
                let tall = (8.5 + 1.8 * sway(t, &[2.9, 3.7, 6.1])) * (1.0 - ducks);
                let flame = 1.0 / (1.0 + ((away - tall) * 0.55).exp());
                let heart = bell(away / 3.2) * (1.0 - ducks);
                let body = mix([14.0, 4.0, 0.0], [112.0, 38.0, 2.0], flame);
                mix(body, [120.0, 64.0, 12.0], heart)
            }
            // The sun at the top, orange and red beside it, violet far off.
            Self::Sunset => {
                let sun = 2.5 * sway(t, &[29.0, 41.0]);
                let away = apart(pixel, sun) + 0.8 * sway(t + pixel, &[17.0, 23.0]);
                let (gold, orange) = ([120.0, 74.0, 12.0], [120.0, 40.0, 3.0]);
                let (red, violet) = ([112.0, 12.0, 10.0], [50.0, 6.0, 60.0]);
                let sky = if away < 4.0 {
                    mix(gold, orange, away / 4.0)
                } else if away < 8.0 {
                    mix(orange, red, (away - 4.0) / 4.0)
                } else {
                    mix(red, violet, (away - 8.0) / 5.0)
                };
                sky.map(|channel| channel * (0.86 + 0.14 * sway(t, &[13.0, 19.0])))
            }
            // Two long swells of different length roll the same way and meet now and then, the high ones with foam.
            Self::Sea => {
                let long = (turn * 2.0 - TAU * t / 7.7).sin();
                let short = (turn * 3.0 - TAU * t / 5.9 + 1.0).sin();
                let swell = 0.6 * long + 0.4 * short;
                let high = (swell + 1.0) / 2.0 * (0.8 + 0.2 * sway(t, &[11.0, 17.0]));
                let water = mix([0.0, 10.0, 62.0], [0.0, 92.0, 104.0], high);
                mix(water, [84.0, 120.0, 116.0], (high - 0.72) * 2.6)
            }
            // Pink, blue and gold go round together, slowly, and one after the other swells.
            Self::Party => {
                let tints = [[120.0, 4.0, 70.0], [6.0, 34.0, 120.0], [120.0, 70.0, 0.0]];
                let mut lit = [2.0, 0.0, 5.0];
                for (n, tint) in tints.into_iter().enumerate() {
                    let third = n as f64 / 3.0;
                    let middle =
                        RING * (t / 20.0 + third) + 2.0 * sway(t + 9.0 * third, &[7.3, 11.1]);
                    let swells = 0.75 + 0.25 * (TAU * (t / 7.0 - third)).sin();
                    let near = bell(apart(pixel, middle) / 4.6) * swells;
                    lit = std::array::from_fn(|c| lit[c] + tint[c] * near);
                }
                lit
            }
            // Red and green lamps on a string, warm white between them, and one after another twinkles.
            Self::Festive => {
                let bead = (pixel / 4.0).floor();
                let tint = if bead % 2.0 == 0.0 {
                    [120.0, 4.0, 0.0]
                } else {
                    [2.0, 84.0, 10.0]
                };
                let lit = match pixel % 4.0 {
                    1.0 => 1.0,
                    3.0 => {
                        let every = 9.0 + bead * 5.0 % 7.0;
                        let twinkle = (TAU * t / every + bead * 1.7).sin().max(0.0).powi(6);
                        return mix([26.0, 13.0, 3.0], [120.0, 92.0, 44.0], twinkle);
                    }
                    _ => 0.55,
                };
                // Each lamp swells in a time of its own.
                let every = 5.0 + 0.7 * (bead * 3.0 % 8.0);
                let glow = 0.62 + 0.38 * (TAU * t / every + bead * 2.1).sin();
                mix([22.0, 10.0, 2.0], tint, lit * glow)
            }
        }
    }
}

const RING: f64 = LightRequest::PIXELS as f64;

/// How far two places on the ring are from each other, in pixels.
fn apart(a: f64, b: f64) -> f64 {
    ((a - b + RING / 2.0).rem_euclid(RING) - RING / 2.0).abs()
}

fn bell(away: f64) -> f64 {
    (-away * away).exp()
}

fn mix(from: Colour, to: Colour, share: f64) -> Colour {
    let share = share.clamp(0.0, 1.0);
    std::array::from_fn(|c| from[c] + (to[c] - from[c]) * share)
}

/// Slow waves of these `seconds`, which never meet again the same way: -1 to 1.
fn sway(t: f64, seconds: &[f64]) -> f64 {
    let waves = seconds.iter().enumerate();
    let sum: f64 = waves
        .map(|(n, every)| (TAU * t / every + n as f64).sin())
        .sum();
    sum / seconds.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks() -> impl Iterator<Item = Look> {
        Light::LOOKS
            .into_iter()
            .map(|name| Look::named(name).expect(name))
    }

    /// Each name the tool offers is drawn, and is a light there is at every level.
    #[test]
    fn each_look_is_a_light_there_is() {
        for look in looks() {
            for level in 1..=Light::BRIGHTEST {
                let now = Light {
                    on: false,
                    colour: "blue".into(),
                    level,
                };
                let near = look.nearest(&now);
                near.check().unwrap();
                assert!(near.on && near.level >= LEAST_LEVEL.max(level), "{look:?}");
                look.drawn(0, near.level).check().unwrap();
            }
        }
        assert_eq!(Look::named("blue"), None);
    }

    /// It goes on for an evening without a seam: what follows begins where the last one stopped.
    #[test]
    fn one_part_begins_where_the_last_one_stopped() {
        for look in looks() {
            for part in [0, 1, 500] {
                let from = part * Look::DRAWN_MS + 7_350;
                let (one, next) = (look.drawn(from, 3), look.drawn(from + Look::DRAWN_MS, 3));
                assert_eq!(one.frames.last(), next.frames.first(), "{look:?}");
            }
        }
    }

    /// It moves, and softly: no pixel jumps, and the whole ring never gets much darker or brighter in a second, so
    /// that nobody's eye is drawn to it all evening.
    #[test]
    fn it_moves_and_never_flashes() {
        for look in looks() {
            let frames: Vec<_> = (0..30)
                .flat_map(|part| look.drawn(part * Look::DRAWN_MS, 5).frames)
                .collect();
            assert!(
                frames.windows(50).all(|some| some[0] != some[49]),
                "{look:?} stands"
            );
            let step = (frames.windows(2))
                .flat_map(|two| two[0].iter().flatten().zip(two[1].iter().flatten()))
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(step <= Some(40), "{look:?}: a pixel jumps by {step:?}");
            let bright = |frame: &Vec<[u8; 3]>| {
                frame.iter().flatten().map(|c| f64::from(*c)).sum::<f64>() / 96.0 / 255.0
            };
            let swing = (frames.windows(10))
                .map(|second| (bright(&second[0]) - bright(&second[9])).abs())
                .fold(0.0, f64::max);
            assert!(swing < 0.1, "{look:?}: the ring swings by {swing}");
        }
    }
}
