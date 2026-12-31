use pai_bus::{Bus, Header, Kind, Message};
use pai_expression::{Catalogue, runtime};
use pai_msgs::{
    ClockStamp, Diagnostic, ExpressionBody, ExpressionLight, ExpressionState, GateSenses,
    JointState, Light, Voice, VoiceEvent, VoiceTiming,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Root(PathBuf);
impl Root {
    fn new() -> Self {
        let path = PathBuf::from(format!(
            "/tmp/ex-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A bus on the test's own clocks (`Bus::clocks`, #1386): a wall, in ms
/// since 1970, that stands at the host's when the bus is made and moves only
/// when the test moves it, and as the monotonic clock that wall in
/// microseconds. Every publish is stamped with that one wall however long
/// the host takes over its topic's files, so a stall can't age an input past
/// its limit before the service reads it (#3315's three rows failed so beside
/// other processes' file churn on a Mac).
fn bus_on_its_own_clocks(root: &Path) -> (Bus, Arc<AtomicU64>) {
    let wall_ms = Arc::new(AtomicU64::new(runtime::unix_ms()));
    let bus = Bus::new(root).unwrap().clocks(
        {
            let wall_ms = wall_ms.clone();
            move || wall_ms.load(Ordering::Relaxed)
        },
        {
            let wall_ms = wall_ms.clone();
            move || wall_ms.load(Ordering::Relaxed) * 1_000
        },
    );
    (bus, wall_ms)
}

/// `world/state` as `pai-world` says it, with what the gate holds and who is
/// here (`None` not known).
fn world(holds: &[&str], here: Option<bool>) -> pai_msgs::WorldView {
    let hold: Vec<_> = holds
        .iter()
        .map(|scope| serde_json::json!({"scope": scope, "why": "asleep"}))
        .collect();
    let mut view: pai_msgs::WorldView = serde_json::from_value(serde_json::json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
        "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
        "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
        "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
        "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
        "at_ms": 1, "seq": 1, "hold": hold
    }))
    .unwrap();
    view.here = here.map(|someone| pai_msgs::WorldHere {
        someone,
        since_us: 1,
        nobody_since_us: None,
        unwatched: false,
        heard_us: None,
        felt_us: None,
        looked_us: None,
        unseen_since_us: None,
        last_sign_us: None,
        last_heard_us: None,
        seen_empty: false,
    });
    view
}

/// [`world`] with `signals` in it.
fn world_with(signals: serde_json::Value) -> pai_msgs::WorldView {
    let mut view = world(&[], None);
    view.signals = Some(serde_json::from_value(signals).unwrap());
    view.check().unwrap();
    view
}

/// `expression/feel`, whose caller is root by hand, as a person who tests a lamp: on Linux this
/// process's own user is refused, rightly.
fn feelings(bus: &Bus) -> pai_expression::held::Asks {
    use pai_msgs::FeelAsk;
    let person = pai_bus::caller::Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(pai_bus::service::TEST_BY_HAND.into()),
    };
    pai_bus::service::Server::bind_private_for_test(
        bus,
        FeelAsk::SERVICE,
        FeelAsk::STEM,
        "expression",
        &pai_expression::held::callers(),
        person,
    )
    .unwrap()
    .into()
}

/// What `expression/feel` answers `body`, with `step` run until it has.
fn asked_to_feel(bus: &Bus, body: serde_json::Value, mut step: impl FnMut()) -> serde_json::Value {
    use pai_msgs::FeelAsk;
    let bus = bus.clone();
    let asking = std::thread::spawn(move || {
        pai_bus::service::Client::new_private(&bus, FeelAsk::SERVICE, FeelAsk::STEM, "test")
            .unwrap()
            // Each its own: one asked again by its id is answered as before.
            .call(
                &format!("a-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
                &body,
                std::time::Duration::from_secs(30),
            )
            .unwrap()
    });
    while !asking.is_finished() {
        step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    asking.join().unwrap()
}

/// `world/state`'s publisher, as `source`.
fn world_from(bus: &Bus, source: &str) -> pai_bus::Publisher {
    bus.publisher_declared(
        pai_msgs::WorldState::TOPIC,
        &pai_msgs::WorldState::declaration(),
        source,
    )
    .unwrap()
}

fn voice(at_us: u64) -> VoiceTiming {
    VoiceTiming {
        stamp: ClockStamp {
            clock_id: "test".into(),
            at_us,
            sequence: 1,
        },
        session_id: "voice_session".into(),
        turn: 1,
        request: 1,
        state: Voice::Listening,
        accepting_input: true,
        event: VoiceEvent::State,
        first_audio_us: None,
    }
}

/// Publishes the fixture's inputs and returns the wall clock just after:
/// a test steps with it for the engine's freshness checks (#844 review, #912).
/// Transport admission still uses the real wall clock. Finish service setup
/// before publishing inputs that the first step must accept. Loosest limit first:
/// the world with the light in it (2 s), the voice (500 ms), the joints (300 ms in
/// the engine) last. A stall between the voice and the clock read longer
/// than 500 ms still fails (docs/realtime-tests.md).
fn populate(bus: &Bus, at_us: u64) -> u64 {
    let joints = JointState {
        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
            .map(str::to_owned)
            .to_vec(),
        position: vec![0.; 5],
        velocity: vec![0.; 5],
        effort: vec![0.; 5],
        commanded: vec![0.; 5],
    };
    let light = Light::new(true, "warm", 2).unwrap();
    world_from(bus, pai_msgs::WorldState::SOURCE)
        .publish_json(
            900_000_000,
            &world_with(serde_json::json!({ "own_light": light })),
        )
        .unwrap();
    bus.publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
        .unwrap()
        .publish_json(5, &voice(at_us))
        .unwrap();
    bus.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
        .unwrap()
        .publish_json(7, &joints)
        .unwrap();
    // The bus's own wall: the host's on a plain bus, the test's on
    // [`bus_on_its_own_clocks`].
    bus.now().unix_ms
}

#[test]
fn shadow_mode_has_diagnostics_but_never_an_actuator_request() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let wall = populate(&bus, 10_000_000);
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), false, "test").unwrap();
    let output = service.step(|| 10_000_000, wall);
    assert!(output.body.is_none() && output.light.is_none());
    assert!(!output.state.enabled);
    assert!(bus.latest(ExpressionBody::TOPIC).unwrap().is_none());
    assert!(bus.latest(ExpressionLight::TOPIC).unwrap().is_none());
    let state: ExpressionState = bus
        .latest(ExpressionState::TOPIC)
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert!(!state.enabled);
    assert!(bus.declaration(Diagnostic::TOPIC).unwrap().is_some());
}

/// Brain v3: of the senses it reads the lamp's one picture alone, with the
/// head's touches and skills' rests too.
#[test]
fn no_sense_is_read_but_out_of_the_world() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let _service = runtime::Service::new(&bus, Catalogue::builtin(), false, "test")
        .unwrap()
        .with_head_touch(&bus)
        .unwrap()
        .with_rest_requests(&bus)
        .unwrap();
    for topic in [
        "humans/faces/tracked",
        "light/command",
        "name/heard",
        "ears/sudden",
        "controls/gesture",
        "controls/touch",
        "controls/touch_state",
        "schedule/due",
        "hearing/turn",
        "voice/mute",
    ] {
        assert!(
            bus.subscribers(topic).unwrap_or_default().is_empty(),
            "{topic}"
        );
    }
    let world = bus.subscribers(pai_msgs::WorldView::TOPIC).unwrap();
    assert_eq!(world.len(), 1);
}

#[test]
fn enabled_output_uses_a_new_session_and_expires_after_input_loss() {
    let root = Root::new();
    let (bus, _) = bus_on_its_own_clocks(&root.0);
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    let wall = populate(&bus, 10_000_000);
    let output = service.step(|| 10_000_000, wall);
    let body = output.body.expect("fresh voice and joints");
    body.check().unwrap();
    let light = output.light.expect("fresh light setting");
    light.check().unwrap();
    assert_ne!(body.lease.session_id, "expression");
    assert_eq!(body.lease.session_id, light.lease.session_id);
    assert_eq!(body.lease.clock_id, "test");
    assert!(body.lease.valid_until_us <= 10_200_000);
    let expired = service.step(|| 12_000_000, wall + 2_000);
    assert!(expired.body.is_none() && expired.light.is_none());
    drop(service);
    let mut restarted = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    // Kept old voice and joints cannot acquire authority after a restart.
    let empty = restarted.step(|| 12_000_000, wall + 2_000);
    assert!(empty.body.is_none() && empty.light.is_none());
    let wall = populate(&bus, 12_100_000);
    let fresh = restarted.step(|| 12_100_000, wall);
    assert_ne!(fresh.body.unwrap().lease.session_id, body.lease.session_id);
}

#[test]
fn two_expression_processes_cannot_own_one_bus() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let first = runtime::Service::new(&bus, Catalogue::builtin(), false, "test").unwrap();
    assert!(runtime::Service::new(&bus, Catalogue::builtin(), true, "test").is_err());
    drop(first);
    assert!(runtime::Service::new(&bus, Catalogue::builtin(), false, "test").is_ok());
}

#[test]
fn expression_does_not_subscribe_to_remarks() {
    use pai_msgs::VoiceRemarked;
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let _service = runtime::Service::new(&bus, Catalogue::builtin(), false, "test").unwrap();
    assert!(
        bus.subscribers(VoiceRemarked::TOPIC)
            .unwrap_or_default()
            .is_empty()
    );
}

#[test]
fn a_remark_is_not_an_expression_input() {
    let mut item = message(
        "voice/remarked",
        "pai_msgs/VoiceRemarked",
        serde_json::json!({"request":7}),
    );
    item.header.kind = Kind::Event;
    assert!(runtime::input_from_message(&item, 500_000, 1_020, "test", 3).is_err());
}

