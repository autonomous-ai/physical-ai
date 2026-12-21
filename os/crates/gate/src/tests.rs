use super::*;

/// A gate whose mute was read and is none, as `main` starts it on a lamp no
/// person muted.
fn read_unmuted() -> Gate {
    let mut gate = Gate::new();
    gate.muted(Mute::Open);
    gate
}
use pai_msgs::{ClockStamp, ControlFault, Familiarity, HoldTier, PrivacySwitch};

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

fn mood(asleep: bool) -> MoodState {
    MoodState {
        stamp: stamp(1, 10),
        session_id: "mood".into(),
        awake: if asleep { 0.0 } else { 0.8 },
        energy: 0.3,
        warmth: 0.6,
        asleep,
        attention: None,
        familiarity: Familiarity::Unknown,
        familiar: None,
        breath: None,
        felt: None,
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
fn asleep_holds_only_the_lamps_own_acts() {
    let mut gate = read_unmuted();
    let hold = gate.hold(0);
    assert!(hold.scopes.is_empty() && hold.check().is_ok());
    gate.mood(&mood(true), S);
    let hold = gate.hold(S);
    assert_eq!(hold.scopes, vec![OWN.to_owned()]);
    assert_eq!(hold.why.as_deref(), Some("asleep"));
    assert!(hold.check().is_ok());
    gate.mood(&mood(false), 2 * S);
    assert!(gate.hold(2 * S).scopes.is_empty());
}

#[test]
fn a_silent_mood_holds_nothing() {
    let mut gate = read_unmuted();
    gate.mood(&mood(true), S);
    assert_eq!(gate.hold(S + MOOD_GONE_US - 1).scopes.len(), 1);
    assert!(gate.hold(S + MOOD_GONE_US).scopes.is_empty());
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
