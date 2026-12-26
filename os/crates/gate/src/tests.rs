use super::*;

/// A gate whose mute was read and is none, as `main` starts it on a lamp no
/// person muted.
fn read_unmuted() -> Gate {
    let mut gate = Gate::new();
    gate.muted(Mute::Open);
    gate
}
use pai_msgs::{ClockStamp, ControlFault, HoldTier, PrivacySwitch};

fn stamp(sequence: u64, at_us: u64) -> ClockStamp {
    ClockStamp {
        clock_id: "boot".into(),
        at_us,
        sequence,
    }
}

/// A slide reading: `Some(closed)` for a level, `None` for a fault.
fn switch(closed: Option<bool>) -> PrivacySwitch {
    match closed {
        Some(closed) => PrivacySwitch {
            stamp: stamp(1, 10),
            reader_session_id: "reader".into(),
            muted: Some(closed),
            fault: None,
        },
        None => PrivacySwitch {
            stamp: stamp(0, 0),
            reader_session_id: "reader".into(),
            muted: None,
            fault: Some(ControlFault::Stale),
        },
    }
}

fn controls(privacy: Option<PrivacySwitch>, no_privacy_slide: bool) -> ControlsState {
    ControlsState {
        stamp: stamp(1, 10),
        session_id: "controls".into(),
        enabled: true,
        ready: true,
        fault: None,
        buttons: Vec::new(),
        head_active: false,
        base_ready: true,
        base_held_us: None,
        base_tier: HoldTier::None,
        latest_stop: None,
        latest_mute: None,
        event_sequence: 0,
        rejected_inputs: 0,
        privacy,
        no_privacy_slide,
    }
}

const S: u64 = 1_000_000;

fn shut_why(gate: &Gate, now_us: u64) -> Option<String> {
    let senses = gate.senses(now_us);
    assert!(senses.check().is_ok(), "{senses:?}");
    (!senses.open).then(|| senses.why.unwrap())
}

#[test]
fn the_senses_are_shut_until_the_controls_are_heard() {
    assert_eq!(shut_why(&read_unmuted(), 0).as_deref(), Some("unknown"));
}

#[test]
fn a_closed_slide_shuts_the_senses_and_opening_it_opens_them() {
    let mut gate = read_unmuted();
    gate.controls(&controls(Some(switch(Some(true))), false), S);
    assert_eq!(shut_why(&gate, S).as_deref(), Some("slide"));
    gate.controls(&controls(Some(switch(Some(false))), false), 2 * S);
    assert_eq!(shut_why(&gate, 2 * S), None);
}

#[test]
fn a_seen_slide_that_goes_silent_shuts_the_senses() {
    let mut gate = read_unmuted();
    gate.controls(&controls(Some(switch(Some(false))), false), S);
    assert_eq!(shut_why(&gate, S + CONTROLS_GONE_US - 1), None);
    assert_eq!(
        shut_why(&gate, S + CONTROLS_GONE_US).as_deref(),
        Some("controls_gone")
    );
}

#[test]
fn a_seen_slide_that_fails_or_goes_unsaid_shuts_the_senses() {
    let mut gate = read_unmuted();
    gate.controls(&controls(Some(switch(Some(false))), false), S);
    gate.controls(&controls(Some(switch(None)), false), 2 * S);
    assert_eq!(shut_why(&gate, 2 * S).as_deref(), Some("slide_fault"));
    gate.controls(&controls(None, false), 3 * S);
    assert_eq!(shut_why(&gate, 3 * S).as_deref(), Some("slide_unsaid"));
}

#[test]
fn a_fault_before_any_level_keeps_the_senses_shut() {
    let mut gate = read_unmuted();
    gate.controls(&controls(Some(switch(None)), false), S);
    assert_eq!(shut_why(&gate, S).as_deref(), Some("slide_fault"));
}

#[test]
fn a_lamp_built_without_a_slide_says_open_with_no_slide() {
    let mut gate = read_unmuted();
    gate.controls(&controls(None, true), S);
    for now in [S, 10 * S] {
        let senses = gate.senses(now);
        assert!(senses.open && senses.check().is_ok());
        assert_eq!(senses.why.as_deref(), Some("no_slide"));
    }
}

#[test]
fn a_slide_the_voice_reads_keeps_the_senses_shut() {
    // The controls don't read the slide: the voice does, and may be muted.
    let mut gate = read_unmuted();
    gate.controls(&controls(None, false), S);
    assert_eq!(shut_why(&gate, S).as_deref(), Some("slide_elsewhere"));
}

#[test]
fn a_lamp_nobody_stopped_holds_nothing() {
    let hold = read_unmuted().hold(0);
    assert!(hold.scopes.is_empty() && hold.check().is_ok());
}

/// Contract 0.19: until the mute is read, the senses stay shut (`unknown`),
/// even with the slide open; a person's mute and a person putting the lamp
/// to sleep shut them whatever the slide says, each with its own why; a lift
/// opens them again.
#[test]
fn a_persons_mute_shuts_the_senses_whatever_the_slide_says() {
    let open_slide = controls(Some(switch(Some(false))), false);
    let mut gate = Gate::new();
    gate.controls(&open_slide, 100);
    assert_eq!(gate.senses(100).why.as_deref(), Some("unknown"));
    gate.muted(Mute::Muted);
    let shut = gate.senses(100);
    assert_eq!((shut.open, shut.why.as_deref()), (false, Some("muted")));
    gate.muted(Mute::PutToSleep);
    assert_eq!(gate.senses(100).why.as_deref(), Some("put_to_sleep"));
    gate.muted(Mute::Open);
    assert!(gate.senses(100).open);
    // A lamp built without a slide: the mute is the only thing that closes it.
    let mut gate = Gate::new();
    gate.controls(&controls(None, true), 100);
    gate.muted(Mute::Muted);
    assert_eq!(gate.senses(100).why.as_deref(), Some("muted"));
    // The slide closed and the lamp muted: the slide's why comes first.
    let mut gate = Gate::new();
    gate.controls(&controls(Some(switch(Some(true))), false), 100);
    gate.muted(Mute::Muted);
    assert_eq!(gate.senses(100).why.as_deref(), Some("slide"));
}