fn message(topic: &str, kind: &str, payload: serde_json::Value) -> Message {
    Message {
        header: Header {
            topic: topic.into(),
            kind: Kind::Latest,
            enc: "json".into(),
            type_name: Some(kind.into()),
            source: "part".into(),
            boot: "0000000000000001".into(),
            seq: 1,
            at_us: 987_654_321,
            at_unix_ms: 1_000,
            expires_ms: None,
            clock: None,
        },
        payload: serde_json::to_vec(&payload).unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

#[test]
fn older_topics_are_aged_by_wall_time_not_private_publisher_time() {
    let item = message(
        "voice/state",
        "pai_msgs/VoiceState",
        serde_json::json!({"state":"listening"}),
    );
    let input = runtime::input_from_message(&item, 500_000, 1_020, "test", 8).unwrap();
    assert_eq!(input.stamp().at_us, 480_000);
    assert_eq!(input.stamp().sequence, 8);
    assert_eq!(input.stamp().clock_id, "test");
    let mut future = item.clone();
    future.header.at_unix_ms = 1_100;
    assert!(runtime::input_from_message(&future, 500_000, 1_020, "test", 8).is_err());
    assert!(runtime::input_from_message(&item, 500_000, 4_000, "test", 8).is_err());
    let mut untyped = item;
    untyped.header.type_name = None;
    assert!(runtime::input_from_message(&untyped, 500_000, 1_020, "test", 8).is_err());
}

#[test]
fn typed_timing_keeps_its_shared_stamp_and_bad_inputs_are_counted() {
    let item = message(
        VoiceTiming::TOPIC,
        VoiceTiming::TYPE,
        serde_json::to_value(voice(400_000)).unwrap(),
    );
    assert_eq!(
        runtime::input_from_message(&item, 500_000, 1_020, "test", 8)
            .unwrap()
            .stamp()
            .at_us,
        400_000
    );
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    let mut publisher = bus
        .publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
        .unwrap();
    publisher
        .publish_json(0, &serde_json::json!({"unexpected":"shape"}))
        .unwrap();
    let output = service.step(|| 1_000_000, runtime::unix_ms());
    assert_eq!(service.counts.refused, 1);
    assert!(output.body.is_none() && output.light.is_none());
}

#[test]
fn boot_identity_cannot_be_empty_or_a_path() {
    assert_eq!(
        runtime::clock_id(Some("test-boot_1")).unwrap(),
        "test-boot_1"
    );
    for id in ["", "two words", "../boot", "new\nboot"] {
        assert!(runtime::clock_id(Some(id)).is_err());
    }
}

#[test]
fn slow_input_draining_does_not_make_old_joints_fresh() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    let wall = populate(&bus, 10_000_000);
    let clock = std::cell::Cell::new(10_000_000_u64);
    let output = service.step(
        || {
            let at = clock.get();
            clock.set(at + 100_000);
            at
        },
        wall,
    );
    // Voice is still under its 500 ms limit, but joints are over their 300 ms
    // limit. Stamping them at receive time would wrongly issue a body command.
    assert!(output.light.is_some());
    assert!(output.body.is_none());
    assert!(
        output
            .state
            .missing
            .iter()
            .any(|reason| reason.contains("joints"))
    );
}

#[test]
fn a_full_output_record_stops_growing_and_counts_loss() {
    let root = Root::new();
    let path = root.0.join("output.jsonl");
    let recorder = runtime::Recorder::new(&path, 0).unwrap();
    let mut engine = pai_expression::Engine::new(Catalogue::builtin(), false, "test").unwrap();
    recorder.record(0, engine.tick(0));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while recorder.lost.load(Ordering::Relaxed) == 0 {
        assert!(
            std::time::Instant::now() < deadline,
            "record worker did not report limit"
        );
        std::thread::yield_now();
    }
    assert_eq!(fs::metadata(&path).unwrap().len(), 0);
    assert!(runtime::Recorder::new(&path, 1_000).is_err());
}

/// What the planner says of itself for the lamp's health. A note about one
/// turn's gesture is said and is no warning; a fault, a failing bus, or an
/// input a switched-on planner lacks is one. (First run on a lamp, with
/// people in the office: "The lamp has a warning: expression: voice turn
/// cancelled" after a colleague's remark.)
#[test]
fn a_note_about_one_turn_is_not_a_warning_and_a_fault_or_a_lacking_input_is() {
    use pai_msgs::Level;
    let state = |enabled: bool, missing: &[&str], warnings: &[&str]| ExpressionState {
        stamp: ClockStamp {
            clock_id: "test".into(),
            at_us: 1,
            sequence: 1,
        },
        mood: None,
        enabled,
        turn: Some(1),
        request: Some(1),
        behaviours: Vec::new(),
        missing: missing.iter().map(|text| (*text).to_owned()).collect(),
        warnings: warnings.iter().map(|text| (*text).to_owned()).collect(),
        body: enabled,
        light: enabled,
        asleep: None,
    };
    let well = runtime::Counts::default();
    let note = "short audio notice; return shortened, arrival unverified";
    // Watching only: well, whatever it lacks, with the note in the message.
    assert_eq!(
        runtime::standing(&well, None, &state(false, &["measured body lag"], &[note])),
        (
            Level::Ok,
            format!("shadow mode; no actuator requests; noted: {note}")
        )
    );
    assert_eq!(
        runtime::standing(&well, None, &state(false, &[], &[])),
        (Level::Ok, "shadow mode; no actuator requests".to_owned())
    );
    // Switched on: an input it lacks is a warning, a note is not.
    assert_eq!(
        runtime::standing(&well, None, &state(true, &["fresh room state"], &[note])),
        (Level::Warn, "waiting for fresh room state".to_owned())
    );
    let (level, message) = runtime::standing(&well, None, &state(true, &[], &[note]));
    assert_eq!(level, Level::Ok);
    assert!(message.ends_with(&format!("noted: {note}")), "{message}");
    // What a turn waits for in its ordinary course is no warning: most
    // turns in an office get no answer and never schedule a first sound.
    let (level, message) =
        runtime::standing(&well, None, &state(true, &["scheduled first audio"], &[]));
    assert_eq!(level, Level::Ok);
    assert_eq!(
        message,
        "planning; this turn waits for scheduled first audio"
    );
    // With an input really missing beside it, still a warning.
    assert_eq!(
        runtime::standing(
            &well,
            None,
            &state(true, &["scheduled first audio", "measured body lag"], &[])
        )
        .0,
        Level::Warn
    );
    // A fault of the planner's own is a warning in either mode, and so is
    // a bus that fails.
    for enabled in [false, true] {
        assert_eq!(
            runtime::standing(
                &well,
                Some("clock moved backwards"),
                &state(enabled, &[], &[])
            ),
            (Level::Warn, "clock moved backwards".to_owned())
        );
    }
    let failing = runtime::Counts {
        input_errors: 1,
        ..runtime::Counts::default()
    };
    assert_eq!(
        runtime::standing(&failing, None, &state(false, &[], &[])).0,
        Level::Warn
    );
}

/// A lamp listening with nobody speaking to a turn it can keep has no
/// fresh person activity, and is well: a healthy Lamp 2's row in the app
/// read "expression: waiting for fresh person activity" as a warning most
/// of the time. A part a working lamp always has (joints, room, voice
/// timing, light setting, body lag) still warns when it is missing.
#[test]
fn listening_without_person_activity_is_ordinary_and_a_missing_part_still_warns() {
    use pai_msgs::Level;
    let state = |missing: &[&str]| ExpressionState {
        stamp: ClockStamp {
            clock_id: "test".into(),
            at_us: 1,
            sequence: 1,
        },
        mood: None,
        enabled: true,
        turn: Some(1),
        request: Some(1),
        behaviours: Vec::new(),
        missing: missing.iter().map(|text| (*text).to_owned()).collect(),
        warnings: Vec::new(),
        body: true,
        light: true,
        asleep: None,
    };
    let well = runtime::Counts::default();
    assert_eq!(
        runtime::standing(&well, None, &state(&["fresh person activity"])),
        (
            Level::Ok,
            "planning; this turn waits for fresh person activity".to_owned()
        )
    );
    for part in [
        "measured body lag",
        "light setting",
        "fresh voice timing",
        "fresh measured joints",
        "fresh room state",
    ] {
        assert_eq!(
            runtime::standing(&well, None, &state(&[part])),
            (Level::Warn, format!("waiting for {part}")),
            "{part}"
        );
        assert_eq!(
            runtime::standing(&well, None, &state(&["fresh person activity", part])),
            (
                Level::Warn,
                format!("waiting for fresh person activity, {part}")
            ),
            "{part}"
        );
    }
}

mod sleep_name {
    use super::*;
    use pai_bus::Publisher;
    use pai_expression::Output;
    use pai_msgs::VoiceProgress;
    use serde_json::{Value, json};
    use std::{
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };

    const TICK_US: u64 = 200_000;
    const SECOND_US: u64 = 1_000_000;
    const START_US: u64 = 1_000 * SECOND_US;

    /// #1670, through the service: the breath it says is the one the head breathes, for the ring and
    /// the body to breathe with, and what the lamp feels makes both quicker and the head's larger.
    #[test]
    fn the_head_breathes_the_breath_the_state_says_and_a_feeling_quickens_it() {
        const STEP_US: u64 = 50_000;
        let mut lamp = SleepingService::new();
        let mut breathes = |feels: Option<&str>| {
            // Named again as its breath is over.
            let again = |lamp: &mut SleepingService, step: u32| {
                if let Some(kind) = feels.filter(|_| step.is_multiple_of(104)) {
                    let bus = lamp.bus.clone();
                    let answer = asked_to_feel(&bus, json!({"kind": kind}), || {
                        lamp.step_by(STEP_US);
                    });
                    assert_eq!(answer["ok"], true, "{answer}");
                }
            };
            // In, past the layer's blend and the breath's catch-up, and the feeling's own move.
            for step in 0..600 {
                again(&mut lamp, step);
                lamp.step_by(STEP_US);
            }
            let (mut in_full, mut out_full) = ((0.0, 0), (0.0, 0));
            let mut pace = 0.0;
            for step in 0..600 {
                again(&mut lamp, 600 + step);
                let output = lamp.step_by(STEP_US);
                let breath = output.state.mood.unwrap().breath;
                pace = breath.pace;
                let phase = breath.phase_at(lamp.now_us);
                let pitch = output.body.map_or(0.0, |body| body.offsets.head_pitch);
                if (phase - 0.5).abs() < 0.03 {
                    in_full = (in_full.0 + pitch, in_full.1 + 1);
                } else if !(0.03..=0.97).contains(&phase) {
                    out_full = (out_full.0 + pitch, out_full.1 + 1);
                }
            }
            let mean = |(sum, count): (f64, u32)| sum / f64::from(count);
            (pace, mean(out_full) - mean(in_full))
        };
        let (calm_pace, calm) = breathes(None);
        assert_eq!(calm_pace, 1.0);
        assert!(calm > 0.01, "the head rises as the breath is in: {calm}");
        // One that keeps the head's height, so that only the breath changes.
        let (pace, curious) = breathes(Some("curious"));
        assert_eq!(pace, pai_msgs::mood_pace(0.45));
        assert!(
            pace > 1.0 && curious > calm * 1.05,
            "{curious} against {calm}"
        );
    }

    struct SleepingService {
        service: runtime::Service,
        voice: Publisher,
        joints: Publisher,
        world: Publisher,
        /// What the world's next picture has beside an empty look of the eyes
        /// and the light: a name, a touch, the line being said.
        signals: Value,
        /// Whether the world says that somebody is here.
        here: Option<bool>,
        /// With `serve --head-touch`: `voice/privacy`.
        head: Option<Publisher>,
        bus: Bus,
        now_us: u64,
        /// The bus's wall clock, in ms since 1970: what every publish here
        /// is stamped with, and what the service is given. It moves only
        /// with `now_us`, so a host that stalls a publish's file work (its
        /// topic's `latest`) ages no input (#1386).
        wall_ms: Arc<AtomicU64>,
        state: Voice,
        _root: Root,
    }

    impl SleepingService {
        fn new() -> Self {
            Self::with(|service| service)
        }

        fn with(change: fn(runtime::Service) -> runtime::Service) -> Self {
            Self::with_head(change, false)
        }

        /// As [`Self::with`], and with `serve --head-touch` when `head`.
        fn with_head(change: fn(runtime::Service) -> runtime::Service, head: bool) -> Self {
            let root = Root::new();
            // On the fixture's own clocks, whose wall moves only with each
            // step (#1386).
            let (bus, wall_ms) = bus_on_its_own_clocks(&root.0);
            let mut catalogue =
                Catalogue::from_json(include_str!("../alive-behaviours.json")).unwrap();
            let sleep = catalogue.alive.as_mut().unwrap().sleep.as_mut().unwrap();
            sleep.name_requires_speech = true;
            catalogue.check().unwrap();
            let mut service = runtime::Service::new(&bus, catalogue, true, "test")
                .unwrap()
                .with_feelings(feelings(&bus), START_US);
            if head {
                service = service.with_head_touch(&bus).unwrap();
            }
            let service = change(service);
            Self {
                service,
                voice: bus
                    .publisher_declared(
                        VoiceProgress::TOPIC,
                        &VoiceProgress::declaration(),
                        "voice",
                    )
                    .unwrap(),
                joints: bus
                    .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
                    .unwrap(),
                world: world_from(&bus, pai_msgs::WorldState::SOURCE),
                signals: json!({}),
                here: None,
                head: head.then(|| {
                    bus.publisher_declared(
                        pai_msgs::GateSenses::TOPIC,
                        &pai_msgs::GateSenses::declaration(),
                        "gate",
                    )
                    .unwrap()
                }),
                bus,
                now_us: START_US,
                wall_ms,
                state: Voice::Resting,
                _root: root,
            }
        }

        /// `gate/senses` with the switch closed or open, read at the next
        /// look.
        fn switch(&mut self, closed: bool) {
            let gate = self.head.as_mut().expect("with the head");
            gate.publish_json(987_654_321, &slide(closed)).unwrap();
        }

        /// [`Self::switch`], then a tap on the head, both read at the next
        /// step.
        fn tap_with_switch(&mut self, closed: bool) {
            self.switch(closed);
            self.tap();
        }

        fn tap(&mut self) {
            self.touch(false);
        }

        /// A tap on its head, or a hand `held` there three seconds.
        fn touch(&mut self, held: bool) {
            use pai_msgs::{TouchGesture, TouchIntent};
            let at = self.now_us;
            let (gesture, intent, when_asleep) = if held {
                (TouchGesture::Hold, TouchIntent::Sleep, None)
            } else {
                (
                    TouchGesture::Tap,
                    TouchIntent::Attend,
                    Some(TouchIntent::Wake),
                )
            };
            let stamp = ClockStamp {
                clock_id: "test".into(),
                at_us: at,
                sequence: at,
            };
            let tap = pai_msgs::TouchEvent {
                stamp,
                session_id: "controls-one".into(),
                reader_session_id: "gpio".into(),
                enabled: true,
                source: pai_msgs::TouchSource::Head,
                name: "head".into(),
                contact_id: at,
                gesture,
                when_speaking: intent,
                when_quiet: intent,
                when_asleep,
                began_us: at - if held { 3_100_000 } else { 300_000 },
                observed_us: at,
                released_us: (!held).then(|| at - 150_000),
                active_mask: u8::from(held).into(),
                active_names: held.then(|| "head".into()).into_iter().collect(),
                position: None,
                toward_pad: None,
                distance: 0.0,
                speed: 0.0,
            };
            tap.check().unwrap();
            self.signals["touch"] = serde_json::to_value(tap).unwrap();
        }

        fn step(&mut self) -> Output {
            self.step_by(TICK_US)
        }

        fn step_by(&mut self, step_us: u64) -> Output {
            self.now_us += step_us;
            // The bus's wall moves with the step, and not while the inputs
            // below are published: each is stamped with `wall`, the one the
            // service is given, however long the host takes over the
            // topics' files. Before, a host stall here aged the first
            // inputs past their limits (#1386), or placed this step's room
            // before the last one's (#1196).
            let wall = self.wall_ms.fetch_add(step_us / 1_000, Ordering::Relaxed) + step_us / 1_000;
            let mut timing = voice(self.now_us);
            timing.stamp.sequence = self.now_us + 1;
            timing.state = self.state;
            // Loosest limit first, strictest last (#912): the world (2 s),
            // the voice (500 ms), the joints (300 ms).
            let mut signals = self.signals.take();
            self.signals = json!({});
            signals["faces"] = json!({ "at_us": self.now_us, "faces": [] });
            signals["own_light"] = json!({ "on": true, "colour": "warm", "level": 1 });
            let mut view = world_with(signals);
            view.here = world(&[], self.here).here;
            self.world.publish_json(987_654_321, &view).unwrap();
            self.voice
                .publish_json(
                    987_654_321,
                    &VoiceProgress {
                        timing,
                        audio_generation: 1,
                        held: false,
                        ring: pai_msgs::RingTurn::default(),
                    },
                )
                .unwrap();
            self.joints
                .publish_json(
                    987_654_321,
                    &JointState {
                        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                            .map(str::to_owned)
                            .to_vec(),
                        position: vec![0.; 5],
                        velocity: vec![],
                        effort: vec![],
                        commanded: vec![],
                    },
                )
                .unwrap();
            let now_us = self.now_us;
            let output = self.service.step(|| now_us, wall);
            assert_eq!(self.service.counts.refused, 0);
            assert_eq!(self.service.counts.input_errors, 0);
            output
        }

        /// A hand is held on its head, and the head bows over its 4 s.
        fn sleep(&mut self) {
            assert!(!has(&self.step(), "asleep"));
            self.switch(false);
            self.touch(true);
            for _ in 0..30 {
                if has(&self.step(), "asleep") {
                    self.state = Voice::Listening;
                    assert!(has(&self.step(), "asleep"));
                    return;
                }
            }
            panic!("the head did not bow under the hand within 6 logical seconds");
        }

        fn name(&mut self) {
            // It began 400 ms ago, and the world tells it at the next step.
            let now = self.now_us;
            self.signals["name"] = json!({
                "began_us": now - 400_000 - TICK_US, "at_us": now, "sure_percent": 96,
            });
        }

        fn speech(&mut self, speaking: bool) {
            // The person's turn by the contract's name (Brain v3): speaking,
            // or paused since 50 ms ago, in the next picture alone.
            self.signals["turn"] = json!({
                "line": "line-1",
                "state": if speaking { "speaking" } else { "pausing" },
                "since_us": self.now_us - 50_000,
            });
        }
    }

    fn has(output: &Output, behaviour: &str) -> bool {
        output.state.behaviours.iter().any(|name| name == behaviour)
    }

    /// It sleeps by itself: the head bows as the thinking says "asleep" and rises as it thinks again, or, before that, as somebody is there.
    /// A mind that is gone or can't think for another reason changes nothing.
    #[test]
    fn the_head_follows_the_sleep_the_thinking_tells_of() {
        let mind = |thinking: bool, why: Option<&str>| {
            let mut mind = json!({"at_us": 1, "thinking": thinking, "since_us": 1});
            if let Some(why) = why {
                mind["why"] = json!(why);
            }
            mind
        };
        for wakes in ["thinks", "somebody"] {
            let mut lamp = SleepingService::new();
            for why in [None, Some("offline"), Some("gone")] {
                lamp.signals["mind"] = mind(why.is_none(), why);
                assert!(!has(&lamp.step(), "asleep"), "{why:?}");
            }
            let bows = (0..50).position(|_| {
                lamp.signals["mind"] = mind(false, Some("asleep"));
                has(&lamp.step(), "asleep")
            });
            // Down once its 4 s of settling are over (`sleep.settle_us`).
            assert_eq!(bows, Some(20));
            for why in ["offline", "gone", "unanswered"] {
                lamp.signals["mind"] = mind(false, Some(why));
                assert!(has(&lamp.step(), "asleep"), "{why}");
            }
            lamp.here = (wakes == "somebody").then_some(true);
            let since_us = lamp.now_us;
            let risen = (0..50).find(|_| {
                lamp.signals["mind"] = match wakes {
                    "thinks" => mind(true, None),
                    _ => mind(false, Some("asleep")),
                };
                has(&lamp.step(), "waking")
            });
            assert!(risen.is_some(), "{wakes}");
            assert!(
                lamp.now_us - since_us <= 400_000,
                "{wakes}: {} us",
                lamp.now_us - since_us
            );
        }
    }

    /// A person has it stand: it sleeps as it stands, and its head stays up.
    #[test]
    fn it_does_not_bow_where_a_person_has_it_stand() {
        let mut view = world_with(
            json!({"mind": {"at_us": 1, "thinking": false, "why": "asleep", "since_us": 1}}),
        );
        assert_eq!(runtime::asleep_by_itself(&view), Some(true));
        for (asked, by_hand) in [
            (json!({"share": 100, "at_unix_ms": 1}), false),
            (json!(null), true),
        ] {
            let lamp = json!({"posture": {"stand": "standing", "share": 100, "since_us": 1, "asked": asked, "by_hand": by_hand}});
            view.lamp = Some(serde_json::from_value(lamp).unwrap());
            assert_eq!(runtime::asleep_by_itself(&view), Some(false));
        }
    }

    /// #711 (First, 17 Oct 10:18): through the bus, a tap on the head is
    /// weighed with `voice/privacy` as it is at that tap. Closed, no look
    /// up; open, the look up as before.
    #[test]
    fn a_tap_while_the_privacy_switch_is_closed_gets_no_look_up() {
        for closed in [false, true] {
            let mut lamp = SleepingService::with_head(|service| service, true);
            for _ in 0..5 {
                lamp.step();
            }
            lamp.tap_with_switch(closed);
            let looked = (0..5).any(|_| has(&lamp.step(), "looking up at a tap"));
            assert_eq!(looked, !closed, "closed: {closed}");
        }
    }

    #[test]
    fn a_privacy_read_error_refuses_a_tap_until_a_valid_open_lease() {
        let mut lamp = SleepingService::with_head(|service| service, true);
        let bus = Bus::new(&lamp._root.0).unwrap();
        for _ in 0..5 {
            lamp.step();
        }
        let switch = |lamp: &mut SleepingService, closed: bool| {
            let at = lamp.now_us;
            let publisher = lamp.head.as_mut().unwrap();
            publisher.publish_json(at, &slide(closed)).unwrap();
            let message = bus.latest(GateSenses::TOPIC).unwrap().unwrap();
            assert_eq!(message.parse::<GateSenses>().unwrap(), slide(closed));
        };

        switch(&mut lamp, true);
        lamp.tap();
        assert!(!has(&lamp.step(), "looking up at a tap"));

        // The retained envelope cannot be read. This is an actual Bus error,
        // distinct from no publisher or a parseable envelope with a bad payload.
        fs::write(lamp._root.0.join("gate/senses/latest"), b"broken\n").unwrap();
        assert_eq!(
            bus.latest(GateSenses::TOPIC).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        lamp.tap();
        for _ in 0..5 {
            assert!(
                !has(&lamp.step(), "looking up at a tap"),
                "a privacy read error must not reopen the tap's look-up"
            );
        }

        switch(&mut lamp, false);
        lamp.tap();
        assert!(
            (0..5).any(|_| has(&lamp.step(), "looking up at a tap")),
            "a new tap works after a valid open lease replaces the unreadable envelope"
        );

        // No new tap: an unreadable envelope during that accepted look must
        // end it with the same bounded ease-out as a valid closed lease.
        fs::write(lamp._root.0.join("gate/senses/latest"), b"broken\n").unwrap();
        assert_eq!(
            bus.latest(GateSenses::TOPIC).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        let steps = (0..20)
            .position(|_| !has(&lamp.step(), "looking up at a tap"))
            .expect("the unreadable privacy envelope ends the active look");
        // The valid-close control below has this same bound: half a second
        // to ease out, well before the uninterrupted look's two seconds.
        assert!(
            steps <= 4,
            "privacy read error left the look up for {steps} steps"
        );
        switch(&mut lamp, false);
        for _ in 0..5 {
            assert!(
                !has(&lamp.step(), "looking up at a tap"),
                "reopening privacy without a new tap must not revive the cancelled look"
            );
        }
    }

    /// The reviewer and the seventh on #1282: the switch closed while it
    /// looks up ends the look, since the switch is read at each step of a
    /// look; it is down well before the look's own 2 s.
    #[test]
    fn the_switch_closed_mid_look_ends_it() {
        let mut lamp = SleepingService::with_head(|service| service, true);
        for _ in 0..5 {
            lamp.step();
        }
        lamp.tap_with_switch(false);
        assert!(has(&lamp.step(), "looking up at a tap"));
        lamp.switch(true);
        // Eased out over half a second (`LOOK_UP_OUT_US`), three 200 ms
        // steps; left alone, the look would hold to its 2 s.
        let steps = (0..20)
            .position(|_| !has(&lamp.step(), "looking up at a tap"))
            .expect("the look ended");
        assert!(steps <= 4, "{steps}");
    }

    #[test]
    fn sleeping_name_requires_validated_speech_through_the_local_bus() {
        let mut lamp = SleepingService::with_head(|service| service, true);
        lamp.sleep();
        lamp.name();
        assert!(has(&lamp.step(), "asleep"));
        lamp.speech(false);
        assert!(has(&lamp.step(), "asleep"));
        lamp.speech(true);
        let output = lamp.step();
        assert!(has(&output, "waking"));
        assert!(!has(&output, "asleep"));
    }

    struct JournalChild(Child);

    impl Drop for JournalChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn an_expired_sleeping_name_is_journaled_once_by_the_service() {
        const CHILD: &str = "PAI_EXPRESSION_SLEEP_NAME_JOURNAL_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let mut lamp = SleepingService::with_head(|service| service, true);
            lamp.sleep();
            lamp.name();
            // Beyond the two-second source window and 300 ms delivery grace,
            // then several further ticks: one rejection must not repeat.
            for _ in 0..25 {
                assert!(has(&lamp.step(), "asleep"));
            }
            return;
        }
        // Capture the real Service stderr in a separate test process so the
        // test harness and parallel cases keep their own descriptors intact.
        let root = Root::new();
        let journal = root.0.join("journal.txt");
        let mut child = JournalChild(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "sleep_name::an_expired_sleeping_name_is_journaled_once_by_the_service",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(CHILD, "1")
                .stdout(Stdio::null())
                .stderr(Stdio::from(fs::File::create(&journal).unwrap()))
                .spawn()
                .unwrap(),
        );
        // A hang guard only: the test checks what the child journaled. Its
        // run is about 0.2 s alone, but every step's four publishes rewrite
        // their topics' `latest` files, and beside eight processes' file
        // churn on a Mac it took 57 to 82 s, journaling as it should (#1386).
        let deadline = Instant::now() + Duration::from_secs(120);
        let status = loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "journal fixture host watchdog");
            std::thread::sleep(Duration::from_millis(5));
        };
        let lines = fs::read_to_string(&journal).unwrap();
        assert!(status.success(), "journal fixture failed: {lines}");
        assert_eq!(
            lines
                .lines()
                .filter(|line| !line.contains("the feeling's liveliness"))
                .collect::<Vec<_>>(),
            ["pai-expression: ignored sleeping name (1): no validated person speech within +/-2 s"]
        );
    }
}

