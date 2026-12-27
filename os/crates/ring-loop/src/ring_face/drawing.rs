//! Seven drawings on a neutral breath (#13006). A dial part way between
//! two shapes gives some of each. The rest is the ordinary moving light.
//! Pixel zero is noon, positive to the right. One study is four counts,
//! stretched to the period the expression asked for.
use super::{Comes, Dials, PI, PIXEL_COUNT, QUICKER, TAU};

type Colour = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mix([f32; 7]);

impl Mix {
    pub const PLAIN: Self = Self([0.; 7]);

    pub fn of(d: Dials) -> Self {
        let warm = d.warmth.max(0.);
        let cold = (-d.warmth).max(0.);
        let back = (-d.direction).max(0.);
        let still = 1. - d.direction.abs();
        let forward = d.direction.max(0.);
        let lift = ((d.energy - QUICKER) / (1. - QUICKER)).max(0.);
        match d.comes {
            Comes::InBursts => Self::PLAIN,
            Comes::Around => Self([forward, 0., 0., 0., 0., 0., 0.]),
            Comes::Steady => Self([
                0.,
                warm * still,
                warm * forward * lift,
                warm * back,
                cold * still,
                warm * forward * (1. - lift),
                cold * back,
            ]),
        }
    }

    pub fn toward(&mut self, to: Self, step: f32) {
        for (share, target) in self.0.iter_mut().zip(to.0) {
            *share += (target - *share) * step;
        }
    }

    pub fn draw(self, cycles: f32, top: f32) -> Drawing {
        let t = 4. * cycles.fract();
        let mut drawing = Drawing {
            pixels: [[0.; 3]; PIXEL_COUNT],
            plain: 1.,
        };
        let [search, lids, crown, blush, rain, smile, eyes] = self.0;
        drawing.layer(search, top, t, look);
        drawing.layer(lids, top, t, close);
        drawing.layer(crown, top, t, rise);
        drawing.layer(blush, top, t, hide);
        drawing.layer(rain, top, t, fall);
        drawing.layer(smile, top, t, spring);
        drawing.layer(eyes, top, t, recoil);
        drawing
    }
}

pub(super) struct Drawing {
    pixels: [Colour; PIXEL_COUNT],
    plain: f32,
}

impl Drawing {
    pub fn over(&self, i: usize, base: Colour) -> Colour {
        std::array::from_fn(|c| self.pixels[i][c] + self.plain * base[c])
    }

    fn layer<F: Fn(f32) -> Colour>(&mut self, share: f32, top: f32, t: f32, stroke: fn(f32) -> F) {
        if share <= f32::EPSILON {
            return;
        }
        let ink = stroke(t);
        self.plain -= share;
        for (i, pixel) in self.pixels.iter_mut().enumerate() {
            let p = if i > 16 { i as f32 - 32. } else { i as f32 };
            for (channel, value) in pixel.iter_mut().zip(ink(p)) {
                *channel += value.min(1.) * top * share;
            }
        }
    }
}

fn paint(layers: &[(u32, f32)]) -> Colour {
    let mut rgb = [0.; 3];
    for &(colour, amount) in layers {
        let [_, r, g, b] = colour.to_be_bytes();
        for (out, byte) in rgb.iter_mut().zip([r, g, b]) {
            *out += f32::from(byte) * amount / 255.;
        }
    }
    rgb
}

fn spot(p: f32, centre: f32, width: f32) -> f32 {
    let d = (p - centre + 16.).rem_euclid(32.) - 16.;
    (-0.5 * (d / width).powi(2)).exp()
}

fn ease(x: f32) -> f32 {
    0.5 - 0.5 * (PI * x.clamp(0., 1.)).cos()
}

fn path(t: f32, start: f32, keys: &[(f32, f32)]) -> f32 {
    let (mut at, mut from) = (0., start);
    for &(end, to) in keys {
        if t < end {
            return from + (to - from) * ease((t - at) / (end - at));
        }
        (at, from) = (end, to);
    }
    from
}

