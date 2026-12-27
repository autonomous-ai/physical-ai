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
        since_us: 3,
        asked: Some(AskedStand {
            share: 30,
            at_unix_ms: 1_797_763_919_208,
        }),
        by_hand: true,
        waits_for_hand: false,
    };
    let json = serde_json::to_value(posture).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"stand": "rising", "share": 42,
            "aim": {"yaw_rad": 0.25, "pitch_rad": -0.5}, "moving": true, "at_us": 7,
            "since_us": 3, "asked": {"share": 30, "at_unix_ms": 1_797_763_919_208u64},
            "by_hand": true})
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

/// A rise and a settle: settled at `share` from `from_us`, by readings 40 ms
/// apart, until `to_us`.
fn hold(posture: &mut Posture, share: f64, from_us: u64, to_us: u64) {
    let mut at = from_us;
    while at <= to_us {
        posture.joints(&joints(share, 0.0, 0.0), at);
        at += 40_000;
    }
}

#[test]
fn the_posture_says_since_when_its_stand_is_what_it_is() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    // Folded from the first reading: nothing earlier is known.
    hold(&mut posture, 0.0, 1_000_000, 2_000_000);
    let folded = posture.take(2_000_000).unwrap();
    assert_eq!((folded.stand, folded.since_us), (Stand::Folded, 1_000_000));
    // It rises over a second and settles at 30%.
    let mut at = 2_040_000;
    for step in 1..=25 {
        let share = 0.3 * f64::from(step) / 25.0;
        posture.joints(&joints(share, 0.0, 30.0), at);
        at += 40_000;
    }
    let rising = posture.take(at).unwrap();
    assert_eq!(rising.stand, Stand::Rising);
    let rose_at = rising.since_us;
    assert!((2_040_000..at).contains(&rose_at), "{rising:?}");
    hold(&mut posture, 0.3, at, at + 2_000_000);
    let standing = posture.take(at + 2_000_000).unwrap();
    assert_eq!((standing.stand, standing.share), (Stand::Standing, 30));
    let stood_at = standing.since_us;
    assert!(
        stood_at > rose_at && stood_at <= at + SETTLE_US + 40_000,
        "{standing:?}"
    );
    // A small shift while standing keeps when it began to stand.
    hold(&mut posture, 0.33, at + 2_040_000, at + 4_000_000);
    let shifted = posture.take(at + 4_000_000).unwrap();
    assert_eq!(
        (shifted.stand, shifted.since_us),
        (Stand::Standing, stood_at)
    );
    assert_eq!(shifted.check(), Ok(()));
}

/// In two hours of the test lamp's recordings (25 Dec) the time was set anew 219 times by dances
/// and new heights, with the lamp up for 28 minutes.
#[test]
fn a_lamp_stands_since_it_stood_up_whatever_its_arm_does_until_it_folds() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    // The arm goes from one share to another in a second, and settles there.
    let mut at = 1_000_000;
    let mut go = |posture: &mut Posture, from: f64, to: f64| {
        let mut seen = Vec::new();
        for step in 1..=25 {
            let share = from + (to - from) * f64::from(step) / 25.0;
            posture.joints(&joints(share, 0.0, 100.0 * (to - from)), at);
            seen.push(posture.take(at));
            at += 40_000;
        }
        hold(posture, to, at, at + 1_000_000);
        at += 1_040_000;
        let ways: Vec<Stand> = seen.into_iter().flatten().map(|said| said.stand).collect();
        (ways, posture.take(at).unwrap())
    };
    hold(&mut posture, 0.0, 100_000, 900_000);
    let (_, up) = go(&mut posture, 0.0, 0.9);
    assert_eq!(up.stand, Stand::Standing);
    // A dance's swing down and up again, then a lower height.
    for (from, to, way) in [
        (0.9, 0.5, Stand::Folding),
        (0.5, 0.9, Stand::Rising),
        (0.9, 0.3, Stand::Folding),
    ] {
        let (ways, after) = go(&mut posture, from, to);
        assert!(ways.contains(&way), "{ways:?}");
        assert_eq!(
            (after.stand, after.since_us),
            (Stand::Standing, up.since_us)
        );
    }
    // Folded, and up again: from then on.
    let (_, folded) = go(&mut posture, 0.3, 0.0);
    assert_eq!(folded.stand, Stand::Folded);
    assert!(folded.since_us > up.since_us);
    let (_, again) = go(&mut posture, 0.0, 0.9);
    assert_eq!(again.stand, Stand::Standing);
    assert!(again.since_us > folded.since_us);
}