/// The keeper's end of `robot/pause`.
fn keeper(bus: &Bus) -> pai_bus::Publisher {
    bus.publisher_declared(
        pai_msgs::Pause::TOPIC,
        &pai_msgs::Pause::declaration(),
        "keeper",
    )
    .unwrap()
}

#[test]
fn paused_by_the_keeper_nothing_is_asked_of_the_body_or_the_light_until_resumed() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let wall = populate(&bus, 10_000_000);
    let mut keeper = keeper(&bus);
    keeper
        .publish_json(1, &pai_msgs::Pause { paused: true })
        .unwrap();
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    let paused = service.step(|| 10_000_000, wall);
    assert!(paused.body.is_none() && paused.light.is_none());
    assert!(bus.latest(ExpressionBody::TOPIC).unwrap().is_none());
    assert!(bus.latest(ExpressionLight::TOPIC).unwrap().is_none());
    keeper
        .publish_json(2, &pai_msgs::Pause { paused: false })
        .unwrap();
    // The pause is looked at once a second, as the body looks at it.
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    let wall = populate(&bus, 10_100_000);
    let resumed = service.step(|| 10_100_000, wall);
    assert!(resumed.body.is_some() && resumed.light.is_some());
    assert!(bus.latest(ExpressionBody::TOPIC).unwrap().is_some());
    // Planned, and never published (Brain v3): nothing reads it.
    assert!(bus.latest(ExpressionLight::TOPIC).unwrap().is_none());
}

