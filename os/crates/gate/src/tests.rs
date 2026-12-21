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
        follow.said(&voice_mute(false, false, false), 1),
        None,
        "no mute, as kept"
    );
    assert_eq!(
        follow.said(&voice_mute(true, false, false), 2),
        Some(Mute::Muted)
    );
    assert_eq!(
        follow.said(&voice_mute(true, false, false), 3),
        None,
        "the republish"
    );
    let dir = tempfile::tempdir().unwrap();
    follow.keep_in(dir.path()).unwrap();
    assert!(follow.kept().muted);
    // pai-voice restarted while muted: it says nothing until it has read its
    // record, then the same mute: nothing changes, nothing is kept.
    let mut after = mute::Follow::from(mute::read(dir.path()));
    assert_eq!(after.said(&voice_mute(true, false, false), 9), None);
    after.keep_in(dir.path()).unwrap();
    assert!(mute::read(dir.path()).unwrap().muted, "never a lift");
    // A paired computer's hold, and a sleep.
    assert_eq!(
        after.said(&voice_mute(true, false, true), 10),
        Some(Mute::Muted)
    );
    assert_eq!(
        after.said(&voice_mute(true, true, false), 11),
        Some(Mute::PutToSleep)
    );
    // A person's lift.
    assert_eq!(
        after.said(&voice_mute(false, false, false), 12),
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
    assert_eq!(follow.said(&said, 2), Some(Mute::Muted));
    // Another writer's is never taken.
    assert_eq!(heard_from("pai-cloud.service"), None);
}

fn gate_mute(muted: bool, sleep: bool, by: pai_msgs::GateMuteBy) -> pai_msgs::GateMute {
    use pai_msgs::{MuteReason, MutedBy};
    pai_msgs::GateMute {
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
    let mut guard = gate_mute(true, false, GateMuteBy::Voice);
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
    let said: pai_msgs::GateMute = serde_json::from_str(text).unwrap();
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
    gate.muted(before);
    assert_eq!(shut_why(&gate, 11).as_deref(), Some("muted"));
    let lift = mute::Record::of_ask(&gate_mute(false, false, GateMuteBy::Button), 2);
    assert_eq!(mute::before_kept(&lift), None, "a lift waits for its keep");
    let dir = tempfile::tempdir().unwrap();
    let mut follow = mute::Follow::from(None);
    // A change of voice/mute waiting to be kept, then an ask: the ask wins.
    assert_eq!(
        follow.said(&voice_mute(true, true, false), 3),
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