/// Contract 0.19: no record is no mute; a record that can't be read is a
/// mute; until the carry-over is marked done, the voice's old record is read
/// too, and a mute there is a mute; once it is, only the gate's own counts.
#[test]
fn the_mute_is_read_from_the_gates_record_and_the_voices_until_carried_over() {
    let dir = tempfile::tempdir().unwrap();
    let voice = dir.path().join("voice-record.json");
    let gate = dir.path().join("gate");
    std::fs::create_dir(&gate).unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Open);
    // The voice's record of today's builds, muted or put to sleep.
    std::fs::write(
        &voice,
        r#"{"version":1,"clock_id":"b","muted":true,"through_us":5}"#,
    )
    .unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Muted);
    std::fs::write(
        &voice,
        r#"{"version":1,"clock_id":"b","muted":true,"through_us":5,"reason":"sleep"}"#,
    )
    .unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::PutToSleep);
    std::fs::write(&voice, "not a record").unwrap();
    assert_eq!(
        mute::load(&gate, &voice),
        Mute::Muted,
        "unreadable is a mute"
    );
    // Carried over: the voice's record no longer counts.
    std::fs::write(gate.join(mute::CARRIED), "").unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Open);
    // The gate's own record, kept and read back.
    let record = |muted: bool, sleep: bool| mute::Record {
        version: 1,
        muted,
        sleep,
        muted_by: sleep.then(|| "sleep".to_owned()),
        control: false,
        by: "button".into(),
        at_ms: 1,
    };
    mute::keep(&gate, &record(true, false)).unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Muted);
    mute::keep(&gate, &record(true, true)).unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::PutToSleep);
    // The restart guard's mute is kept apart, and still a mute.
    let guard = mute::Record {
        muted_by: Some("restart_guard".into()),
        ..record(true, false)
    };
    mute::keep(&gate, &guard).unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Muted);
    mute::keep(&gate, &record(false, false)).unwrap();
    assert_eq!(mute::load(&gate, &voice), Mute::Open);
    std::fs::write(gate.join(mute::FILE), "{").unwrap();
    assert_eq!(
        mute::load(&gate, &voice),
        Mute::Muted,
        "unreadable is a mute"
    );
}

fn voice_mute(muted: bool, sleep: bool, control: bool) -> pai_msgs::VoiceMute {
    use pai_msgs::{MuteReason, MutedBy};
    pai_msgs::VoiceMute {
        muted,
        reason: (muted && sleep).then_some(MuteReason::Sleep),
        muted_by: (muted && sleep).then_some(MutedBy::Sleep),
        control: muted && control,
        hears_name: false,
    }
}

/// Contract 0.27 (Scholes's conditions on #11876): the gate keeps a change
/// of `voice/mute`, never the second's republish; a restarted voice saying
/// its mute again is no change, so no lift is ever kept; a paired computer's
/// hold is a person's mute; a sleep is a sleep; a lift opens.
#[test]
fn following_voice_mute_takes_its_edges_only() {
    let mut follow = mute::Follow::from(None);
    assert_eq!(
        follow
            .said(&voice_mute(false, false, false), 1)
            .map(|r| r.mute()),
        None,
        "no mute, as kept"
    );
    assert_eq!(
        follow
            .said(&voice_mute(true, false, false), 2)
            .map(|r| r.mute()),
        Some(Mute::Muted)
    );
    assert_eq!(
        follow
            .said(&voice_mute(true, false, false), 3)
            .map(|r| r.mute()),
        None,
        "the republish"
    );
    let dir = tempfile::tempdir().unwrap();
    follow.keep_in(dir.path()).unwrap();
    assert!(follow.kept().muted);
    // pai-voice restarted while muted: it says nothing until it has read its
    // record, then the same mute: nothing changes, nothing is kept.
    let mut after = mute::Follow::from(mute::read(dir.path()));
    assert_eq!(
        after
            .said(&voice_mute(true, false, false), 9)
            .map(|r| r.mute()),
        None
    );
    after.keep_in(dir.path()).unwrap();
    assert!(mute::read(dir.path()).unwrap().muted, "never a lift");
    // A paired computer's hold, and a sleep.
    assert_eq!(
        after
            .said(&voice_mute(true, false, true), 10)
            .map(|r| r.mute()),
        Some(Mute::Muted)
    );
    assert_eq!(
        after
            .said(&voice_mute(true, true, false), 11)
            .map(|r| r.mute()),
        Some(Mute::PutToSleep)
    );
    // A person's lift.
    assert_eq!(
        after
            .said(&voice_mute(false, false, false), 12)
            .map(|r| r.mute()),
        Some(Mute::Open)
    );
    after.keep_in(dir.path()).unwrap();
    assert_eq!(mute::load(dir.path(), &dir.path().join("none")), Mute::Open);
}

/// Contract 0.19: the root step carries the voice's record over once: a
/// mute stays a mute, a sleep a sleep, one that can't be read is a mute,
/// none leaves no mute, and a second run changes nothing.
#[test]
fn the_voices_record_is_carried_over_once() {
    let dir = tempfile::tempdir().unwrap();
    let voice = dir.path().join("record.json");
    let gate = |name: &str| {
        let gate = dir.path().join(name);
        std::fs::create_dir(&gate).unwrap();
        gate
    };
    let muted = gate("muted");
    std::fs::write(
        &voice,
        r#"{"version":1,"clock_id":"b","muted":true,"through_us":5}"#,
    )
    .unwrap();
    assert!(mute::carry_over(&muted, &voice).unwrap());
    assert!(muted.join(mute::CARRIED).exists());
    assert_eq!(mute::load(&muted, &voice), Mute::Muted);
    // Done once: the voice's record no longer counts, and nothing is redone.
    std::fs::write(
        &voice,
        r#"{"version":1,"clock_id":"b","muted":false,"through_us":6}"#,
    )
    .unwrap();
    assert!(!mute::carry_over(&muted, &voice).unwrap());
    assert_eq!(mute::load(&muted, &voice), Mute::Muted);
    let asleep = gate("asleep");
    std::fs::write(
        &voice,
        r#"{"version":1,"clock_id":"b","muted":true,"through_us":5,"reason":"sleep"}"#,
    )
    .unwrap();
    mute::carry_over(&asleep, &voice).unwrap();
    assert_eq!(mute::load(&asleep, &voice), Mute::PutToSleep);
    let unreadable = gate("unreadable");
    std::fs::write(&voice, "{").unwrap();
    mute::carry_over(&unreadable, &voice).unwrap();
    let record = mute::read(&unreadable).unwrap();
    assert_eq!(
        (record.muted, record.muted_by.as_deref()),
        (true, Some("unreadable"))
    );
    // An empty credential, and the unit's blank one (one newline, as
    // `SetCredential=voice-mute:\n` gives when the voice has no record): no
    // mute, before the carry-over and after it.
    for (name, blank) in [("empty", ""), ("blank", "\n")] {
        let folder = gate(name);
        std::fs::write(&voice, blank).unwrap();
        assert_eq!(mute::load(&folder, &voice), Mute::Open, "{name}");
        mute::carry_over(&folder, &voice).unwrap();
        assert!(mute::read(&folder).is_none(), "{name}");
        assert_eq!(mute::load(&folder, &voice), Mute::Open, "{name}");
    }
    // A mark that is a dangling link counts as done, and nothing is made
    // through it: the carry-over never writes where a link points.
    let linked = gate("linked");
    let target = dir.path().join("target-of-link");
    std::os::unix::fs::symlink(&target, linked.join(mute::CARRIED)).unwrap();
    assert!(!mute::carry_over(&linked, &voice).unwrap());
    assert!(!target.exists());
    let none = gate("none");
    mute::carry_over(&none, &dir.path().join("absent.json")).unwrap();
    assert!(none.join(mute::CARRIED).exists());
    assert!(mute::read(&none).is_none());
    assert_eq!(mute::load(&none, &voice), Mute::Open);
}