#[test]
fn without_a_pause_said_expression_asks_exactly_as_before() {
    // Nothing kept on `robot/pause`, and a kept "not paused": the same
    // requests, but for the lease each new session names.
    let asked = |said: Option<bool>| {
        let root = Root::new();
        let (bus, _) = bus_on_its_own_clocks(&root.0);
        if let Some(paused) = said {
            keeper(&bus)
                .publish_json(1, &pai_msgs::Pause { paused })
                .unwrap();
        }
        let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
        let wall = populate(&bus, 10_000_000);
        let output = service.step(|| 10_000_000, wall);
        let mut body = serde_json::to_value(output.body.expect("a body request")).unwrap();
        let mut light = serde_json::to_value(output.light.expect("a light request")).unwrap();
        body["lease"].take();
        light["lease"].take();
        (body, light)
    };
    assert_eq!(asked(None), asked(Some(false)));
}

/// What Expression asks of the body and the light while `source` says
/// `world/state` with `scopes` held, said now on the bus's clock.
/// The bus runs on the test's own clocks, which stand still: on the host's,
/// a loaded machine can take longer than `voice/timing`'s 500 ms between
/// [`populate`] and the step, and the bus then reads it as expired.
fn asked_under_hold(source: &str, scopes: &[&str]) -> (bool, bool) {
    let root = Root::new();
    let (bus, _) = bus_on_its_own_clocks(&root.0);
    let mut service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test").unwrap();
    let wall = populate(&bus, 10_000_000);
    let mut view = world(scopes, None);
    let light = Light::new(true, "warm", 2).unwrap();
    view.signals = Some(pai_msgs::WorldSignals {
        own_light: Some(light),
        ..Default::default()
    });
    world_from(&bus, source)
        .publish_json(bus.now().monotonic_us, &view)
        .unwrap();
    let output = service.step(|| 10_000_000, wall);
    (output.body.is_some(), output.light.is_some())
}

