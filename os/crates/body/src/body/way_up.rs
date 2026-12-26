//! The lamp gets up by itself from where a fall left it (#12964, lamp-dbda, 26 Dec: its elbow thrown
//! back to 3,758, past anywhere it goes by itself, the head on the table behind the base).
//!
//! V1's body model stays the first yes to every fold ([`super::fold_plan`]). Where that says that the way
//! would tip the lamp, the body study is asked, along the whole way and at the pace it is moved: does
//! the weight keep pressing [`cog::FEET_MM`] inside the feet, is no motor over its rating, does the way
//! leave the table and the lamp alone? Only if all of it holds does anything move.
//!
//! The way is three moves the lamp makes anyway, one after the other: the elbow up to where it stands,
//! alone, which lifts the head off the table; the head and the base home, up there; the arm folded.
//! Stopped on the way up, it goes back down the way it came and asks for a hand: it never stays
//! stretched out in the air.
use super::*;
use crate::collide::{self, Sweep};

/// What the elbow's motor reads as it slowly lifts its rated torque ([`cog::RATED_NM`]), so no more is
/// asked of it. From the elbow's own slow lifts on lamp-dbda, 26 Dec, build 2 and builds 3 and 4 apart,
/// against the study's torque: 250 to 281 there, 198 to 224 at the 0.77 Nm that the way up from its fall
/// takes. `--recover-load`'s 250 is within what such a lift may read. Under `--recover-force`'s 300.
const LIFT_LOAD: u16 = 270;
/// Poses the way is judged at, for each of its moves.
const STEPS: u16 = 64;

/// A way up that holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WayUp {
    /// Where the elbow stands: the head is home from there.
    elbow: u16,
    /// Pitch, roll and yaw at home.
    home: [u16; 3],
    /// The least the weight stays inside the feet, mm, and the most the elbow carries, Nm.
    pub margin_mm: f64,
    pub elbow_nm: f64,
}

/// How a way up ended short.
pub(super) enum Short {
    /// It lies where it was found again.
    Down(Stop),
    /// It couldn't go back either: it is held where it stopped.
    Held(Stop),
}

/// A pose by `Joint::index`, as the study's clips have it: pitch, roll, yaw, shoulder, elbow.
fn as_a_clip(pose: [u16; 5]) -> [u16; 5] {
    [pose[4], pose[3], pose[0], pose[1], pose[2]]
}

/// The way up from `found`, or why there is none.
pub(super) fn way_up(
    up: Standing,
    found: &[Sample; 5],
    home: [u16; 3],
    limits: &Limits,
) -> Result<WayUp, String> {
    let at = found.map(|sample| sample.position);
    let [shoulder, elbow] = ARM.map(|joint| found[joint.index()]);
    let stands = up.pose[4];
    if elbow.position <= stands.saturating_add(Standing::FOUND_SLACK) {
        return Err(format!("its elbow at {} isn't thrown back", elbow.position));
    }
    // Stretched out, the arm is twice what the shoulder's motor is rated for: its rest has to carry it.
    if shoulder.position > up.folded[0].saturating_add(Standing::FOUND_SLACK)
        || shoulder.load > STALL_LOAD
    {
        return Err(format!(
            "its shoulder at {} doesn't lie on its rest (load {})",
            shoulder.position, shoulder.load
        ));
    }
    let raised = [at[0], at[1], stands, at[3], at[4]];
    let homed = [home[2], at[1], stands, home[1], home[0]];
    let folded = [home[2], up.folded[0], up.folded[1], home[1], home[0]];
    let fold = limits.fold_speed();
    let mut way = WayUp {
        elbow: stands,
        home,
        margin_mm: f64::INFINITY,
        elbow_nm: 0.0,
    };
    // Lying where it is, the head touches the table. Once it is clear it stays so.
    let mut clear = false;
    for (from, to, speed) in [
        (at, raised, fold),
        (raised, homed, limits.wake_speed()),
        (homed, folded, fold),
    ] {
        let part = |share: f32| -> [f32; 5] {
            std::array::from_fn(|joint| {
                f32::from(from[joint])
                    + (f32::from(to[joint]) - f32::from(from[joint])) * smooth(share)
            })
        };
        let farthest = (0..5).map(|joint| from[joint].abs_diff(to[joint])).max();
        let seconds = 1.5 * f32::from(farthest.unwrap_or(0)) / speed;
        let step_us = ((seconds * 1e6) as u64 / u64::from(STEPS)).max(1);
        let frames: Vec<[i16; 5]> = (0..=STEPS)
            .map(|step| {
                let pose = part(f32::from(step) / f32::from(STEPS));
                let off = std::array::from_fn(|joint| {
                    (pose[joint] - f32::from(from[joint])).round() as i16
                });
                let [yaw, shoulder, elbow, roll, pitch]: [i16; 5] = off;
                [pitch, roll, yaw, shoulder, elbow]
            })
            .collect();
        let Some(moving) = cog::worst_moving(as_a_clip(from), &frames, |_| step_us) else {
            return Err("the way can't be judged".to_owned());
        };
        way.margin_mm = way.margin_mm.min(moving.margin_mm);
        let elbow = Joint::ElbowPitch.index();
        way.elbow_nm = way.elbow_nm.max(moving.load_nm[elbow]);
        if moving.margin_mm < cog::FEET_MM {
            return Err(format!(
                "by the study its weight would press {:.0} mm inside its feet, {:.0} is the least",
                moving.margin_mm,
                cog::FEET_MM
            ));
        }
        for joint in Joint::ALL {
            // The rest carries the shoulder, and it can only push up.
            let over = if joint == Joint::BasePitch {
                moving.least_nm[joint.index()] < 0.0
            } else {
                moving.load_nm[joint.index()] > cog::RATED_NM
            };
            if over {
                return Err(format!(
                    "by the study {} would carry {:.2} Nm",
                    joint.name(),
                    moving.load_nm[joint.index()]
                ));
            }
        }
        // The fold is the one it makes at every start.
        if to == folded {
            continue;
        }
        for step in 0..=STEPS {
            let judged = collide::judge(part(f32::from(step) / f32::from(STEPS)));
            clear |= judged == Sweep::Clear;
            if clear && judged != Sweep::Clear {
                return Err("on the way the head may meet the table or the lamp".to_owned());
            }
        }
        if !clear {
            return Err("whether the head comes free isn't known".to_owned());
        }
    }
    Ok(way)
}

