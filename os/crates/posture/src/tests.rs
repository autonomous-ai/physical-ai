use super::*;
use pai_msgs::JointLimits;

/// lamp-fc4b's limits as pai-body says them (the counts pai-sim's servos
/// use): shoulder 2048 folded, 2621 up; elbow 1946 folded, 2558 up.
fn limits(poses: bool) -> BodyLimits {
    let joint = |name: &str, home: Option<u16>, folded: u16, stand: u16| JointLimits {
        name: name.to_owned(),
        min: 0,
        max: 4_095,
        home,
        folded: poses.then_some(folded),
        stand: poses.then_some(stand),
    };
    BodyLimits {
        joints: vec![
            joint("base_yaw", Some(2_028), 0, 0),
            joint("shoulder", None, 2_048, 2_621),
            joint("elbow", None, 1_946, 2_558),
            joint("head_roll", Some(2_085), 0, 0),
            joint("head_pitch", Some(1_817), 0, 0),
        ],
        speed: 1_000.0,
        acceleration: 1_000.0,
        force: None,
        heat_stop: 69,
        stands: poses,
        app_reach: false,
    }
}

/// The joints at `share` of the arm's way, with the head and base at home
/// turned by `yaw` counts, and the arm turning at `rate` points a second.
fn joints(share: f64, yaw: f64, rate: f64) -> JointState {
    let at = |folded: f64, stand: f64| (folded + (stand - folded) * share - MIDDLE) * TAU / 4096.0;
    let speed = |folded: f64, stand: f64| (stand - folded) * rate / 100.0 * TAU / 4096.0;
    JointState {
        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
            .map(str::to_owned)
            .to_vec(),
        position: vec![
            (2_028.0 + yaw - MIDDLE) * TAU / 4096.0,
            at(2_048.0, 2_621.0),
            at(1_946.0, 2_558.0),
            (2_085.0 - MIDDLE) * TAU / 4096.0,
            (1_817.0 - MIDDLE) * TAU / 4096.0,
        ],
        velocity: vec![
            0.0,
            speed(2_048.0, 2_621.0),
            speed(1_946.0, 2_558.0),
            0.0,
            0.0,
        ],
        effort: Vec::new(),
        commanded: Vec::new(),
    }
}

#[test]
fn nothing_is_said_without_limits_poses_or_a_fresh_reading() {
    let mut posture = Posture::new();
    assert_eq!(posture.silent(0), Some(Silent::NoLimits));
    posture.joints(&joints(0.0, 0.0, 0.0), 1_000);
    assert_eq!(posture.take(1_000), None);
    posture.limits(&limits(false));
    assert_eq!(posture.silent(1_000), Some(Silent::NoPoses));
    assert_eq!(posture.take(1_000), None);
    posture.limits(&limits(true));
    // The reading taken before the limits is measured once they come.
    assert_eq!(posture.silent(1_000), None);
    let said = posture.take(1_000).unwrap();
    assert_eq!(
        (said.stand, said.share, said.moving),
        (Stand::Folded, 0, false)
    );
    // A body that stopped saying where it is: nothing more is said.
    assert_eq!(posture.silent(1_000 + STALE_US + 1), Some(Silent::Stale));
    assert_eq!(posture.take(1_000 + STALE_US + 1), None);
}

#[test]
fn the_share_is_the_arms_way_from_folded_to_the_stand_pose() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    posture.joints(&joints(0.6, 0.0, 0.0), 1_000);
    let said = posture.take(1_000).unwrap();
    assert_eq!(said.share, 60);
    // Still, partway up: a lamp may stand part of the way.
    assert_eq!(said.stand, Stand::Standing);
    // Past either pose is clamped to it.
    posture.joints(&joints(1.2, 0.0, 0.0), 2_000_000);
    assert_eq!(posture.take(2_000_000).unwrap().share, 100);
}

#[test]
fn the_aim_is_from_home_and_a_turning_joint_is_moving() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    // The base turned 256 counts: an eighth of a half turn.
    posture.joints(&joints(0.0, 256.0, 0.0), 1_000);
    let said = posture.take(1_000).unwrap();
    assert!((said.aim.yaw_rad - TAU / 16.0).abs() < 1e-9, "{said:?}");
    assert!(said.aim.pitch_rad.abs() < 1e-9);
    let mut turning = joints(0.0, 256.0, 0.0);
    turning.velocity[0] = 0.5;
    posture.joints(&turning, 50_000);
    assert!(posture.take(150_000).unwrap().moving);
    // Still again: moving until it has been still for a while.
    posture.joints(&joints(0.0, 256.0, 0.0), 100_000);
    assert!(posture.now.unwrap().moving);
    posture.joints(&joints(0.0, 256.0, 0.0), 50_000 + SETTLE_US);
    assert!(!posture.now.unwrap().moving);
}

#[test]
fn a_small_shift_while_standing_stays_standing_and_a_big_one_folds() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    let mut at = 0;
    let mut feed = |posture: &mut Posture, share: f64, rate: f64| {
        at += 40_000;
        posture.joints(&joints(share, 0.0, rate), at);
        posture.now.unwrap().stand
    };
    for _ in 0..20 {
        assert_eq!(feed(&mut posture, 1.0, 0.0), Stand::Standing);
    }
    // An idle shift down by 6 points, then back.
    assert_eq!(feed(&mut posture, 0.97, -40.0), Stand::Standing);
    assert_eq!(feed(&mut posture, 0.94, -40.0), Stand::Standing);
    assert_eq!(feed(&mut posture, 0.97, 40.0), Stand::Standing);
    // Going down past the drift is folding, and it is folded at the bottom.
    let mut share = 1.0;
    let mut seen = Vec::new();
    while share > 0.0 {
        share = (share - 0.02_f64).max(0.0);
        seen.push(feed(&mut posture, share, -50.0));
    }
    assert!(seen.contains(&Stand::Folding));
    assert_eq!(seen.last(), Some(&Stand::Folded));
}

#[test]
fn a_change_is_said_at_once_or_soon_and_nothing_new_each_second() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    posture.joints(&joints(0.0, 0.0, 0.0), 1_000);
    assert!(posture.take(1_000).is_some());
    posture.joints(&joints(0.0, 0.0, 0.0), 40_000);
    assert_eq!(posture.take(40_000), None);
    // Each second, said again.
    assert!(posture.take(1_000 + HEARTBEAT_US).is_some());
    // The aim moved, under the least gap: said once it has passed.
    posture.joints(&joints(0.0, 100.0, 0.0), 1_050_000);
    assert_eq!(posture.take(1_050_000), None);
    assert!(posture.take(1_000 + HEARTBEAT_US + LEAST_GAP_US).is_some());
}

#[test]
fn the_posture_is_written_as_the_contract_has_it() {
    let posture = BodyPosture {
        stand: Stand::Rising,
        share: 42,
        aim: Aim {
            yaw_rad: 0.25,
            pitch_rad: -0.5,
        },
        moving: true,
        at_us: 7,
    };
    let json = serde_json::to_value(posture).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"stand": "rising", "share": 42,
            "aim": {"yaw_rad": 0.25, "pitch_rad": -0.5}, "moving": true, "at_us": 7})
    );
    assert_eq!(posture.check(), Ok(()));
    assert!(
        BodyPosture {
            share: 101,
            ..posture
        }
        .check()
        .is_err()
    );
}
