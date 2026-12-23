//! `fall_asleep` (the PM's 14:07 on #12464, 23 Dec 2026): the lamp nodding
//! off as v1's `sleepy` does, and staying down.
//!
//! v1's recording sinks slowly and then springs back up in its last 0.7 s,
//! which is a lamp fighting sleep. This is its sink alone, as slow as the
//! body's own cut of it: at the lowest point the body lets the lamp go on
//! down into its fold (`crate::body`), the sink easing out on the way. A
//! lamp folded already stays folded: it isn't stood up to show it is tired.
//! `pai-expression` asks it as the one sleep rule says asleep.

use crate::clips::{Clip, SLEEPY};
use std::{sync::OnceLock, time::Duration};

pub const NAME: &str = "fall_asleep";
/// The sink eases out over this, as the lamp folds: quicker, the arm lifts on
/// the way (31 counts at 2.5 s); slower, it presses under its fold (51 at 6 s).
pub const EASE: Duration = Duration::from_millis(4_000);
/// What an ask of a folded lamp is told.
pub const FOLDED: &str = "dropped: folded, as when asleep";

/// The sink's last frame: where the elbow is lowest.
fn lowest() -> usize {
    (0..SLEEPY.frames.len())
        .min_by_key(|&frame| SLEEPY.frames[frame][4])
        .unwrap_or(0)
}

/// The move: the sink, and back along it, which is never reached.
pub fn clip() -> &'static Clip {
    static MADE: OnceLock<Clip> = OnceLock::new();
    MADE.get_or_init(|| {
        let sink = &SLEEPY.frames[..=lowest()];
        let frames: Vec<_> = sink.iter().chain(sink.iter().rev()).copied().collect();
        Clip {
            name: NAME,
            step_ms: SLEEPY.step_ms,
            frames: Box::leak(frames.into_boxed_slice()),
        }
    })
}

/// How long the sink takes with the clip played over `within` (the clip is
/// the sink and its mirror, so half of it).
pub fn sunk_after(within: Duration) -> Duration {
    within / 2
}
