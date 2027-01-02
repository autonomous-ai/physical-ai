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
    for at_us in [2 * S, 2 * S + OPEN_STEADY_US] {
        gate.controls(&controls(Some(switch(Some(false))), false), at_us);
    }
    assert_eq!(shut_why(&gate, 2 * S + OPEN_STEADY_US), None);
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

/// Who reads the slide on `gate/senses` has it as the switch stands, muted or not
/// ([`GateSenses::slide`]).
#[test]
fn the_slide_is_told_through_a_mute() {
    use pai_msgs::SlideState::{Closed, Open, Unknown};
    for mute in [Mute::Open, Mute::Muted, Mute::PutToSleep] {
        for (said, slide) in [
            (controls(Some(switch(Some(true))), false), Closed),
            (controls(Some(switch(Some(false))), false), Open),
            (controls(None, true), Open),
            (controls(Some(switch(None)), false), Unknown),
            (controls(None, false), Unknown),
        ] {
            let mut gate = Gate::new();
            gate.muted(mute);
            gate.controls(&said, S);
            assert_eq!(gate.senses(S).slide(), slide, "{:?}", gate.senses(S));
        }
    }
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
    // Done once: nothing is redone, and lifted here it stays lifted, whatever the voice's record still says.
    assert!(!mute::carry_over(&muted, &voice).unwrap());
    mute::keep(&muted, &mute::Record::open()).unwrap();
    assert!(!mute::carry_over(&muted, &voice).unwrap());
    assert_eq!(mute::load(&muted, &voice), Mute::Open);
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

/// The lamp went back to an older build and came here again: what somebody did there is the newer word, a mute and a lift alike.
/// Until it's taken over, a mute in either record is one. What didn't change since, or says nothing new, changes nothing.
#[test]
fn a_mute_taken_on_an_older_build_in_between_is_carried_over_too() {
    let record = |muted: bool, more: &str, at: u32| {
        format!(r#"{{"version":1,"clock_id":"boot-7","muted":{muted},"through_us":{at}{more}}}"#)
    };
    let (open, muted) = (record(false, "", 5), record(true, "", 9));
    let asleep = record(true, r#","reason":"sleep""#, 9);
    let mine = |mute: Mute| mute::Record {
        muted: mute != Mute::Open,
        sleep: matches!(mute, Mute::PutToSleep | Mute::PutToSleepAndMuted),
        control: mute == Mute::PutToSleepAndMuted,
        by: "button".into(),
        ..mute::Record::open()
    };
    for (name, first, own, then, before, after) in [
        (
            "muted there",
            &open,
            Mute::Open,
            muted.as_str(),
            Mute::Muted,
            Mute::Muted,
        ),
        (
            "put to sleep there",
            &open,
            Mute::Open,
            &asleep,
            Mute::PutToSleep,
            Mute::PutToSleep,
        ),
        (
            "lifted there",
            &open,
            Mute::Muted,
            &record(false, "", 9),
            Mute::Muted,
            Mute::Open,
        ),
        (
            "not to be read",
            &open,
            Mute::Open,
            "{",
            Mute::Muted,
            Mute::Muted,
        ),
        (
            "the same word, a start later",
            &open,
            Mute::Open,
            &record(false, "", 9),
            Mute::Open,
            Mute::Open,
        ),
        (
            "never there, muted here",
            &open,
            Mute::Muted,
            &open,
            Mute::Muted,
            Mute::Muted,
        ),
        (
            "never there, lifted here",
            &muted,
            Mute::Open,
            &muted,
            Mute::Open,
            Mute::Open,
        ),
        (
            "no record any more",
            &open,
            Mute::Muted,
            "\n",
            Mute::Muted,
            Mute::Muted,
        ),
        (
            "never one before",
            &"\n".to_owned(),
            Mute::Open,
            &muted,
            Mute::Muted,
            Mute::Muted,
        ),
        (
            "as much as it can say of both mutes",
            &open,
            Mute::PutToSleepAndMuted,
            &muted,
            Mute::Muted,
            Mute::PutToSleepAndMuted,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (gate, voice) = (dir.path().join("gate"), dir.path().join("record.json"));
        std::fs::create_dir(&gate).unwrap();
        std::fs::write(&voice, first).unwrap();
        mute::carry_over(&gate, &voice).unwrap();
        mute::keep(&gate, &mine(own)).unwrap();
        std::fs::write(&voice, then).unwrap();
        assert_eq!(mute::load(&gate, &voice), before, "{name}, before");
        mute::carry_over(&gate, &voice).unwrap();
        assert_eq!(mute::load(&gate, &voice), after, "{name}, taken over");
        // Taken over once: what is done here afterwards stands, over a power cut too.
        mute::keep(&gate, &mine(Mute::Muted)).unwrap();
        assert!(!mute::carry_over(&gate, &voice).unwrap(), "{name}");
        assert_eq!(mute::load(&gate, &voice), Mute::Muted, "{name}, later");
    }
}

/// Gone back to, an older build's voice reads its own record and no other. So the mute is left there as the gate ends, and that
/// voice, reading it by its own reader, is muted, asleep or listening as the lamp was. Coming back, nothing has changed by it.
#[test]
fn an_older_builds_voice_finds_the_mute_as_the_gate_ends() {
    use pai_controls::mute::MuteRecord;
    use std::os::unix::fs::PermissionsExt;
    for (name, mute, muted, asleep) in [
        ("listening", Mute::Open, false, false),
        ("muted", Mute::Muted, true, false),
        ("asleep", Mute::PutToSleep, true, true),
        ("asleep and muted", Mute::PutToSleepAndMuted, true, false),
    ] {
        for before in [None, Some(false), Some(true)] {
            let dir = tempfile::tempdir().unwrap();
            let (gate, folder) = (dir.path().join("gate"), dir.path().join("voice/mute"));
            let voice = folder.join("record.json");
            std::fs::create_dir(&gate).unwrap();
            if let Some(before) = before {
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
                let mut old = MuteRecord::new("boot-6").unwrap();
                if before {
                    old.request_mute(4);
                }
                old.save(&voice).unwrap();
                // What a voice that was cut off leaves beside it.
                for left in ["record.json.restart-guard", ".record.json.pending"] {
                    std::fs::write(folder.join(left), "boot-6\n4\n").unwrap();
                }
            }
            mute::carry_over(&gate, &voice).unwrap();
            let kept = mute::Record {
                muted: mute != Mute::Open,
                sleep: matches!(mute, Mute::PutToSleep | Mute::PutToSleepAndMuted),
                control: mute == Mute::PutToSleepAndMuted,
                by: "button".into(),
                ..mute::Record::open()
            };
            mute::keep(&gate, &kept).unwrap();
            assert!(
                mute::hand_back(&gate, &voice, "boot-7", 53)
                    .unwrap()
                    .is_some()
            );
            let (read, note) = MuteRecord::load_noting(&voice, "boot-7", 60).unwrap();
            assert_eq!(note, None, "{name}, {before:?}");
            assert_eq!(
                (read.muted, read.asleep()),
                (muted, asleep),
                "{name}, {before:?}"
            );
            // On this boot: a mute of an earlier one that voice lifts.
            assert_eq!((read.clock_id.as_str(), read.through_us), ("boot-7", 53));
            assert!(!folder.join("record.json.restart-guard").exists());
            // Begun again here, the gate goes by its own record, which says more.
            mute::carry_over(&gate, &voice).unwrap();
            assert_eq!(mute::load(&gate, &voice), mute, "{name}, {before:?}");
        }
    }
    // Nothing kept yet: the voice's record isn't touched.
    let dir = tempfile::tempdir().unwrap();
    let voice = dir.path().join("record.json");
    assert_eq!(
        mute::hand_back(dir.path(), &voice, "boot-7", 53).unwrap(),
        None
    );
    assert!(!voice.exists());
    // One that can't be read is a mute there too, and the unit does it at each end.
    std::fs::write(dir.path().join(mute::FILE), "{").unwrap();
    assert_eq!(
        mute::hand_back(dir.path(), &voice, "boot-7", 53).unwrap(),
        Some(Mute::Muted)
    );
    let unit = include_str!("../../../deploy/product/pai-gate.service");
    assert!(unit.contains(&format!(
        "\nExecStopPost=-+/opt/pai/gate/current/pai-gate --hand-back {} --state-dir /var/lib/pai-gate\n",
        mute::VOICE_RECORD
    )));
}

/// An older gate's mark is empty: what the voice's record was then, nobody kept. So the gate's own word stands, and from there
/// on a change is seen.
#[test]
fn beside_an_older_gates_empty_mark_the_gates_own_word_stands() {
    let dir = tempfile::tempdir().unwrap();
    let (gate, voice) = (dir.path().join("gate"), dir.path().join("record.json"));
    std::fs::create_dir(&gate).unwrap();
    std::fs::write(gate.join(mute::CARRIED), "").unwrap();
    let said = r#"{"version":1,"clock_id":"b","muted":true,"through_us":5}"#;
    std::fs::write(&voice, said).unwrap();
    assert!(!mute::carry_over(&gate, &voice).unwrap());
    assert_eq!(mute::load(&gate, &voice), Mute::Open);
    std::fs::write(&voice, said.replace('5', "6")).unwrap();
    assert!(mute::carry_over(&gate, &voice).unwrap());
    assert_eq!(mute::load(&gate, &voice), Mute::Muted);
}

/// The voice ran unmuted and was killed, or the power went: the disk says "muted" and the guard's mark says that it was only the guard. A lamp updated then
/// listens, as nobody had muted it. Whatever isn't just that stays what it was: a person's mute beside a mark left over, a sleep, a mark cut in half or
/// longer, one of another boot, none, and a record that can't be read.
#[test]
fn a_mute_that_is_only_the_restart_guards_is_nobodys() {
    let record = |more: &str| {
        format!(r#"{{"version":1,"clock_id":"boot-7","muted":true,"through_us":53{more}}}"#)
    };
    let (plain, sleep) = (record(""), record(r#","reason":"sleep""#));
    let no_time = r#"{"version":1,"clock_id":"boot-7","muted":true}"#.to_owned();
    for (name, said, mark, wanted) in [
        ("the guard's own", &plain, Some("boot-7\n53\n"), Mute::Open),
        ("no mark", &plain, None, Mute::Muted),
        ("the unit's blank", &plain, Some("\n"), Mute::Muted),
        (
            "a person's mute, moved on",
            &plain,
            Some("boot-7\n52\n"),
            Mute::Muted,
        ),
        ("another boot's", &plain, Some("boot-6\n53\n"), Mute::Muted),
        ("cut in the number", &plain, Some("boot-7\n5"), Mute::Muted),
        ("cut in the name", &plain, Some("boot-7"), Mute::Muted),
        (
            "a line too many",
            &plain,
            Some("boot-7\n53\nmore\n"),
            Mute::Muted,
        ),
        ("a sleep", &sleep, Some("boot-7\n53\n"), Mute::PutToSleep),
        (
            "a reason not known here",
            &record(r#","reason":"other""#),
            Some("boot-7\n53\n"),
            Mute::Muted,
        ),
        (
            "neither says when",
            &no_time,
            Some("boot-7\nnever\n"),
            Mute::Muted,
        ),
        (
            "no record at all",
            &"{".to_owned(),
            Some("boot-7\n53\n"),
            Mute::Muted,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let gate = dir.path().join("gate");
        std::fs::create_dir(&gate).unwrap();
        // As systemd hands both over, by their names in the unit.
        let voice = dir.path().join(mute::VOICE_CREDENTIAL);
        std::fs::write(&voice, said).unwrap();
        if let Some(mark) = mark {
            let beside = format!("{}{}", mute::VOICE_CREDENTIAL, mute::GUARD_MARK);
            std::fs::write(dir.path().join(beside), mark).unwrap();
        }
        assert_eq!(mute::load(&gate, &voice), wanted, "{name}, before");
        assert!(mute::carry_over(&gate, &voice).unwrap());
        assert_eq!(mute::load(&gate, &voice), wanted, "{name}, carried over");
    }
    // The unit hands over just those two files, by names that stand beside each other.
    let unit = include_str!("../../../deploy/product/pai-gate.service");
    for (name, file) in [
        (
            mute::VOICE_CREDENTIAL.to_owned(),
            mute::VOICE_RECORD.to_owned(),
        ),
        (
            format!("{}{}", mute::VOICE_CREDENTIAL, mute::GUARD_MARK),
            format!("{}{}", mute::VOICE_RECORD, mute::GUARD_MARK),
        ),
    ] {
        assert!(
            unit.contains(&format!("\nLoadCredential={name}:{file}\n")),
            "{name}"
        );
        assert!(
            unit.contains(&format!("\nSetCredential={name}:\\n\n")),
            "{name}"
        );
    }
}

use pai_msgs::{
    CallKind, CallVerdict, Called, ControlGesture, ControlIntent, ControlSource, GateStop, Gesture,
    StopBy,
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
        settled: false,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        said_to: None,
        name_confirmed: false,
        seems_for_it: false,
        name_read: false,
        again: None,
        care: false,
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
    assert_eq!(held(&gate, 10 * S + HOLDS_US - 1), all);
    // Then the lamp is its own again, though nobody has said a word to it since.
    assert_eq!(held(&gate, 10 * S + HOLDS_US), (vec![], None));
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
    for kind in [None, Some(CallKind::Start)] {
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

/// "Wait" ends what runs, once, and nothing is held for it: the gate says that the lamp was told to wait
/// until somebody speaks to it (contract 0.346). A line said to somebody else changes
/// nothing, and neither does one that ended before it.
#[test]
fn a_wait_ends_what_runs_and_is_known_until_somebody_speaks_to_the_lamp() {
    let wait = Some(CallKind::Pause);
    let told = |gate: &Gate| gate.hold(30 * S).told_to_wait.map(|told| told.since_us);
    let mut gate = read_unmuted();
    let verdict = CallVerdict {
        ended_us: Some(9 * S),
        ..judged("line-2", wait, 10 * S)
    };
    let asked = gate.verdict(&verdict, 10 * S).unwrap();
    assert_eq!(asked.check(), Ok(()));
    assert_eq!(
        (asked.id.as_str(), asked.by, asked.said()),
        ("wait-line-2", StopBy::Wait, 9 * S)
    );
    assert_eq!(GateStop::of(&asked.asks()), Some(asked));
    assert_eq!(held(&gate, 10 * S), (vec![], None));
    assert_eq!(gate.verdict(&verdict, 10 * S), None, "once");
    let settled = |line: &str, open: bool, ended_us| CallVerdict {
        called: Called { open, why: None },
        settled: true,
        ended_us: Some(ended_us),
        ..judged(line, None, ended_us + S)
    };
    let own = CallVerdict {
        kind: wait,
        ..settled("line-2", false, 9 * S)
    };
    for verdict in [
        own,
        settled("line-1", true, 8 * S),
        settled("line-3", false, 20 * S),
    ] {
        assert_eq!(gate.verdict(&verdict, verdict.at_us), None);
        assert_eq!(told(&gate), Some(9 * S), "{verdict:?}");
    }
    // A gate that begins again knows it from its own last word.
    let mut again = read_unmuted();
    again.held_before(&gate.hold(30 * S));
    assert_eq!(told(&again), Some(9 * S));
    let next = settled("line-5", true, 22 * S);
    gate.verdict(&next, next.at_us);
    assert_eq!(told(&gate), None);
    // "Wait... no, stop": the stop after it, in the same line, is one of its own.
    gate.verdict(&judged("line-6", wait, 40 * S), 40 * S);
    let stop = gate.verdict(&judged("line-6", Some(CallKind::Stop), 41 * S), 41 * S);
    assert_eq!(
        stop.map(|stop| (stop.id, stop.by)),
        Some(("line-6".into(), StopBy::Said))
    );
    assert_eq!(told(&gate), None);
}

/// What `pai-stop` hears at `word_us`, over `words` and a `move`.
fn word(word_us: u64, words: bool, r#move: bool) -> StopHeard {
    StopHeard {
        score: 0.93,
        ago_ms: 0,
        word_us,
        word: None,
        over: pai_msgs::StopOver { words, r#move },
    }
}

/// `pai-mind` knows what each word up to `until_us` was.
fn known(until_us: u64) -> StopSettled {
    StopSettled { until_us }
}

/// A stop word heard over something to stop (contracts 0.308 and 0.338): the lamp's moves are held at
/// once, no stop is said, and they stay held, however long it takes, until the mind knows what that very
/// word was. Its words are not held (0.403). A stop among them is said as one.
#[test]
fn a_word_that_may_be_a_stop_holds_the_lamp_until_it_is_known_what_it_was() {
    let body = (vec!["move".to_owned()], Some("maybe_stop".to_owned()));
    let mut gate = read_unmuted();
    gate.heard(&word(10 * S, false, true));
    for at_us in [10 * S, 13 * S, 40 * S] {
        assert_eq!(held(&gate, at_us), body);
    }
    assert_eq!(gate.hold(40 * S).word_us, Some(10 * S));
    // Of a word before it nothing follows, nor of any verdict.
    gate.settled(&known(10 * S - 1));
    assert_eq!(gate.verdict(&judged("line-1", None, 40 * S), 40 * S), None);
    assert_eq!(held(&gate, 40 * S), body);
    // A second word while the first is judged: only when that is known too.
    gate.heard(&word(41 * S, true, false));
    gate.settled(&known(10 * S));
    assert_eq!(held(&gate, 42 * S), body);
    gate.settled(&known(41 * S));
    assert_eq!(held(&gate, 42 * S), (vec![], None));
    // One lost is no loss: it is said again, and further.
    gate.heard(&word(50 * S, true, false));
    gate.settled(&known(60 * S));
    assert_eq!(held(&gate, 50 * S), (vec![], None));
    // "Stop": said as one, and what was held for it is over with it.
    gate.heard(&word(70 * S, false, true));
    gate.settled(&known(70 * S));
    let stop = judged("line-2", Some(CallKind::Stop), 71 * S);
    assert!(gate.verdict(&stop, 71 * S).is_some());
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    assert_eq!(held(&gate, 71 * S), all);
    assert_eq!(held(&gate, 71 * S + HOLDS_US), (vec![], None));
    // Over its words alone the body is held too; over nothing it is a word of a talk.
    for (over, holds) in [
        (word(80 * S, true, false), true),
        (word(80 * S, false, false), false),
    ] {
        let mut gate = read_unmuted();
        gate.heard(&over);
        assert_eq!(!held(&gate, 80 * S).0.is_empty(), holds, "{over:?}");
    }
}

/// With no mind there nobody can say that it was a "wait": it was a stop, once,
/// as old as the word. With nothing heard, a mind that is gone stops nothing.
#[test]
fn a_word_nobody_can_judge_is_a_stop() {
    let mut gate = read_unmuted();
    assert_eq!(gate.unjudged(9 * S), None);
    gate.heard(&word(10 * S, false, true));
    let stop = gate.unjudged(10 * S + 20_000).unwrap();
    assert_eq!((stop.by, stop.said()), (StopBy::Said, 10 * S));
    assert!(stop.check().is_ok());
    assert_eq!(held(&gate, 10 * S + 20_000).0, vec!["all".to_owned()]);
    assert_eq!(gate.unjudged(10 * S + 40_000), None);
    // One the mind knew is none.
    gate.heard(&word(20 * S, true, false));
    gate.settled(&known(20 * S));
    assert_eq!(gate.unjudged(21 * S), None);
}

/// The gate itself begins again while it holds: its own `gate/hold` says for which word, and it holds on
/// for that one.
#[test]
fn a_gate_begun_again_holds_on_for_the_same_word() {
    let mut before = read_unmuted();
    before.heard(&word(10 * S, true, false));
    let said = before.hold(10 * S);
    assert_eq!(said.check(), Ok(()));
    let mut again = read_unmuted();
    again.held_before(&said);
    assert_eq!(again.hold(11 * S), said);
    again.settled(&known(10 * S));
    assert_eq!(held(&again, 11 * S), (vec![], None));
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

/// "Stop", something new asked for, and "stop" again, all within the three seconds after the first: the
/// second is a word nobody knows yet, and is said as one. So is a "wait" said there.
#[test]
fn what_is_said_right_after_a_stop_is_not_hidden_by_it() {
    let mut gate = read_unmuted();
    let stop = judged("line-1", Some(CallKind::Stop), 10 * S);
    assert!(gate.verdict(&stop, 10 * S).is_some());
    gate.heard(&word(12 * S, true, false));
    let hold = gate.hold(12 * S);
    assert_eq!(hold.check(), Ok(()));
    assert_eq!(hold.scopes, ["all"]);
    assert_eq!(hold.why.as_deref(), Some(GateHold::MAYBE_STOP));
    assert_eq!(hold.word_us, Some(12 * S));
    // It was none: what is left is the first one's.
    gate.settled(&known(12 * S));
    let all = (vec!["all".to_owned()], Some("stop".to_owned()));
    assert_eq!(held(&gate, 12 * S), all);
    // The first one's three seconds are over, and the word isn't known yet.
    gate.heard(&word(12 * S + 1, true, false));
    assert_eq!(held(&gate, 10 * S + HOLDS_US).0, ["move"]);
    gate.settled(&known(13 * S));

    let wait = judged("line-2", Some(CallKind::Pause), 12 * S);
    assert!(gate.verdict(&wait, 12 * S).is_some());
    let told = gate.hold(12 * S).told_to_wait.unwrap();
    assert_eq!((told.line.as_str(), told.since_us), ("line-2", 12 * S));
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

fn gate_mute(muted: bool, sleep: bool, by: pai_msgs::GateMuteBy) -> pai_msgs::GateMuteRequest {
    use pai_msgs::{MuteReason, MutedBy};
    pai_msgs::GateMuteRequest {
        muted,
        reason: (muted && sleep).then_some(MuteReason::Sleep),
        muted_by: (muted && sleep).then_some(MutedBy::Sleep),
        by,
    }
}

fn by_ask(stood: &mute::Record, ask: &pai_msgs::GateMuteRequest) -> mute::Record {
    assert_eq!(ask.check(), Ok(()));
    let next = stood.after(ask, 5);
    assert_eq!(next.says(false).check(), Ok(()));
    next
}

/// Contract 0.19 and 0.21: an ask is kept as what it is, and a lift that gives a reason is no ask.
#[test]
fn an_ask_is_kept_as_what_it_is() {
    use pai_msgs::{GateMuteBy, MutedBy};
    let none = mute::Record::open();
    for by in [GateMuteBy::Head, GateMuteBy::Button] {
        let sleep = by_ask(&none, &gate_mute(true, true, by));
        assert_eq!(sleep.mute(), Mute::PutToSleep);
        assert_eq!(sleep.says(false).muted_by, Some(MutedBy::Sleep));
        assert!(!sleep.says(false).control);
    }
    let mut guard = gate_mute(true, false, GateMuteBy::Button);
    guard.muted_by = Some(MutedBy::RestartGuard);
    let guard = by_ask(&none, &guard);
    assert_eq!(guard.says(false).muted_by, Some(MutedBy::RestartGuard));
    assert_eq!(guard.mute(), Mute::Muted);
    let mut wrong = gate_mute(false, false, GateMuteBy::Button);
    wrong.muted_by = Some(MutedBy::Button);
    assert!(wrong.check().is_err(), "a lift says no muted_by");
}

/// A computer's mute stands beside a person's: its lift lifts its own alone, whichever came first. A
/// hand lifts both. Asleep never takes the place of a person's plain mute.
#[test]
fn a_computer_never_lifts_a_persons_mute() {
    use pai_msgs::{GateMuteBy, MutedBy};
    let computer = |on| gate_mute(on, false, GateMuteBy::Computer);
    let none = mute::Record::open();
    // Carried over from an older build: a plain mute that says nobody.
    let mut carried = by_ask(&none, &gate_mute(true, false, GateMuteBy::Button));
    carried.muted_by = None;
    for persons in [
        by_ask(&none, &gate_mute(true, true, GateMuteBy::Head)),
        by_ask(&none, &gate_mute(true, false, GateMuteBy::Button)),
        carried,
    ] {
        let both = by_ask(&persons, &computer(true));
        assert!(both.says(false).control && both.says(false).muted_by.is_some());
        // Beside a sleep it keeps the lamp from hearing its name.
        let stands = match persons.mute() {
            Mute::PutToSleep => Mute::PutToSleepAndMuted,
            mute => mute,
        };
        assert_eq!(both.mute(), stands);
        let left = by_ask(&both, &computer(false));
        assert_eq!(
            (left.mute(), left.says(false).control),
            (persons.mute(), false)
        );
        for by in [GateMuteBy::Head, GateMuteBy::Button, GateMuteBy::App] {
            assert_eq!(
                by_ask(&both, &gate_mute(false, false, by)).mute(),
                Mute::Open
            );
        }
        // A computer that holds none lifts nothing.
        assert_eq!(by_ask(&persons, &computer(false)).mute(), persons.mute());
    }
    // Its own first, then a person's sleep.
    let held = by_ask(&none, &computer(true));
    assert_eq!(
        (held.says(false).muted_by, held.says(false).control),
        (None, true)
    );
    assert_eq!(by_ask(&held, &computer(false)).mute(), Mute::Open);
    let both = by_ask(&held, &gate_mute(true, true, GateMuteBy::Head));
    assert_eq!(both.mute(), Mute::PutToSleepAndMuted);
    assert_eq!(by_ask(&both, &computer(false)).mute(), Mute::PutToSleep);
    let plain = by_ask(&none, &gate_mute(true, false, GateMuteBy::Button));
    let sleep = by_ask(&plain, &gate_mute(true, true, GateMuteBy::Head));
    assert_eq!(sleep.says(false).muted_by, Some(MutedBy::Button));
}

/// Contract 0.19: a mute stands though it can't be written, says so, and is written once it can be. A
/// lift that can't be written lifts nothing. What is kept survives a restart.
#[test]
fn a_mute_stands_before_it_is_kept_and_a_lift_only_once_it_is() {
    use pai_msgs::GateMuteBy;
    let dir = tempfile::tempdir().unwrap();
    let (kept_in, gone) = (dir.path().join("kept"), dir.path().join("gone"));
    std::fs::create_dir(&kept_in).unwrap();
    let after = |standing: &mute::Standing, on| {
        by_ask(standing.now(), &gate_mute(on, false, GateMuteBy::Button))
    };
    let read = |dir: &std::path::Path| mute::load(dir, &dir.join("none"));
    let mut standing = mute::Standing::from(mute::Record::open());
    let muted = after(&standing, true);
    assert!(!standing.take(&gone, muted).unwrap());
    assert_eq!(standing.now().mute(), Mute::Muted);
    assert!(!standing.keep_in(&gone), "the disk still takes nothing");
    assert!(standing.keep_in(&kept_in));
    assert!(!standing.keep_in(&kept_in), "once");
    assert_eq!(read(&kept_in), Mute::Muted);
    let lift = after(&standing, false);
    assert!(standing.take(&gone, lift.clone()).is_err());
    assert_eq!(standing.now().mute(), Mute::Muted);
    assert!(standing.take(&kept_in, lift).unwrap());
    assert_eq!(
        (standing.now().mute(), read(&kept_in)),
        (Mute::Open, Mute::Open)
    );
}

/// With the slide closed the lamp is asleep, whoever muted it or nobody; the button's plain mute stays
/// one, and a computer's stands beside it.
#[test]
fn a_closed_slide_is_a_sleep_and_never_takes_the_place_of_a_plain_mute() {
    use pai_msgs::GateMuteBy;
    let open = mute::Record::open();
    let sleep = by_ask(&open, &gate_mute(true, true, GateMuteBy::Head));
    let plain = by_ask(&open, &gate_mute(true, false, GateMuteBy::Button));
    let computers = by_ask(&open, &gate_mute(true, false, GateMuteBy::Computer));
    for (record, asleep, control) in [
        (&open, true, false),
        (&sleep, true, false),
        (&plain, false, false),
        (&computers, true, true),
    ] {
        let says = record.says(true);
        assert_eq!(says.check(), Ok(()), "{record:?}");
        assert_eq!(
            (says.muted, says.asleep(), says.control),
            (true, asleep, control),
            "{record:?}"
        );
    }
    // A sleep is the slide's from then on, and ends with it; nothing else is lifted.
    assert_eq!(
        sleep.slide_closes(2).map(|record| record.mute()),
        Some(Mute::Open)
    );
    assert!(
        [&open, &plain, &computers]
            .iter()
            .all(|record| record.slide_closes(2).is_none())
    );
}

/// The slide as it is known: closed at once, open once it has read so for [`OPEN_STEADY_US`]. What can't
/// be read leaves it as it was, and a lamp with none wired has none closed.
#[test]
fn a_slide_closes_at_once_and_opens_once_it_is_steady() {
    let mut gate = read_unmuted();
    assert_eq!(gate.slide_closed(), None);
    let read = |level: Option<bool>| controls(Some(switch(level)), false);
    let (open, closed, lost) = (read(Some(false)), read(Some(true)), read(None));
    let ms = |ms: u64| S + ms * 1_000;
    for (state, at_us, known) in [
        (&lost, ms(0), None),
        (&open, ms(20), Some(false)),
        (&closed, ms(40), Some(true)),
        (&open, ms(60), Some(true)),
        (&open, ms(100), Some(true)),
        // It bounced: from the beginning again.
        (&closed, ms(110), Some(true)),
        (&open, ms(130), Some(true)),
        (&open, ms(180), Some(true)),
        (&open, ms(190), Some(false)),
        (&closed, ms(200), Some(true)),
        // Opened while it couldn't be read.
        (&lost, ms(220), Some(true)),
        (&open, ms(240), Some(true)),
        (&open, ms(300), Some(false)),
        (&closed, ms(320), Some(true)),
        (&controls(None, true), ms(340), Some(false)),
    ] {
        gate.controls(state, at_us);
        assert_eq!(gate.slide_closed(), known, "at {at_us}");
        // Never open to the senses and asleep, nor the other way round.
        let senses = gate.senses(at_us);
        assert_eq!(senses.open, known == Some(false), "at {at_us}: {senses:?}");
    }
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

/// A hand on the head in a dance somebody asked for, without a word: a stop, as over its words. In a dance or a move of its own, as it
/// is petted, and once nobody tells any more what it does, a hand is a hand.
#[test]
fn a_hand_on_the_head_ends_what_the_lamp_was_asked_for() {
    let hand = |began_us: u64| {
        let mut hand = touch(began_us, began_us + 20_000, true);
        hand.gesture = pai_msgs::TouchGesture::Touch;
        hand.when_quiet = TouchIntent::Notice;
        hand.released_us = None;
        hand
    };
    // As `pai-act` says it: its "hm" at a tap is asked by that touch.
    let act = |from: &str, asked_by: Option<&str>, what: &str| -> ActNow {
        let mut now = serde_json::json!({"id": "a-1", "from": from, "kind": "act", "what": what, "since_us": 9 * S});
        if let Some(asked_by) = asked_by {
            now["asked_by"] = asked_by.into();
        }
        let none = serde_json::json!({"now": null, "waiting": []});
        let head = serde_json::json!({"now": now, "waiting": []});
        serde_json::from_value(serde_json::json!({"head": head, "voice": none, "skills": none}))
            .unwrap()
    };
    for (from, asked_by, what, stops) in [
        ("talk", None, "dance_529", true),
        ("skill", None, "dance_529", true),
        ("app", None, "dance_529", true),
        ("thought", None, "dance_529", false),
        // The thinking does what somebody asked for.
        ("thought", Some("line-1"), "dance_529", true),
        ("expression", Some("touch-1"), "hm", false),
        ("attention", None, "look", false),
    ] {
        let mut gate = read_unmuted();
        gate.voice(VoiceState::of(Voice::Resting), 10 * S);
        let act = act(from, asked_by, what);
        act.check().unwrap();
        gate.act(&act, 10 * S);
        let stop = gate.touched(&hand(10 * S), 10 * S + 25_000);
        assert_eq!(
            stop.map(|stop| stop.by),
            stops.then_some(StopBy::Touch),
            "{from} {asked_by:?}"
        );
        // The same hand asks no second one.
        assert!(gate.touched(&hand(10 * S), 10 * S + 45_000).is_none());
        gate.act(&ActNow::default(), 11 * S);
        assert!(
            gate.touched(&hand(11 * S), 11 * S + 25_000).is_none(),
            "it's over"
        );
        gate.act(&act, 12 * S);
        let later = 12 * S + ActNow::LASTS.as_micros() as u64 + 1;
        assert!(
            gate.touched(&hand(later), later + 25_000).is_none(),
            "nobody tells of it any more"
        );
    }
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
        gate.voice(VoiceState::of(voice), at_us);
        gate
    };
    let mut gate = speaking(Voice::Speaking, 10 * S);
    let stop = (gate.touched(&hand(10 * S, 10 * S + 60_000, true), 10 * S + 70_000)).unwrap();
    assert_eq!((stop.by, stop.said_us), (StopBy::Touch, Some(10 * S)));
    assert!(stop.check().is_ok(), "{stop:?}");
    assert_eq!(held(&gate, 11 * S).1.as_deref(), Some("stop"));
    // The same hand told again, and as it is let go, asks nothing more.
    assert_eq!(
        gate.touched(&hand(10 * S, 10 * S + 60_000, true), 10 * S + 80_000),
        None
    );
    assert_eq!(
        gate.touched(&touch(10 * S, 10 * S + 200_000, true), 10 * S + 210_000),
        None
    );
    // Another hand is another stop.
    gate.voice(VoiceState::of(Voice::Speaking), 70 * S);
    assert!(
        gate.touched(&hand(70 * S, 70 * S + 60_000, true), 70 * S + 70_000)
            .is_some()
    );
    // It lets somebody talk, and has more to say: a hand is for that.
    let mut lets_talk = speaking(Voice::Listening, 80 * S);
    let while_held = hand(80 * S, 80 * S + 60_000, true);
    assert_eq!(lets_talk.touched(&while_held, 80 * S + 70_000), None);
    lets_talk.voice(
        VoiceState {
            holds: true,
            ..VoiceState::of(Voice::Listening)
        },
        80 * S,
    );
    assert!(
        lets_talk
            .touched(&while_held, 80 * S + 80_000)
            .is_some_and(|stop| stop.by == StopBy::Touch)
    );
    // In the quiet, with a voice that says nothing any more, with touch off, read late or asleep and silent: no stop.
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
    let mut asleep = speaking(Voice::Resting, 20 * S);
    asleep.muted(Mute::PutToSleep);
    assert_eq!(of(&mut asleep, true, 0), None);
    // What sounds on a lamp put to sleep is an alarm (contract 0.367): the hand ends it.
    let mut rings = speaking(Voice::Speaking, 20 * S);
    rings.muted(Mute::PutToSleep);
    assert!(of(&mut rings, true, 0).is_some());
}

/// Contract 0.367: what the lamp may say goes by what a person wants, not by what may come in. Asleep it
/// says only what they set; muted or behind the slide, nothing. What was asked before they wanted less ends,
/// and a mute over a sleep ends what sounds then too.
#[test]
fn what_the_lamp_may_say_goes_by_what_a_person_wants() {
    let mut gate = Gate::new();
    let says = |gate: &mut Gate, at_us: u64| {
        let says = gate.may_say(at_us).unwrap();
        assert!(says.check().is_ok(), "{says:?}");
        (says.may, says.ends_before_us)
    };
    assert_eq!(gate.may_say(S), None);
    gate.muted(Mute::Open);
    let open = controls(Some(switch(Some(false))), false);
    let closed = controls(Some(switch(Some(true))), false);
    gate.controls(&open, 2 * S);
    assert_eq!(says(&mut gate, 2 * S), (MaySay::All, None));
    gate.muted(Mute::PutToSleep);
    assert_eq!(says(&mut gate, 3 * S), (MaySay::Set, Some(3 * S)));
    gate.controls(&open, 4 * S);
    assert_eq!(says(&mut gate, 4 * S), (MaySay::Set, Some(3 * S)));
    gate.muted(Mute::Muted);
    assert_eq!(says(&mut gate, 5 * S), (MaySay::Nothing, Some(5 * S)));
    gate.muted(Mute::Open);
    gate.controls(&open, 5 * S);
    assert_eq!(says(&mut gate, 5 * S), (MaySay::All, None));
    gate.controls(&closed, 6 * S);
    assert_eq!(says(&mut gate, 6 * S), (MaySay::Nothing, Some(6 * S)));
    // Begun again on a lamp asleep: whatever sounds is from before.
    let mut again = Gate::new();
    again.muted(Mute::PutToSleep);
    again.controls(&open, 7 * S);
    assert_eq!(says(&mut again, 7 * S), (MaySay::Set, Some(7 * S)));
}

/// A gate begun again says nothing of what it doesn't know yet, and asks for no quiet of its own: an
/// alarm that sounds on a sleeping lamp sounds on. A mute it reads itself, so it says that at once, and a
/// slide closed meanwhile counts from now.
#[test]
fn a_gate_begun_again_ends_nothing_by_itself() {
    let asleep = GateMaySay {
        may: MaySay::Set,
        ends_before_us: Some(3 * S),
    };
    let begun = |mute: Mute, before: &GateMaySay| {
        let mut gate = Gate::new();
        gate.let_say_before(before);
        gate.muted(mute);
        gate
    };
    let slide = |closed: bool| controls(Some(switch(Some(closed))), false);
    let nothing = |since: u64| GateMaySay {
        may: MaySay::Nothing,
        ends_before_us: Some(since),
    };

    let mut gate = begun(Mute::PutToSleep, &asleep);
    assert_eq!(gate.may_say(7 * S), None);
    gate.controls(&slide(false), 7 * S);
    assert_eq!(gate.may_say(7 * S), Some(asleep.clone()));

    let mut gate = begun(Mute::PutToSleep, &asleep);
    gate.controls(&slide(true), 7 * S);
    assert_eq!(gate.may_say(7 * S), Some(nothing(7 * S)));

    let mut gate = begun(Mute::Muted, &nothing(4 * S));
    assert_eq!(gate.may_say(7 * S), Some(nothing(4 * S)));

    let all = GateMaySay::of(MaySay::All);
    let mut gate = begun(Mute::Open, &all);
    assert_eq!(gate.may_say(7 * S), None);
    gate.controls(&slide(false), 7 * S);
    assert_eq!(gate.may_say(7 * S), Some(all));
}

/// Nobody asked for quiet as the slide can't be read: what sounds goes on, what they set still sounds, and
/// a mute asked then counts.
#[test]
fn a_fault_takes_away_only_the_lamps_own_words() {
    let mut gate = read_unmuted();
    gate.controls(&controls(Some(switch(Some(false))), false), S);
    let gone = S + CONTROLS_GONE_US;
    assert_eq!(shut_why(&gate, gone).as_deref(), Some("controls_gone"));
    let says = gate.may_say(gone).unwrap();
    assert_eq!((says.may, says.ends_before_us), (MaySay::Set, None));
    assert!(says.lets(true) && !says.lets(false) && !says.ends(1));
    gate.muted(Mute::Muted);
    let says = gate.may_say(gone + S).unwrap();
    assert_eq!((says.may, says.ends(gone)), (MaySay::Nothing, true));
    assert_eq!(gate.senses(gone + S).slide(), pai_msgs::SlideState::Unknown);
}

/// A tap on a sleeping lamp only wakes it; while an alarm sounds there it ends that too.
#[test]
fn a_tap_on_a_sleeping_lamp_ends_the_alarm_that_sounds() {
    let mut gate = read_unmuted();
    assert_eq!(gate.controls(&pressed(1, true), S), None);
    gate.muted(Mute::PutToSleep);
    let mut tap = touch(2 * S, 2 * S + 60_000, true);
    tap.when_asleep = Some(TouchIntent::Wake);
    assert_eq!(gate.touched(&tap, 2 * S + 70_000), None);
    gate.voice(VoiceState::of(Voice::Speaking), 3 * S);
    let mut tap = touch(3 * S, 3 * S + 60_000, true);
    tap.when_asleep = Some(TouchIntent::Wake);
    let stop = gate.touched(&tap, 3 * S + 70_000).unwrap();
    assert_eq!((stop.by, stop.said_us), (StopBy::Touch, Some(3 * S)));
    gate.voice(VoiceState::of(Voice::Speaking), 9 * S);
    assert!(gate.controls(&pressed(2, true), 9 * S).is_some());
}

/// Put to sleep, by a word or a hand, it may be listened to for its name alone, and its name wakes it (the PM, 28 Dec:
/// "Call my name and I'll wake up", called seven times, and it slept on). Muted or with the slide closed nothing is
/// listened for, whatever is heard.
#[test]
fn its_name_wakes_a_lamp_put_to_sleep_and_never_a_muted_one() {
    let name = |score: f32, ago_ms: u32| pai_msgs::NameHeard {
        hearing: 0,
        score,
        ago_ms,
        rising: false,
        greeted: None,
    };
    const S: u64 = 1_000_000;
    for (mute, closed) in [
        (Mute::PutToSleep, false),
        (Mute::PutToSleep, true),
        (Mute::Muted, false),
        (Mute::Open, false),
    ] {
        let mut gate = Gate::new();
        gate.controls(&controls(Some(switch(Some(closed))), false), 10 * S);
        gate.muted(mute);
        let _ = gate.may_say(10 * S);
        gate.controls(&controls(Some(switch(Some(closed))), false), 20 * S);
        let senses = gate.senses(20 * S);
        senses.check().unwrap();
        let hears = (mute, closed) == (Mute::PutToSleep, false);
        assert_eq!(senses.name, hears, "{mute:?} {closed}");
        assert!(!senses.open || mute == Mute::Open);
        assert_eq!(gate.woken_by(&name(0.95, 300), 20 * S, 20 * S), hears);
        // Not as sure as a call, or called before it slept.
        assert!(!gate.woken_by(&name(0.89, 300), 20 * S, 20 * S));
        assert!(!gate.woken_by(&name(0.95, 11_000), 20 * S, 20 * S));
    }
}

/// Its name ends the sleep. Where a paired computer has muted the lamp too, nothing is listened for, whichever came first.
#[test]
fn a_name_ends_the_sleep_alone() {
    let asleep = mute::Record {
        muted: true,
        sleep: true,
        muted_by: Some("sleep".into()),
        by: "said".into(),
        ..mute::Record::open()
    };
    assert!(asleep.says(false).hears_name && !asleep.says(true).hears_name);
    asleep.says(false).check().unwrap();
    let woken = asleep.woken(7).unwrap();
    assert_eq!((woken.mute(), woken.by.as_str()), (Mute::Open, "name"));
    let both = mute::Record {
        control: true,
        ..asleep
    };
    assert_eq!(both.mute(), Mute::PutToSleepAndMuted);
    both.says(false).check().unwrap();
    let mut gate = Gate::new();
    gate.controls(&controls(Some(switch(Some(false))), false), 10);
    gate.muted(both.mute());
    let senses = gate.senses(10);
    assert!(!senses.open && !senses.name, "{senses:?}");
    // What was set still rings, as in any sleep.
    assert_eq!(gate.may_say(10).unwrap().may, pai_msgs::MaySay::Set);
    for other in [mute::Record::open(), both] {
        assert!(other.woken(8).is_none());
        assert!(!other.says(false).hears_name);
    }
}

/// `call/open` as `pai-mind` says it: the ear open to a hand until `until_us`, or closed.
fn ear(until_us: Option<u64>) -> CallOpen {
    CallOpen {
        open: until_us.map(|until_us| pai_msgs::EarOpen {
            why: CalledWhy::Touch,
            since_us: 1,
            until_us,
        }),
    }
}

fn turn(line: &str, state: &str, words: Option<bool>) -> HearingTurn {
    serde_json::from_value(
        serde_json::json!({"line": line, "state": state, "since_us": 1, "words": words}),
    )
    .unwrap()
}

/// A lamp put to sleep, and a short touch at 10 s that the mind has opened its ear for.
fn touched_asleep() -> Gate {
    let mut gate = read_unmuted();
    gate.controls(&pressed(1, true), 9 * S);
    gate.muted(Mute::PutToSleep);
    assert_eq!(shut_why(&gate, 9 * S).as_deref(), Some("put_to_sleep"));
    gate.ear(&ear(Some(18 * S)), 9 * S);
    assert!(!gate.senses(9 * S).open, "nobody has touched it");
    // Read before the touch it is for.
    gate.touched(&touch(9 * S, 9 * S + 60_000, true), 9 * S + 70_000);
    assert!(gate.senses(9 * S + 70_000).open);
    gate.ear(&ear(None), 9 * S + 80_000);
    assert!(!gate.senses(9 * S + 80_000).open);
    gate.controls(&pressed(1, true), 10 * S);
    gate.touched(&touch(10 * S, 10 * S + 60_000, true), 10 * S + 70_000);
    assert!(
        !gate.senses(10 * S + 70_000).open,
        "the mind hasn't opened its ear"
    );
    gate.ear(&ear(Some(18 * S)), 10 * S + 80_000);
    let senses = gate.senses(10 * S + 80_000);
    assert_eq!(
        (senses.open, senses.why.as_deref()),
        (true, Some(GateSenses::TOUCHED))
    );
    assert!(!senses.may_see(), "its eyes stay shut");
    let may = gate.may_say(10 * S + 80_000).unwrap();
    assert_eq!(may.may, MaySay::Set, "the sleep still stands");
    gate
}

/// Nobody speaks: once the ear closes, or nobody says any more that it is open, it sleeps on.
#[test]
fn a_short_touch_opens_the_ears_of_a_sleeping_lamp_and_it_sleeps_on() {
    let mut gate = touched_asleep();
    gate.controls(&pressed(1, true), 12 * S);
    gate.ear(&ear(None), 12 * S);
    assert_eq!(shut_why(&gate, 12 * S).as_deref(), Some("put_to_sleep"));
    gate.ear(&ear(Some(18 * S)), 12 * S + 1);
    assert!(!gate.senses(12 * S + 1).open, "a new touch, or none");
    assert!(!gate.spoken_awake());
    let mut gate = touched_asleep();
    gate.controls(&pressed(1, true), 14 * S);
    assert!(!gate.senses(14 * S).open, "the mind is silent");
    // Before anybody speaks nobody tells of a line. One that is told of no more is over.
    let mut gate = touched_asleep();
    gate.deaf();
    assert!(gate.senses(10 * S + 90_000).open, "a line may still begin");
    gate.turn(&turn("l-1", "speaking", None), 10 * S + 90_000);
    gate.ear(&ear(None), 11 * S);
    gate.deaf();
    gate.controls(&pressed(1, true), 11 * S);
    assert!(!gate.senses(11 * S).open, "the ear for it is gone");
    // A cough is a line without words, and somebody else's line isn't for the lamp.
    for ends in [true, false] {
        let mut gate = touched_asleep();
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.ear(&ear(None), 12 * S);
        gate.controls(&pressed(1, true), 12 * S);
        assert!(gate.senses(12 * S).open, "somebody is speaking");
        if ends {
            gate.turn(&turn("l-1", "ended", Some(false)), 12 * S);
        } else {
            let mut others = judged("l-1", None, 12 * S);
            (others.called.open, others.settled) = (false, true);
            gate.verdict(&others, 12 * S);
        }
        assert!(!gate.senses(12 * S).open && !gate.spoken_awake());
    }
}

/// Somebody speaks to it after the touch: it wakes. "Stop" is for the alarm, and it sleeps on.
#[test]
fn a_word_after_the_touch_wakes_it_and_a_stop_does_not() {
    for (kind, wakes) in [(None, true), (Some(CallKind::Stop), false)] {
        let mut gate = touched_asleep();
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        let mut verdict = judged("l-1", None, 11 * S);
        (verdict.called.open, verdict.settled) = (true, false);
        gate.verdict(&verdict, 11 * S);
        assert!(!gate.spoken_awake(), "as it begins, nobody knows yet");
        verdict = judged("l-1", kind, 12 * S);
        (verdict.called.open, verdict.settled) = (kind.is_none(), true);
        gate.verdict(&verdict, 12 * S);
        assert_eq!(gate.spoken_awake(), wakes, "{kind:?}");
        assert!(!gate.spoken_awake(), "told once");
    }
    // A line from before the touch, and one with the slide closed, wake nobody.
    let mut gate = touched_asleep();
    let mut verdict = judged("l-0", None, 12 * S);
    (verdict.called.open, verdict.settled) = (true, true);
    gate.verdict(&verdict, 12 * S);
    assert!(!gate.spoken_awake());
    gate.controls(&controls(Some(switch(Some(true))), false), 12 * S);
    assert_eq!(shut_why(&gate, 12 * S).as_deref(), Some("slide"));
    let mut plain = read_unmuted();
    plain.controls(&pressed(1, true), 10 * S);
    plain.muted(Mute::Muted);
    plain.touched(&touch(10 * S, 10 * S, true), 10 * S);
    plain.ear(&ear(Some(18 * S)), 10 * S);
    assert_eq!(shut_why(&plain, 10 * S).as_deref(), Some("muted"));
}

/// Asleep, it is called by its name or touched, and the two go together (0.470 and 0.521): touched, its ears are open for
/// whatever is said, and its name in that is no waking by the name; once nobody has spoken it hears its name again, and wakes at
/// it. With a computer's mute beside the sleep a touch opens nothing either.
#[test]
fn a_touch_and_its_name_in_one_sleep() {
    let name = pai_msgs::NameHeard {
        hearing: 0,
        score: 0.95,
        ago_ms: 0,
        rising: false,
        greeted: None,
    };
    let mut gate = touched_asleep();
    let _ = gate.may_say(9 * S);
    let at = 10 * S + 90_000;
    let senses = gate.senses(at);
    assert!(senses.open && !senses.name && senses.check().is_ok());
    assert!(
        !gate.woken_by(&name, at, at),
        "the line that follows says whom it is for"
    );
    gate.controls(&pressed(1, true), 12 * S);
    gate.ear(&ear(None), 12 * S);
    let senses = gate.senses(12 * S);
    assert!(!senses.open && senses.name && senses.asleep(), "{senses:?}");
    assert!(gate.woken_by(&name, 12 * S, 12 * S));
    gate.muted(Mute::PutToSleepAndMuted);
    gate.touched(&touch(13 * S, 13 * S + 60_000, true), 13 * S + 70_000);
    gate.ear(&ear(Some(18 * S)), 13 * S + 80_000);
    let senses = gate.senses(13 * S + 80_000);
    assert!(!senses.open && !senses.name, "{senses:?}");
}

/// Whoever speaks to it after a touch may be answered from their first word on, before the gate knows that it is awake. A cough,
/// and a line for somebody else, take that back.
#[test]
fn it_may_answer_whoever_speaks_to_it_after_a_touch() {
    let may = |gate: &mut Gate, at_us| gate.may_say(at_us).unwrap().may;
    for (ends, after) in [
        ("cough", MaySay::Set),
        ("others", MaySay::Set),
        ("lamp", MaySay::All),
    ] {
        let mut gate = touched_asleep();
        let slept = gate.may_say(10 * S + 90_000).unwrap();
        assert_eq!(slept.may, MaySay::Set, "nobody speaks yet");
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.controls(&pressed(1, true), 11 * S);
        assert_eq!(may(&mut gate, 11 * S), MaySay::All, "{ends}: they speak");
        let mut verdict = judged("l-1", None, 12 * S);
        (verdict.called.open, verdict.settled) = (ends == "lamp", true);
        match ends {
            "cough" => gate.turn(&turn("l-1", "ended", Some(false)), 12 * S),
            _ => {
                gate.verdict(&verdict, 12 * S);
            }
        }
        // As the program does with it, in the same pass.
        if gate.spoken_awake() {
            gate.muted(Mute::Open);
        }
        gate.controls(&pressed(1, true), 12 * S);
        assert_eq!(may(&mut gate, 12 * S), after, "{ends}");
        if after == MaySay::Set {
            // An alarm that began to ring meanwhile isn't from before the sleep.
            assert_eq!(gate.may_say(12 * S).unwrap(), slept, "{ends}");
        }
    }
    // The slide's reading goes in the middle of a line.
    let mut deaf = touched_asleep();
    deaf.turn(&turn("l-1", "speaking", None), 11 * S);
    deaf.controls(&pressed(1, true), 11 * S);
    assert_eq!(may(&mut deaf, 11 * S), MaySay::All);
    let gone = 11 * S + CONTROLS_GONE_US;
    assert!(!deaf.senses(gone).open);
    assert_eq!(may(&mut deaf, gone), MaySay::Set, "nobody is heard");
    let mut both = touched_asleep();
    both.muted(Mute::PutToSleepAndMuted);
    both.turn(&turn("l-1", "speaking", None), 11 * S);
    assert_eq!(
        may(&mut both, 11 * S),
        MaySay::Set,
        "beside a computer's mute"
    );
}

/// How far the ear has listened, and the line that is open there.
fn listened(until_us: u64, line: Option<&str>) -> pai_msgs::HearingHeard {
    pai_msgs::HearingHeard {
        until_us,
        line: line.map(|id| pai_msgs::OpenLine {
            id: id.into(),
            start_us: until_us.min(10 * S),
        }),
    }
}

fn like_its_name(score: f32, rising: bool) -> pai_msgs::NameHeard {
    pai_msgs::NameHeard {
        hearing: 10 * S,
        score,
        ago_ms: 100,
        rising,
        greeted: None,
    }
}

/// A lamp put to sleep, whose ear is there, and its name at 10 s, as sure as `score`.
fn pricks_up_its_ears(score: f32) -> Gate {
    let mut gate = read_unmuted();
    gate.controls(&pressed(1, true), 9 * S);
    gate.muted(Mute::PutToSleep);
    let _ = gate.may_say(9 * S);
    let at = 10 * S + 100_000;
    gate.controls(&pressed(1, true), at);
    gate.listened(&listened(9 * S, None), at);
    assert!(!gate.woken_by(&like_its_name(score, true), at, at));
    assert!(!gate.senses(at).open, "it is still being said");
    let over = at + 400_000;
    gate.listened(&listened(9 * S, None), over);
    assert!(!gate.woken_by(&like_its_name(score, false), over, over));
    let senses = gate.senses(over);
    senses.check().unwrap();
    assert_eq!(
        (senses.open, senses.why.as_deref()),
        (true, Some(GateSenses::LIKE_ITS_NAME))
    );
    assert!(senses.asleep() && !senses.may_see() && !senses.name);
    assert_eq!(gate.may_say(over).unwrap().may, MaySay::Set);
    gate
}

/// Surely heard, whether it was called is told by what they said: for the lamp, it wakes; to somebody else, or "stop", and it has slept on,
/// its ears shut at once. That no word of it could be read says nothing against a sure name: "Lamp?" is a call.
#[test]
fn a_sound_like_its_name_opens_its_ears_and_what_was_said_decides() {
    for score in [0.9, 0.97] {
        for (said, wakes) in [
            ("lamp", true),
            ("others", false),
            ("nothing to read", true),
            ("stop", false),
        ] {
            let mut gate = pricks_up_its_ears(score);
            gate.turn(&turn("l-1", "speaking", None), 11 * S);
            for at in [11 * S, 11 * S + S / 2, 12 * S] {
                gate.listened(&listened(at, Some("l-1")), at);
            }
            gate.controls(&pressed(1, true), 12 * S);
            assert!(gate.senses(12 * S).open, "{said}: somebody is speaking");
            assert_eq!(gate.may_say(12 * S).unwrap().may, MaySay::All);
            if said == "nothing to read" {
                gate.turn(&turn("l-1", "ended", Some(false)), 12 * S);
            } else {
                let kind = (said == "stop").then_some(CallKind::Stop);
                let mut verdict = judged("l-1", kind, 12 * S);
                (verdict.called.open, verdict.settled) = (said != "others", true);
                gate.verdict(&verdict, 12 * S);
            }
            assert_eq!(gate.spoken_awake(), wakes, "{said} {score}");
            assert!(!gate.senses(12 * S).open, "{said}: its ears are shut again");
            assert!(gate.senses(12 * S).name, "{said}: it hears its name again");
            assert_eq!(gate.may_say(12 * S).unwrap().may, MaySay::Set, "{said}");
        }
    }
}

/// Nobody spoke, by the ear's own word: the sleep goes on with no wait. Sound from before the name's end says nothing of it.
#[test]
fn a_sound_like_its_name_with_nobody_there_is_over_once_the_ear_has_listened() {
    let mut gate = pricks_up_its_ears(0.9);
    gate.listened(&listened(10 * S + 400_000, None), 10 * S + 600_000);
    assert!(gate.senses(10 * S + 600_000).open, "not listened to yet");
    gate.listened(&listened(10 * S + 600_000, None), 10 * S + 800_000);
    let senses = gate.senses(10 * S + 800_000);
    assert!(!senses.open && senses.name && !gate.spoken_awake());
    // A line is open there that this gate hasn't been told of.
    let mut gate = pricks_up_its_ears(0.9);
    gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
    gate.controls(&pressed(1, true), 11 * S);
    assert!(gate.senses(11 * S).open);
}

/// With no ear to listen, or one that has gone, nothing is opened. Then its name alone wakes it, and a sound like it doesn't.
#[test]
fn with_no_ear_there_its_name_alone_wakes_it() {
    for (score, wakes) in [(0.97, true), (0.85, false), (0.6, false)] {
        let mut gate = read_unmuted();
        gate.controls(&pressed(1, true), 9 * S);
        gate.muted(Mute::PutToSleep);
        let _ = gate.may_say(9 * S);
        gate.controls(&pressed(1, true), 10 * S + 500_000);
        let at = 10 * S + 500_000;
        assert_eq!(
            gate.woken_by(&like_its_name(score, false), at, at),
            wakes,
            "{score}"
        );
        assert!(!gate.senses(at).open);
    }
    // It goes in the middle of a line, and one that begins again knows nothing of that line.
    let mut gate = pricks_up_its_ears(0.97);
    gate.turn(&turn("l-1", "speaking", None), 11 * S);
    gate.controls(&pressed(1, true), 12 * S);
    assert!(!gate.senses(12 * S).open, "silent for more than a second");
    let mut away = pricks_up_its_ears(0.97);
    away.turn(&turn("l-1", "speaking", None), 11 * S);
    away.controls(&pressed(1, true), 12 * S);
    gate.ear_began_again();
    gate.listened(&listened(12 * S, None), 12 * S);
    let senses = gate.senses(12 * S);
    assert!(!senses.open && senses.name, "{senses:?}");
    // The same one, only not heard for a while, still knows it.
    away.listened(&listened(12 * S, Some("l-1")), 12 * S);
    assert!(away.senses(12 * S).open, "{:?}", away.senses(12 * S));
}

/// Lines are told of only while somebody speaks. In the quiet before one, and while it is judged, the ear is there all the same.
#[test]
fn ears_a_sound_opened_go_by_the_ear_and_not_by_whether_a_line_is_told_of() {
    let mut gate = pricks_up_its_ears(0.9);
    gate.deaf();
    gate.turn(&turn("l-1", "speaking", None), 11 * S);
    gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
    gate.turn(&turn("l-1", "ended", Some(true)), 11 * S);
    gate.controls(&pressed(1, true), 11 * S);
    gate.deaf();
    assert!(
        gate.senses(11 * S).open,
        "nobody has said yet whom it was for"
    );
    let mut verdict = judged("l-1", None, 11 * S);
    (verdict.called.open, verdict.settled) = (true, true);
    gate.verdict(&verdict, 11 * S);
    assert!(gate.spoken_awake());
}

/// Muted, by the slide, a person or a paired computer, or awake: such a sound opens nothing. A touch while the ears are open is a touch.
#[test]
fn a_sound_like_its_name_opens_no_muted_lamp_and_a_touch_goes_before_it() {
    for (mute, closed) in [
        (Mute::PutToSleep, true),
        (Mute::Muted, false),
        (Mute::PutToSleepAndMuted, false),
        (Mute::Open, false),
    ] {
        let mut gate = Gate::new();
        let slide = controls(Some(switch(Some(closed))), false);
        gate.controls(&slide, 9 * S);
        gate.muted(mute);
        let _ = gate.may_say(9 * S);
        gate.controls(&slide, 10 * S);
        gate.listened(&listened(9 * S, None), 10 * S);
        let before = gate.senses(10 * S);
        assert!(!gate.woken_by(&like_its_name(0.97, false), 10 * S, 10 * S));
        assert_eq!(gate.senses(10 * S), before, "{mute:?} {closed}");
    }
    let mut muted = pricks_up_its_ears(0.97);
    muted.muted(Mute::PutToSleepAndMuted);
    assert!(!muted.senses(10 * S + 600_000).open);
    let mut gate = pricks_up_its_ears(0.9);
    let at = 10 * S + 600_000;
    gate.turn(&turn("l-1", "speaking", None), at);
    gate.touched(&touch(10 * S + 500_000, at, true), at);
    gate.ear(&ear(Some(18 * S)), at);
    assert_eq!(gate.senses(at).why.as_deref(), Some(GateSenses::TOUCHED));
    let mut verdict = judged("l-1", None, at);
    (verdict.called.open, verdict.settled) = (true, true);
    gate.verdict(&verdict, at);
    assert!(
        gate.spoken_awake(),
        "the line begun before the touch counts"
    );
}

/// What the mind made of the line was lost on the way. The next line it judges was said into the same open ears: a call wakes the lamp,
/// anything else shuts them, and no ears stay open for a word that never comes.
#[test]
fn a_lost_verdict_leaves_no_ears_open_and_no_call_unheard() {
    let lost = || {
        let mut gate = pricks_up_its_ears(0.9);
        gate.turn(&turn("l-1", "speaking", None), 10 * S + 900_000);
        gate.turn(&turn("l-1", "ended", Some(true)), 11 * S);
        gate.listened(&listened(11 * S, None), 11 * S);
        gate.controls(&pressed(1, true), 11 * S);
        assert!(gate.senses(11 * S).open, "its verdict is still to come");
        gate
    };
    let said = |line: &str, open: bool, settled: bool| {
        let mut verdict = judged(line, None, 11 * S);
        (verdict.called.open, verdict.settled) = (open, settled);
        verdict
    };
    for calls in [true, false] {
        let mut gate = lost();
        for settled in [false, true] {
            let verdict = said("l-2", calls, settled);
            if !settled {
                gate.missed_a_verdict(Some(&verdict));
            }
            gate.verdict(&verdict, 11 * S);
            assert_eq!(gate.senses(11 * S).open, !settled, "{calls}");
        }
        assert_eq!(gate.spoken_awake(), calls);
        assert!(gate.senses(11 * S).name);
    }
    // Only its first word was lost, or one that can't be read came after it.
    let mut gate = lost();
    let its_own = said("l-1", true, true);
    gate.missed_a_verdict(Some(&its_own));
    gate.verdict(&its_own, 11 * S);
    assert!(gate.spoken_awake());
    let mut gate = lost();
    gate.missed_a_verdict(None);
    assert!(!gate.senses(11 * S).open && gate.senses(11 * S).name);
    // Before anybody spoke none is awaited.
    let mut gate = pricks_up_its_ears(0.9);
    gate.missed_a_verdict(Some(&said("l-0", false, true)));
    assert!(gate.senses(10 * S + 600_000).open);
}

/// "Lamp?" and no more, surely heard, and the reader made no word of it: that is a call, once it is over. Until then they may go on.
#[test]
fn a_bare_name_that_no_reader_could_write_is_a_call_all_the_same() {
    let mut gate = pricks_up_its_ears(0.97);
    gate.turn(&turn("l-1", "speaking", None), 11 * S);
    gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
    gate.turn(&turn("l-1", "pausing", Some(false)), 11 * S + S / 4);
    assert!(!gate.spoken_awake(), "they may go on");
    gate.turn(&turn("l-1", "ended", Some(false)), 11 * S + S / 2);
    gate.controls(&pressed(1, true), 12 * S);
    assert!(gate.spoken_awake());
    assert!(!gate.senses(12 * S).open);
}

/// Hardly heard, its ears open as well, and only what is written wakes it: a line for the lamp, by the mind's word. One without any word says
/// nothing then, and it sleeps on.
#[test]
fn a_name_hardly_heard_opens_its_ears_and_wakes_it_by_a_verdict_alone() {
    for called in [true, false] {
        let mut gate = pricks_up_its_ears(NameHeard::OPENS_EARS);
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
        gate.turn(&turn("l-1", "ended", Some(called)), 11 * S + S / 2);
        gate.controls(&pressed(1, true), 11 * S + S / 2);
        if called {
            assert!(!gate.spoken_awake() && gate.senses(11 * S + S / 2).open);
            let mut verdict = judged("l-1", None, 11 * S + S / 2);
            (verdict.called.open, verdict.settled) = (true, true);
            gate.verdict(&verdict, 11 * S + S / 2);
        }
        gate.controls(&pressed(1, true), 12 * S);
        assert_eq!(gate.spoken_awake(), called);
        assert!(!gate.senses(12 * S).open);
    }
}

/// "Lamp? Lamp!", nearly heard and then surely, in one line that no reader could write: as much a call as the second alone. But not where the
/// ear can tell that it was no greeting (contract 0.570).
#[test]
fn a_sure_name_behind_one_nearly_heard_is_a_call_without_a_word() {
    for (again, greeted, wakes) in [
        (0.97, None, true),
        (0.97, Some(true), true),
        (0.97, Some(false), false),
        (0.85, None, false),
    ] {
        let mut gate = pricks_up_its_ears(0.85);
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
        let again = pai_msgs::NameHeard {
            greeted,
            ..like_its_name(again, false)
        };
        assert!(!gate.woken_by(&again, 11 * S, 11 * S));
        assert!(!gate.spoken_awake(), "they may go on");
        gate.turn(&turn("l-1", "ended", Some(false)), 11 * S + S / 2);
        assert_eq!(gate.spoken_awake(), wakes);
    }
}

/// Something only a little like its name opens nothing. What open ears hear goes out to be read, to a server, and whoever sent the lamp to
/// sleep was told that it listens for its name alone.
#[test]
fn a_sound_only_a_little_like_its_name_opens_no_ears() {
    for score in [0.3, 0.5, 0.59] {
        let mut gate = read_unmuted();
        gate.controls(&pressed(1, true), 9 * S);
        gate.muted(Mute::PutToSleep);
        let _ = gate.may_say(9 * S);
        let at = 10 * S + 500_000;
        gate.controls(&pressed(1, true), at);
        gate.listened(&listened(9 * S, None), at);
        for rising in [true, false] {
            assert!(!gate.woken_by(&like_its_name(score, rising), at, at));
            let senses = gate.senses(at);
            assert!(!senses.open && senses.name, "{score}");
        }
    }
}

/// Its name read in an open line wakes it while they still speak. What the settled word says later wakes nothing a second time, and puts
/// nobody back to sleep. The first word on a line, by the sound alone, wakes nobody.
#[test]
fn its_name_read_in_an_open_line_wakes_it_before_the_line_is_over() {
    let call = |read: bool, settled: bool, open: bool, at_us: u64| {
        let mut verdict = judged("l-1", None, at_us);
        (verdict.called.open, verdict.settled, verdict.name_read) = (open, settled, read);
        verdict.called.why = open.then_some(CalledWhy::Name);
        verdict.check().unwrap();
        verdict
    };
    for ends_for_it in [true, false] {
        let mut gate = pricks_up_its_ears(0.7);
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.verdict(&call(false, false, true, 11 * S), 11 * S);
        assert!(!gate.spoken_awake(), "by the sound alone");
        gate.verdict(&call(true, false, true, 12 * S), 12 * S);
        assert!(gate.spoken_awake(), "its name was read");
        // As the program does with it, in the same pass.
        gate.muted(Mute::Open);
        gate.verdict(&call(false, true, ends_for_it, 20 * S), 20 * S);
        assert!(!gate.spoken_awake(), "once");
        gate.controls(&pressed(1, true), 20 * S);
        let senses = gate.senses(20 * S);
        assert!(senses.open && senses.why.is_none(), "{senses:?}");
    }
    // Of another line than the one its ears are open for.
    let mut gate = pricks_up_its_ears(0.7);
    gate.turn(&turn("l-0", "speaking", None), 11 * S);
    gate.verdict(&call(true, false, true, 12 * S), 12 * S);
    assert!(!gate.spoken_awake());
}

/// Whoever muted it, or closed the slide, isn't overruled by a name in the room, however it was read.
#[test]
fn a_read_name_opens_no_lamp_that_is_muted_or_behind_its_slide() {
    let mut read = judged("l-1", None, 12 * S);
    (read.called.open, read.name_read) = (true, true);
    read.called.why = Some(CalledWhy::Name);
    for mute in [Mute::Muted, Mute::PutToSleepAndMuted] {
        let mut gate = pricks_up_its_ears(0.97);
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.muted(mute);
        gate.verdict(&read, 12 * S);
        assert!(!gate.spoken_awake(), "{mute:?}");
    }
    let mut gate = pricks_up_its_ears(0.97);
    gate.turn(&turn("l-1", "speaking", None), 11 * S);
    gate.controls(&controls(Some(switch(Some(true))), false), 11 * S + S / 2);
    gate.verdict(&read, 12 * S);
    // The program made the sleep the slide's as it closed (`Record::slide_closes`), so there is none to end: behind it all is shut.
    assert_eq!(shut_why(&gate, 12 * S).as_deref(), Some("slide"));
    assert_eq!(gate.may_say(12 * S).unwrap().may, MaySay::Nothing);
}

/// Woken by its read name and put to sleep again, with that line still open: what is settled of it later wakes nobody (Touch's case, 30 Dec).
#[test]
fn a_line_that_woke_it_wakes_no_later_sleep() {
    let mut gate = pricks_up_its_ears(0.97);
    gate.turn(&turn("l-1", "speaking", None), 11 * S);
    let mut verdict = judged("l-1", None, 12 * S);
    (verdict.called.open, verdict.name_read) = (true, true);
    verdict.called.why = Some(CalledWhy::Name);
    gate.verdict(&verdict, 12 * S);
    assert!(gate.spoken_awake());
    gate.muted(Mute::Open);
    gate.muted(Mute::PutToSleep);
    (verdict.name_read, verdict.settled) = (false, true);
    gate.verdict(&verdict, 20 * S);
    assert!(!gate.spoken_awake());
}

/// An ear that looks closer says a hearing twice: rising, however sure, and then its last word, no greeting or nothing at all (contract
/// 0.570). Only that one is sure: behind a name nearly heard, and where no ear is there to listen.
#[test]
fn a_hearing_still_rising_wakes_nobody_before_its_last_word() {
    for (last, greeted, wakes) in [
        (0.97, Some(false), false),
        (0.0, None, false),
        (0.97, Some(true), true),
        (0.97, None, true),
    ] {
        let rising = like_its_name(0.97, true);
        let end = pai_msgs::NameHeard {
            greeted,
            ..like_its_name(last, false)
        };
        let case = format!("{last} {greeted:?}");
        let mut gate = pricks_up_its_ears(0.85);
        gate.turn(&turn("l-1", "speaking", None), 11 * S);
        gate.listened(&listened(11 * S, Some("l-1")), 11 * S);
        assert!(!gate.woken_by(&rising, 11 * S, 11 * S), "{case}");
        let at = 11 * S + S / 5;
        assert!(!gate.woken_by(&end, at, at), "{case}");
        gate.turn(&turn("l-1", "ended", Some(false)), 11 * S + S / 2);
        assert_eq!(gate.spoken_awake(), wakes, "{case}: without a word");

        // The ear has said nothing for long.
        let mut gate = pricks_up_its_ears(0.85);
        let at = 60 * S;
        gate.controls(&pressed(1, true), at);
        let _ = gate.may_say(at);
        assert!(!gate.woken_by(&rising, at, at), "{case}: it still rises");
        let at = at + S / 5;
        assert_eq!(gate.woken_by(&end, at, at), wakes, "{case}: no ear there");
    }
}