/// Contract 0.27 on the bus: a gate that starts after the mute was said
/// (killed, muted on the button, started) is muted by the voice's next
/// once-a-second republish, live and writer-checked: a writer-checked
/// subscriber never reads the kept file, which any group member may write.
/// One from a writer other than `pai-voice.service` is passed over.
#[test]
fn the_gate_follows_only_the_voices_kept_mute() {
    use pai_bus::{Bus, service::Caller};
    use pai_msgs::VoiceMute;
    use std::time::Duration;
    let root = tempfile::Builder::new()
        .prefix("gvm")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path().join("bus")).unwrap();
    let mut voice = bus
        .publisher_declared(VoiceMute::TOPIC, &VoiceMute::declaration(), "voice")
        .unwrap();
    let muted = voice_mute(true, false, false);
    // Muted on the button while no gate runs.
    voice.publish_json(pai_bus::monotonic_us(), &muted).unwrap();
    let named = |unit: &'static str| -> pai_bus::Namer {
        Box::new(move |_| {
            Some(Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.into()),
            })
        })
    };
    let mut heard_from = |unit: &'static str| -> Option<VoiceMute> {
        let mut gate = bus
            .subscribe_from_naming(
                VoiceMute::TOPIC,
                "gate",
                VoiceMute::TYPE,
                mute::VOICE,
                named(unit),
            )
            .unwrap();
        // The voice's republishes, as each second on a lamp, until heard.
        for _ in 0..20 {
            voice.publish_json(pai_bus::monotonic_us(), &muted).unwrap();
            if let Some(message) = gate.recv(Duration::from_millis(100)).unwrap() {
                return message.parse::<VoiceMute>().ok();
            }
        }
        None
    };
    // The gate starts: the voice's republish is its first message.
    let said = heard_from("pai-voice.service").expect("the voice's mute");
    let mut follow = mute::Follow::from(None);
    assert_eq!(follow.said(&said, 2).map(|r| r.mute()), Some(Mute::Muted));
    // Another writer's is never taken.
    assert_eq!(heard_from("pai-cloud.service"), None);
}

use pai_msgs::{
    CallKind, CallVerdict, Called, CalledWhy, ControlGesture, ControlIntent, ControlSource,
    GateStop, Gesture, StopBy,
};

/// `pai-call`'s verdict on `line` (empty: none), of `kind`, said at `at_us`.
fn judged(line: &str, kind: Option<CallKind>, at_us: u64) -> CallVerdict {
    CallVerdict {
        line: line.into(),
        called: Called {
            open: false,
            why: None,
        },
        score: None,
        waited_ms: 300,
        at_us,
        kind,
        unsure: false,
        settled: false,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        again: None,
    }
}

/// A press the controls read as a stop, numbered `sequence`.
fn pressed(sequence: u64, enabled: bool) -> ControlsState {
    let mut state = controls(Some(switch(Some(false))), false);
    state.latest_stop = Some(ControlGesture {
        stamp: stamp(sequence, 10),
        session_id: "controls".into(),
        source: ControlSource::Button,
        name: "button".into(),
        gesture: Gesture::Tap,
        intent: ControlIntent::Stop,
        duration_us: 80_000,
        released_us: 10,
        enabled,
    });
    state
}

fn held(gate: &Gate, now_us: u64) -> (Vec<String>, Option<String>) {
    let hold = gate.hold(now_us);
    assert!(hold.check().is_ok(), "{hold:?}");
    (hold.scopes, hold.why)
}

const HOLDS_US: u64 = GateStop::HOLDS.as_micros() as u64;
const FRESH_US: u64 = GateStop::FRESH.as_micros() as u64;

#[test]
fn a_line_judged_a_stop_is_said_once_and_holds_everything() {
    let mut gate = read_unmuted();
    let stop = gate
        .verdict(
            &judged("line-1", Some(CallKind::Stop), 10 * S),
            10 * S + 1_000,
        )
        .unwrap();
    assert_eq!(
        stop,
        GateStop {
            id: "line-1".into(),
            by: StopBy::Said,
            at_us: 10 * S + 1_000,
            // As it was heard, not as it was read here.
            said_us: Some(10 * S),
        }
    );
    assert!(stop.check().is_ok() && stop.fresh(10 * S + 1_000));
    assert!(!stop.fresh(10 * S + 1_000 + FRESH_US));
    // The kept verdict read again is no second stop.
    assert_eq!(
        gate.verdict(
            &judged("line-1", Some(CallKind::Stop), 10 * S),
            10 * S + 2_000
        ),
        None
    );
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    assert_eq!(held(&gate, 10 * S + 1_000), all);
    assert_eq!(held(&gate, 10 * S + HOLDS_US), all);
    assert_eq!(held(&gate, 10 * S + 1_000 + HOLDS_US), all);
    // A press between, then the line's verdict read again: still one stop.
    assert!(gate.controls(&pressed(1, true), 11 * S).is_none());
    assert!(gate.controls(&pressed(2, true), 11 * S).is_some());
    assert_eq!(
        gate.verdict(&judged("line-1", Some(CallKind::Stop), 11 * S), 11 * S),
        None
    );
    // The next line's stop is its own.
    assert_eq!(
        gate.verdict(&judged("line-2", Some(CallKind::Stop), 20 * S), 20 * S)
            .map(|stop| stop.id),
        Some("line-2".to_owned())
    );
}

