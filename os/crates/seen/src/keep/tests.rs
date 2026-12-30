//! The keep's rules, read from the bus as `serve` reads it
//! ([`crate::scene::Scene`]).
use super::*;
use crate::scene::{S, Scene};

/// One step of `serve`'s keep at `at`, with posture said and a sitting
/// under way.
fn plan(scene: &mut Scene, keep: &mut Keep, at: u64, stood_up: bool, forgot: bool) -> Plan {
    scene.renew(at);
    let inputs = scene.readings.inputs(scene.opted_in, at);
    let seen = scene.readings.on_track(at);
    let gate = crate::gate::may_request(&inputs);
    let desk = crate::gate::may_request(&Inputs {
        opted_in: true,
        privacy_open: Some(true),
        asleep: Some(false),
        ..inputs
    });
    keep.step(
        &Now {
            now_us: at,
            inputs: &inputs,
            seen: &seen,
            stood_up,
            forgot,
            posture_gate: gate,
            desk,
            watching: true,
        },
        true,
        false,
    )
}

/// A face `id` whose box is 0.2 across, its left edge at `x`, as
/// [`Scene::faces`] makes it.
fn track(id: &str, x: f32) -> Track {
    Track {
        id: id.into(),
        edges: [x, 0.3, x + 0.2, 0.6],
    }
}

/// One face in view, or none, and no word of the world's.
fn seen(face: Option<&Track>) -> OnTrack {
    OnTrack {
        track: face.cloned(),
        ..OnTrack::default()
    }
}

fn owner(scene: &mut Scene, keep: &mut Keep, at: u64) -> Plan {
    owner_as(scene, keep, "f1", at)
}

/// A face `id` alone in view at `at`.
fn owner_as(scene: &mut Scene, keep: &mut Keep, id: &str, at: u64) -> Plan {
    scene.faces(&[(id, 0.4)], at);
    plan(scene, keep, at, false, false)
}

#[test]
fn the_face_lost_30_s_then_back_and_recognised_goes_on() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    assert_eq!(owner(&mut scene, &mut keep, S).posture, Step::Open);
    // The face lost at 2 s: nobody in view.
    scene.faces(&[], 2 * S);
    let lost = plan(&mut scene, &mut keep, 2 * S, false, false);
    assert_eq!(lost.hard, None);
    assert_eq!((lost.posture, lost.sitting), (Step::Began, Step::Began));
    for at in [10 * S, 20 * S, 31 * S] {
        scene.faces(&[], at);
        let still = plan(&mut scene, &mut keep, at, false, false);
        assert_eq!((still.posture, still.sitting), (Step::Kept, Step::Kept));
        assert!(still.posture.holds() && still.sitting.holds());
    }
    // Back on the same passing id: open at once, no recogniser's level
    // waited for.
    scene.faces(&[("f1", 0.4)], 32 * S);
    let open = plan(&mut scene, &mut keep, 32 * S, false, false);
    assert_eq!(scene.gate(32 * S), Ok(()));
    assert_eq!((open.posture, open.sitting), (Step::Resumed, Step::Resumed));
    assert_eq!(
        open.posture.line("posture's window", "open").unwrap(),
        "posture's window goes on: the gate opened again within 120 s"
    );
    assert_eq!(owner(&mut scene, &mut keep, 33 * S).posture, Step::Open);
}

#[test]
fn a_second_remembered_person_within_120_s_starts_afresh() {
    // The owner (f1) leaves; another person (f7) sits down 30 s later: the
    // window and timers kept for f1 are wiped, never taken on by f7.
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[], 2 * S);
    let lost = plan(&mut scene, &mut keep, 2 * S, false, false);
    assert_eq!((lost.posture, lost.sitting), (Step::Began, Step::Began));
    scene.faces(&[("f7", 0.4)], 32 * S);
    let other = plan(&mut scene, &mut keep, 32 * S, false, false);
    assert_eq!(scene.gate(32 * S), Ok(()));
    assert_eq!(other.hard, None);
    assert_eq!(
        (other.posture, other.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    assert_eq!(
        other.sitting.line("the sitting's timers", "open").unwrap(),
        "the sitting's timers wiped: the gate opened again on another face than the one it was kept for"
    );
    // f7's own sitting from here, open as any new one; f7 then lost and
    // back on f7 goes on as f7's.
    assert_eq!(
        owner_as(&mut scene, &mut keep, "f7", 33 * S).posture,
        Step::Open
    );
    scene.faces(&[], 34 * S);
    assert!(
        plan(&mut scene, &mut keep, 34 * S, false, false)
            .posture
            .holds()
    );
    let again = owner_as(&mut scene, &mut keep, "f7", 40 * S);
    assert_eq!(
        (again.posture, again.sitting),
        (Step::Resumed, Step::Resumed)
    );
}

#[test]
fn a_keep_begun_with_no_face_known_never_goes_on() {
    let mut away = Away::default();
    let (f1, f2) = (track("f1", 0.4), track("f2", 0.4));
    // Held from its first step with no face in view: whose it is not known.
    assert_eq!(
        away.step(S, true, None, true, &seen(None), Some(0)),
        Step::Began
    );
    assert_eq!(
        away.step(2 * S, false, None, true, &seen(Some(&f1)), Some(1)),
        Step::Wiped(Why::OtherFace)
    );
    // Open with f1, kept, reopened with no face in view: not known either.
    assert_eq!(
        away.step(3 * S, false, None, true, &seen(Some(&f1)), Some(1)),
        Step::Open
    );
    assert_eq!(
        away.step(4 * S, true, None, true, &seen(None), Some(0)),
        Step::Began
    );
    assert_eq!(
        away.step(5 * S, false, None, true, &seen(None), Some(0)),
        Step::Wiped(Why::OtherFace)
    );
    // A face lost for a step while open keeps whose it is.
    assert_eq!(
        away.step(6 * S, false, None, true, &seen(Some(&f2)), Some(1)),
        Step::Open
    );
    assert_eq!(
        away.step(7 * S, false, None, true, &seen(None), Some(0)),
        Step::Open
    );
    assert_eq!(
        away.step(8 * S, true, None, true, &seen(None), Some(0)),
        Step::Began
    );
    assert_eq!(
        away.step(9 * S, false, None, true, &seen(Some(&f2)), Some(1)),
        Step::Resumed
    );
    // A timer's keep begun with no face known never carries either.
    let mut timer = Away::timer();
    assert_eq!(
        timer.step(S, true, None, true, &seen(None), Some(0)),
        Step::Began
    );
    assert_eq!(
        timer.step(2 * S, false, None, true, &seen(Some(&f1)), Some(1)),
        Step::Wiped(Why::OtherFace)
    );
    assert_eq!(timer.detail(), Some("no face known when it was kept"));
}

#[test]
fn closed_past_120_s_wipes() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[], 2 * S);
    let began = plan(&mut scene, &mut keep, 2 * S, false, false);
    assert_eq!(
        began.posture.line("posture's window", "nobody").unwrap(),
        "posture's window kept unsaid for up to 120 s: the gate closed (nobody)"
    );
    scene.faces(&[], 121 * S);
    assert_eq!(
        plan(&mut scene, &mut keep, 121 * S, false, false).posture,
        Step::Kept
    );
    scene.faces(&[], 132 * S);
    let gone = plan(&mut scene, &mut keep, 132 * S, false, false);
    assert_eq!(gone.posture, Step::Wiped(Why::Expired));
    assert_eq!(gone.sitting, Step::Wiped(Why::Expired));
    assert_eq!(
        gone.sitting.line("the sitting's timers", "nobody").unwrap(),
        "the sitting's timers wiped: the gate stayed closed 120 s (nobody)"
    );
}