/// The gate holds only the lamp's own acts, each by its output, asked of
/// `GateHold::holds` (#11791's whole read, point 1): what Expression asks
/// of the body and the light goes on under every hold, as under `own` (the
/// breath, the turn's signs, a tap and a hand answered); a hold another
/// program says is no hold.
#[test]
fn the_gate_holds_only_the_lamps_own_acts_and_never_its_requests() {
    for scopes in [
        &[][..],
        &["own"],
        &["all"],
        &["move"],
        &["light"],
        &["speak"],
        &["move", "light"],
    ] {
        assert_eq!(
            asked_under_hold(pai_msgs::WorldState::SOURCE, scopes),
            (true, true),
            "{scopes:?}"
        );
    }
    assert_eq!(asked_under_hold("voice", &["all"]), (true, true));
}

/// What each scope holds of the lamp's own acts, by output, as
/// `GateHold::holds` says: `own` and `all` both, `move` its moves, `light`
/// its light, `speak` neither (Expression does not speak), a scope this
/// lamp does not know nothing.
#[test]
fn each_scope_holds_the_lamps_own_acts_by_their_output() {
    let held = |scopes: &[&str]| runtime::GateHeld::of(&world(scopes, None));
    let both = runtime::GateHeld {
        own_moves: true,
        own_light: true,
    };
    assert_eq!(held(&["own"]), both);
    assert_eq!(held(&["all"]), both);
    assert_eq!(
        held(&["move"]),
        runtime::GateHeld {
            own_moves: true,
            own_light: false,
        }
    );
    assert_eq!(
        held(&["light"]),
        runtime::GateHeld {
            own_moves: false,
            own_light: true,
        }
    );
    assert_eq!(held(&["speak"]), runtime::GateHeld::default());
    assert_eq!(held(&["warp"]), runtime::GateHeld::default());
    assert_eq!(held(&[]), runtime::GateHeld::default());
}

/// #711: with `--head-touch`, a request from the head is weighed with the
/// last `gate/senses` said: a slide closed or not known, and a word that
/// can't be, count as closed however late (no sender's trouble reads as open,
/// the reviewer on #1282 and #1301); only an open slide, or nothing ever
/// said, is open.
#[test]
fn a_closed_switch_reads_from_the_last_word_of_the_gate() {
    let root = Root::new();
    let bus = Bus::new(&root.0).unwrap();
    let latest = || bus.latest(GateSenses::TOPIC).unwrap();
    assert!(!runtime::privacy_muted_in(latest()));
    let mut out = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
        .unwrap();
    for (at, (open, why, closed)) in (1..).zip([
        (false, Some("slide"), true),
        (true, None, false),
        (false, Some("slide_fault"), true),
        (false, Some("controls_gone"), true),
        // A mute closes no slide, and a lamp without one has none to close.
        (false, Some("muted"), false),
        (false, Some("put_to_sleep"), false),
        (true, Some("no_slide"), false),
        // Shut with no reason is no word of the gate's.
        (false, None, true),
    ]) {
        let why = why.map(str::to_owned);
        out.publish_json(
            at,
            &GateSenses {
                open,
                why,
                name: false,
            },
        )
        .unwrap();
        assert_eq!(runtime::privacy_muted_in(latest()), closed, "{at}");
    }
    // Closed, and nothing said since for longer than it lasts: still closed.
    out.publish_json(9, &slide(true)).unwrap();
    let mut old = latest().unwrap();
    old.expired = true;
    assert!(runtime::privacy_muted_in(Some(old)));
}

/// The gate's word with the slide closed or open.
fn slide(closed: bool) -> GateSenses {
    GateSenses {
        open: !closed,
        why: closed.then(|| "slide".to_owned()),
        name: false,
    }
}

/// The journal says the liveliness the idle layer takes from the feeling, first and on a change
/// (the first builder on #1722, 03:54).
#[test]
fn the_liveliness_taken_is_said_on_a_change_and_no_more_than_once_a_minute() {
    let mut said = pai_msgs::MoodTaken::default();
    assert_eq!(
        runtime::liveliness_line(&mut said, 0.0, 1).as_deref(),
        Some("pai-expression: the feeling's liveliness 0.00")
    );
    assert_eq!(runtime::liveliness_line(&mut said, 0.0, 120_000_000), None);
    assert!(runtime::liveliness_line(&mut said, 0.5, 120_000_000).is_some());
    // A change 59 s after the last line waits for the minute.
    assert_eq!(runtime::liveliness_line(&mut said, 0.0, 179_000_000), None);
    assert!(runtime::liveliness_line(&mut said, 0.0, 180_000_001).is_some());
}

/// The feeling in the ring, through the service and its bus (`glow.rs`).
mod feeling_light {
    use super::*;
    use pai_bus::{Publisher, Subscriber};
    use pai_expression::{feeling, glow, notice};
    use pai_msgs::ActLibrary;
    use pai_msgs::{ActFrom, ActNow, ActRequest, ActionKind, FeltKind, VoiceState, WorldState};
    use serde_json::{Value, json};
    use std::time::Duration;

    const TICK_US: u64 = 100_000;
    const NOON: i32 = 12 * 60;

    /// A lamp at rest whose person has white at level 3, on the test's own
    /// clocks, with every input said again each step.
    struct Lamp {
        service: runtime::Service,
        bus: Bus,
        voice: Publisher,
        joints: Publisher,
        joints_say: bool,
        world: Publisher,
        asks: Subscriber,
        wall_ms: Arc<AtomicU64>,
        now_us: u64,
        state: Voice,
        /// Whether it stands still in the middle of its words.
        still: bool,
        /// Whether what someone says is for the lamp, as far as it was heard.
        called: bool,
        /// The moves it asked for.
        acts: Vec<ActRequest>,
        /// The person's own light, as the world says it.
        own_light: Option<Light>,
        /// What the gate holds, and whether someone is here, as the world
        /// says them.
        holds: Vec<&'static str>,
        here: Option<bool>,
        /// Since when someone says a line, as the world says it.
        line_since: Option<u64>,
        /// Whether the world still says anything, and as whom.
        world_says: bool,
        /// Whether the voice still says where it is.
        voice_says: bool,
        /// Work that waits for a person's answer, and a look on the web, as the world has them.
        waits: bool,
        looks: bool,
        /// The ask that tells what the look brought is there.
        tells: bool,
        /// Its `voice/state`, which goes with its timing.
        voice_state: Publisher,
        /// What `pai-act` says has the head; none, and it says nothing.
        turns: Option<ActNow>,
        library: Publisher,
        /// The acts there are, until they are said: the topic keeps them.
        there: Option<Vec<&'static str>>,
        now: Publisher,
        _root: Root,
    }

    /// One step: what the ring was asked in it, and the feeling the head
    /// shows in the state it said.
    struct Step {
        at_us: u64,
        asks: Vec<ActRequest>,
        /// The ring's lifts for a person (`notice.rs`).
        lifts: usize,
        head: Option<&'static str>,
        /// What it said it feels.
        felt: Option<FeltKind>,
        body_requested: bool,
        /// Listening, it knows of nobody who talks.
        no_line: bool,
    }

