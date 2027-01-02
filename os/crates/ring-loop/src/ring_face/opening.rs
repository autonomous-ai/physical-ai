//! The first gesture under a spoken line. The lamp already has a feeling.
//! Paint its dials, including positions between the familiar poses.
use super::Dials;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy)]
pub(super) struct Opening {
    seconds: f32,
    gain: f32,
    weight: [f32; 8],
    release: f32,
    /// How far it has come over the words that went on before it: a feeling mostly arrives after their first one.
    comes: f32,
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Opening {
    pub(super) fn new(d: Dials, seconds: f32, voice: f32, dim: f32, comes: f32) -> Self {
        // Crossfade the three regions of warmth. In the cold the light sinks or
        // recoils, in the middle it leans or opens. A warm retreat blushes.
        // The remaining warm arc goes from a closing lid through a glance
        // to a smile. Above that the four lively warm voices share the smile.
        let cold = (-d.warmth).max(0.0);
        let neutral = 1.0 - d.warmth.abs();
        let warm = d.warmth.max(0.0);
        let back = (-d.direction).max(0.0);
        let forward = warm * (1.0 - back);
        let lid = 1.0 - ease(d.energy * 2.0);
        let smile = ease((d.energy - 0.5) / 0.2);
        let weight = [
            cold * (1.0 - back),
            cold * back,
            neutral * back,
            neutral * (1.0 - back),
            warm * back,
            forward * lid,
            forward * smile,
            forward * (1.0 - lid - smile),
        ];
        Self {
            seconds,
            // As bright as the words it opens, which no level of the light changes: at level 1, where a lamp stands,
            // it was four of the ring's thirty steps, and the light swelled up in the middle of the sentence.
            gain: dim * (0.71 + 0.29 * voice),
            weight,
            release: ease(seconds - 2.25),
            comes,
        }
    }

    pub(super) fn over(self, angle: f32, breath: [f32; 3]) -> [f32; 3] {
        if self.release == 1.0 {
            return breath;
        }
        let t = self.seconds;
        let top = angle.cos();
        // The shortest distance to a point, wrapping smoothly across the crown.
        let spot = |at: f32, width: f32| {
            let arc = (angle - at + PI).rem_euclid(TAU) - PI;
            (-(arc / width).powi(2)).exp()
        };
        let beat = |at: f32, width: f32| (-((t - at) / width).powi(2)).exp();
        let mut pixel = [0.0; 3];
        let mut paint = |i: usize, rgb: [f32; 3], glow: f32| {
            let share = self.weight[i] * glow.clamp(0.0, 1.0);
            for (out, colour) in pixel.iter_mut().zip(rgb) {
                *out += share * colour;
            }
        };

        // A blue arch falls away behind a single tear.
        let fall = ease(t / 1.85);
        let arch = 0.14 + 0.72 * (top * 2.6 + 0.25).clamp(0.0, 1.0);
        paint(
            0,
            [0.025, 0.25, 1.0],
            arch * (1.0 - 0.83 * fall) + 0.59 * spot(1.45 + 1.66 * fall, 0.18),
        );
        // A small coral point recoils across the foot, trailed by a fainter one.
        // Keep green and blue in it, well clear of the slide's pure red.
        let swing = TAU * t * 1.04;
        let point = spot(PI + 1.97 * swing.sin(), 0.5);
        let tail = spot(PI + 1.6 * (swing - 0.7).sin(), 0.44);
        paint(1, [1.0, 0.21, 0.18], 0.04 + 0.95 * point + 0.25 * tail);
        // One intake from the sides opens wide, then gently lets go.
        let open = ease((t - 0.15) / 0.155);
        let sides = spot(FRAC_PI_2, 0.31) + spot(-FRAC_PI_2, 0.31);
        paint(
            2,
            [0.93, 0.97, 1.0],
            0.03 + 0.26 * sides * (1.0 - open) + open * (0.97 - 0.59 * ease((t - 1.5) / 1.2)),
        );
        // Unequal violet arcs rock from side to side.
        let lean = (TAU * 0.76 * t).sin();
        let swap = ease(0.5 + lean);
        paint(
            3,
            [0.60, 0.21, 1.0],
            0.03 + swap * spot(1.24 + lean * 0.54, 0.97)
                + (1.0 - swap) * spot(-1.56 + lean * 0.56, 0.83),
        );
        // Two pink cheeks blush together and tuck in.
        let blush = beat(0.63, 0.42) + 0.60 * beat(1.75, 0.42);
        let cheek = 1.79 + 0.43 * ease(t / 1.55);
        paint(
            4,
            [1.0, 0.10, 0.57],
            0.05 + blush * 0.10 + (0.30 + 0.60 * blush) * (spot(cheek, 0.55) + spot(-cheek, 0.55)),
        );
        // A warm lid closes from the top.
        let lid = (6.0 * (1.10 - 1.95 * fall - top)).clamp(0.0, 1.0);
        paint(5, [1.0, 0.41, 0.20], (0.53 - 0.41 * fall) * lid + 0.025);
        // A golden smile lifts twice, then settles.
        let lift = beat(0.43, 0.27) + 0.83 * beat(1.16, 0.23) + 0.5 * beat(2.05, 0.28);
        let smile = (5.0 * (0.10 + 0.52 * lift - top)).clamp(0.0, 1.0);
        paint(6, [1.0, 0.77, 0.025], (0.79 + 0.21 * lift) * smile + 0.06);
        // A single mint glance looks up, pauses, then looks back.
        let at = -1.22 + 2.34 * ease(t / 0.62) - 1.45 * ease((t - 0.97) / 0.64)
            + 0.75 * ease((t - 2.1) / 0.5);
        paint(7, [0.08, 1.0, 0.73], 0.06 + 0.94 * spot(at, 0.47));

        std::array::from_fn(|i| {
            let from = pixel[i] * self.gain;
            let kept = 1.0 - (1.0 - self.release) * self.comes;
            from + (breath[i] - from) * kept
        })
    }
}