#[test]
fn the_privacy_slide_wipes_posture_at_once() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.privacy = false;
    let shut = owner(&mut scene, &mut keep, 2 * S);
    assert_eq!(shut.hard, Some(Hard::PrivacyClosed));
    assert_eq!(shut.posture, Step::Wiped(Why::Hard(Hard::PrivacyClosed)));
    // The doing timers never ended on the privacy alone: the desk is open.
    assert_eq!(shut.sitting, Step::Open);
    // Sleep and the opt-in off wipe at once too.
    for (asleep, opted_in, hard) in [(true, true, Hard::Asleep), (false, false, Hard::OptInOff)] {
        let mut scene = Scene::owner_at(0);
        let mut keep = Keep::default();
        scene.asleep = asleep;
        scene.opted_in = opted_in;
        let closed = owner(&mut scene, &mut keep, S);
        assert_eq!(closed.posture, Step::Wiped(Why::Hard(hard)));
    }
}

#[test]
fn the_privacy_after_the_face_was_lost_still_wipes_at_once() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[], 2 * S);
    assert!(
        plan(&mut scene, &mut keep, 2 * S, false, false)
            .posture
            .holds()
    );
    scene.privacy = false;
    scene.faces(&[], 3 * S);
    let shut = plan(&mut scene, &mut keep, 3 * S, false, false);
    assert_eq!(shut.posture, Step::Wiped(Why::Hard(Hard::PrivacyClosed)));
}

#[test]
fn a_second_face_or_a_guest_goes_on() {
    // No stranger check (the owner's word on #6543): a second face beside
    // the owner closes and wipes nothing.
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[("f1", 0.4), ("f2", 0.1)], 2 * S);
    let two = plan(&mut scene, &mut keep, 2 * S, false, false);
    assert_eq!(two.hard, None);
    assert_eq!((two.posture, two.sitting), (Step::Open, Step::Open));
    // The owner turned away and read under a new id in the same step: the
    // gate stays open, so nothing kept and nothing wiped.
    scene.faces(&[("f9", 0.4)], 3 * S);
    let them = plan(&mut scene, &mut keep, 3 * S, false, false);
    assert_eq!(them.hard, None);
    assert_eq!((them.posture, them.sitting), (Step::Open, Step::Open));
}

#[test]
fn standing_up_or_a_forget_wipes_at_once() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[], 2 * S);
    plan(&mut scene, &mut keep, 2 * S, false, false);
    scene.faces(&[], 3 * S);
    let up = plan(&mut scene, &mut keep, 3 * S, true, false);
    assert_eq!(up.posture, Step::Wiped(Why::Hard(Hard::StoodUp)));
    assert_eq!(up.sitting, Step::Wiped(Why::Hard(Hard::StoodUp)));
    assert_eq!(
        up.posture.line("posture's window", "nobody").unwrap(),
        "posture's window wiped at once (stood_up)"
    );
    // Standing up with the gate open ends the sitting too.
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    scene.faces(&[("f1", 0.4)], S);
    let open_up = plan(&mut scene, &mut keep, S, true, false);
    assert!(open_up.sitting.wipes());
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    scene.faces(&[("f1", 0.4)], S);
    let forgot = plan(&mut scene, &mut keep, S, false, true);
    assert_eq!(forgot.sitting, Step::Wiped(Why::Hard(Hard::Forgot)));
}

#[test]
fn nothing_to_keep_is_as_before() {
    let mut away = Away::default();
    assert_eq!(
        away.step(0, true, None, false, &seen(None), None),
        Step::Open
    );
    assert_eq!(
        away.step(0, true, Some(Hard::Asleep), false, &seen(None), None),
        Step::Open
    );
    assert_eq!(
        away.step(S, true, None, true, &seen(None), None),
        Step::Began
    );
    assert_eq!(
        away.step(S + KEEP_US - 1, true, None, true, &seen(None), None),
        Step::Kept
    );
    assert_eq!(
        away.step(S + KEEP_US, true, None, true, &seen(None), None),
        Step::Wiped(Why::Expired)
    );
    assert_eq!(
        away.step(S + KEEP_US, true, None, false, &seen(None), None),
        Step::Open
    );
}

