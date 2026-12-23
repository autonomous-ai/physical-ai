//! The moving check, against sums done by hand and against the standing
//! check's own centre of mass moved through time.

use pai_lean::{Angles, Base, GRAVITY_M_S2 as G, Geometry, Joint, Link, Measurement, Model};

const JOINTS: [Joint; 5] = [
    Joint::BaseYaw,
    Joint::Shoulder,
    Joint::Elbow,
    Joint::HeadPitch,
    Joint::HeadRoll,
];

/// A 1 kg base under one 0.5 kg weight, 0.4 m up on the shoulder's arm.
fn one_weight() -> Geometry {
    let axes = [
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
    ];
    Geometry {
        schema_version: 1,
        measurement: Measurement::StandIn,
        label: "One weight on an arm; no lamp measurements".into(),
        footprint_m: vec![[-0.1, -0.1], [0.1, -0.1], [0.1, 0.1], [-0.1, 0.1]],
        margin_m: 0.0,
        base: Base {
            mass_kg: 1.0,
            com_m: [0.0; 3],
        },
        links: std::array::from_fn(|index| Link {
            joint: JOINTS[index],
            origin_m: [0.0; 3],
            rpy_rad: [0.0; 3],
            axis: axes[index],
            angle_zero_rad: 0.0,
            mass_kg: if index == 1 { 0.5 } else { 0.0 },
            com_m: if index == 1 {
                [0.0, 0.0, 0.4]
            } else {
                [0.0; 3]
            },
            inertia_kg_m2: None,
            stops_rad: None,
        }),
    }
}

/// The lamp's own chain (V1's), with every part given a centre off its joint
/// and an inertia, so that no term is nothing.
fn lamp() -> Geometry {
    let mut lamp = Geometry::from_json(include_str!(
        "../../../../deploy/lamp-4ace/lean-first-software.json"
    ))
    .unwrap();
    for (index, link) in lamp.links.iter_mut().enumerate() {
        let off = 0.01 * (index + 1) as f64;
        link.com_m = [off, -0.5 * off, 1.5 * off];
        link.inertia_kg_m2 = Some([3e-4, 4e-4, 5e-4, 2e-5, -3e-5, 1e-5]);
    }
    lamp
}

fn near(actual: f64, expected: f64, within: f64) {
    assert!(
        (actual - expected).abs() <= within,
        "expected {expected}, got {actual}"
    );
}

fn at(values: [f64; 5]) -> Angles {
    Angles::new(values).unwrap()
}

#[test]
fn at_rest_it_is_the_standing_check() {
    let model = Model::new(lamp()).unwrap();
    for pose in [
        [0.0; 5],
        [0.4, 0.9, 0.7, -0.3, 0.2],
        [-1.0, 0.1, 1.2, 0.5, -0.6],
    ] {
        let still = model.check_pose(at(pose));
        let moving = model.check_moving(at(pose), [0.0; 5], [0.0; 5]).unwrap();
        near(moving.pressing_at_m[0], still.centre_of_mass_m[0], 1e-12);
        near(moving.pressing_at_m[1], still.centre_of_mass_m[1], 1e-12);
        near(moving.clearance_m, still.clearance_m, 1e-12);
    }
}

#[test]
fn starting_a_swing_presses_the_base_the_other_way() {
    let model = Model::new(one_weight()).unwrap();
    // Upright, speeding up toward +x at 10 rad/s²: the weight gains 4 m/s²,
    // so the desk pushes at -(0.5 * 4 * 0.4) / (1.5 g).
    let mut faster = [0.0; 5];
    faster[Joint::Shoulder.index()] = 10.0;
    let check = model.check_moving(at([0.0; 5]), [0.0; 5], faster).unwrap();
    near(check.pressing_at_m[0], -0.8 / (1.5 * G), 1e-12);
    near(check.pressing_at_m[1], 0.0, 1e-12);
    // The motor gives m l² times the acceleration.
    near(check.torque_nm[Joint::Shoulder.index()], 0.8, 1e-12);
    // Standing still there it is right in the middle; hard enough, it tips.
    faster[Joint::Shoulder.index()] = 25.0;
    let check = model.check_moving(at([0.0; 5]), [0.0; 5], faster).unwrap();
    assert!(!check.within_margin() && check.clearance_m < 0.0);
}

#[test]
fn a_level_arm_is_held_against_its_weight_and_a_fast_turn_pulls_it_out() {
    let model = Model::new(one_weight()).unwrap();
    let mut level = [0.0; 5];
    level[Joint::Shoulder.index()] = std::f64::consts::FRAC_PI_2;
    let held = model.check_moving(at(level), [0.0; 5], [0.0; 5]).unwrap();
    // A positive turn lowers it, so holding it is the other way.
    near(
        held.torque_nm[Joint::Shoulder.index()],
        -0.5 * G * 0.4,
        1e-12,
    );
    // Turning about the base at 3 rad/s pulls the weight, level with the
    // support plane, straight outward: no moment, so nothing is tipped.
    let mut turning = [0.0; 5];
    turning[Joint::BaseYaw.index()] = 3.0;
    let turned = model.check_moving(at(level), turning, [0.0; 5]).unwrap();
    near(turned.pressing_at_m[0], held.pressing_at_m[0], 1e-12);
    // Halfway up, the pull acts at a height and presses farther out.
    level[Joint::Shoulder.index()] = std::f64::consts::FRAC_PI_4;
    let half = 0.4 * std::f64::consts::FRAC_1_SQRT_2;
    let turned = model.check_moving(at(level), turning, [0.0; 5]).unwrap();
    near(
        turned.pressing_at_m[0],
        (0.5 * G * half + 0.5 * 9.0 * half * half) / (1.5 * G),
        1e-12,
    );
}