/// After a stop the lamp stays quiet until someone speaks to it (the PM's
/// 23:07 on #12464), however long that is; its first 3 s hold whatever comes.
#[test]
fn a_stop_holds_until_the_lamp_is_spoken_to() {
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    let called = |line: &str, kind: Option<CallKind>, at_us: u64| CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        ..judged(line, kind, at_us)
    };
    let start = Some(CallKind::Start);
    let stopped = || {
        let mut gate = read_unmuted();
        let stop = judged("line-1", Some(CallKind::Stop), 10 * S);
        assert!(gate.verdict(&stop, 10 * S).is_some());
        gate
    };
    // Long after, with only talk that isn't for the lamp: still held.
    let mut gate = stopped();
    gate.verdict(&judged("line-2", None, 20 * S), 20 * S);
    assert_eq!(held(&gate, 600 * S), all);
    // Spoken to: held no more.
    gate.verdict(&called("line-3", start, 601 * S), 601 * S);
    assert_eq!(held(&gate, 601 * S), (vec![], None));
    // Spoken to at once: the first 3 s still hold.
    let mut gate = stopped();
    gate.verdict(&called("line-2", None, 11 * S), 11 * S);
    assert_eq!(held(&gate, 11 * S), all);
    assert_eq!(held(&gate, 10 * S + HOLDS_US), (vec![], None));
    // "Stop, what time is it?": the stop's own line asks more by its words.
    let mut gate = stopped();
    gate.verdict(&called("line-1", None, 12 * S), 12 * S);
    assert_eq!(held(&gate, 12 * S), all);
    assert_eq!(held(&gate, 10 * S + HOLDS_US), (vec![], None));
    // A call before the stop, a pause, and an old verdict end nothing.
    let mut gate = stopped();
    gate.verdict(&called("line-1", start, 9 * S + 900_000), 10 * S + 1_000);
    gate.verdict(&called("line-2", Some(CallKind::Pause), 12 * S), 12 * S);
    gate.verdict(&called("line-3", start, 13 * S), 13 * S + FRESH_US);
    assert_eq!(held(&gate, 60 * S), all);
    // "Hey Lamp, stop" after a stop heard in the sound: called first, then a
    // stop by its words, which holds anew.
    let mut gate = read_unmuted();
    gate.verdict(&judged("", Some(CallKind::Stop), 10 * S), 10 * S);
    gate.verdict(&called("line-1", start, 11 * S), 11 * S);
    let words = called("line-1", Some(CallKind::Stop), 12 * S);
    assert!(gate.verdict(&words, 12 * S).is_some());
    assert_eq!(held(&gate, 60 * S), all);
}

/// A tap on the head, its hand there from `began_us`.
fn touch(began_us: u64, observed_us: u64, enabled: bool) -> TouchEvent {
    serde_json::from_value(serde_json::json!({
        "stamp": stamp(7, observed_us), "session_id": "controls",
        "reader_session_id": "reader", "enabled": enabled, "source": "head",
        "name": "head", "contact_id": 3, "gesture": "tap", "when_speaking": "stop",
        "when_quiet": "attend", "when_asleep": null, "began_us": began_us,
        "observed_us": observed_us, "released_us": observed_us, "active_mask": 0,
        "active_names": [], "position": null, "toward_pad": null, "distance": 0.0,
        "speed": 0.0,
    }))
    .unwrap()
}

/// A hand on the lamp ends the quiet too, but never the press that made the
/// stop, whichever of its two topics is read first.
#[test]
fn a_touch_after_a_stop_ends_its_hold_and_the_stops_own_press_does_not() {
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    let pressed_to_stop = || {
        let mut gate = read_unmuted();
        gate.controls(&pressed(1, true), 9 * S);
        assert!(gate.controls(&pressed(2, true), 10 * S).is_some());
        gate
    };
    // Its own press, read after the stop or before it.
    let mut gate = pressed_to_stop();
    gate.touched(&touch(9 * S + 900_000, 10 * S, true), 10 * S + 5_000);
    assert_eq!(held(&gate, 60 * S), all);
    let mut gate = read_unmuted();
    gate.controls(&pressed(1, true), 9 * S);
    gate.touched(&touch(9 * S + 900_000, 10 * S, true), 10 * S);
    assert!(gate.controls(&pressed(2, true), 10 * S + 5_000).is_some());
    assert_eq!(held(&gate, 60 * S), all);
    // A later hand ends it; one read late, or with touch off, doesn't.
    let mut gate = pressed_to_stop();
    gate.touched(&touch(20 * S, 20 * S + 100_000, false), 20 * S + 200_000);
    gate.touched(&touch(20 * S, 20 * S + 100_000, true), 22 * S);
    assert_eq!(held(&gate, 22 * S), all);
    gate.touched(&touch(30 * S, 30 * S + 100_000, true), 30 * S + 200_000);
    assert_eq!(held(&gate, 30 * S + 200_000), (vec![], None));
}

#[test]
fn a_stop_heard_before_any_line_is_one_stop_by_its_time() {
    let mut gate = read_unmuted();
    let early = judged("", Some(CallKind::Stop), 10 * S);
    assert!(early.check().is_ok());
    let stop = gate.verdict(&early, 10 * S).unwrap();
    assert_eq!((stop.id.as_str(), stop.by), ("said-10000000", StopBy::Said));
    assert!(stop.check().is_ok());
    assert_eq!(gate.verdict(&early, 10 * S + 1_000), None);
    let next = gate.verdict(&judged("", Some(CallKind::Stop), 12 * S), 12 * S);
    assert_eq!(next.map(|stop| stop.id), Some("said-12000000".to_owned()));
}

#[test]
fn only_a_fresh_verdict_of_kind_stop_stops() {
    let mut gate = read_unmuted();
    for kind in [None, Some(CallKind::Start), Some(CallKind::Pause)] {
        assert_eq!(
            gate.verdict(&judged("line-1", kind, 10 * S), 10 * S),
            None,
            "{kind:?}"
        );
    }
    // A stop kept from before the gate started, or read late, is old.
    assert_eq!(
        gate.verdict(
            &judged("line-1", Some(CallKind::Stop), 10 * S),
            10 * S + FRESH_US
        ),
        None
    );
    assert_eq!(held(&gate, 10 * S + FRESH_US), (vec![], None));
}