#[test]
fn a_hold_ended_on_another_face_wipes_both_as_another_face() {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    assert_eq!(owner(&mut scene, &mut keep, S).posture, Step::Open);
    scene.faces(&[("f2", 0.4)], 2 * S);
    scene.renew(2 * S);
    let inputs = scene.readings.inputs(scene.opted_in, 2 * S);
    let seen = scene.readings.on_track(2 * S);
    let gate = crate::gate::may_request(&inputs);
    let step = |keep: &mut Keep, sitting: bool, watching: bool| {
        keep.step(
            &Now {
                now_us: 2 * S,
                inputs: &inputs,
                seen: &seen,
                stood_up: false,
                forgot: false,
                posture_gate: gate,
                desk: gate,
                watching,
            },
            sitting,
            true,
        )
    };
    let plan = step(&mut keep, true, true);
    assert_eq!(plan.hard, None);
    assert_eq!(
        (plan.posture, plan.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    // Nothing under way: nothing to wipe.
    let plan = step(&mut Keep::default(), false, false);
    assert_eq!((plan.posture, plan.sitting), (Step::Open, Step::Open));
    // The new face's id is kept: lost and back under it, it goes on.
    scene.faces(&[], 3 * S);
    let lost = plan_at(&mut scene, &mut keep, 3 * S);
    assert_eq!((lost.posture, lost.sitting), (Step::Began, Step::Began));
    let back = owner_as(&mut scene, &mut keep, "f2", 10 * S);
    assert_eq!((back.posture, back.sitting), (Step::Resumed, Step::Resumed));
}

fn plan_at(scene: &mut Scene, keep: &mut Keep, at: u64) -> Plan {
    plan(scene, keep, at, false, false)
}

/// One step of `serve`'s seat at `at` ([`Seat::step`]), with posture said,
/// `room/activity`'s arrival at 0, and the break a stand-up.
fn seat_step(
    scene: &mut Scene,
    seat: &mut Seat,
    at: u64,
    stood_up: Option<u64>,
    hold_notes: &[crate::hold::Note],
) -> Plan {
    scene.renew(at);
    scene.readings.sitting_of(seat.whose(), seat.face());
    let inputs = scene.readings.inputs(scene.opted_in, at);
    let seen = scene.readings.on_track(at);
    let gate = crate::gate::may_request(&inputs);
    seat.step(
        &Now {
            now_us: at,
            inputs: &inputs,
            seen: &seen,
            stood_up: stood_up == Some(at),
            forgot: false,
            posture_gate: gate,
            desk: gate,
            watching: true,
        },
        hold_notes,
        &Begin {
            arrived_us: 0,
            more: false,
            break_is_standing: true,
            stood_up_us: stood_up,
        },
    )
}

/// What `humans/doing` says at `at`: break, drink and eating, in seconds.
fn timers(seat: &Seat, at: u64) -> (u32, u32, u32) {
    let doing = seat.sitting().expect("a sitting").doing(at);
    (doing.break_s_ago, doing.drank_s_ago, doing.ate_s_ago)
}

#[test]
fn seat_a_held_sitting_ended_on_another_face_begins_the_next_from_then() {
    // lamp-06c1, run 8 (#7506), through `serve`'s step: `room/activity`
    // still says the sitting began at 0 when another face ends the hold
    // at 2_100 s; the next person's timers count from then.
    use crate::hold::{End, Note};
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    seat_step(&mut scene, &mut seat, S, None, &[Note::Began]);
    assert_eq!(timers(&seat, 60 * S), (60, 60, 60), "from the arrival");
    scene.faces(&[("f2", 0.4)], 2_100 * S);
    let plan = seat_step(
        &mut scene,
        &mut seat,
        2_100 * S,
        None,
        &[Note::Ended(End::OtherFace), Note::Began],
    );
    assert_eq!(
        (plan.posture, plan.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    assert_eq!(timers(&seat, 2_160 * S), (60, 60, 60));
    // Later wipes of other kinds keep that floor.
    scene.faces(&[], 2_200 * S);
    seat_step(&mut scene, &mut seat, 2_200 * S, None, &[]);
    scene.faces(&[("f2", 0.4)], 2_210 * S);
    seat_step(&mut scene, &mut seat, 2_210 * S, None, &[]);
    assert_eq!(timers(&seat, 2_260 * S), (160, 160, 160));
}

#[test]
fn seat_120_s_with_nobody_begins_the_next_from_the_wipe() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    seat_step(&mut scene, &mut seat, S, None, &[]);
    for at in [2 * S, 60 * S] {
        scene.faces(&[], at);
        seat_step(&mut scene, &mut seat, at, None, &[]);
    }
    scene.faces(&[], 122 * S);
    let plan = seat_step(&mut scene, &mut seat, 122 * S, None, &[]);
    assert_eq!(plan.sitting, Step::Wiped(Why::Expired));
    scene.faces(&[("f2", 0.4)], 130 * S);
    seat_step(&mut scene, &mut seat, 130 * S, None, &[]);
    assert_eq!(timers(&seat, 182 * S), (60, 60, 60));
}

#[test]
fn seat_a_stand_up_begins_from_the_arrival_as_before() {
    // Twelve's P2 on #7635: one person's ~30 s stand-up keeps the drink
    // and eating timers from the first arrival; the break counts from
    // the return (`PAI_SEEN_BREAK_IS_STANDING`).
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    seat_step(&mut scene, &mut seat, S, None, &[]);
    let plan = seat_step(&mut scene, &mut seat, 2_072 * S, Some(2_072 * S), &[]);
    assert_eq!(plan.sitting, Step::Wiped(Why::Hard(Hard::StoodUp)));
    scene.faces(&[], 2_073 * S);
    seat_step(&mut scene, &mut seat, 2_073 * S, Some(2_072 * S), &[]);
    scene.faces(&[("f4", 0.4)], 2_100 * S);
    seat_step(&mut scene, &mut seat, 2_100 * S, Some(2_072 * S), &[]);
    assert_eq!(timers(&seat, 3_000 * S), (900, 3_000, 3_000));
}

#[test]
fn seat_a_plain_new_id_without_the_hold_begins_from_the_arrival_as_before() {
    // The keep's own OtherFace: the gate open again on a new passing id,
    // most often the same person looking back up. The arrival stands.
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    seat_step(&mut scene, &mut seat, S, None, &[]);
    scene.faces(&[], 2_090 * S);
    seat_step(&mut scene, &mut seat, 2_090 * S, None, &[]);
    scene.faces(&[("f3", 0.4)], 2_100 * S);
    let plan = seat_step(&mut scene, &mut seat, 2_100 * S, None, &[]);
    assert_eq!(plan.sitting, Step::Wiped(Why::OtherFace));
    assert_eq!(timers(&seat, 2_160 * S), (2_160, 2_160, 2_160));
}

#[test]
fn the_06c1_slump_a_new_id_2_s_later_in_the_same_place_goes_on() {
    // lamp-06c1, 23 Nov 15:51 (#6543): the owner slumped, the face list
    // went stale ("gate nobody" at 15:51:06), and the same face came back
    // 2 s later under a new passing id in the same place. Posture's window
    // and the sitting's timers were wiped as "another face"; they go on.
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    assert_eq!(owner(&mut scene, &mut keep, S).posture, Step::Open);
    // The eyes' list goes empty: the gate reads nobody.
    scene.faces(&[], 3 * S + 1);
    let lost = plan_at(&mut scene, &mut keep, 3 * S + 1);
    assert_eq!(scene.gate(3 * S + 1), Err(crate::gate::Closed::Nobody));
    assert_eq!((lost.posture, lost.sitting), (Step::Began, Step::Began));
    scene.faces(&[("f3", 0.41)], 5 * S + 1);
    let back = plan_at(&mut scene, &mut keep, 5 * S + 1);
    assert_eq!(scene.gate(5 * S + 1), Ok(()));
    assert!(!back.posture.wipes() && !back.sitting.wipes(), "{back:?}");
    assert!(!back.posture.holds() && !back.sitting.holds(), "{back:?}");
    assert_eq!((back.posture, back.sitting), (Step::Carried, Step::Carried));
    assert_eq!(
        back.posture_line("open").unwrap(),
        "posture's window goes on: the gate opened again within 4 s on a new passing id in the same place (f1 to f3 after 2000 ms: centres 0.010 apart, within the new box's width 0.200)"
    );
    assert!(back.sitting_line("open").unwrap().starts_with(
        "the sitting's timers goes on: the gate opened again within 4 s on a new passing id"
    ));
    // Carried onto f3: f3 lost and back goes on as f3's.
    assert_eq!(
        owner_as(&mut scene, &mut keep, "f3", 6 * S).posture,
        Step::Open
    );
    scene.faces(&[], 7 * S);
    assert!(plan_at(&mut scene, &mut keep, 7 * S).posture.holds());
    let again = owner_as(&mut scene, &mut keep, "f3", 30 * S);
    assert_eq!(
        (again.posture, again.sitting),
        (Step::Resumed, Step::Resumed)
    );
}

/// The owner (`f1` at 0.4) open at 1 s, the gate closed (nobody) at 2 s,
/// and `faces` back at `at`: the plan then.
fn back_after_nobody(faces: &[(&str, f32)], at: u64) -> Plan {
    let mut scene = Scene::owner_at(0);
    let mut keep = Keep::default();
    owner(&mut scene, &mut keep, S);
    scene.faces(&[], 2 * S);
    let lost = plan_at(&mut scene, &mut keep, 2 * S);
    assert_eq!((lost.posture, lost.sitting), (Step::Began, Step::Began));
    scene.faces(faces, at);
    let back = plan_at(&mut scene, &mut keep, at);
    assert_eq!(scene.gate(at), Ok(()));
    back
}

#[test]
fn a_new_id_in_the_same_place_up_to_4_s_goes_on_and_5_s_wipes() {
    let at_4_s = back_after_nobody(&[("f3", 0.4)], 2 * S + CARRY_GAP_US);
    assert_eq!(
        (at_4_s.posture, at_4_s.sitting),
        (Step::Carried, Step::Carried)
    );
    let late = back_after_nobody(&[("f3", 0.4)], 7 * S);
    assert_eq!(
        (late.posture, late.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    assert_eq!(
        late.posture_line("open").unwrap(),
        "posture's window wiped: the gate opened again on another face than the one it was kept for (f1 to f3 after 5000 ms, over 4000 ms)"
    );
}

#[test]
fn a_new_id_far_from_the_kept_box_wipes() {
    // Centres 0.21 apart, over the new box's 0.2: another place.
    let far = back_after_nobody(&[("f3", 0.61)], 4 * S);
    assert_eq!(
        (far.posture, far.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    assert_eq!(
        far.sitting_line("open").unwrap(),
        "the sitting's timers wiped: the gate opened again on another face than the one it was kept for (f1 to f3 after 2000 ms: centres 0.210 apart, over the new box's width 0.200)"
    );
    // Just within the width still goes on.
    let near = back_after_nobody(&[("f3", 0.59)], 4 * S);
    assert_eq!((near.posture, near.sitting), (Step::Carried, Step::Carried));
}

#[test]
fn two_faces_back_wipes() {
    let two = back_after_nobody(&[("f3", 0.4), ("f4", 0.1)], 4 * S);
    assert_eq!(
        (two.posture, two.sitting),
        (Step::Wiped(Why::OtherFace), Step::Wiped(Why::OtherFace))
    );
    assert_eq!(
        two.posture_line("open").unwrap(),
        "posture's window wiped: the gate opened again on another face than the one it was kept for (2 faces in view)"
    );
}

#[test]
fn a_keep_about_a_person_never_carries_onto_a_new_id() {
    // The first builder's condition on #6543: the carry is for timers only.
    // The keep holds no kind about a person (posture's window and the
    // sitting's timers are both timers); anything kept about a person
    // keeps `Away::default`'s rule, the same id only, and is wiped by the
    // very step that carries a timer.
    let (f1, f3) = (track("f1", 0.4), track("f3", 0.41));
    let mut person = Away::default();
    let mut timer = Away::timer();
    for away in [&mut person, &mut timer] {
        assert_eq!(
            away.step(S, false, None, true, &seen(Some(&f1)), Some(1)),
            Step::Open
        );
        assert_eq!(
            away.step(2 * S, true, None, true, &seen(None), Some(0)),
            Step::Began
        );
    }
    assert_eq!(
        person.step(4 * S, false, None, true, &seen(Some(&f3)), Some(1)),
        Step::Wiped(Why::OtherFace)
    );
    assert_eq!(person.detail(), None);
    assert_eq!(
        timer.step(4 * S, false, None, true, &seen(Some(&f3)), Some(1)),
        Step::Carried
    );
    // Both of the keep's kinds are timers.
    let keep = Keep::default();
    assert!(keep.posture.carries && keep.sitting.carries);
}

#[test]
fn seat_desk_time_goes_on_across_a_carry() {
    // Desk time is the sitting's own (`desk_s`, on in the product): a
    // carry keeps the sitting, so its desk time goes on; a wipe would
    // begin a new one at 0.
    use crate::sitting::More;
    use pai_msgs::DeskWork;
    let desk = More {
        desk_work: Some(DeskWork::Computer),
        ..More::default()
    };
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    let step = |scene: &mut Scene, seat: &mut Seat, at: u64| {
        scene.renew(at);
        let inputs = scene.readings.inputs(scene.opted_in, at);
        let seen = scene.readings.on_track(at);
        let gate = crate::gate::may_request(&inputs);
        seat.step(
            &Now {
                now_us: at,
                inputs: &inputs,
                seen: &seen,
                stood_up: false,
                forgot: false,
                posture_gate: gate,
                desk: gate,
                watching: true,
            },
            &[],
            &Begin {
                arrived_us: 0,
                more: true,
                break_is_standing: false,
                stood_up_us: None,
            },
        )
    };
    let desk_s = |seat: &Seat, at: u64| seat.sitting().unwrap().doing_more(at).unwrap().desk_s;
    scene.faces(&[("f1", 0.4)], S);
    step(&mut scene, &mut seat, S);
    seat.sitting_mut().unwrap().saw_more(&desk, S);
    scene.faces(&[("f1", 0.4)], 61 * S);
    step(&mut scene, &mut seat, 61 * S);
    seat.sitting_mut().unwrap().saw_more(&desk, 61 * S);
    assert_eq!(desk_s(&seat, 61 * S), 60);
    // The slump: nobody at 64 s, a new id in the same place at 66 s.
    scene.faces(&[], 64 * S);
    assert_eq!(step(&mut scene, &mut seat, 64 * S).sitting, Step::Began);
    scene.faces(&[("f3", 0.41)], 66 * S);
    let back = step(&mut scene, &mut seat, 66 * S);
    assert_eq!(back.sitting, Step::Carried);
    assert_eq!(desk_s(&seat, 66 * S), 60, "kept across the carry");
    seat.sitting_mut().unwrap().saw_more(&desk, 121 * S);
    assert_eq!(desk_s(&seat, 121 * S), 120, "and it runs on");
}

/// Whoever sits there looks down for three seconds, leans aside, and has another passing id then, and somebody beside them: by the world's number
/// it is them, so all goes on. It wipes for another number, in the very same place too.
#[test]
fn whose_it_is_goes_by_the_worlds_number_for_them() {
    let back = [("f2", 0.7), ("f3", 0.1)];
    for (faces, whose, does) in [
        (&back[..1], &[("f2", "a")][..], Step::Resumed),
        (&back[..], &[("f2", "a"), ("f3", "b")], Step::Resumed),
        (&back[1..], &[("f3", "b")], Step::Wiped(Why::OtherFace)),
        (&[("f3", 0.4)], &[("f3", "b")], Step::Wiped(Why::OtherFace)),
        // The world has no number for one of them yet.
        (&back[..], &[("f3", "b")], Step::Kept),
    ] {
        let mut scene = Scene::owner_at(0);
        let mut keep = Keep::default();
        scene.numbers(&[("f1", "a")], S);
        owner(&mut scene, &mut keep, S);
        scene.faces(&[], 2 * S);
        scene.numbers(&[], 2 * S);
        plan(&mut scene, &mut keep, 2 * S, false, false);
        scene.faces(faces, 5 * S);
        scene.numbers(whose, 5 * S);
        let now = plan(&mut scene, &mut keep, 5 * S, false, false);
        assert_eq!(
            (now.posture, now.sitting),
            (does, does),
            "{faces:?} {whose:?}"
        );
    }
}

/// A face is in view a moment before the world has a number for it: nothing is wiped or said until it has. Is the world silent, the
/// passing id is all there is, as before.
#[test]
fn the_worlds_word_for_a_new_face_is_waited_for() {
    for (says, does) in [
        (Some("a"), Step::Resumed),
        (Some("b"), Step::Wiped(Why::OtherFace)),
        (None, Step::Wiped(Why::OtherFace)),
    ] {
        let mut scene = Scene::owner_at(0);
        let mut keep = Keep::default();
        scene.numbers(&[("f1", "a")], S);
        owner(&mut scene, &mut keep, S);
        scene.faces(&[], 2 * S);
        plan(&mut scene, &mut keep, 2 * S, false, false);
        scene.faces(&[("f2", 0.7)], 10 * S);
        if let Some(number) = says {
            scene.numbers(&[], 10 * S);
            let waits = plan(&mut scene, &mut keep, 10 * S, false, false);
            assert!(waits.sitting.holds() && waits.posture.holds());
            scene.numbers(&[("f2", number)], 11 * S);
        }
        scene.faces(&[("f2", 0.7)], 11 * S);
        let now = plan(&mut scene, &mut keep, 11 * S, false, false);
        assert_eq!(now.sitting, does, "{says:?}");
    }
}

/// Somebody leaves at 2 s and another sits down at 5 s, whom the world takes for the first by the time alone. At 11 s it knows better:
/// all begins anew, alone or beside somebody, whether they are new or were there earlier that day (World on #13038, 28 Dec). Whoever
/// had their own number and is known again after that goes on.
#[test]
fn a_number_the_world_takes_back_was_somebody_else() {
    let sat = [("f2", 0.7), ("f3", 0.1)];
    for (faces, says, does) in [
        (&sat[..1], "f2", Step::Wiped(Why::OtherFace)),
        (&sat[..], "f2", Step::Wiped(Why::OtherFace)),
        (&sat[..1], "earlier", Step::Wiped(Why::OtherFace)),
        (&sat[..], "earlier", Step::Wiped(Why::OtherFace)),
        (&sat[..1], "a", Step::Open),
    ] {
        let mut scene = Scene::owner_at(0);
        let mut keep = Keep::default();
        scene.numbers(&[("f1", "a")], S);
        owner(&mut scene, &mut keep, S);
        scene.faces(&[], 2 * S);
        plan(&mut scene, &mut keep, 2 * S, false, false);
        let mut step = |at: u64, number: &str| {
            scene.faces(faces, at);
            scene.numbers(&[("f2", number), ("f3", "b")], at);
            plan(&mut scene, &mut keep, at, false, false).sitting
        };
        assert_eq!(step(5 * S, "a"), Step::Resumed);
        assert_eq!(step(6 * S, "a"), Step::Open);
        assert_eq!(step(11 * S, says), does, "{faces:?} {says}");
        assert_eq!(step(12 * S, says), Step::Open);
        if says == "f2" {
            assert_eq!(step(20 * S, "earlier"), Step::Open, "known again");
        }
    }
}

/// They drink at 10 s and turn away at 20 s. Somebody else is alone in view from 23 s on, and at 30 s they are back, under another passing id.
/// It is still theirs. Was that one only at the back of the room, nothing was theirs who passed. Did they come to the lamp, they had one of their
/// own; and a world that doesn't say how far anybody is has nobody passed over.
#[test]
fn only_somebody_within_reach_takes_the_sitting() {
    for (near, gap) in [
        (Some(false), true),
        // They go while the other is in view already: nothing closes in between.
        (Some(false), false),
        (Some(true), true),
        (None, true),
    ] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        let mut step = |at: u64, faces: &[(&str, f32)]| {
            scene.faces(faces, at);
            match near {
                Some(near) => scene.people(
                    &[("f1", "a", true), ("f2", "b", near), ("f3", "a", near)],
                    at,
                ),
                None => scene.numbers(&[("f1", "a"), ("f2", "b"), ("f3", "a")], at),
            }
            let plan = seat_step(&mut scene, &mut seat, at, None, &[]);
            if at == 10 * S {
                let drank = pai_msgs::DoingSeen {
                    what: pai_msgs::Doing::Drinking,
                    confidence: 0.9,
                };
                seat.sitting_mut().unwrap().saw(&[drank], at);
            }
            (plan.sitting, timers(&seat, at).1)
        };
        step(S, &[("f1", 0.4)]);
        step(10 * S, &[("f1", 0.4)]);
        if gap {
            assert_eq!(step(20 * S, &[]).0, Step::Began);
        } else {
            assert_eq!(step(20 * S, &[("f1", 0.4), ("f2", 0.7)]).0, Step::Open);
        }
        for at in 23..30 {
            let passes = step(at * S, &[("f2", 0.7)]).0;
            assert_eq!(passes.holds(), near == Some(false), "{at}: {passes:?}");
        }
        let back = step(30 * S, &[("f3", 0.4)]);
        assert_eq!(back.1, 20, "{near:?} {gap} {back:?}");
    }
}

/// Whoever sits there may lean as far back as they like; and at the back of the room somebody has a sitting where nobody else has one.
#[test]
fn out_of_reach_is_no_matter_without_somebody_elses_sitting() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    for at in 1..200 {
        scene.faces(&[("f1", 0.4)], at * S);
        scene.people(&[("f1", "a", false)], at * S);
        let plan = seat_step(&mut scene, &mut seat, at * S, None, &[]);
        assert_eq!(plan.sitting, Step::Open, "{at}");
    }
    assert_eq!(seat.whose(), Some("a"));
    // They go for good, and the other stays where they are: 120 s later it is that one's.
    let mut had = None;
    for at in 200..330 {
        scene.faces(&[("f2", 0.7)], at * S);
        scene.people(&[("f2", "b", false)], at * S);
        seat_step(&mut scene, &mut seat, at * S, None, &[]);
        had = had.or((seat.whose() == Some("b")).then_some(at));
    }
    assert!(had.is_some_and(|at| (320..=322).contains(&at)), "{had:?}");
}

/// Somebody sits down a step out of reach where nobody sat; a moment later their print says they were here before, and the world gives them
/// their earlier number. It is the same face, and it goes on.
#[test]
fn whoever_sits_there_and_is_known_a_moment_later_is_not_passed_over() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    for at in 1..60 {
        let number = if at < 5 { "f1" } else { "earlier" };
        scene.faces(&[("f1", 0.4)], at * S);
        scene.people(&[("f1", number, false)], at * S);
        let plan = seat_step(&mut scene, &mut seat, at * S, None, &[]);
        assert_eq!(plan.sitting, Step::Open, "{at}");
    }
    assert_eq!(seat.whose(), Some("earlier"));
}

/// Taken for whoever left while still far off, and known better before they are at the lamp: nothing of the other's is theirs (first-hey on
/// #13080, 29 Dec).
#[test]
fn a_number_taken_back_at_the_back_of_the_room_is_wiped_too() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    let mut wiped = false;
    for (at, face, number, near) in [
        (1, "f1", "a", true),
        (10, "f1", "a", true),
        (20, "", "", false),
        (21, "f2", "a", false),
        (22, "f2", "a", false),
        (23, "f2", "b", false),
        (24, "f2", "b", false),
        (26, "f2", "b", true),
    ] {
        if face.is_empty() {
            scene.faces(&[], at * S);
        } else {
            scene.faces(&[(face, 0.4)], at * S);
            scene.people(&[(face, number, near)], at * S);
        }
        wiped |= seat_step(&mut scene, &mut seat, at * S, None, &[])
            .sitting
            .wipes();
    }
    assert!(wiped, "what was a's is b's now");
}

/// Two at the lamp; `a` drank at 10 s and gets up at 20 s, `b` stays. What `a` did is not `b`'s, and it is `a`'s again if they are alone there within
/// the 120 s: `b` keeps their own then too. After that both begin anew.
#[test]
fn whoever_takes_the_place_has_their_own_times_and_the_first_one_keeps_theirs() {
    for (back_at, theirs) in [(60, true), (150, false)] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        let mut step = |at: u64, faces: &[(&str, f32)], drinks: bool| {
            scene.faces(faces, at * S);
            scene.people(
                &[("f1", "a", true), ("f2", "b", true), ("f3", "a", true)],
                at * S,
            );
            let plan = seat_step(&mut scene, &mut seat, at * S, None, &[]);
            if drinks {
                let drank = pai_msgs::DoingSeen {
                    what: pai_msgs::Doing::Drinking,
                    confidence: 0.9,
                };
                seat.sitting_mut().unwrap().saw(&[drank], at * S);
            }
            (plan.sitting, timers(&seat, at * S).1)
        };
        step(1, &[("f1", 0.4)], false);
        step(10, &[("f1", 0.4)], true);
        assert_eq!(
            step(19, &[("f1", 0.4), ("f2", 0.7)], false),
            (Step::Open, 9)
        );
        let taken = step(20, &[("f2", 0.7)], false);
        assert_eq!(
            taken,
            (Step::Wiped(Why::HandedOn), 0),
            "b sat down just now"
        );
        for at in 21..back_at {
            let (plan, drank) = step(at, &[("f2", 0.7)], at == 30);
            assert_eq!(plan, Step::Open, "{at}");
            assert_eq!(
                drank,
                (at - if at > 30 { 30 } else { 20 }) as u32 * u32::from(at != 30),
                "{at}"
            );
        }
        // Back, under another passing id.
        let (plan, drank) = step(back_at, &[("f3", 0.4)], false);
        assert_eq!(plan, Step::Wiped(Why::HandedOn));
        assert_eq!(drank, if theirs { back_at as u32 - 10 } else { 0 });
        let (_, drank) = step(back_at + 5, &[("f2", 0.7)], false);
        assert_eq!(drank, back_at as u32 + 5 - 30, "b's own");
    }
}

/// The picture was empty in between: the first one's is theirs again all the same. A stand-up leaves nobody's aside.
#[test]
fn what_is_set_aside_goes_with_a_stand_up() {
    for (stood_up, drank_s_ago) in [(None, 40), (Some(40 * S), 0)] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        let mut last = 0;
        for (at, face) in [
            (1, "f1"),
            (10, "f1"),
            (20, ""),
            (30, "f2"),
            (31, "f2"),
            (40, "f2"),
            (41, "f2"),
            (50, "f3"),
        ] {
            if face.is_empty() {
                scene.faces(&[], at * S);
            } else {
                scene.faces(&[(face, 0.4)], at * S);
            }
            scene.people(
                &[("f1", "a", true), ("f2", "b", true), ("f3", "a", true)],
                at * S,
            );
            seat_step(&mut scene, &mut seat, at * S, stood_up, &[]);
            if at == 10 {
                let drank = pai_msgs::DoingSeen {
                    what: pai_msgs::Doing::Drinking,
                    confidence: 0.9,
                };
                seat.sitting_mut().unwrap().saw(&[drank], at * S);
            }
            last = timers(&seat, at * S).1;
        }
        assert_eq!(last, drank_s_ago, "{stood_up:?}");
    }
}

/// The picture is ahead of the world by a second or more. `a` drank at 10 s; at 20 s `b` is there alone, and the world still names `a`; at 40 s `a` is back
/// under a new face, whose number comes late, or is that face's own at first. Each has their own all the same, and nothing is said until it's known
/// whose it is (Rooms 16 on #13080, 29 Dec).
#[test]
fn a_number_that_comes_late_gives_nobody_anothers_times() {
    for late in [0, 1, 3] {
        for itself_first in [false, true] {
            let mut scene = Scene::owner_at(0);
            let mut seat = Seat::default();
            let mut drank = [0; 60];
            for at in 1..60 {
                let (face, whose) = match at {
                    1..20 => ("f1", Some("a")),
                    20..40 => ("f2", (at >= 20 + late).then_some("b")),
                    _ => (
                        "f3",
                        match at >= 40 + late {
                            true => Some("a"),
                            false => itself_first.then_some("f3"),
                        },
                    ),
                };
                scene.faces(&[(face, 0.4)], at * S);
                scene.people(
                    &[(
                        if whose.is_some() { face } else { "gone" },
                        whose.unwrap_or("a"),
                        true,
                    )],
                    at * S,
                );
                let plan = seat_step(&mut scene, &mut seat, at * S, None, &[]);
                if at == 40 + late {
                    assert!(plan.timers_changed(), "publish the restored sitting");
                }
                if at > 40 + late {
                    assert!(!plan.timers_changed(), "only once");
                }
                assert!(whose.is_some() || plan.sitting.holds(), "{at}: {plan:?}");
                if at == 10 {
                    let drank = pai_msgs::DoingSeen {
                        what: pai_msgs::Doing::Drinking,
                        confidence: 0.9,
                    };
                    seat.sitting_mut().unwrap().saw(&[drank], at * S);
                }
                drank[at as usize] = timers(&seat, at * S).1;
            }
            let case = format!("{late} s late, itself first {itself_first}");
            assert!(
                drank[25] <= 5,
                "b has nothing of a's, {case}: {}",
                drank[25]
            );
            assert_eq!(drank[50], 40, "a has their own again, {case}");
        }
    }
}

/// `a` drank at 6 s, and at 20 s `b` is there alone, whom the world hasn't numbered. Then the world is silent for 4 s, so that its last word runs out:
/// that tells nobody who `b` is, and all stays unsaid until it speaks again. So it is after an empty picture too (Rooms 16 on #13080, 29 Dec).
#[test]
fn a_world_that_falls_silent_hands_nothing_on() {
    for empty_ms in [0, 500] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        for tick in 1..300 {
            let at = tick * S / 10;
            let b_is_here = at >= 20 * S + empty_ms * 1000;
            match (at < 20 * S, b_is_here) {
                (true, _) => scene.faces(&[("f1", 0.4)], at),
                (_, true) => unlike(&mut scene, "f2", "f1", at),
                _ => scene.faces(&[], at),
            }
            if at < 21 * S {
                scene.people(&[("f1", "a", true)], at);
            } else if at >= 25 * S {
                scene.people(&[("f2", "b", true)], at);
            }
            let plan = seat_step(&mut scene, &mut seat, at, None, &[]).sitting;
            if at == 6 * S {
                let drank = pai_msgs::DoingSeen {
                    what: pai_msgs::Doing::Drinking,
                    confidence: 0.9,
                };
                seat.sitting_mut().unwrap().saw(&[drank], at);
            }
            if (20 * S..25 * S).contains(&at) {
                assert!(plan.holds(), "{empty_ms} {at}: {plan:?}");
            }
        }
        let own = timers(&seat, 29 * S + 900_000);
        assert_eq!(own, (9, 9, 9), "since b sat down, gap {empty_ms} ms");
    }
}