// A point of mint overshoots, comes back for a closer look and leans in again.
fn look(t: f32) -> impl Fn(f32) -> Colour {
    let x = path(
        t,
        -4.6,
        &[
            (0.42, -4.6),
            (1.17, 6.4),
            (1.51, 5.1),
            (2.1, 5.1),
            (2.69, 7.1),
            (3., 7.1),
            (3.85, -4.6),
        ],
    );
    let width = 0.82 + 0.24 * (TAU * t).sin();
    move |p| {
        paint(&[
            (0x00cd95, 0.055 + 0.66 * spot(p, x, 2.15)),
            (0xaaffed, spot(p, x, width)),
        ])
    }
}

// Two lids sink together. Leave just the ember at six until they lift again.
fn close(t: f32) -> impl Fn(f32) -> Colour {
    let open = path(
        t,
        0.2,
        &[
            (0.48, 1.),
            (1.08, 0.6),
            (1.38, 0.7),
            (2.85, 0.),
            (3.72, 0.),
            (4., 0.2),
        ],
    );
    move |p| {
        paint(&[
            (
                0xff4407,
                (0.19 + 0.36 * open) * spot(p, 16., 1.7 + open * 6.),
            ),
            (0xffba61, 0.62 * open * spot(p.abs(), 16. - 11. * open, 1.3)),
        ])
    }
}

// Shoulders rising to three high points of gold.
fn rise(t: f32) -> impl Fn(f32) -> Colour {
    let lift = path(t, 0., &[(1.35, 1.), (3.35, 1.), (4., 0.)]);
    let gold = 0.23 + 0.72 * lift;
    move |p| {
        let crown = spot(p, 0., 1.3) + 0.78 * spot(p.abs(), 3.9, 0.85);
        paint(&[
            (0xffa313, 0.07 + gold * (0.38 * spot(p, 0., 5.2) + crown)),
            (0xffe394, lift * crown),
            (0xea7500, 0.76 * spot(p.abs(), 11. - 6.8 * lift, 1.65)),
        ])
    }
}

// A blush on either side disappears, then peeks out again.
fn hide(t: f32) -> impl Fn(f32) -> Colour {
    let show = path(
        t,
        0.15,
        &[
            (0.9, 1.),
            (1.25, 0.94),
            (1.85, 0.),
            (2.35, 0.),
            (3.18, 0.75),
            (4., 0.15),
        ],
    );
    let x = 11.7 - show * 3.;
    move |p| {
        paint(&[
            (
                0xff196c,
                0.042 + (0.25 + 0.64 * show) * spot(p.abs(), x, 0.95 + 1.25 * show),
            ),
            (0xff8283, 0.45 * show * spot(p.abs(), x, 0.92)),
        ])
    }
}

// The second drop trails the first. Both settle in the same pool.
fn fall(t: f32) -> impl Fn(f32) -> Colour {
    let drops = [t, (t - 0.42).rem_euclid(4.)].map(|at| {
        let u = at / 4.;
        let a = (PI * u).sin();
        (3. + 13. * ease(u * 1.3), a, a.powf(0.7))
    });
    move |p| {
        let [(x, a, left), (y, b, right)] = drops;
        paint(&[
            (0x0532c7, 0.72 * spot(p, 16., 3.6)),
            (
                0x086eff,
                left * spot(p, x - 1.3, 1.9) + right * spot(-p, y - 1.3, 1.9),
            ),
            (0x50abff, a * spot(p, x, 0.62) + b * spot(-p, y, 0.62)),
        ])
    }
}

// Two bounces of a smile. Rays run up the sides on the offbeat.
fn spring(t: f32) -> impl Fn(f32) -> Colour {
    let u = t % 2.;
    let bounce = path(
        u,
        0.05,
        &[
            (0.35, 1.),
            (0.77, 0.26),
            (1.08, 0.87),
            (1.58, 0.03),
            (2., 0.05),
        ],
    );
    let ray = (PI * u.min(1.)).sin().powi(2);
    move |p| {
        let smile = ease((4.3 + 5.1 * bounce - (16. - p.abs())) / 2.7);
        paint(&[
            (0xff9d00, 0.16 + 0.65 * smile),
            (0xffef29, 0.58 * bounce * smile),
            (0xfff276, ray * spot(p.abs(), 9. - 8. * u, 0.65)),
        ])
    }
}

