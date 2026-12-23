use super::*;

const STAND: [f32; JOINT_COUNT] = [2048.0, 2657.0, 2602.0, 2048.0, 1772.0];

fn looking(across_deg: f64, up_deg: f64) -> Look {
    Look {
        across_deg,
        up_deg,
        close: false,
    }
}

fn counts(aim: &Aim) -> [f32; JOINT_COUNT] {
    aim.counts.map(f32::from)
}

/// Inside V1's stops, leaning back no farther than a look may, and no
/// farther off the base's axis than any move may.
fn fit_for_the_lamp(aim: &Aim, what: &str) {
    let at = counts(aim);
    assert!(
        within_stops(at, full_span()),
        "{what}: past a stop {:?}",
        aim.counts
    );
    assert!(
        cog::lean_back_mm(at) <= cog::LOOK_MM,
        "{what}: leans back {:.1} mm {:?}",
        cog::lean_back_mm(at),
        aim.counts
    );
    assert!(
        cog::off_axis_mm(at) <= cog::CLIP_MM,
        "{what}: {:.1} mm off the axis {:?}",
        cog::off_axis_mm(at),
        aim.counts
    );
}

/// The camera looks along the head's +x: at the stand pose it looks 15° up,
/// so a sitting person's face is in the picture; the roll alone pans the
/// view with its height held, as the device test saw (`vision-tracking.md`);
/// fewer counts of head pitch look up, as `look_up` does; and V1's `desk`
/// preset points it down at the desk.
#[test]
fn the_camera_looks_along_the_heads_x() {
    let (across, up) = way(camera(STAND).0);
    assert!((10.0..=20.0).contains(&up), "{up}");
    assert!(across.abs() <= 3.0, "{across}");
    let rolled = |by: f32| {
        let mut at = STAND;
        at[3] += by;
        way(camera(at).0)
    };
    let ((left, left_up), (right, right_up)) = (rolled(-300.0), rolled(300.0));
    assert!(
        left >= across + 15.0 && right <= across - 15.0,
        "{left} {right}"
    );
    assert!((left_up - up).abs() <= 4.0 && (right_up - up).abs() <= 4.0);
    let mut raised = STAND;
    raised[4] -= 100.0;
    assert!(way(camera(raised).0).1 > up + 5.0);
    let desk = SHAPES.iter().find(|(name, _)| *name == "desk").unwrap().1;
    assert!(way(camera(desk.map(f32::from)).0).1 <= -35.0);
}

/// The base's turn turns the whole view about the vertical, as the chain
/// itself says, and fewer counts turn it left.
#[test]
fn the_base_turns_the_whole_view_as_the_chain_says() {
    let (ahead, _) = camera(STAND);
    for heading in [-120.0f64, -30.0, 45.0, 100.0] {
        let target = unit(Look {
            across_deg: heading,
            up_deg: 0.0,
            close: false,
        });
        let (yaw, said) = turned(ahead, target, full_span());
        let mut at = STAND;
        at[0] = yaw as f32;
        let (chain, _) = camera(at);
        assert!(apart(said, chain) < 0.01, "{heading}: {said:?} {chain:?}");
        assert_eq!(yaw < MIDDLE, heading > way(ahead).0, "{heading}");
    }
}

/// Brain Loop's cases (#12464 c7981371412), on V1's stops as Mood corrected
/// them (c7981443745): down at the desk, level ahead, either side, far left
/// and far right, and straight up at the ceiling. Each is reached within
/// half a degree, inside the stops and the tipping limits.
#[test]
fn brain_loops_cases_are_reached_inside_v1s_stops_and_lean() {
    for (across, up) in [
        (0.0, -88.0),
        (0.0, -30.0),
        (0.0, 0.0),
        (90.0, 0.0),
        (-90.0, 0.0),
        (150.0, 0.0),
        (-143.0, 0.0),
        (45.0, -45.0),
        (0.0, 30.0),
        (0.0, 60.0),
        (0.0, 88.0),
    ] {
        let aim = aim(looking(across, up));
        let what = format!("{across}/{up}");
        assert!(aim.off_deg <= 0.5, "{what}: {aim:?}");
        fit_for_the_lamp(&aim, &what);
    }
}