/// The 120 s of what is set aside count from when it was last open, not from when the world said whose the new face is.
#[test]
fn what_is_set_aside_lasts_from_when_they_were_last_there() {
    for (back_ms, theirs) in [(119_500, true), (120_100, false)] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        let back = 20 * S + back_ms * 1000;
        for tick in 1..=back / 100_000 {
            let at = tick * 100_000;
            let (face, number) = match at {
                _ if at < 20 * S => ("f1", "a"),
                _ if at < 21 * S => ("f2", ""),
                _ if at < back => ("f2", "b"),
                _ => ("f3", "a"),
            };
            scene.faces(&[(face, 0.4)], at);
            let known = if number.is_empty() {
                ("f1", "a")
            } else {
                (face, number)
            };
            scene.people(&[(known.0, known.1, true)], at);
            seat_step(&mut scene, &mut seat, at, None, &[]);
            if at == 6 * S {
                let drank = pai_msgs::DoingSeen {
                    what: pai_msgs::Doing::Drinking,
                    confidence: 0.9,
                };
                seat.sitting_mut().unwrap().saw(&[drank], at);
            }
        }
        let own = timers(&seat, back).1;
        assert_eq!(own > 100, theirs, "{back_ms}: {own}");
    }
}

/// The room's clock runs through an empty picture. The second sitter
/// starts fresh, and the first still has their own time on coming back.
#[test]
fn another_sitter_after_a_gap_starts_at_their_own_arrival() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    for at in [599, 600] {
        scene.faces(&[("f1", 0.4)], at * S);
        scene.numbers(&[("f1", "a")], at * S);
        seat_step(&mut scene, &mut seat, at * S, None, &[]);
    }
    assert_eq!(timers(&seat, 600 * S), (600, 600, 600));
    scene.faces(&[], 601 * S);
    scene.numbers(&[], 601 * S);
    seat_step(&mut scene, &mut seat, 601 * S, None, &[]);

    unlike(&mut scene, "f2", "f1", 604 * S);
    scene.numbers(&[("f2", "b")], 604 * S);
    seat_step(&mut scene, &mut seat, 604 * S, None, &[]);
    assert_eq!(seat.whose(), Some("b"));
    assert_eq!(timers(&seat, 604 * S), (0, 0, 0));

    scene.faces(&[("f3", 0.4)], 605 * S);
    scene.numbers(&[("f3", "a")], 605 * S);
    seat_step(&mut scene, &mut seat, 605 * S, None, &[]);
    assert_eq!(timers(&seat, 605 * S), (605, 605, 605));
}