// The eyes widen, recoil to the foot and tremble there, then come up slowly.
fn recoil(t: f32) -> impl Fn(f32) -> Colour {
    let u = t % 2.;
    let jump = path(
        u,
        0.,
        &[(0.18, 1.), (0.45, 0.67), (0.63, 1.), (1.1, 0.88), (2., 0.)],
    );
    let jitter = 0.85 * jump * (TAU * 4. * t).sin();
    let x = 5.6 + 7. * jump;
    move |p| {
        let side = (p - jitter).abs();
        paint(&[
            (0x6620ed, 0.10 + 0.64 * spot(side, x, 2.4)),
            (
                0xcecaff,
                (0.42 + 0.58 * jump) * spot(side, x, 0.7 + 0.58 * jump),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Face, LEVEL_GLOW, Lit, Mood};
    use super::*;
    use pai_msgs::{
        FeltKind::{self, *},
        Light,
    };
    use pai_ring::Rgb;

    // Take the request from the expression. Sample the second breath, after
    // coming up from dark, on the same 30-step ceiling as the seven films.
    fn film(kind: FeltKind) -> Vec<[Rgb; PIXEL_COUNT]> {
        let dials = kind.dials();
        let (light, pattern) = pai_expression::glow::over(
            dials,
            &Light {
                on: true,
                colour: "warm".into(),
                level: 1,
            },
        )
        .unwrap();
        let pattern = pattern.unwrap();
        let mut face = Face::new();
        face.light(Lit::of(true, &light.colour, light.level).unwrap());
        face.pattern(Some((pattern, 1_000_000)));
        face.feeling(true);
        face.feels(Some(dials));
        let top = (LEVEL_GLOW[usize::from(light.level - 1)].0 * 30.).ceil() as u8;
        (0..240_u64)
            .map(|n| {
                let time = 1_000_000 + n * u64::from(pattern.period_ms) * 1000 / 120;
                let frame = face.render(Mood::Resting, 0, time, 30);
                assert!(
                    frame.iter().all(|p| p.red.max(p.green).max(p.blue) <= top),
                    "{kind:?}"
                );
                frame
            })
            .skip(120)
            .collect()
    }

    #[test]
    fn seven_drawings_on_the_expressions_own_breath() {
        let search = film(Curious);
        assert!(search[10][27].green > search[10][6].green);
        assert!(search[50][27].green < search[50][6].green);
        let lids = film(Sleepy);
        assert!(lids[20][6].red > lids[100][6].red && lids[100][16].red > 0);
        let crown = film(Excited);
        assert!(crown[60][0].green > crown[60][16].green && crown[60][0].green > crown[0][0].green);
        let blush = film(Shy);
        for i in [9, 23] {
            assert!(blush[30][i].red > blush[60][i].red && blush[100][i].red > blush[60][i].red);
        }
        let drops = film(Sad);
        assert!(drops[30][6].blue > drops[30][26].blue);
        assert!(drops[70][14].blue > drops[70][6].blue);
        let smile = film(Happy);
        for start in [0, 60] {
            assert!(smile[start + 10][16].green > smile[start + 10][0].green);
            assert!(smile[start + 10][10].green > smile[start][10].green);
        }
        let eyes = film(Scared);
        for start in [0, 60] {
            assert!(eyes[start][6].blue > eyes[start][12].blue);
            assert!(eyes[start + 10][6].blue < eyes[start + 10][12].blue);
        }
    }

    #[test]
    fn dial_mixtures_stay_inside_the_light() {
        for comes in [Comes::Around, Comes::Steady, Comes::InBursts] {
            for d in -10..=10 {
                for w in -10..=10 {
                    let mix = Mix::of(Dials {
                        comes,
                        ..Dials::new(0.95, w as f32 / 10., d as f32 / 10.)
                    });
                    assert!(
                        mix.0.iter().all(|v| *v >= 0.)
                            && mix.0.iter().sum::<f32>() <= 1. + f32::EPSILON
                    );
                }
            }
        }
    }
}
