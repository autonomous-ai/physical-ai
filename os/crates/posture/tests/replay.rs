//! pai-posture's detector replayed on recorded joints: each fixture is the
//! real pai-body's `body/limits` and `body/joint_states`, as it said them
//! driving the virtual lamp's simulated servos (pai-sim run, lamp-fc4b's counts): told
//! `listening` on its mood socket it stood up, shifted at rest, and folded when
//! stopped (SIGTERM). Turned from a `pai-bus record` into one readable line a
//! message, `{"at_us", "topic", "value"}`, the time from the first message;
//! only the body's first run, as its stamps start again with its process.
//!
//! The replay feeds each message at its own time and asks for the posture
//! every 10 ms, as the program's loop does, so what is said, and when, is
//! what the program would say.
use pai_msgs::{BodyLimits, JointState};
use pai_posture::{BodyPosture, DRIFT, HEARTBEAT_US, LEAST_GAP_US, Posture, Stand};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Line {
    at_us: u64,
    topic: String,
    value: serde_json::Value,
}

/// Every posture said, and when, from a fixture.
fn replay(name: &str) -> Vec<(u64, BodyPosture)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<Line> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut posture = Posture::new();
    let mut said = Vec::new();
    let end = lines.last().unwrap().at_us;
    let mut next = 0;
    let mut now = 0;
    while now <= end {
        while next < lines.len() && lines[next].at_us <= now {
            let line = &lines[next];
            match line.topic.as_str() {
                "body/limits" => posture
                    .limits(&serde_json::from_value::<BodyLimits>(line.value.clone()).unwrap()),
                "body/joint_states" => posture.joints(
                    &serde_json::from_value::<JointState>(line.value.clone()).unwrap(),
                    line.at_us,
                ),
                other => panic!("{name}: a topic not the body's: {other}"),
            }
            next += 1;
        }
        if let Some(posture) = posture.take(now) {
            assert_eq!(posture.check(), Ok(()), "{posture:?}");
            said.push((now, posture));
        }
        now += 10_000;
    }
    said
}

/// The stands said, each once in the order they came.
fn stands(said: &[(u64, BodyPosture)]) -> Vec<Stand> {
    let mut stands: Vec<Stand> = Vec::new();
    for (_, posture) in said {
        if stands.last() != Some(&posture.stand) {
            stands.push(posture.stand);
        }
    }
    stands
}

/// Said at least each second, at most each [`LEAST_GAP_US`] but for a
/// change of stand.
fn cadence(said: &[(u64, BodyPosture)]) {
    for pair in said.windows(2) {
        let ((was_at, was), (at, now)) = (pair[0], pair[1]);
        let gap = at - was_at;
        assert!(
            gap <= HEARTBEAT_US + 10_000,
            "silent {gap} us after {was:?}"
        );
        assert!(
            gap >= LEAST_GAP_US || was.stand != now.stand,
            "said again after {gap} us: {was:?} then {now:?}"
        );
    }
}

#[test]
fn the_virtual_lamp_folded_stands_up_and_folds_again() {
    let said = replay("fc4b-stand-fold.jsonl");
    assert_eq!(
        stands(&said),
        [
            Stand::Folded,
            Stand::Rising,
            Stand::Standing,
            Stand::Folding,
            Stand::Folded
        ]
    );
    cadence(&said);
    let first = said.first().unwrap().1;
    let last = said.last().unwrap().1;
    assert_eq!((first.share, first.moving), (0, false), "{first:?}");
    assert!(last.share <= 2 && !last.moving, "{last:?}");
    // Up: settled at the stand pose. Standing goes on through the first
    // points of the fold, until it has dropped more than the drift.
    let up: Vec<BodyPosture> = said
        .iter()
        .map(|(_, posture)| *posture)
        .filter(|posture| posture.stand == Stand::Standing)
        .collect();
    assert!(
        up.iter()
            .all(|posture| posture.share >= 100 - DRIFT - 1
                && (posture.moving || posture.share >= 95)),
        "{up:?}"
    );
    // The body's idle shift while up turned the head and left it standing.
    let pitches: Vec<f64> = up.iter().map(|posture| posture.aim.pitch_rad).collect();
    let (least, most) = pitches
        .iter()
        .fold((f64::MAX, f64::MIN), |(least, most), pitch| {
            (least.min(*pitch), most.max(*pitch))
        });
    assert!(most - least > 0.05, "{pitches:?}");
    // On the way it moves, and the share goes its way.
    let way = |stand: Stand| -> Vec<BodyPosture> {
        said.iter()
            .map(|(_, posture)| *posture)
            .filter(|posture| posture.stand == stand)
            .collect()
    };
    let rising = way(Stand::Rising);
    let folding = way(Stand::Folding);
    assert!(rising.iter().any(|posture| posture.moving), "{rising:?}");
    assert!(folding.iter().any(|posture| posture.moving), "{folding:?}");
    assert!(rising.first().unwrap().share < rising.last().unwrap().share);
    assert!(folding.first().unwrap().share > folding.last().unwrap().share);
}