/// The elbow alone to `to`, slowly, eased at both ends, everything else held.
fn elbow_to<P: PortIo, R: Runtime>(
    bus: &mut Bus<'_, P, R>,
    report: &mut BodyReport,
    limits: &Limits,
    up: Standing,
    to: u16,
    now: [Sample; 5],
    watching: Option<Watching<'_>>,
) -> Result<[Sample; 5], Stop> {
    let lifting = Limits {
        recover_load: Some(LIFT_LOAD),
        ..*limits
    };
    // `fold_joints` goes to where the arm is folded: for this move that is where the elbow is to be.
    let there = Standing {
        folded: [up.folded[0], to],
        ..up
    };
    if watching.is_none() {
        let far = now[Joint::ElbowPitch.index()].position.abs_diff(to);
        extend_start(
            bus,
            1.5 * f32::from(far) / limits.fold_speed() + SETTLE_SECONDS,
        );
    }
    let head = COMMANDED.map(|joint| now[joint.index()].position);
    fold_joints(
        bus,
        report,
        &lifting,
        there,
        &[Joint::ElbowPitch],
        head,
        now,
        watching,
    )
}

/// The head and the base to `to`, the arm held where it is.
fn head_to<P: PortIo, R: Runtime>(
    bus: &mut Bus<'_, P, R>,
    report: &mut BodyReport,
    limits: &Limits,
    to: [u16; 3],
    now: [Sample; 5],
    watching: Option<Watching<'_>>,
) -> Result<[Sample; 5], Stop> {
    let from = COMMANDED.map(|joint| now[joint.index()].position);
    if from == to {
        return Ok(now);
    }
    if watching.is_none() {
        extend_start(bus, wake_seconds(from, to, limits.wake_speed()));
    }
    let arm = ARM.map(|joint| now[joint.index()].position);
    let speed = limits.wake_speed();
    let turned = wake(
        bus,
        report,
        limits,
        speed,
        (from, to),
        Some(arm),
        now,
        watching,
    );
    // `woke` is the start's own wake, after this.
    report.woke = None;
    turned
}

/// Gets up along `way`: the arm is folded at its end, the head and the base home.
pub(super) fn get_up<P: PortIo, R: Runtime>(
    bus: &mut Bus<'_, P, R>,
    report: &mut BodyReport,
    limits: &Limits,
    up: Standing,
    way: &WayUp,
    found: [Sample; 5],
    mut watching: Option<Watching<'_>>,
) -> Result<[Sample; 5], Short> {
    macro_rules! watched {
        () => {
            watching
                .as_mut()
                .map(|(watch, glimpse)| (&mut **watch as &mut dyn FnMut(&Glimpse), *glimpse))
        };
    }
    report.lowered = None;
    let lay = found.map(|sample| sample.position);
    let mut turned = false;
    let raised = elbow_to(bus, report, limits, up, way.elbow, found, watched!());
    let homed = raised.and_then(|now| {
        turned = true;
        head_to(bus, report, limits, way.home, now, watched!())
    });
    let stop = match homed {
        Ok(now) => {
            // It stands on its rest with its elbow where that stands: from here it folds as at every start.
            let fold = Fold {
                straight: None,
                head_to: None,
                joints: vec![Joint::ElbowPitch, Joint::BasePitch],
                order: FoldOrder::InTurn,
            };
            match fold_arm(bus, report, limits, up, &fold, now, watched!()) {
                Ok(now) => return Ok(now),
                // Down is where it was going: it holds there and gives way to a hand, as a fold does.
                Err(stop) => return Err(Short::Held(stop)),
            }
        }
        Err(stop) => stop,
    };
    let Some(last) = report.last else {
        return Err(Short::Held(stop));
    };
    eprintln!("pai-body: stopped on its way up ({stop:?}): it goes back down the way it came");
    // A refused goal is over: what it goes back along is where it has been.
    bus.refused = None;
    let mut now = last;
    if turned {
        let back = COMMANDED.map(|joint| lay[joint.index()]);
        match head_to(bus, report, limits, back, now, watched!()) {
            Ok(there) => now = there,
            Err(_) => return Err(Short::Held(stop)),
        }
    }
    let elbow = lay[Joint::ElbowPitch.index()];
    match elbow_to(bus, report, limits, up, elbow, now, watched!()) {
        Ok(_) => Err(Short::Down(stop)),
        Err(_) => Err(Short::Held(stop)),
    }
}
