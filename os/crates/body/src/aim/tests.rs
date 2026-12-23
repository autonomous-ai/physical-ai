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
    assert!(within_stops(at), "{what}: past a stop {:?}", aim.counts);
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

/// The camera looks across the head's roll axis: at the stand pose it looks
/// 27° down, at a sitting person's chest; the roll alone pans the view with
/// its height held, as the device test saw (`vision-tracking.md`); fewer
/// counts of head pitch look up, as `look_up` does; and V1's `desk` preset
/// points it at the desk.
#[test]
fn the_camera_looks_across_the_heads_roll_and_pitch() {
    let (across, up) = way(camera(STAND).0);
    assert!((-32.0..=-22.0).contains(&up), "{up}");
    assert!(across.abs() <= 3.0, "{across}");
    let rolled = |by: f32| {
        let mut at = STAND;
        at[3] += by;
        way(camera(at).0)
    };
    let ((left, left_up), (right, right_up)) = (rolled(-300.0), rolled(300.0));
    assert!(
        left >= across + 20.0 && right <= across - 20.0,
        "{left} {right}"
    );
    assert!((left_up - up).abs() <= 4.0 && (right_up - up).abs() <= 4.0);
    let mut raised = STAND;
    raised[4] -= 100.0;
    assert!(way(camera(raised).0).1 > up + 5.0);
    let desk = SHAPES.iter().find(|(name, _)| *name == "desk").unwrap().1;
    assert!(way(camera(desk.map(f32::from)).0).1 <= -80.0);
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
        let (yaw, said) = turned(ahead, target);
        let mut at = STAND;
        at[0] = yaw as f32;
        let (chain, _) = camera(at);
        assert!(apart(said, chain) < 0.01, "{heading}: {said:?} {chain:?}");
        assert_eq!(yaw < MIDDLE, heading > way(ahead).0, "{heading}");
    }
}

/// Brain Loop's cases (#12464 c7981371412), on V1's stops as Mood corrected
/// them (c7981443745): down at the desk, level ahead, either side, far left
/// and far right, behind at 28° up, and up to 60° from standing. Each is
/// reached within half a degree, inside the stops and the tipping limits.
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
        (180.0, 28.0),
        (45.0, -45.0),
        (0.0, 45.0),
        (0.0, 60.0),
    ] {
        let aim = aim(looking(across, up));
        let what = format!("{across}/{up}");
        assert!(aim.off_deg <= 0.5, "{what}: {aim:?}");
        fit_for_the_lamp(&aim, &what);
    }
}

/// A page on the desk is read from close: straight down from about 16 cm
/// over the desk, where the picture is about 25 by 19 cm (Brain Loop's
/// case), not from the stand's 30 cm.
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
    fit_for_the_lamp(&close, "close");
}

/// The ceiling straight up is past V1's anti-tip rule: the nearest look is
/// still high enough that the top of the 62.5° picture reaches straight up.
#[test]
fn the_ceiling_is_past_v1s_lean_and_the_nearest_look_still_sees_it() {
    let aim = aim(looking(0.0, 88.0));
    assert!(aim.off_deg > 10.0, "{aim:?}");
    assert!(aim.up_deg >= 58.0, "{aim:?}");
    assert!(aim.up_deg + 62.5 / 2.0 >= 88.0, "{aim:?}");
    fit_for_the_lamp(&aim, "ceiling");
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
        assert!(allowed(*counts), "{counts:?}");
    }
}