    /// The acts the product has, by their files, as `pai-act` lists them on `act/library`.
    fn own_library() -> Vec<&'static str> {
        static ACTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let acts = ACTS.get_or_init(|| {
            let acts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
            let files = std::fs::read_dir(acts).unwrap();
            let names = files.filter_map(|file| {
                let name = file.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".py").map(str::to_owned)
            });
            names.collect()
        });
        acts.iter().map(String::as_str).collect()
    }

    impl Lamp {
        fn new(minute: i32) -> Self {
            Self::lit(minute, Some(glow::LOW))
        }

        /// With the person's light white at `level`; none, and nobody ever set one.
        fn lit(minute: i32, level: Option<u8>) -> Self {
            let root = Root::new();
            let (bus, wall_ms) = bus_on_its_own_clocks(&root.0);
            let offset = minute - i32::from(runtime::minute_of_day(bus.now().unix_ms, 0));
            let service = runtime::Service::new(&bus, Catalogue::builtin(), true, "test")
                .unwrap()
                .with_local_time(offset)
                .with_feelings(feelings(&bus), bus.now().monotonic_us)
                .with_feeling_light(&bus);
            let publisher = |topic: &str, declared, source: &str| {
                bus.publisher_declared(topic, &declared, source).unwrap()
            };
            let own_light = level.map(|level| Light::new(true, "white", level).unwrap());
            Self {
                now: publisher(ActNow::TOPIC, ActNow::declaration(), "act"),
                library: publisher(ActLibrary::TOPIC, ActLibrary::declaration(), "act"),
                there: Some(own_library()),
                voice: publisher(VoiceTiming::TOPIC, VoiceTiming::declaration(), "voice"),
                voice_state: publisher(VoiceState::TOPIC, VoiceState::declaration(), "voice"),
                joints_say: true,
                joints: publisher(JointState::TOPIC, JointState::declaration(), "body"),
                world: world_from(&bus, WorldState::SOURCE),
                asks: bus
                    .subscribe_typed(ActRequest::TOPIC, "act", ActRequest::TYPE)
                    .unwrap(),
                acts: Vec::new(),
                own_light,
                now_us: bus.now().monotonic_us,
                service,
                bus,
                wall_ms,
                state: Voice::Resting,
                still: false,
                called: false,
                holds: Vec::new(),
                here: None,
                line_since: None,
                world_says: true,
                voice_says: true,
                waits: false,
                looks: false,
                tells: false,
                turns: Some(ActNow::default()),
                _root: root,
            }
        }

        fn step(&mut self) -> Step {
            self.now_us += TICK_US;
            let wall = self.wall_ms.fetch_add(TICK_US / 1_000, Ordering::Relaxed) + TICK_US / 1_000;
            let stamp = ClockStamp {
                clock_id: "test".into(),
                at_us: self.now_us,
                sequence: self.now_us,
            };
            if self.world_says {
                let mut view = world(&self.holds, self.here);
                view.signals = Some(pai_msgs::WorldSignals {
                    own_light: self.own_light.clone(),
                    turn: self.line_since.map(|since_us| {
                        serde_json::from_value(serde_json::json!({
                            "line": "l1", "state": "speaking", "since_us": since_us
                        }))
                        .unwrap()
                    }),
                    looking: (self.looks)
                        .then(|| {
                            let mut look = json!({"line": "l-0", "since_us": 1});
                            if self.tells {
                                look["ask"] = json!("found-1");
                            }
                            serde_json::from_value(look).unwrap()
                        })
                        .into_iter()
                        .collect(),
                    verdict: (self.looks || self.called).then(|| {
                        let line = if self.called { "l1" } else { "l-0" };
                        serde_json::from_value(json!({"line": line, "waited_ms": 0, "at_us": 1,
                            "called": {"open": true, "why": "name"}}))
                        .unwrap()
                    }),
                    ..Default::default()
                });
                if self.waits {
                    let work = json!({"doing": [], "tasks": [{"id": 7, "status": "started",
                        "line_us": 5, "waits_for": "person", "asks": 1}]});
                    view.lamp = Some(serde_json::from_value(work).unwrap());
                }
                self.world.publish_json(self.now_us, &view).unwrap();
            }
            let mut timing = voice(self.now_us);
            timing.stamp = stamp;
            timing.state = self.state;
            // It takes what someone says while they say it.
            timing.accepting_input = self.line_since.is_some();
            if self.voice_says {
                self.voice.publish_json(self.now_us, &timing).unwrap();
                let mut state = json!({"state": self.state});
                if self.still {
                    state["holds"] = json!(true);
                }
                self.voice_state.publish_json(self.now_us, &state).unwrap();
            }
            let joints = JointState {
                name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                    .map(str::to_owned)
                    .to_vec(),
                position: vec![0.; 5],
                velocity: vec![0.; 5],
                effort: vec![0.; 5],
                commanded: vec![0.; 5],
            };
            if self.joints_say {
                self.joints.publish_json(self.now_us, &joints).unwrap();
            }
            if let Some(turns) = &self.turns {
                self.now.publish_json(self.now_us, turns).unwrap();
            }
            let act =
                |name: &&str| json!({"name": name, "line": "A move.", "digest": "0a".repeat(32)});
            if let Some(there) = self.there.take() {
                let acts: Vec<Value> = there.iter().map(act).collect();
                let library = json!({"acts": acts});
                self.library.publish_json(self.now_us, &library).unwrap();
            }
            let now = self.now_us;
            let output = self.service.step(|| now, wall);
            let (mut asks, mut lifts) = (Vec::new(), 0);
            while let Some(message) = self.asks.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.source, "expression");
                let ask: ActRequest = message.parse().unwrap();
                ask.check().unwrap();
                if matches!(ask.action.kind, ActionKind::Act | ActionKind::Body) {
                    self.acts.push(ask);
                } else if [Some(notice::CAUSE), Some(ActRequest::WAITS)]
                    .contains(&ask.cause.as_deref())
                {
                    lifts += 1;
                } else {
                    asks.push(ask);
                }
            }
            let names = [feeling::name(FeltKind::Happy), feeling::name(FeltKind::Sad)];
            Step {
                at_us: now,
                asks,
                lifts,
                body_requested: output.body.is_some(),
                felt: (output.state.mood.as_ref())
                    .and_then(|mood| mood.felt.as_ref())
                    .map(|felt| felt.kind),
                head: names
                    .into_iter()
                    .find(|name| output.state.behaviours.iter().any(|said| said == name)),
                no_line: output
                    .state
                    .missing
                    .iter()
                    .any(|what| what == "fresh person activity"),
            }
        }

        /// The mind names a feeling, or `calm`: the steps until it is held.
        fn feel(&mut self, body: serde_json::Value) -> Vec<Step> {
            let (bus, mut steps) = (self.bus.clone(), Vec::new());
            let answer = asked_to_feel(&bus, body, || steps.push(self.step()));
            assert_eq!(answer["ok"], true, "{answer}");
            steps
        }

        /// A test's own, which `calm` ends at once.
        fn feels(&mut self, kind: &str) -> Vec<Step> {
            self.feel(json!({"kind": kind}))
        }

        fn run(&mut self, seconds: u64) -> Vec<Step> {
            (0..seconds * 1_000_000 / TICK_US)
                .map(|_| self.step())
                .collect()
        }
    }

    fn asked(steps: &[Step]) -> Vec<&ActRequest> {
        steps.iter().flat_map(|step| &step.asks).collect()
    }

    /// Glad and low: the ring is first asked in the very step the head
    /// first shows it, at `idle`, with the feeling's own light, for as long
    /// as the head shows it. Even the lowest breathes: a still light says nothing.
    #[test]
    fn a_feeling_begins_in_the_head_and_the_ring_in_one_step() {
        for (kind, colour, level) in [
            (FeltKind::Happy, "warm", glow::LOW + 2),
            (FeltKind::Sad, "white", glow::LOW),
        ] {
            let mut lamp = Lamp::new(NOON);
            assert!(asked(&lamp.run(2)).is_empty(), "nothing felt");
            let mut steps = lamp.feel(json!({"kind": kind}));
            steps.extend(lamp.run(3));
            let ring = steps.iter().position(|step| !step.asks.is_empty());
            assert!(ring.is_some(), "{kind:?}");
            assert_eq!(
                ring,
                steps.iter().position(|step| step.head.is_some()),
                "{kind:?}"
            );
            for ask in asked(&steps) {
                assert_eq!(ask.cause.as_deref(), Some(glow::CAUSE));
                assert_eq!(ask.from, ActFrom::Expression);
                assert_eq!(
                    (ask.action.what.as_str(), &ask.action.args["level"]),
                    (colour, &level.into())
                );
                let pattern = ask.action.args.get("pattern").map(|made| &made["kind"]);
                assert_eq!(pattern, Some(&serde_json::json!("breathe")), "{kind:?}");
            }
            assert!(
                steps.last().unwrap().head.is_some(),
                "the head shows it still"
            );
        }
    }

    /// A new lamp, whose light nobody has set, glows as one at the light its ring rests in.
    #[test]
    fn a_lamp_nobody_has_set_a_light_on_glows_too() {
        let glows = |level| {
            let mut lamp = Lamp::lit(NOON, level);
            let mut steps = lamp.feels("happy");
            steps.extend(lamp.run(5));
            asked(&steps)
                .first()
                .map(|ask| ask.action.args["level"].clone())
        };
        assert!(glows(None).is_some());
        assert_eq!(glows(None), glows(Some(1)));
    }

    /// A big feeling asks `pai-act` for one gesture, for the step that named it, and a small one for
    /// none. Begun under the gate's hold or the lamp's words, it comes once they are over.
    #[test]
    fn a_big_feeling_asks_for_one_gesture_when_the_head_may_show_it() {
        let acts = |lamp: &mut Lamp| std::mem::take(&mut lamp.acts);
        let mut lamp = Lamp::new(NOON);
        lamp.feel(json!({"id": "t-0", "kind": "happy"}));
        lamp.run(5);
        assert!(acts(&mut lamp).is_empty(), "a small one");
        lamp.state = Voice::Speaking;
        lamp.feel(json!({"id": "t-1", "kind": "happy", "strength": "big"}));
        lamp.run(5);
        assert!(acts(&mut lamp).is_empty(), "under its own words");
        lamp.state = Voice::Resting;
        lamp.holds = vec!["move"];
        lamp.run(2);
        assert!(acts(&mut lamp).is_empty(), "held");
        lamp.holds.clear();
        lamp.run(20);
        let asked = acts(&mut lamp);
        let [ask] = &asked[..] else {
            panic!("{asked:?}");
        };
        ask.check().unwrap();
        assert_eq!(ask.from, ActFrom::Expression);
        assert_eq!(ask.cause.as_deref(), Some("t-1"));
        assert_eq!(
            ask.action.what,
            pai_expression::gesture::nearest(FeltKind::Happy.dials())[0]
        );
    }

    #[test]
    fn a_spoken_feeling_adds_no_second_move_during_or_after_the_words() {
        let mut lamp = Lamp::new(NOON);
        lamp.state = Voice::Speaking;
        lamp.feel(json!({"id":"line-1","from":"talk","kind":"sad","strength":"small"}));
        lamp.run(3);
        assert!(lamp.acts.is_empty());
        lamp.state = Voice::Resting;
        lamp.run(5);
        lamp.feel(json!({"id":"line-2","from":"talk","kind":"sad","strength":"small"}));
        lamp.run(5);
        assert!(lamp.acts.is_empty());
    }

    /// Somebody begins a line into its words, and the voice stands still for them (`voice/state`, `holds`): so it was all 58
    /// times that a line took a feeling in the middle of a reply (28 Dec, Brain Loop found it). It says on, 0.9 s later in the
    /// middle, with what it felt. Where the line takes the word, that ends there.
    #[test]
    fn a_feeling_stays_while_the_voice_stands_still_for_somebody() {
        for says_on in [true, false] {
            let mut lamp = Lamp::new(NOON);
            lamp.state = Voice::Speaking;
            lamp.feel(json!({"id":"l-0","from":"talk","kind":"sad","strength":"small"}));
            lamp.run(2);
            (lamp.line_since, lamp.called) = (Some(lamp.now_us), true);
            (lamp.state, lamp.still) = (Voice::Listening, true);
            let still = lamp.run(12);
            assert!(still.iter().all(|step| step.felt == Some(FeltKind::Sad)));
            lamp.still = false;
            lamp.state = if says_on {
                Voice::Speaking
            } else {
                Voice::Thinking
            };
            let after = lamp.run(2);
            let felt = says_on.then_some(FeltKind::Sad);
            // One step may lie between the voice's word and what is felt.
            assert!(after[1..].iter().all(|step| step.felt == felt), "{says_on}");
        }
    }

    /// On the lamp 4 of 71 feelings lost their move as `busy` (Pipeline, 25 Dec): asked beside another's
    /// move it is passed over, and it is asked once. So it comes as the head is free, if the feeling is
    /// still held then.
    #[test]
    fn a_feelings_move_waits_out_another_that_has_the_head() {
        let turn = json!({"id": "a-1", "from": "attention", "what": "aim_left", "since_us": 1});
        let turns = |head: Value| {
            let none = json!({"now": null, "waiting": []});
            let turns = json!({"head": head, "voice": none.clone(), "skills": none});
            Some(serde_json::from_value::<ActNow>(turns).unwrap())
        };
        let kept = [
            turns(json!({"now": turn.clone(), "waiting": []})),
            turns(json!({"now": null, "waiting": [turn]})),
            None,
        ];
        for kept in kept {
            let mut lamp = Lamp::new(NOON);
            lamp.turns = kept.clone();
            lamp.feel(json!({"id": "t-1", "kind": "happy", "strength": "big"}));
            lamp.run(3);
            assert!(lamp.acts.is_empty(), "{kept:?}: {:?}", lamp.acts);
            lamp.turns = Some(ActNow::default());
            lamp.run(20);
            assert_eq!(lamp.acts.len(), 1, "{kept:?}");
        }
        // Calm by the time the head is free: nothing is made up for.
        let mut lamp = Lamp::new(NOON);
        lamp.turns =
            turns(json!({"now": {"id": "a-1", "from": "attention", "since_us": 1}, "waiting": []}));
        lamp.feel(json!({"id": "t-1", "kind": "happy", "strength": "big"}));
        lamp.feel(json!({"kind": "calm"}));
        lamp.turns = Some(ActNow::default());
        lamp.run(20);
        assert!(lamp.acts.is_empty(), "{:?}", lamp.acts);
    }

    /// It asks for an act there is, by `act/library`. With none that shows it, the feeling has its light
    /// and its posture, and nobody is asked for a move that isn't there.
    #[test]
    fn a_feelings_move_is_one_the_lamp_has() {
        for (there, asked) in [
            (vec!["droop", "fear"], vec!["droop"]),
            (vec!["laugh", "fear"], vec![]),
            (vec![], vec![]),
        ] {
            let mut lamp = Lamp::new(NOON);
            lamp.there = Some(there);
            let mut steps = lamp.feel(json!({"id": "t-1", "kind": "sad", "strength": "big"}));
            steps.extend(lamp.run(20));
            let acts: Vec<&str> = lamp
                .acts
                .iter()
                .map(|ask| ask.action.what.as_str())
                .collect();
            assert_eq!(acts, asked);
            assert!(steps.iter().any(|step| !step.asks.is_empty()));
        }
    }

    #[test]
    fn the_ring_shows_a_feeling_without_joints_and_the_head_joins_when_they_return() {
        let mut lamp = Lamp::new(NOON);
        lamp.joints_say = false;
        let mut alone = lamp.feels("happy");
        alone.extend(lamp.run(2));
        assert!(alone.iter().all(|step| !step.body_requested));
        assert!(lamp.acts.is_empty());
        let glow = asked(&alone);
        let first = glow.first().expect("a light without a move");
        assert_eq!(first.cause.as_deref(), Some(glow::CAUSE));
        assert_eq!(first.action.what, "warm");
        assert_eq!(first.action.args["level"], 4);
        lamp.joints_say = true;
        let together = lamp.run(2);
        assert!(
            together.iter().any(
                |step| step.body_requested && step.head == Some(feeling::name(FeltKind::Happy))
            )
        );
        let again = asked(&together);
        assert!(!again.is_empty());
        assert!(again.iter().all(|ask| ask.id == first.id));

        lamp.feels("calm");
        lamp.feels("happy");
        lamp.joints_say = false;
        lamp.run(1);
        let stale = lamp.run(2);
        // The internal posture eases out, but the arm gets no request.
        assert!(stale.iter().all(|step| !step.body_requested));
        assert!(!asked(&stale).is_empty());

        // A loss of voice timing is still a stop, even on a tick that
        // returns early, before the planner has computed a new glow.
        lamp.voice_says = false;
        lamp.run(1);
        assert!(asked(&lamp.run(2)).is_empty());
    }

    #[test]
    fn the_ring_respects_holds_pause_and_speech_with_or_without_joints() {
        type Kept = (&'static str, i32, fn(&mut Lamp));
        let kept: [Kept; 5] = [
            ("the gate holds own", NOON, |lamp| {
                lamp.holds = vec!["own"];
            }),
            ("the gate holds moves", NOON, |lamp| {
                lamp.holds = vec!["move"];
            }),
            ("the gate holds light", NOON, |lamp| {
                lamp.holds = vec!["light"];
            }),
            ("it speaks", NOON, |lamp| lamp.state = Voice::Speaking),
            ("paused", NOON, |lamp| {
                keeper(&lamp.bus)
                    .publish_json(1, &pai_msgs::Pause { paused: true })
                    .unwrap();
            }),
        ];
        for (why, minute, keep) in kept {
            for joints in [true, false] {
                let mut lamp = Lamp::new(minute);
                lamp.joints_say = joints;
                keep(&mut lamp);
                // The pause is looked at once a second of the host's own time.
                if why == "paused" {
                    std::thread::sleep(Duration::from_millis(1_100));
                }
                lamp.run(1);
                assert!(asked(&lamp.feels("happy")).is_empty(), "{why}");
                assert!(asked(&lamp.run(5)).is_empty(), "{why}, joints={joints}");
            }
        }
    }

    /// Joy shows in the light at any hour, and as often as it is felt anew:
    /// at 22:00, three times in half a minute.
    #[test]
    fn joy_shows_in_the_light_at_night_and_each_time_it_is_felt() {
        let mut lamp = Lamp::new(22 * 60);
        for time in 1..=3 {
            lamp.feels("happy");
            assert!(!asked(&lamp.run(5)).is_empty(), "time {time}");
            lamp.feels("calm");
            lamp.run(5);
        }
    }

    /// Low felt while glad still shows: the head turns to it at once, and the
    /// ring in the same step.
    #[test]
    fn the_next_feeling_takes_the_ring_with_the_head() {
        let mut lamp = Lamp::new(NOON);
        lamp.feels("happy");
        assert!(!asked(&lamp.run(6)).is_empty());
        let mut steps = lamp.feels("sad");
        let held_us = lamp.now_us;
        steps.extend(lamp.run(5));
        // Sad's own white: while the ask is on its way the ring goes on asking for happy's.
        let ring = steps
            .iter()
            .position(|step| step.asks.iter().any(|ask| ask.action.what == "white"));
        let head = steps
            .iter()
            .position(|step| step.head == Some(feeling::name(FeltKind::Sad)));
        assert!(ring.is_some() && ring == head, "{ring:?} {head:?}");
        assert!(steps[ring.unwrap()].at_us < held_us + 1_000_000);
    }

    /// With nothing fresh from the voice no head is planned, and no ring.
    #[test]
    fn a_silent_voice_ends_the_ring() {
        let mut lamp = Lamp::new(NOON);
        lamp.feels("happy");
        assert!(!asked(&lamp.run(3)).is_empty());
        lamp.voice_says = false;
        // Its last word is good for half a second.
        lamp.run(1);
        assert!(asked(&lamp.run(3)).is_empty());
    }

    /// Held once it has begun, the ring is asked no more, and what it was
    /// asked is over by the time the head is back. Let go, both come back.
    #[test]
    fn a_hold_in_the_middle_ends_the_ring_with_the_head() {
        let mut lamp = Lamp::new(NOON);
        lamp.feels("sad");
        let steps = lamp.run(3);
        let glow = asked(&steps);
        let last = glow.last().expect("a glow");
        let last = last.at_us + last.action.args["lasts_ms"].as_u64().unwrap() * 1_000;
        lamp.holds = vec!["own"];
        let held_us = lamp.now_us;
        let after = lamp.run(4);
        assert!(asked(&after).is_empty(), "asked under the hold");
        assert!(last <= held_us + glow::HOLDS_US);
        assert!(after.last().unwrap().head.is_none());
        lamp.holds.clear();
        assert!(
            !asked(&lamp.run(4)).is_empty(),
            "it comes back with the head"
        );
    }

    /// What it feels is its own: with the world gone quiet it still shows it, head and ring, until
    /// its own time ends it.
    #[test]
    fn a_feeling_goes_on_when_the_world_goes_quiet_and_ends_by_its_own_time() {
        let mut lamp = Lamp::new(NOON);
        lamp.feels("sad");
        assert!(!asked(&lamp.run(2)).is_empty(), "it is felt");
        lamp.world_says = false;
        lamp.run(4);
        let steps = lamp.run(2);
        assert!(!asked(&steps).is_empty() && steps.iter().all(|step| step.head.is_some()));
        lamp.run(4);
        assert!(asked(&lamp.run(3)).is_empty(), "its breath is over");
    }

    /// Through the program: somebody speaks into what it says. Its voice stands still for them, and as it says on no new move and
    /// no second light is asked for.
    #[test]
    fn a_feeling_goes_on_with_the_words_it_was_said_with() {
        let listens = |lamp: &mut Lamp| {
            (lamp.state, lamp.still) = (Voice::Listening, true);
            lamp.line_since = Some(lamp.now_us);
            lamp.run(2);
            (lamp.still, lamp.line_since) = (false, None);
        };
        // A light somebody works by was lifted for it before the words: not once more as they go on, nor after them.
        let mut lamp = Lamp::new(NOON);
        lamp.own_light = Some(Light::new(true, "white", 4).unwrap());
        lamp.run(1);
        let mut steps = lamp.feel(json!({"id": "t-1", "kind": "happy"}));
        steps.extend(lamp.run(1));
        assert_eq!(asked(&steps).len(), 1);
        lamp.state = Voice::Speaking;
        lamp.run(2);
        listens(&mut lamp);
        lamp.state = Voice::Speaking;
        let mut steps = lamp.run(2);
        assert_eq!(steps.last().unwrap().felt, Some(FeltKind::Happy));
        lamp.state = Voice::Resting;
        steps.extend(lamp.run(3));
        assert!(asked(&steps).is_empty());
    }

    /// Through the program: an act with a beat has the head, and the feeling's light is asked for with that beat, for as long as
    /// the act goes on. Then the light is the feeling's own again, or over.
    #[test]
    fn the_ring_goes_in_the_beat_of_the_act() {
        let act = |beat: Option<u32>| {
            let beat = beat.map(|every| match every {
                // As an older `pai-act` says it, and with when the head is high.
                400 => json!({"every_ms": every, "since_us": 1}),
                _ => json!({"every_ms": every, "since_us": 1, "high_us": 77}),
            });
            let mut held = json!({"id": "a-1", "from": "thought", "kind": "act", "what": "happy_wiggle", "since_us": 1});
            if let Some(beat) = beat {
                held["beat"] = beat;
            }
            let queue = json!({"now": held, "waiting": []});
            serde_json::from_value::<ActNow>(
                json!({"head": queue, "voice": {"now": null, "waiting": []},
                "skills": {"now": null, "waiting": []}}),
            )
            .ok()
        };
        let beats = |steps: &[Step]| {
            let of = |ask: &&ActRequest| {
                ask.action
                    .args
                    .get("pattern")
                    .map(|made| made["beat_ms"].clone())
            };
            asked(steps).iter().filter_map(of).collect::<Vec<_>>()
        };
        // Its own there-and-back; and a quick one's two to a beat.
        for (every, told) in [(1_292, 1_292), (400, 800)] {
            let mut lamp = Lamp::new(NOON);
            lamp.run(1);
            lamp.feel(json!({"id": "t-1", "kind": "happy"}));
            assert!(beats(&lamp.run(1)).iter().all(Value::is_null), "no act yet");
            lamp.turns = act(Some(every));
            lamp.run(1);
            let steps = lamp.run(8);
            assert!(steps.iter().all(|step| step.felt == Some(FeltKind::Happy)));
            let said = beats(&steps);
            let high = asked(&steps)[0].action.args["pattern"]["high_us"].as_u64();
            assert_eq!(high, (every != 400).then_some(77));
            assert!(
                said.len() >= 8 && said.iter().all(|beat| *beat == told),
                "{said:?}"
            );
            lamp.turns = Some(ActNow::default());
            lamp.run(1);
            let after = lamp.run(3);
            assert!(
                after.iter().all(|step| step.felt.is_none()),
                "it goes with the act"
            );
            assert!(asked(&after).is_empty());
        }
        // A sadness only breathes, at its own pace, and stays with the act all the same.
        let mut lamp = Lamp::new(NOON);
        lamp.turns = act(Some(1_760));
        lamp.feel(json!({"id": "t-1", "kind": "sad"}));
        let steps = lamp.run(12);
        assert!(beats(&steps).iter().all(Value::is_null));
        assert!(steps.last().unwrap().felt.is_some());
        // One without a beat changes nothing.
        let mut lamp = Lamp::new(NOON);
        lamp.turns = act(None);
        lamp.feel(json!({"id": "t-1", "kind": "happy"}));
        assert!(beats(&lamp.run(3)).iter().all(Value::is_null));
        assert!(lamp.run(6).last().unwrap().felt.is_none());
    }

    /// Through the program: work that waits for them is seen once, after the lamp's own words; and while it looks something
    /// up for them the point goes round though its voice rests.
    #[test]
    fn the_ring_says_that_work_waits_and_that_it_is_still_looking() {
        let lifts = |steps: &[Step]| steps.iter().map(|step| step.lifts).sum::<usize>();
        let points = |steps: &[Step]| {
            let point = |ask: &&ActRequest| ask.cause.as_deref() == Some(ActRequest::THINKS);
            asked(steps).into_iter().filter(point).count()
        };
        let mut lamp = Lamp::new(NOON);
        lamp.here = Some(true);
        lamp.run(1);
        (lamp.waits, lamp.state) = (true, Voice::Speaking);
        assert_eq!(lifts(&lamp.run(3)), 0, "it still says what it asks them");
        lamp.state = Voice::Resting;
        assert_eq!(lifts(&lamp.run(20)), 1);
        (lamp.waits, lamp.looks) = (false, true);
        let steps = lamp.run(4);
        assert!(points(&steps) >= 4, "{}", points(&steps));
        lamp.tells = true;
        assert!(points(&lamp.run(2)) > 0, "its telling waits for its turn");
        lamp.state = Voice::Speaking;
        lamp.run(1);
        assert_eq!(points(&lamp.run(2)), 0, "it says what came");
        // The mind lets go of the look a moment after the last word.
        lamp.state = Voice::Resting;
        assert_eq!(points(&lamp.run(1)), 0, "it is told");
        lamp.looks = false;
        assert_eq!(points(&lamp.run(2)), 0);
    }

    /// The world says its picture at a change and else once a second, and a
    /// line being said counts for less than that: someone who talks on is
    /// still talking between two pictures, and no longer once the world is
    /// gone.
    #[test]
    fn a_line_goes_on_between_two_pictures() {
        let mut lamp = Lamp::new(NOON);
        lamp.state = Voice::Listening;
        assert!(lamp.run(1).iter().all(|step| step.no_line), "nobody talks");
        lamp.line_since = Some(lamp.now_us);
        assert!(!lamp.step().no_line, "the line has begun");
        lamp.world_says = false;
        let lost = lamp.run(2).iter().filter(|step| step.no_line).count();
        assert_eq!(lost, 0, "steps in which the line was lost");
        lamp.run(2);
        assert!(lamp.step().no_line, "the world is gone");
    }

    /// The ring lifts once, in the step that hears from the world that someone
    /// has come; not for someone already here, and not under a hold on its own
    /// light.
    #[test]
    fn the_ring_lifts_once_when_the_world_says_someone_has_come() {
        let lifts = |steps: &[Step]| steps.iter().map(|step| step.lifts).sum::<usize>();
        let mut lamp = Lamp::new(NOON);
        assert_eq!(lifts(&lamp.run(1)), 0, "not known");
        lamp.here = Some(true);
        assert_eq!(lifts(&lamp.run(1)), 0, "here before it was known");
        for (holds, expected) in [(vec![], 1), (vec!["light"], 0)] {
            let mut lamp = Lamp::new(NOON);
            lamp.holds = holds;
            lamp.here = Some(false);
            assert_eq!(lifts(&lamp.run(1)), 0, "nobody");
            lamp.here = Some(true);
            assert_eq!(lamp.step().lifts, expected, "{:?}", lamp.holds);
            assert_eq!(lifts(&lamp.run(5)), 0, "once");
        }
    }
}