/// The main lamp on 23 Dec: `body/stand_asked {"share":30}` kept since 20 Dec
/// 17:51:59, and every pai-body since stood it at 30%. The posture says it.
#[test]
fn the_posture_says_the_stand_a_person_asked_and_when() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    let asked_at = 1_797_763_919_208;
    posture.asked(Some((StandAsked::theirs(30), asked_at)));
    hold(&mut posture, 0.3, 1_000_000, 2_000_000);
    let said = posture.take(2_000_000).unwrap();
    assert_eq!(
        (said.stand, said.share, said.asked),
        (
            Stand::Standing,
            30,
            Some(AskedStand {
                share: 30,
                at_unix_ms: asked_at
            })
        )
    );
    // A new ask is said within the least gap, not a second later.
    posture.asked(Some((StandAsked::theirs(60), asked_at + 60_000)));
    posture.joints(&joints(0.3, 0.0, 0.0), 2_040_000);
    assert_eq!(posture.take(2_040_000), None);
    let again = posture.take(2_000_000 + LEAST_GAP_US).unwrap();
    assert_eq!(again.asked.map(|asked| asked.share), Some(60));
    // An agent has it lower still: the person's is as it was, and so is its time. A lower stand
    // nobody asked for is no person's.
    let own = |share, person| StandAsked {
        share,
        person: Some(person),
    };
    posture.asked(Some((own(20, 60), asked_at + 90_000)));
    let theirs = AskedStand {
        share: 60,
        at_unix_ms: asked_at + 60_000,
    };
    assert_eq!(posture.asked, Some(theirs));
    posture.asked(Some((own(20, 100), asked_at + 95_000)));
    assert_eq!(posture.asked, None);
    // None kept, one the body would not take, or the stand as made: no ask.
    let mut at = 3_000_000;
    for kept in [
        None,
        Some((StandAsked::theirs(0), asked_at)),
        Some((StandAsked::theirs(101), asked_at)),
        Some((StandAsked::theirs(100), asked_at)),
    ] {
        posture.asked(kept);
        posture.joints(&joints(0.3, 0.0, 0.0), at);
        assert_eq!(posture.take(at).unwrap().asked, None, "{kept:?}");
        at += HEARTBEAT_US;
    }
}

/// The joints with the head's pitch at `pitch` counts from home, turning at
/// `speed` radians a second, the arm settled at 30%.
fn head_at(pitch: f64, speed: f64) -> JointState {
    let mut state = joints(0.3, 0.0, 0.0);
    state.position[4] = (1_817.0 + pitch - MIDDLE) * TAU / 4096.0;
    state.velocity[4] = speed;
    state
}

/// A hand pushes the head down and lets go: the posture says a hand left it
/// there, until the body turns it again by itself. A turn with no hand, or
/// with a push heard over a second ago, is the body's own.
#[test]
fn the_posture_says_a_hand_left_it_where_it_is_until_the_body_moves() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    hold(&mut posture, 0.3, 1_000_000, 2_000_000);
    assert!(!posture.take(2_000_000).unwrap().by_hand);
    // Pushed: the head turns under the hand.
    posture.hand(true, 2_040_000);
    posture.joints(&head_at(-40.0, -0.5), 2_040_000);
    posture.joints(&head_at(-80.0, -0.5), 2_080_000);
    assert!(posture.take(2_000_000 + LEAST_GAP_US).unwrap().by_hand);
    // Let go, it stays where the hand left it: still a hand's.
    posture.hand(false, 2_120_000);
    hold_head(&mut posture, -80.0, 2_120_000, 3_000_000);
    assert!(posture.take(3_000_000).unwrap().by_hand);
    // The body turns the head back by itself: no longer where a hand left it.
    posture.joints(&head_at(-40.0, 0.5), 3_040_000);
    assert!(!posture.take(3_000_000 + LEAST_GAP_US).unwrap().by_hand);
    // A push heard more than a second before a turn is no hand on that turn.
    posture.hand(true, 3_080_000);
    posture.joints(&head_at(-60.0, -0.5), 3_080_000 + HAND_FRESH_US + 40_000);
    assert!(
        !posture
            .take(3_080_000 + HAND_FRESH_US + 40_000)
            .unwrap()
            .by_hand
    );
}