/// A hearing that couldn't say "stop" from "wait" (contract 0.67): the body
/// is held at once, no stop is said, and the line's words end it: "stop" as
/// a stop, "wait" or anything else at once, no words by itself.
#[test]
fn a_hearing_unsure_of_its_word_holds_the_body_until_the_words_tell() {
    let unsure = |line: &str, kind: Option<CallKind>, at_us: u64| CallVerdict {
        unsure: true,
        ..judged(line, kind, at_us)
    };
    let pause = Some(CallKind::Pause);
    let body = (vec!["move".to_owned()], Some("maybe_stop".to_owned()));
    let heard = |line: &str| {
        let mut gate = read_unmuted();
        assert_eq!(gate.verdict(&unsure(line, pause, 10 * S), 10 * S), None);
        assert_eq!(held(&gate, 10 * S), body);
        gate
    };
    // No words: for as long as a stop holds, and the same hearing read
    // again holds no longer.
    let mut gate = heard("line-1");
    gate.verdict(&unsure("line-1", pause, 10 * S), 10 * S + 500_000);
    assert_eq!(held(&gate, 10 * S + HOLDS_US - 1), body);
    assert_eq!(held(&gate, 10 * S + HOLDS_US), (vec![], None));
    // "Wait": lifted at once, and not held by the hearing read again.
    let mut gate = heard("line-1");
    assert_eq!(gate.verdict(&judged("line-1", None, 11 * S), 11 * S), None);
    assert_eq!(held(&gate, 11 * S), (vec![], None));
    gate.verdict(&unsure("line-1", pause, 10 * S), 10 * S + 900_000);
    assert_eq!(held(&gate, 11 * S), (vec![], None));
    // "Stop": a stop.
    let mut gate = heard("line-1");
    let stop = judged("line-1", Some(CallKind::Stop), 11 * S);
    assert!(gate.verdict(&stop, 11 * S).is_some());
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    assert_eq!(held(&gate, 11 * S), all);
    assert_eq!(held(&gate, 11 * S + HOLDS_US), all);
    // Heard before its line began: the line's first verdict, unsure too,
    // lifts nothing; another line's doesn't either; its words do.
    let mut gate = heard("");
    gate.verdict(&judged("line-1", None, 10 * S + 50_000), 10 * S + 50_000);
    assert_eq!(held(&gate, 10 * S + 50_000), body);
    gate.verdict(&unsure("line-2", None, 10 * S + 100_000), 10 * S + 100_000);
    gate.verdict(&judged("line-1", None, 10 * S + 200_000), 10 * S + 200_000);
    assert_eq!(held(&gate, 10 * S + 200_000), body);
    gate.verdict(&judged("line-2", None, 11 * S), 11 * S);
    assert_eq!(held(&gate, 11 * S), (vec![], None));
    // A pause whose word was told holds no body.
    let mut gate = read_unmuted();
    gate.verdict(&judged("line-3", pause, 20 * S), 20 * S);
    assert_eq!(held(&gate, 20 * S), (vec![], None));
}

#[test]
fn a_stop_holds_until_the_lamp_is_spoken_to_and_a_maybe_the_body_alone() {
    let mut gate = read_unmuted();
    assert!(
        gate.verdict(&judged("line-1", Some(CallKind::Stop), 10 * S), 10 * S)
            .is_some()
    );
    assert_eq!(held(&gate, 11 * S).0, vec!["all".to_owned()]);
    // Past the stop's 3 s it still holds, until someone speaks to the lamp.
    assert_eq!(held(&gate, 13 * S).0, vec!["all".to_owned()]);
    let called = CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        ..judged("line-3", Some(CallKind::Start), 13 * S)
    };
    assert_eq!(gate.verdict(&called, 13 * S), None);
    assert_eq!(held(&gate, 13 * S), (vec![], None));
    // One that may be a stop holds the body.
    let maybe = CallVerdict {
        unsure: true,
        ..judged("line-2", Some(CallKind::Pause), 14 * S)
    };
    assert_eq!(gate.verdict(&maybe, 14 * S), None);
    assert_eq!(
        held(&gate, 14 * S),
        (vec!["move".to_owned()], Some("maybe_stop".to_owned()))
    );
}

#[test]
fn a_new_press_read_as_a_stop_stops_but_the_one_kept_at_start_never() {
    let mut gate = read_unmuted();
    // The controls keep their last stop: the first reading's is old.
    assert_eq!(gate.controls(&pressed(4, true), S), None);
    assert_eq!(gate.controls(&pressed(4, true), 2 * S), None);
    let stop = gate.controls(&pressed(5, true), 3 * S).unwrap();
    assert_eq!(
        (stop.id.as_str(), stop.by, stop.at_us),
        ("touch-3000000", StopBy::Touch, 3 * S)
    );
    assert_eq!(held(&gate, 3 * S).1.as_deref(), Some("stop"));
    // Said again ten times a second, it is the same press.
    assert_eq!(gate.controls(&pressed(5, true), 3 * S + 100_000), None);
    // A press in shadow is none.
    assert_eq!(gate.controls(&pressed(6, false), 4 * S), None);
    assert_eq!(
        gate.controls(&pressed(7, true), 5 * S).map(|stop| stop.id),
        Some("touch-5000000".to_owned())
    );
    // The first press after `pai-gate` begins again is no stop somebody already took.
    let mut again = read_unmuted();
    assert_eq!(again.controls(&pressed(7, true), 6 * S), None);
    assert_eq!(
        again.controls(&pressed(8, true), 7 * S).map(|stop| stop.id),
        Some("touch-7000000".to_owned())
    );
}

#[test]
fn a_press_on_a_lamp_put_to_sleep_or_muted_wakes_it_and_stops_nothing() {
    let mut gate = read_unmuted();
    assert_eq!(gate.controls(&pressed(1, true), S), None);
    gate.muted(Mute::PutToSleep);
    assert_eq!(gate.controls(&pressed(2, true), 2 * S), None);
    gate.muted(Mute::Muted);
    assert_eq!(gate.controls(&pressed(3, true), 3 * S), None);
    gate.muted(Mute::Open);
    assert!(gate.controls(&pressed(4, true), 4 * S).is_some());
}