/// A page on the desk is read from close: straight down from about 16 cm
/// over the desk (Brain Loop's case), with the base kept near square, not
/// from the 23 cm a plain look down takes.
#[test]
fn a_page_on_the_desk_is_read_from_close() {
    let far = aim(looking(0.0, -88.0));
    let close = aim(Look {
        close: true,
        ..looking(0.0, -88.0)
    });
    assert!(close.off_deg <= 1.0, "{close:?}");
    assert!(close.camera_mm[2] <= 200.0, "{close:?}");
    assert!(
        close.camera_mm[2] + 50.0 <= far.camera_mm[2],
        "{close:?} {far:?}"
    );
    assert!(
        (f64::from(close.counts[0]) - MIDDLE).abs() <= 300.0,
        "{close:?}"
    );
    fit_for_the_lamp(&close, "close");
}

/// Behind at 28° up is reached within 2.5°: the base stops at V1's
/// calibrated span (107°), short of the ±105% Brain Loop's case turned it
/// to, and the head's roll and pitch give the rest.
#[test]
fn behind_is_reached_within_the_bases_stop() {
    let aim = aim(looking(180.0, 28.0));
    assert!(aim.off_deg <= 2.5, "{aim:?}");
    fit_for_the_lamp(&aim, "behind");
}

/// A look ahead keeps the base and the head square, as V1's presets stand:
/// no turn of the base undone by the head's roll.
#[test]
fn a_look_ahead_keeps_the_base_and_the_head_square() {
    let aim = aim(looking(0.0, 0.0));
    let [yaw, _, _, roll, _] = aim.counts.map(f64::from);
    assert!((yaw - MIDDLE).abs() <= 30.0, "{aim:?}");
    assert!((roll - MIDDLE).abs() <= 60.0, "{aim:?}");
}

/// Left is fewer counts of the base, as `look_left` turns it.
#[test]
fn left_is_fewer_counts_of_the_base() {
    assert!(aim(looking(45.0, 0.0)).counts[0] < 2048 - 300);
    assert!(aim(looking(-45.0, 0.0)).counts[0] > 2048 + 300);
}

/// Pure: the same look gives the same counts.
#[test]
fn the_same_look_gives_the_same_joints() {
    for look in [looking(30.0, -20.0), looking(-120.0, 10.0)] {
        assert_eq!(aim(look), aim(look));
    }
}

/// Every posture the search starts from is inside the stops and the tipping
/// limits, and there are enough to start from.
#[test]
fn the_grid_is_inside_the_stops_and_the_lean() {
    assert!(GRID.len() > 1_000, "{}", GRID.len());
    for (counts, _) in GRID.iter() {
        assert!(allowed(*counts, full_span()), "{counts:?}");
    }
}

/// The base held to the body's own reach either side of home (#12607's 480
/// counts, 42°): a look inside it is the same as with the whole stops; one
/// past it turns the base to the reach's end and the arm and the head do
/// the rest, within half a degree out to 90° to the left; straight up and
/// down at the desk need no turn. The base never goes past the span.
#[test]
fn held_to_the_bodys_reach_the_base_stays_in_it_and_the_arm_does_the_rest() {
    let base = [2_048 - 480, 2_048 + 480];
    for (across, up) in [(0.0, 0.0), (0.0, -88.0), (30.0, 0.0), (0.0, 60.0)] {
        let held = aim_within(looking(across, up), base);
        assert_eq!(
            held.counts,
            aim(looking(across, up)).counts,
            "{across} {up}"
        );
    }
    for (across, up, most) in [
        (60.0, 0.0, 0.5),
        (90.0, 0.0, 1.0),
        (45.0, -45.0, 0.5),
        (0.0, 88.0, 0.5),
        (150.0, 0.0, 0.5),
    ] {
        let held = aim_within(looking(across, up), base);
        assert!(held.off_deg <= most, "{across} {up}: {held:?}");
        assert!(
            (base[0]..=base[1]).contains(&held.counts[0]),
            "{across} {up}: the base past its span {held:?}"
        );
        fit_for_the_lamp(&held, "held");
    }
    let left = aim_within(looking(90.0, 0.0), base);
    assert_eq!(left.counts[0], base[0], "{left:?}");
}

/// A span wider than the stops is cut to them, and one wholly past a stop
/// keeps the base at that stop.
#[test]
fn a_span_past_the_stops_is_cut_to_them() {
    let look = looking(150.0, 0.0);
    assert_eq!(aim_within(look, [0, 4_095]).counts, aim(look).counts);
    let past = aim_within(look, [3_500, 3_900]);
    assert_eq!(past.counts[0], STOPS[0][1], "{past:?}");
}
