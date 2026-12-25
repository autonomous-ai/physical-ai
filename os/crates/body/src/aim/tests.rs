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
        let (yaw, said) = turned(ahead, target, full_span()[0]);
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

/// A page on the desk is read from as close as the sweep lets the head come:
/// straight down from about 23 cm over the desk, with the base kept near
/// square, and no higher than a plain look down. Brain Loop's 16 cm (their
/// first case) has the head in the lamp or the desk: the CAD check on #12717
/// finds every close look of the old aim among its 32 collisions.
#[test]
fn a_page_on_the_desk_is_read_from_close() {
    let far = aim(looking(0.0, -88.0));
    let close = aim(Look {
        close: true,
        ..looking(0.0, -88.0)
    });
    assert!(close.off_deg <= 1.0, "{close:?}");
    assert!(close.camera_mm[2] <= 240.0, "{close:?}");
    assert!(
        close.camera_mm[2] <= far.camera_mm[2] + 1.0,
        "{close:?} {far:?}"
    );
    assert!(clear(close.counts.map(f64::from)), "{close:?}");
    assert!(
        (f64::from(close.counts[0]) - MIDDLE).abs() <= 300.0,
        "{close:?}"
    );
    fit_for_the_lamp(&close, "close");
}

/// Behind at 28° up is reached within 9.5°: the base stops at V1's
/// calibrated span (107°), short of the ±105% Brain Loop's case turned it
/// to, and the head's roll and pitch give what the sweep calls clear. The
/// 2.5° the arm came within before has the head in the lamp (#12717: the
/// looks 150° to 180° round were among the 32).
#[test]
fn behind_is_reached_within_the_bases_stop() {
    let aim = aim(looking(180.0, 28.0));
    assert!(aim.off_deg <= 9.5, "{aim:?}");
    assert!(clear(aim.counts.map(f64::from)), "{aim:?}");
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
    // A span the look doesn't need leaves the aim where it was, within a
    // degree or so of the base's turn where the base's pull toward square
    // stops short (the search starts from the grid turned into each span).
    for (across, up) in [(0.0, 0.0), (0.0, -88.0), (30.0, 0.0), (0.0, 60.0)] {
        let held = aim_within(looking(across, up), base);
        let free = aim(looking(across, up));
        for joint in 0..JOINT_COUNT {
            let most = if joint == 0 { 16 } else { 4 };
            assert!(
                held.counts[joint].abs_diff(free.counts[joint]) <= most,
                "{across} {up}: {held:?} {free:?}"
            );
        }
        assert!(held.off_deg <= 0.5, "{across} {up}: {held:?}");
    }
    for (across, up, most) in [
        (60.0, 0.0, 0.5),
        (90.0, 0.0, 1.0),
        (45.0, -45.0, 0.5),
        (0.0, 88.0, 0.5),
        // Held to 42° of the base's turn, the arm and the head would reach
        // back over the lamp, where the sweep has the head in the base: the
        // nearest clear posture looks 33° high.
        (150.0, 0.0, 35.0),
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

const STAND_COUNTS: [u16; JOINT_COUNT] = SHAPES[0].1;

/// The five whole-arm looks, played from the stand with every joint's
/// stops, keep a drawn move's bounds: they begin and end at nothing, last
/// 1.5 to 10 s, ask no joint past its fastest and hand over once there.
#[test]
fn the_whole_arm_looks_are_moves_the_body_can_play() {
    for (name, look) in MOVES {
        let drawn = frames(look, STAND_COUNTS, STOPS);
        let file = crate::moves::Move {
            name: name.to_owned(),
            step_ms: drawn.step_ms,
            frames: drawn.frames.clone(),
            hand_over_at_ms: drawn.hand_over_at_ms,
        };
        assert_eq!(
            crate::moves::check_reach(&file, &crate::moves::Reach::ANY),
            Ok(()),
            "{name}"
        );
        assert!(drawn.frames.len() <= DrawnMove::MOST_FRAMES, "{name}");
    }
}

/// Each look eases in over at least a second, as a person turns to look,
/// holds where [`aim_inside`] puts it for [`HOLD_MS`], and only then turns
/// back: the hold's frames are the aim's counts less the pose.
#[test]
fn a_whole_arm_look_eases_in_holds_the_aim_and_eases_back() {
    for (name, look) in MOVES {
        let drawn = frames(look, STAND_COUNTS, STOPS);
        let step = u32::from(drawn.step_ms);
        // It hands over the moment it is there.
        let there = drawn.hand_over_at_ms.expect("a moment it is there") / step;
        let held = drawn.frames[there as usize];
        let aim = aim_inside(look, STOPS);
        let order = [4, 3, 0, 1, 2];
        let offset = order.map(|j| (i32::from(aim.counts[j]) - i32::from(STAND_COUNTS[j])) as i16);
        assert_eq!(held, offset, "{name}");
        let ease = drawn
            .frames
            .iter()
            .position(|frame| *frame == held)
            .expect("reached") as u32;
        assert!(ease * step >= 1_000, "{name}: in {} ms", ease * step);
        assert!(there - ease <= 1, "{name}: there at {there}, in at {ease}");
        let back = drawn.frames.iter().rposition(|frame| *frame == held);
        assert_eq!(
            (back.expect("held") as u32 - there) * step,
            HOLD_MS,
            "{name}"
        );
        // Smooth: each joint moves one way in, never back and forth.
        for joint in 0..JOINT_COUNT {
            let way: Vec<i16> = drawn.frames[..=ease as usize]
                .iter()
                .map(|f| f[joint])
                .collect();
            assert!(
                way.windows(2)
                    .all(|w| (w[1] - w[0]) * offset[joint].signum() >= 0),
                "{name}: joint {joint} goes back and forth on the way in"
            );
        }
    }
}

/// Every frame keeps each joint inside the span the body gives the move,
/// however narrow: the reach is the run's to give, the aim does the rest.
#[test]
fn a_whole_arm_look_stays_inside_the_spans_it_is_given() {
    let order = [4, 3, 0, 1, 2];
    let narrow: [[u16; 2]; JOINT_COUNT] = std::array::from_fn(|j| {
        let reach = [480, 350, 350, 200, 220][j];
        [STAND_COUNTS[j] - reach, STAND_COUNTS[j] + reach]
    });
    for (name, look) in MOVES {
        let drawn = frames(look, STAND_COUNTS, narrow);
        for frame in &drawn.frames {
            for (k, &joint) in order.iter().enumerate() {
                let at = i32::from(STAND_COUNTS[joint]) + i32::from(frame[k]);
                let [low, high] = narrow[joint].map(i32::from);
                assert!((low..=high).contains(&at), "{name}: joint {joint} at {at}");
            }
        }
    }
}

/// A look begun where another holds the lamp goes from there to where it looks in one ease, no
/// joint back and forth, no faster than a move may, and is a move the body can play but for where
/// it begins. Held and eased back it is the look from the pose.
#[test]
fn a_look_from_where_another_holds_goes_straight_there() {
    let held_by = |look| {
        let drawn = frames(look, STAND_COUNTS, STOPS);
        let there = drawn.hand_over_at_ms.unwrap() / u32::from(drawn.step_ms);
        (drawn.frames[there as usize], drawn)
    };
    for (first, one) in MOVES {
        let (held, _) = held_by(one);
        for (then, other) in MOVES {
            let (wanted, alone) = held_by(other);
            let drawn = frames_from(other, STAND_COUNTS, STOPS, held);
            let there = (drawn.hand_over_at_ms.unwrap() / u32::from(drawn.step_ms)) as usize;
            let what = format!("{first} then {then}");
            assert_eq!(
                (drawn.frames[0], drawn.frames[there]),
                (held, wanted),
                "{what}"
            );
            assert_eq!(drawn.frames.last(), alone.frames.last(), "{what}");
            assert!(drawn.frames.len() <= DrawnMove::MOST_FRAMES, "{what}");
            for (joint, fastest) in crate::moves::FASTEST.into_iter().enumerate() {
                let way = i32::from(wanted[joint] - held[joint]).signum();
                for pair in drawn.frames[..=there].windows(2) {
                    let moved = i32::from(pair[1][joint]) - i32::from(pair[0][joint]);
                    assert!(
                        moved * way >= 0,
                        "{what}: joint {joint} goes back and forth"
                    );
                    let speed = moved.abs() as f32 * 1_000.0 / f32::from(STEP_MS);
                    assert!(speed <= fastest, "{what}: joint {joint} at {speed}");
                }
            }
        }
    }
}

/// The names: only the seven, and the desk's is the close look.
#[test]
fn the_whole_arm_looks_are_named() {
    assert_eq!(
        MOVES.map(|(name, _)| name),
        [
            "aim_desk",
            "aim_user",
            "aim_wall",
            "aim_left",
            "aim_right",
            "aim_up",
            "aim_down"
        ]
    );
    assert!(named("aim_desk").is_some_and(|look| look.close && look.up_deg < -80.0));
    assert!(named("aim_left").is_some_and(|look| look.across_deg > 0.0));
    // Up is higher than the wall, and down is short of the desk's close look.
    let up = |name: &str| named(name).unwrap().up_deg;
    assert!(up("aim_up") >= up("aim_wall") + 20.0);
    assert!((up("aim_desk") + 30.0..=-20.0).contains(&up("aim_down")));
    assert_eq!(named("nod"), None);
}

/// Every frame of a whole-arm look, laid over the pose as the body lays it
/// ([`cog::worst_frame`]), keeps the centre of gravity under 85% of the
/// body's 22 mm, from the stand with every joint's stops and within a
/// gesture's reach (where the desk look leans farthest): the body never
/// refuses one as "it would tip".
#[test]
fn no_frame_of_a_whole_arm_look_comes_near_the_bodys_tipping_limit() {
    let gesture: [[u16; 2]; JOINT_COUNT] = std::array::from_fn(|j| {
        let reach = [480, 350, 350, 200, 200][j];
        [STAND_COUNTS[j] - reach, STAND_COUNTS[j] + reach]
    });
    let order = [4, 3, 0, 1, 2];
    let pose = order.map(|j| STAND_COUNTS[j]);
    for spans in [STOPS, gesture] {
        for (name, look) in MOVES {
            let drawn = frames(look, STAND_COUNTS, spans);
            let (at, mm) = cog::worst_frame(pose, &drawn.frames);
            assert!(
                mm <= cog::CLIP_MM * cog::WARN_SHARE,
                "{name} in {spans:?}: frame {at} is {mm:.1} mm off the axis"
            );
        }
    }
}

/// Every way to look ends in a pose the sweep calls clear: 10° steps all the
/// way round, from 80° down to 20° up, and a close look every 30° round
/// (Reviewer 4 and Brain Loop on #12717 and #12656: of the study's 396 aims,
/// 32 ended with the head in the base or the desk). The aim keeps to the
/// sweep's clear set, so `aim_desk` is never a pose the lamp meets itself in.
#[test]
fn no_aim_ends_where_the_sweep_finds_the_lamp_meeting_itself_or_the_desk() {
    let mut looks: Vec<Look> = Vec::new();
    for across in (-18..=18).map(|k| f64::from(k) * 10.0) {
        for up in (-8..=2).map(|k| f64::from(k) * 10.0) {
            looks.push(looking(across, up));
        }
    }
    // Higher, where the study found no collision: every 30° round.
    for across in (-6..=6).map(|k| f64::from(k) * 30.0) {
        for up in [30.0, 50.0, 70.0] {
            looks.push(looking(across, up));
        }
    }
    for across in (-6..=6).map(|k| f64::from(k) * 30.0) {
        looks.push(Look {
            across_deg: across,
            up_deg: -88.0,
            close: true,
        });
    }
    looks.extend(MOVES.iter().map(|(_, look)| *look));
    let mut bad = Vec::new();
    for look in &looks {
        let aim = aim(*look);
        let judged = crate::collide::judge(counts(&aim));
        assert_eq!(
            aim.clear,
            judged == crate::collide::Sweep::Clear,
            "{look:?}"
        );
        if judged != crate::collide::Sweep::Clear {
            bad.push((look.across_deg, look.up_deg, look.close, judged, aim.counts));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} aims not clear: {bad:?}",
        bad.len(),
        looks.len()
    );
}

/// Every frame of the five whole-arm looks, played from the stand, is a pose
/// the sweep calls clear, not only where each ends: the old `aim_desk` had 43
/// of its 63 frames where the head may meet the lamp or the desk. A frame is
/// an offset from the pose in the body's order (pitch, roll, yaw, shoulder,
/// elbow), as `frames` writes it.
#[test]
fn no_frame_of_a_whole_arm_look_meets_the_lamp_or_the_desk() {
    const SLOT: [usize; JOINT_COUNT] = [2, 3, 4, 1, 0];
    for (name, look) in MOVES {
        let drawn = frames(look, STAND_COUNTS, STOPS);
        for (index, offsets) in drawn.frames.iter().enumerate() {
            let at: [f32; JOINT_COUNT] = std::array::from_fn(|joint| {
                f32::from(STAND_COUNTS[joint]) + f32::from(offsets[SLOT[joint]])
            });
            assert_eq!(
                crate::collide::judge(at),
                crate::collide::Sweep::Clear,
                "{name} frame {index}: {at:?}"
            );
        }
    }
}

/// Where the camera is told to point is where each look by name goes; straight down it is to neither
/// side.
#[test]
fn the_camera_is_told_to_point_where_each_look_goes() {
    for (name, look) in MOVES {
        let counts = aim(look).counts;
        let (left, up) = points(counts.map(|count| (f64::from(count) - MIDDLE) * TAU / 4096.0));
        assert!((up - look.up_deg).abs() < 6.0, "{name}: {up}");
        assert!((left - look.across_deg).abs() < 6.0, "{name}: {left}");
    }
}