fn hold_head(posture: &mut Posture, pitch: f64, from_us: u64, to_us: u64) {
    let mut at = from_us;
    while at <= to_us {
        posture.joints(&head_at(pitch, 0.0), at);
        at += 40_000;
    }
}

/// lamp-dbda, 26 Dec (#12964): its shoulder folded and its elbow thrown back past its stand, it was told
/// as "standing, 51" while it lay on the table and waited for a hand. It says so, and doesn't stand;
/// once the body has got up, or is gone, the joints alone tell again.
#[test]
fn a_lamp_that_waits_for_a_hand_does_not_stand() {
    const S: u64 = 1_000_000;
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    let mut thrown = joints(0.0, 0.0, 0.0);
    thrown.position[2] = (3_758.0 - MIDDLE) * TAU / 4096.0;
    posture.wanted(true, S);
    posture.joints(&thrown, S);
    let said = posture.take(S).unwrap();
    assert!(said.waits_for_hand);
    assert_eq!((said.stand, said.share), (Stand::Folded, 0));
    assert_eq!(said.check(), Ok(()));
    posture.wanted(false, 2 * S);
    posture.joints(&joints(0.0, 0.0, 0.0), 2 * S);
    assert!(!posture.take(2 * S).unwrap().waits_for_hand);
    // A body that is gone wants nothing.
    let later = 3 * S + HAND_FRESH_US + 1;
    posture.wanted(true, 3 * S);
    posture.joints(&joints(0.0, 0.0, 0.0), later);
    assert!(!posture.take(later).unwrap().waits_for_hand);
}

#[test]
fn a_tall_move_and_its_return_leave_the_lamp_standing() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    posture.stand_motion(Some(StandMotion::Still), 1);
    for (at, share, rate) in [(1, 0.75, 0.0), (80_001, 0.93, 50.0), (160_001, 0.75, -50.0)] {
        posture.joints(&joints(share, 0.0, rate), at);
        let reading = posture.now.unwrap();
        assert_eq!(reading.stand, Stand::Standing);
        assert_eq!(reading.since_us, 1);
        assert_eq!(reading.share, (share * 100.0) as u8);
        assert_eq!(reading.moving, rate != 0.0);
    }
}

#[test]
fn stand_controller_changes_are_distinct_from_gesture_motion() {
    let mut posture = Posture::new();
    posture.limits(&limits(true));
    for (at, motion, share, want) in [
        (1, StandMotion::Still, 0.0, Stand::Folded),
        (2, StandMotion::Rising, 0.3, Stand::Rising),
        (3, StandMotion::Still, 0.7, Stand::Standing),
        (4, StandMotion::Folding, 0.6, Stand::Folding),
        (5, StandMotion::Folding, 0.0, Stand::Folded),
    ] {
        posture.stand_motion(Some(motion), at);
        posture.joints(&joints(share, 0.0, 0.0), at);
        assert_eq!(posture.now.unwrap().stand, want);
    }
}

#[test]
fn a_hand_a_lost_body_and_an_older_body_leave_posture_to_the_joints() {
    for source in ["hand", "lost", "old"] {
        let mut p = Posture::new();
        p.limits(&limits(true));
        p.stand_motion(Some(StandMotion::Still), 1);
        p.joints(&joints(0.9, 0.0, 0.0), 1);
        let at = if source == "lost" {
            BodyNow::LASTS.as_micros() as u64 + 2
        } else {
            80_001
        };
        if source == "hand" {
            p.hand(true, at);
        }
        if source == "old" {
            p.stand_motion(None, at);
        }
        p.joints(&joints(0.5, 0.0, -50.0), at);
        assert_eq!(p.now.unwrap().stand, Stand::Folding, "{source}");
    }
}