/// A settled verdict (contract 0.114) repeats a stop said before its line had
/// an id: no second stop.
#[test]
fn a_settled_verdict_is_no_second_stop() {
    let mut gate = read_unmuted();
    let mut said = judged("", Some(CallKind::Stop), 5_000_000);
    assert!(gate.verdict(&said, 5_000_000).is_some());
    said.line = "l-1".into();
    said.settled = true;
    assert_eq!(gate.verdict(&said, 5_500_000), None);
    // Nor does the settled word on a line called before the stop end its hold.
    let mut before = judged("l-0", Some(CallKind::Start), 6_000_000);
    before.called = Called {
        open: true,
        why: Some(CalledWhy::Name),
    };
    before.settled = true;
    gate.verdict(&before, 6_000_000);
    assert_eq!(
        held(&gate, 60 * S),
        (vec!["all".to_owned()], Some("stop".to_owned()))
    );
}

/// The words of a line called before the stop come after it: its settled
/// verdict is no new word to the lamp. A computer's line has only that one.
#[test]
fn a_settled_call_from_before_a_stop_does_not_end_its_hold() {
    let mut gate = read_unmuted();
    let stop = judged("line-2", Some(CallKind::Stop), 10 * S);
    assert!(gate.verdict(&stop, 10 * S).is_some());
    let settled = |line: &str, why: CalledWhy, at_us: u64| CallVerdict {
        called: Called {
            open: true,
            why: Some(why),
        },
        settled: true,
        ..judged(line, None, at_us)
    };
    gate.verdict(&settled("line-1", CalledWhy::Window, 11 * S), 11 * S);
    assert_eq!(held(&gate, 60 * S).0, vec!["all".to_owned()]);
    gate.verdict(&settled("line-3", CalledWhy::Computer, 61 * S), 61 * S);
    assert!(held(&gate, 61 * S).0.is_empty());
}

/// "Wait", heard first as what may be a stop: its settled pause lets the body
/// go again, and stops nothing.
#[test]
fn a_settled_pause_ends_the_hold_of_an_unsure_one() {
    let mut gate = read_unmuted();
    let pause = Some(CallKind::Pause);
    let mut unsure = judged("line-1", pause, 10 * S);
    unsure.unsure = true;
    assert_eq!(gate.verdict(&unsure, 10 * S), None);
    assert_eq!(held(&gate, 10 * S).0, vec!["move".to_owned()]);
    let mut settled = judged("line-1", pause, 10 * S + 1_000);
    settled.settled = true;
    assert_eq!(gate.verdict(&settled, 10 * S + 1_000), None);
    assert!(held(&gate, 10 * S + 1_000).0.is_empty());
}

fn asked(line: &str, said_us: u64) -> GateAskStopRequest {
    GateAskStopRequest {
        line: line.into(),
        said_us,
    }
}

/// Contract 0.122: the model answers a second or more after the words. Its
/// stop is the line's, at the line's time, and is said once however often it
/// is asked; nobody passes over it as an old one.
#[test]
fn a_stop_a_model_finds_in_the_words_is_said_once_at_the_lines_time() {
    let mut gate = read_unmuted();
    let stop = gate.ask_stop(&asked("line-1", 10 * S), 12 * S).unwrap();
    assert_eq!((stop.id.as_str(), stop.by), ("line-1", StopBy::Said));
    assert_eq!((stop.at_us, stop.said()), (12 * S, 10 * S));
    assert!(stop.check().is_ok() && stop.fresh(12 * S));
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    assert_eq!(held(&gate, 12 * S), all);
    assert_eq!(gate.ask_stop(&asked("line-1", 10 * S), 13 * S), None);
    // The line's own verdict, a stop too, is no second one.
    assert_eq!(
        gate.verdict(&judged("line-1", Some(CallKind::Stop), 13 * S), 13 * S),
        None
    );
    // Nor is an ask for a line already a stop by its sound, before it ended.
    let mut heard = read_unmuted();
    let by_sound = judged("line-1", Some(CallKind::Stop), 9 * S);
    assert!(heard.verdict(&by_sound, 9 * S).is_some());
    assert_eq!(heard.ask_stop(&asked("line-1", 10 * S), 12 * S), None);
    // A newer stop has ended all an older line's would.
    assert!(gate.controls(&pressed(1, true), 19 * S).is_none());
    assert!(gate.controls(&pressed(2, true), 20 * S).is_some());
    assert_eq!(gate.ask_stop(&asked("line-2", 18 * S), 21 * S), None);
    assert!(gate.ask_stop(&asked("line-3", 22 * S), 23 * S).is_some());
}

/// Who called the lamp, or touched it, after the line and before the model
/// found it a stop has ended its quiet already. The line's own call has not.
#[test]
fn a_call_or_a_touch_since_the_line_has_ended_its_quiet() {
    let called = |line: &str, at_us| CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        ..judged(line, Some(CallKind::Start), at_us)
    };
    let quiet = |gate: &Gate, at_us| held(gate, at_us).0 == ["all"];

    let mut gate = read_unmuted();
    gate.verdict(&called("line-1", 9 * S), 9 * S);
    gate.ask_stop(&asked("line-1", 10 * S), 12 * S).unwrap();
    assert!(quiet(&gate, 60 * S));

    let mut gate = read_unmuted();
    gate.verdict(&called("line-2", 11 * S), 11 * S);
    gate.ask_stop(&asked("line-1", 10 * S), 12 * S).unwrap();
    assert!(quiet(&gate, 12 * S));
    assert!(!quiet(&gate, 10 * S + HOLDS_US));

    // The stop's own line, called once more after it, hides nobody's call.
    let mut gate = read_unmuted();
    gate.verdict(&called("line-2", 11 * S), 11 * S);
    gate.verdict(&called("line-1", 11 * S + 1), 11 * S + 1);
    gate.verdict(&called("line-1", 11 * S + 2), 11 * S + 2);
    gate.ask_stop(&asked("line-1", 10 * S), 12 * S).unwrap();
    assert!(!quiet(&gate, 10 * S + HOLDS_US));

    let mut gate = read_unmuted();
    gate.touched(&touch(11 * S, 11 * S, true), 11 * S);
    gate.ask_stop(&asked("line-1", 10 * S), 12 * S).unwrap();
    assert!(!quiet(&gate, 10 * S + HOLDS_US));
}

/// A stop heard in a line still open is as old as its verdict, not as the line's start: a line open for
/// two seconds as a story began still ends that story, and the quiet after it counts from then.
#[test]
fn a_judged_stop_is_as_old_as_it_was_heard() {
    let mut gate = Gate::new();
    let late = CallVerdict {
        waited_ms: 2_000,
        ..judged("line-1", Some(CallKind::Stop), 10 * S)
    };
    let story_asked_us = 9 * S;
    let stop = gate.verdict(&late, 10 * S + 5_000).unwrap();
    assert_eq!((stop.at_us, stop.said()), (10 * S + 5_000, 10 * S));
    assert!(story_asked_us < stop.said());
    assert_eq!(stop.check(), Ok(()));
    assert_eq!(held(&gate, 9 * S + HOLDS_US).0, ["all"]);
}