fn unlike(scene: &mut Scene, id: &str, previous: &str, at: u64) {
    let mut faces = pai_msgs::FacesAged {
        faces: pai_msgs::Faces {
            faces: vec![crate::scene::face(id, 0.4)],
        },
        age_ms: None,
        again: Default::default(),
        unlike: Default::default(),
    };
    faces
        .unlike
        .insert(id.to_owned(), vec![previous.to_owned()]);
    scene.readings.tracked(&faces, at);
}

#[test]
fn a_missed_look_during_the_wait_keeps_the_first_look_of_that_face_only() {
    for before in [false, true] {
        for back in ["f2", "f3"] {
            let mut scene = Scene::owner_at(0);
            let mut seat = Seat::default();
            for at in [599, 600] {
                scene.faces(&[("f1", 0.4)], at * S);
                scene.numbers(&[("f1", "a")], at * S);
                seat_step(&mut scene, &mut seat, at * S, None, &[]);
            }
            if before {
                scene.faces(&[], 601 * S);
                seat_step(&mut scene, &mut seat, 601 * S, None, &[]);
            }
            scene.faces(&[("f2", 0.4)], 602 * S);
            scene.numbers(&[], 602 * S);
            assert!(
                seat_step(&mut scene, &mut seat, 602 * S, None, &[])
                    .sitting
                    .holds()
            );
            scene.faces(&[], 603 * S);
            seat_step(&mut scene, &mut seat, 603 * S, None, &[]);
            unlike(&mut scene, back, "f1", 604 * S);
            scene.numbers(&[(back, "b")], 604 * S);
            seat_step(&mut scene, &mut seat, 604 * S, None, &[]);
            let age = if back == "f2" { 2 } else { 0 };
            assert_eq!(timers(&seat, 604 * S), (age, age, age));
        }
    }
}