/// The lamp's own chain, every joint moving at once: the work the motors do
/// is what the lamp gains in height and motion. Any wrong sign, axis or
/// left-out term in the chain breaks it.
#[test]
fn the_motors_work_is_the_energy_the_lamp_gains() {
    let model = Model::new(lamp()).unwrap();
    let geometry = lamp();
    let mass: f64 = geometry.base.mass_kg + geometry.links.iter().map(|l| l.mass_kg).sum::<f64>();
    let phase = |joint: usize| 0.7 * joint as f64;
    let moved = |t: f64| {
        let pose = std::array::from_fn(|j| 0.3 + 0.4 * (3.0 * t + phase(j)).sin());
        let speed: [f64; 5] = std::array::from_fn(|j| 1.2 * (3.0 * t + phase(j)).cos());
        let faster: [f64; 5] = std::array::from_fn(|j| -3.6 * (3.0 * t + phase(j)).sin());
        (pose, speed, faster)
    };
    // Kinetic energy is half of speed · (mass matrix · speed), and the mass
    // matrix's product is the torque for that acceleration from rest, less
    // the torque that only holds the pose.
    let energy = |t: f64| {
        let (pose, speed, _) = moved(t);
        let gain = model.check_moving(at(pose), [0.0; 5], speed).unwrap();
        let hold = model.check_moving(at(pose), [0.0; 5], [0.0; 5]).unwrap();
        let kinetic: f64 = (0..5)
            .map(|j| 0.5 * speed[j] * (gain.torque_nm[j] - hold.torque_nm[j]))
            .sum();
        kinetic + mass * G * model.check_pose(at(pose)).centre_of_mass_m[2]
    };
    for t in [0.0, 0.31, 0.74, 1.3] {
        let (pose, speed, faster) = moved(t);
        let check = model.check_moving(at(pose), speed, faster).unwrap();
        let power: f64 = (0..5).map(|j| check.torque_nm[j] * speed[j]).sum();
        let h = 1e-5;
        near(power, (energy(t + h) - energy(t - h)) / (2.0 * h), 1e-6);
    }
}

#[test]
fn a_throw_that_would_lift_the_lamp_never_passes() {
    let mut light = one_weight();
    light.base.mass_kg = 0.01;
    let model = Model::new(light).unwrap();
    let mut level = [0.0; 5];
    level[Joint::Shoulder.index()] = std::f64::consts::FRAC_PI_2;
    let mut down = [0.0; 5];
    down[Joint::Shoulder.index()] = 100.0;
    let check = model.check_moving(at(level), [0.0; 5], down).unwrap();
    assert_eq!(check.clearance_m, f64::NEG_INFINITY);
    assert!(!check.within_margin());
}

#[test]
fn the_joint_farthest_past_its_stop_is_named_and_one_without_stops_is_not_judged() {
    let mut geometry = one_weight();
    geometry.links[1].stops_rad = Some([-0.5, 1.0]);
    geometry.links[2].stops_rad = Some([-0.5, 1.0]);
    let model = Model::new(geometry).unwrap();
    assert!(model.past_stops(at([3.0, 1.0, -0.5, 0.0, 0.0])).is_none());
    let (joint, past) = model.past_stops(at([0.0, 1.1, -0.9, 0.0, 0.0])).unwrap();
    assert_eq!(joint, Joint::Elbow);
    near(past, 0.4, 1e-12);
}

#[test]
fn what_no_body_can_be_is_refused() {
    let refused = |change: fn(&mut Geometry)| {
        let mut geometry = one_weight();
        change(&mut geometry);
        assert!(Model::new(geometry).is_err());
    };
    refused(|g| g.links[1].stops_rad = Some([1.0, -1.0]));
    refused(|g| g.links[1].stops_rad = Some([f64::NAN, 1.0]));
    refused(|g| g.links[1].stops_rad = Some([-4.0, 1.0]));
    refused(|g| g.links[1].inertia_kg_m2 = Some([1.0, 1.0, 3.0, 0.0, 0.0, 0.0]));
    refused(|g| g.links[1].inertia_kg_m2 = Some([1.0, 1.0, 1.0, 2.0, 0.0, 0.0]));
    refused(|g| g.links[1].inertia_kg_m2 = Some([f64::NAN; 6]));
    let model = Model::new(one_weight()).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(
            model
                .check_moving(at([0.0; 5]), [bad; 5], [0.0; 5])
                .is_err()
        );
        assert!(
            model
                .check_moving(at([0.0; 5]), [0.0; 5], [bad; 5])
                .is_err()
        );
    }
}