/// "Stop.", and at once "Hey Lamp, what's the time?", called by its name before the first one's words
/// are read: somebody spoke to the lamp since, so no quiet begins (Reviewer 1 on #12831).
#[test]
fn a_stop_read_after_the_next_line_was_called_holds_nothing() {
    let next = CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        ..judged("line-2", None, 9 * S + 500_000)
    };
    let read = CallVerdict {
        waited_ms: 2_000,
        ended_us: Some(9 * S),
        again: None,
        ..judged("line-1", Some(CallKind::Stop), 10 * S)
    };
    for (called, quiet) in [(false, true), (true, false)] {
        let mut gate = Gate::new();
        if called {
            assert!(gate.verdict(&next, 9 * S + 500_000).is_none());
        }
        assert!(gate.verdict(&read, 10 * S).is_some());
        assert_eq!(
            held(&gate, 9 * S + HOLDS_US + S).0 == ["all"],
            quiet,
            "{called}"
        );
    }
}

/// One known only once its words were read is as old as its line's end, so a line said meanwhile is
/// no part of what it ends.
#[test]
fn a_stop_judged_late_is_as_old_as_its_lines_end() {
    let mut gate = Gate::new();
    let read_late = CallVerdict {
        waited_ms: 2_000,
        ended_us: Some(9 * S),
        again: None,
        ..judged("line-1", Some(CallKind::Stop), 10 * S)
    };
    assert_eq!(read_late.check(), Ok(()));
    let stop = gate.verdict(&read_late, 10 * S + 5_000).unwrap();
    assert_eq!((stop.at_us, stop.said()), (10 * S + 5_000, 9 * S));
}

/// "And tomorrow?", "Stop.", and only then the model's yes to the first (Reviewer 1 on #12831): nobody
/// has spoken to the lamp since the stop. Whoever does ends its quiet.
#[test]
fn a_late_yes_to_a_line_from_before_the_stop_ends_no_quiet() {
    let yes = |line: &str, at_us, waited_ms| CallVerdict {
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        waited_ms,
        ..judged(line, None, at_us)
    };
    let quiet = |gate: &Gate| held(gate, 10 * S + HOLDS_US).0 == ["all"];
    // Read after the stop.
    let mut gate = read_unmuted();
    let stop = judged("line-2", Some(CallKind::Stop), 10 * S);
    assert!(gate.verdict(&stop, 10 * S).is_some());
    gate.verdict(&yes("line-1", 11 * S, 4_000), 11 * S);
    assert!(quiet(&gate));
    // The stop's own words ask more, though it began before the stop was heard.
    gate.verdict(&yes("line-2", 11 * S, 4_000), 11 * S);
    assert!(!quiet(&gate));
    // Read before the stop itself was, which was said earlier.
    let mut gate = read_unmuted();
    gate.verdict(&yes("line-1", 11 * S, 4_000), 11 * S);
    assert!(gate.ask_stop(&asked("line-2", 10 * S), 12 * S).is_some());
    assert!(quiet(&gate));
    gate.verdict(&yes("line-3", 12 * S, 300), 12 * S);
    assert!(!quiet(&gate));
}

fn gate_mute(muted: bool, sleep: bool, by: pai_msgs::GateMuteBy) -> pai_msgs::GateMuteRequest {
    use pai_msgs::{MuteReason, MutedBy};
    pai_msgs::GateMuteRequest {
        muted,
        reason: (muted && sleep).then_some(MuteReason::Sleep),
        muted_by: (muted && sleep).then_some(MutedBy::Sleep),
        by,
    }
}

/// Contract 0.19 and 0.21: a `gate/mute` ask is kept as what it is: a sleep
/// a sleep, `muted_by` as asked, who asked; a lift with a reason is refused
/// before anything is kept.
#[test]
fn an_ask_is_kept_as_what_it_is() {
    use pai_msgs::{GateMuteBy, MutedBy};
    let sleep = mute::Record::of_ask(&gate_mute(true, true, GateMuteBy::Head), 5);
    assert_eq!(
        (
            sleep.muted,
            sleep.sleep,
            sleep.muted_by.as_deref(),
            sleep.by.as_str()
        ),
        (true, true, Some("sleep"), "head")
    );
    assert_eq!(sleep.mute(), Mute::PutToSleep);
    let mut guard = gate_mute(true, false, GateMuteBy::Button);
    guard.muted_by = Some(MutedBy::RestartGuard);
    let guard = mute::Record::of_ask(&guard, 6);
    assert_eq!(guard.muted_by.as_deref(), Some("restart_guard"));
    assert_eq!(guard.mute(), Mute::Muted);
    let lift = gate_mute(false, false, GateMuteBy::Computer);
    assert!(lift.check().is_ok());
    assert_eq!(mute::Record::of_ask(&lift, 7).mute(), Mute::Open);
    let mut wrong = lift.clone();
    wrong.muted_by = Some(MutedBy::Button);
    assert!(wrong.check().is_err(), "a lift says no muted_by");
    let text = r#"{"muted":true,"reason":"sleep","muted_by":"sleep","by":"button"}"#;
    let said: pai_msgs::GateMuteRequest = serde_json::from_str(text).unwrap();
    assert_eq!(said, gate_mute(true, true, GateMuteBy::Button));
}

