//! A control for the video count. Every look has a perfect open hand in
//! reach. Test the actual pai-eyes judge, without the detector or any lamp.
//! See README.md for build and test commands.
#![allow(dead_code)]
#[path = "../../../crates/eyes/src/gestures.rs"]
mod gestures;
#[path = "../../../crates/eyes/src/hands.rs"]
mod hands;

use gestures::{Face, Gestures, HandSeen};
use hands::{Hand, HandCrop, Pose};

fn open_hand(palm: f32) -> HandSeen {
    let mut points = [(0., 0., 0.); 21];
    for finger in 0..4 {
        for joint in 0..4 {
            let x = (finger as f32 - 1.) / 5.;
            let y = -1. - joint as f32 / 3.;
            points[5 + finger * 4 + joint] = (x * palm, y * palm, 0.);
        }
    }
    let hand = Hand {
        points,
        presence: 1.,
        crop: HandCrop {
            centre: (0., 0.),
            side: 4. * palm,
            cos: 1.,
            sin: 0.,
            pivot: (0., 0.),
        },
    };
    let pose = hands::pose(&hand);
    assert_eq!(pose, Some(Pose::OpenPalm));
    HandSeen {
        x: 0.65,
        y: 0.4,
        palm: hand.palm() / 640.,
        pose,
        presence: 1.,
    }
}

// Start the open hand at each millisecond offset within a look. Remove it
// when the hold ends. A frame at the end belongs to the next pose.
fn count(hz: u64, duration_ms: u64, palm: f32, drift_px_per_s: f32, miss: Option<u64>) -> u64 {
    let face = Face {
        x: 0.45,
        y: 0.4,
        width: 0.1,
        height: 0.14,
    };
    let hand = open_hand(palm);
    let interval = 1000 / hz;
    (0..interval)
        .filter(|offset| {
            let mut g = Gestures::default();
            let mut t = *offset;
            while t < duration_ms {
                let x = hand.x + drift_px_per_s * t as f32 / 1000. / 640.;
                let seen = HandSeen { x, ..hand };
                let hands = if miss == Some(t / interval) {
                    &[][..]
                } else {
                    std::slice::from_ref(&seen)
                };
                if !g.look(t * 1000, hands, Some(face), 640. / 480.).is_empty() {
                    return true;
                }
                t += interval;
            }
            false
        })
        .count() as u64
}

fn main() {
    time_from_first_to_sixth_look();
    movement_is_relative_to_palm_length();
    for (duration, drift) in [(1000, 0.), (1500, 0.), (1500, 16.)] {
        for hz in [4, 8] {
            for palm in [12., 48.] {
                let said = count(hz, duration, palm, drift, None);
                println!(
                    "{duration} ms, {hz} Hz, {palm} px palm, {drift} px/s drift: {said}/{} phases",
                    1000 / hz
                );
            }
        }
    }
}

fn time_from_first_to_sixth_look() {
    for palm in [12., 48.] {
        assert_eq!(count(4, 1000, palm, 0., None), 0);
        assert_eq!(count(8, 1000, palm, 0., None), 125);
        assert_eq!(count(4, 1500, palm, 0., None), 250);
        for miss in 0..6 {
            assert_eq!(count(4, 1500, palm, 0., Some(miss)), 0);
        }
    }
}

fn movement_is_relative_to_palm_length() {
    assert_eq!(count(4, 1500, 12., 16., None), 0);
    assert_eq!(count(4, 1500, 48., 16., None), 250);
    for palm in [12., 48.] {
        assert_eq!(count(4, 1500, palm, 0.8 * palm, None), 250);
        assert_eq!(count(4, 1500, palm, 1.2 * palm, None), 0);
        assert_eq!(count(8, 1500, palm, 16., None), 125);
    }
}