#[test]
fn after_a_gap_a_new_number_alone_does_not_restart_the_desk_clock() {
    let mut scene = Scene::owner_at(0);
    let mut seat = Seat::default();
    for at in [2999, 3000] {
        scene.faces(&[("f1", 0.4)], at * S);
        scene.numbers(&[("f1", "a")], at * S);
        seat_step(&mut scene, &mut seat, at * S, None, &[]);
    }
    scene.faces(&[], 3001 * S);
    seat_step(&mut scene, &mut seat, 3001 * S, None, &[]);
    scene.faces(&[("f2", 0.4)], 3004 * S);
    scene.numbers(&[("f2", "b")], 3004 * S);
    seat_step(&mut scene, &mut seat, 3004 * S, None, &[]);
    assert_eq!(timers(&seat, 3004 * S), (3004, 3004, 3004));
    unlike(&mut scene, "f2", "f1", 3006 * S);
    scene.numbers(&[("f2", "b")], 3006 * S);
    assert!(seat_step(&mut scene, &mut seat, 3006 * S, None, &[]).timers_changed());
    assert_eq!(timers(&seat, 3006 * S), (2, 2, 2));
    assert!(!seat_step(&mut scene, &mut seat, 3007 * S, None, &[]).timers_changed());
}

#[test]
fn a_number_withdrawn_across_an_empty_look_keeps_each_drink_with_its_sitter() {
    for different in [false, true] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        for at in [580, 590] {
            scene.faces(&[("f1", 0.4)], at * S);
            scene.numbers(&[("f1", "f1")], at * S);
            seat_step(&mut scene, &mut seat, at * S, None, &[]);
        }
        let drink = pai_msgs::DoingSeen {
            what: pai_msgs::Doing::Drinking,
            confidence: 0.9,
        };
        seat.sitting_mut().unwrap().saw(&[drink], 590 * S);
        scene.faces(&[("f2", 0.4)], 600 * S);
        scene.numbers(&[("f2", "f1")], 600 * S);
        seat_step(&mut scene, &mut seat, 600 * S, None, &[]);
        scene.faces(&[], 601 * S);
        scene.numbers(&[], 601 * S);
        seat_step(&mut scene, &mut seat, 601 * S, None, &[]);
        if different {
            unlike(&mut scene, "f2", "f1", 602 * S);
        } else {
            scene.faces(&[("f2", 0.4)], 602 * S);
        }
        scene.numbers(&[("f2", "f2")], 602 * S);
        seat_step(&mut scene, &mut seat, 602 * S, None, &[]);
        let age = if different { 2 } else { 602 };
        assert_eq!(timers(&seat, 602 * S), (age, age, age));
        assert_eq!(seat.sitting().unwrap().doing(602 * S).seen, None);
        scene.faces(&[("f3", 0.4)], 603 * S);
        scene.numbers(&[("f3", "f1")], 603 * S);
        seat_step(&mut scene, &mut seat, 603 * S, None, &[]);
        assert_eq!(timers(&seat, 603 * S), (603, 13, 603));
    }
}