/// Contract 0.19, "A mute closes at once": a mute shuts the senses before it
/// is kept, a lift opens them only once kept; a kept ask replaces a change of
/// `voice/mute` still waiting, and survives a restart; a write that fails
/// keeps nothing.
#[test]
fn a_mute_shuts_at_once_and_a_lift_opens_once_kept() {
    use pai_msgs::GateMuteBy;
    let open_slide = controls(Some(switch(Some(false))), false);
    let mut gate = read_unmuted();
    gate.controls(&open_slide, 10);
    assert!(gate.senses(10).open);
    let muted = mute::Record::of_ask(&gate_mute(true, false, GateMuteBy::Button), 1);
    let before = mute::before_kept(&muted).expect("a mute shuts before it is kept");
    gate.muted(before.mute());
    assert_eq!(shut_why(&gate, 11).as_deref(), Some("muted"));
    let lift = mute::Record::of_ask(&gate_mute(false, false, GateMuteBy::Button), 2);
    assert_eq!(mute::before_kept(&lift), None, "a lift waits for its keep");
    let dir = tempfile::tempdir().unwrap();
    let mut follow = mute::Follow::from(None);
    // A change of voice/mute waiting to be kept, then an ask: the ask wins.
    assert_eq!(
        follow
            .said(&voice_mute(true, true, false), 3)
            .map(|r| r.mute()),
        Some(Mute::PutToSleep)
    );
    follow.asked(dir.path(), muted).unwrap();
    follow.keep_in(dir.path()).unwrap();
    assert_eq!(mute::read(dir.path()).unwrap().by, "button");
    // Restarted: still muted.
    assert_eq!(
        mute::load(dir.path(), &dir.path().join("none")),
        Mute::Muted
    );
    // A lift that can't be written keeps nothing: the mute stays.
    let gone = dir.path().join("gone");
    assert!(follow.asked(&gone, lift.clone()).is_err());
    assert!(follow.kept().muted);
    assert!(mute::read(dir.path()).unwrap().muted);
    // Kept, it opens.
    follow.asked(dir.path(), lift).unwrap();
    gate.muted(follow.kept().mute());
    assert!(gate.senses(12).open);
    assert_eq!(mute::load(dir.path(), &dir.path().join("none")), Mute::Open);
}

/// While the old voice still runs, it says "not muted" each second, and knows
/// nothing of a mute asked on `gate/mute`: that one stays until it is lifted
/// there, across a restart too, and the voice's own mute meanwhile takes
/// nothing over.
#[test]
fn the_voice_never_lifts_a_mute_asked_of_the_gate() {
    use pai_msgs::GateMuteBy;
    let dir = tempfile::tempdir().unwrap();
    let mut follow = mute::Follow::from(None);
    let (open, muted) = (
        voice_mute(false, false, false),
        voice_mute(true, false, false),
    );
    assert_eq!(follow.said(&open, 1).map(|r| r.mute()), None);
    let ask = |on: bool| mute::Record::of_ask(&gate_mute(on, false, GateMuteBy::Button), 2);
    follow.asked(dir.path(), ask(true)).unwrap();
    assert_eq!(
        follow.said(&open, 3).map(|r| r.mute()),
        None,
        "the republish"
    );
    assert_eq!(follow.said(&muted, 4).map(|r| r.mute()), None);
    assert_eq!(
        follow.said(&open, 5).map(|r| r.mute()),
        None,
        "its own mute's lift"
    );
    let mut after = mute::Follow::from(mute::read(dir.path()));
    assert_eq!(
        after.said(&open, 6).map(|r| r.mute()),
        None,
        "its first word to a new gate"
    );
    assert_eq!(mute::read(dir.path()).unwrap().mute(), Mute::Muted);
    // Lifted there while the voice says its own old mute: open, until it
    // mutes anew.
    after.said(&muted, 7).map(|r| r.mute());
    after.asked(dir.path(), ask(false)).unwrap();
    assert_eq!(
        after.said(&muted, 8).map(|r| r.mute()),
        None,
        "the republish"
    );
    assert_eq!(after.said(&open, 9).map(|r| r.mute()), None);
    assert_eq!(after.said(&muted, 10).map(|r| r.mute()), Some(Mute::Muted));
    after.keep_in(dir.path()).unwrap();
    assert_eq!(
        after.said(&open, 11).map(|r| r.mute()),
        Some(Mute::Open),
        "the voice's own"
    );
}

/// A hand on the head: a stop while the lamp speaks, once for each hand, and none in the quiet.
#[test]
fn a_hand_on_the_head_stops_the_lamp_while_it_speaks() {
    let hand = |began_us: u64, observed_us: u64, enabled: bool| -> TouchEvent {
        let mut hand = touch(began_us, observed_us, enabled);
        hand.gesture = pai_msgs::TouchGesture::Touch;
        hand.when_quiet = TouchIntent::Notice;
        hand.released_us = None;
        hand.active_mask = 2;
        hand.active_names = vec!["head-2".into()];
        assert!(hand.check().is_ok(), "{hand:?}");
        hand
    };
    let speaking = |voice: Voice, at_us: u64| {
        let mut gate = read_unmuted();
        gate.voice(VoiceState { state: voice }, at_us);
        gate
    };
    let mut gate = speaking(Voice::Speaking, 10 * S);
    let stop = (gate.touched(&hand(10 * S, 10 * S + 60_000, true), 10 * S + 70_000)).unwrap();
    assert_eq!((stop.by, stop.said_us), (StopBy::Touch, Some(10 * S)));
    assert!(stop.check().is_ok(), "{stop:?}");
    assert_eq!(held(&gate, 11 * S).1.as_deref(), Some("stop"));
    // The same hand told again, and as it is let go, asks nothing more, and the quiet lasts.
    assert_eq!(
        gate.touched(&hand(10 * S, 10 * S + 60_000, true), 10 * S + 80_000),
        None
    );
    assert_eq!(
        gate.touched(&touch(10 * S, 10 * S + 200_000, true), 10 * S + 210_000),
        None
    );
    assert_eq!(held(&gate, 60 * S).1.as_deref(), Some("stop"));
    // Another hand is another stop.
    gate.voice(
        VoiceState {
            state: Voice::Speaking,
        },
        70 * S,
    );
    assert!(
        gate.touched(&hand(70 * S, 70 * S + 60_000, true), 70 * S + 70_000)
            .is_some()
    );
    // In the quiet, with a voice that says nothing any more, with touch off, read late or asleep: no stop.
    let of = |gate: &mut Gate, enabled, late| {
        gate.touched(
            &hand(20 * S, 20 * S + 60_000, enabled),
            20 * S + 70_000 + late,
        )
    };
    assert_eq!(of(&mut speaking(Voice::Resting, 20 * S), true, 0), None);
    assert_eq!(of(&mut speaking(Voice::Speaking, 10 * S), true, 0), None);
    assert_eq!(of(&mut speaking(Voice::Speaking, 20 * S), false, 0), None);
    assert_eq!(
        of(&mut speaking(Voice::Speaking, 20 * S), true, FRESH_US),
        None
    );
    let mut muted = speaking(Voice::Speaking, 20 * S);
    muted.muted(Mute::PutToSleep);
    assert_eq!(of(&mut muted, true, 0), None);
}
