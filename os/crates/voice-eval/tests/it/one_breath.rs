//! The lamp breathes as one (#1670, `docs/creature.md` "one creature"): the
//! ring's resting breath (`pai-voice`) and the head's (`pai-expression`'s
//! idle layer) are two processes, held to one breath here, in a crate that
//! links both: the plain 5.2 s on the boot clock.
use pai_expression::{Breath, RING_BREATH_US};
use pai_msgs::{BodyOffsets, MOOD_BREATH_US};
use pai_voice::ring_face::resting_breath;

/// The head's breath at its plain period, the ring's.
fn head() -> Breath {
    Breath {
        period_us: RING_BREATH_US,
        inhale: BodyOffsets::ZERO,
    }
}

#[test]
fn the_ring_and_the_head_take_the_same_breath() {
    assert_eq!(RING_BREATH_US, MOOD_BREATH_US);
    let head = head();
    // Over an hour's span, across the hour's turn, a moment every 37 ms.
    for step in 0..120_000u64 {
        let now_us = 3_590_000_000 + step * 37_000;
        // The boot clock, both.
        let (ring, body) = (resting_breath(None, now_us), head.share_at(now_us));
        assert!(
            (f64::from(ring) - body).abs() < 1e-3,
            "{now_us}: {ring} {body}"
        );
    }
}