/// What was seen of desk work is gone with a no, of who sits there and of who is back soon after
/// somebody else sat there. With a yes throughout it is kept, for both.
#[test]
fn a_no_forgets_what_more_was_seen_of_who_is_there_and_who_is_set_aside() {
    use crate::sitting::More;
    let desk = More {
        desk_work: Some(pai_msgs::DeskWork::Computer),
        ..More::default()
    };
    for (no_at, kept) in [(None, true), (Some(8), false), (Some(24), false)] {
        let mut scene = Scene::owner_at(0);
        let mut seat = Seat::default();
        for s in 1..=32 {
            let at = s * S;
            let (face, number) = match s {
                ..20 => ("f1", "a"),
                20..30 => ("f2", "b"),
                _ => ("f3", "a"),
            };
            scene.opted_in = no_at != Some(s);
            scene.faces(&[(face, 0.4)], at);
            scene.people(&[(face, number, true)], at);
            scene.renew(at);
            let inputs = scene.readings.inputs(scene.opted_in, at);
            let seen = scene.readings.on_track(at);
            let desk_gate = crate::gate::may_request(&Inputs {
                opted_in: true,
                ..inputs
            });
            seat.step(
                &Now {
                    now_us: at,
                    inputs: &inputs,
                    seen: &seen,
                    stood_up: false,
                    forgot: false,
                    posture_gate: crate::gate::may_request(&inputs),
                    desk: desk_gate,
                    watching: true,
                },
                &[],
                &Begin {
                    arrived_us: 0,
                    more: true,
                    break_is_standing: false,
                    stood_up_us: None,
                },
            );
            if (2..=6).contains(&s) {
                seat.sitting_mut().unwrap().saw_more(&desk, at);
            }
        }
        assert_eq!(seat.whose(), Some("a"), "{no_at:?}: theirs again");
        let more = seat.sitting().unwrap().doing_more(32 * S).unwrap();
        assert_eq!(more.desk_s > 0, kept, "{no_at:?}: {more:?}");
    }
}
