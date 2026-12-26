//! The real service and bus, with a mixer that can stop at its I/O edge.
use pai_bus::{
    Bus, Subscriber,
    service::{Caller, Client, Server, Writer},
};
use pai_ipc::volume_call::{TYPE, VOLUME_CALL};
use pai_msgs::{Diagnostic, OutputCaps, SpeakerState};
use pai_volume::{
    caps,
    caps_service::{Config, Moment, Service as CapsService},
    service::{Speaker, serve},
    sound::{Mixer, Volume},
    speaker_state::Service,
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const WALL: u64 = 1_800_000_000_000;

fn restriction(token: &str, issued: u64, volume: Option<u8>, light: Option<u16>) -> caps::Put {
    caps::Put {
        source: "night".into(),
        token: token.into(),
        issued_unix_ms: issued,
        valid_until_unix_ms: issued + 60_000,
        light_channel_max: light,
        volume_raw_max: volume,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Read,
    Write,
}

struct Barrier {
    edge: Edge,
    entered: mpsc::SyncSender<Option<SpeakerState>>,
    release: mpsc::Receiver<()>,
}

type Block = (mpsc::Receiver<Option<SpeakerState>>, mpsc::SyncSender<()>);

struct Control {
    level: AtomicU8,
    reads: AtomicUsize,
    writes: AtomicUsize,
    fail_read: AtomicBool,
    fail_write: AtomicBool,
    fail_readback: AtomicBool,
    stuck: AtomicBool,
    barrier: Mutex<Option<Barrier>>,
    bus_root: PathBuf,
}

impl Control {
    fn edge(&self, edge: Edge) {
        let barrier = {
            let mut pending = self.barrier.lock().unwrap();
            if pending.as_ref().is_some_and(|barrier| barrier.edge == edge) {
                pending.take()
            } else {
                None
            }
        };
        if let Some(barrier) = barrier {
            let state = Bus::new(&self.bus_root)
                .unwrap()
                .latest(SpeakerState::TOPIC)
                .ok()
                .flatten()
                .map(|message| message.parse().unwrap());
            barrier.entered.send(state).unwrap();
            barrier
                .release
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }
    }

    fn block(&self, edge: Edge) -> Block {
        let (entered, receive) = mpsc::sync_channel(1);
        let (release, wait) = mpsc::sync_channel(1);
        *self.barrier.lock().unwrap() = Some(Barrier {
            edge,
            entered,
            release: wait,
        });
        (receive, release)
    }
}

struct Fake(Arc<Control>);
impl Mixer for Fake {
    fn get(&mut self) -> io::Result<u8> {
        self.0.edge(Edge::Read);
        self.0.reads.fetch_add(1, Ordering::AcqRel);
        if self.0.fail_read.load(Ordering::Acquire) {
            return Err(io::Error::other("read failed"));
        }
        Ok(self.0.level.load(Ordering::Acquire))
    }
    fn set(&mut self, level: u8) -> io::Result<()> {
        self.0.edge(Edge::Write);
        self.0.writes.fetch_add(1, Ordering::AcqRel);
        if self.0.fail_write.load(Ordering::Acquire) {
            return Err(io::Error::other("write failed"));
        }
        if !self.0.stuck.load(Ordering::Acquire) {
            self.0.level.store(level, Ordering::Release);
        }
        if self.0.fail_readback.load(Ordering::Acquire) {
            self.0.fail_read.store(true, Ordering::Release);
        }
        Ok(())
    }
}

struct Running {
    _home: tempfile::TempDir,
    bus: Bus,
    control: Arc<Control>,
    stop: Arc<AtomicBool>,
    /// Its health as last said, whether the limits stand: what it says, not what it holds.
    health: RefCell<(Subscriber, Option<bool>)>,
    clock: Arc<AtomicU64>,
    join: Option<JoinHandle<io::Result<()>>>,
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn ask(bus: &Bus, name: &str, args: Value) -> Value {
    exchange(bus, json!({"op":"call","name":name,"args":args}))
}

fn exchange(bus: &Bus, request: Value) -> Value {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let id = format!("ask{}", ASKED.fetch_add(1, Ordering::Relaxed));
    Client::new_private(bus, VOLUME_CALL, TYPE, "act")
        .unwrap()
        .call(&id, &request, Duration::from_secs(5))
        .unwrap()
}

/// The service on `bus`, every caller named as `pai-act`.
fn server(bus: &Bus) -> Server {
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-act.service".into()),
    };
    let callers = &[Writer::new("pai-act.service", "root")];
    Server::bind_private_for_test(bus, VOLUME_CALL, TYPE, "volume", callers, caller).unwrap()
}

fn health(bus: &Bus) -> pai_bus::Publisher {
    bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), "volume")
        .unwrap()
}

impl Running {
    fn new(enabled: bool, level: u8, block_initial: bool) -> (Self, Option<Block>) {
        Self::outputs(enabled, false, false, level, block_initial)
    }

    fn outputs(
        enabled: bool,
        caps_enabled: bool,
        restored: bool,
        level: u8,
        block_initial: bool,
    ) -> (Self, Option<Block>) {
        Self::prepared_outputs(enabled, caps_enabled, restored, level, block_initial, false)
    }

    fn prepared_outputs(
        enabled: bool,
        caps_enabled: bool,
        restored: bool,
        level: u8,
        block_initial: bool,
        publication_failure: bool,
    ) -> (Self, Option<Block>) {
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let root = home.path().join("bus");
        let bus = Bus::new(&root).unwrap();
        let speaker =
            enabled.then(|| Service::new(Bus::new(&root).unwrap(), "fixture-host".into()).unwrap());
        if publication_failure {
            assert!(enabled);
            std::fs::create_dir(root.join(SpeakerState::TOPIC).join("latest")).unwrap();
        }
        let config = Config {
            directory: home.path().join("caps"),
            bus_root: root.clone(),
        };
        if restored {
            assert!(caps_enabled);
            let mut controller = caps::Controller::open(&config.directory, Some(WALL)).unwrap();
            controller
                .put(restriction("one", WALL, Some(40), None), Some(WALL))
                .unwrap();
        }
        let control = Arc::new(Control {
            level: AtomicU8::new(level),
            reads: AtomicUsize::new(0),
            writes: AtomicUsize::new(0),
            fail_read: AtomicBool::new(false),
            fail_write: AtomicBool::new(false),
            fail_readback: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            barrier: Mutex::new(None),
            bus_root: root,
        });
        let barrier = block_initial.then(|| control.block(Edge::Read));
        let stop = Arc::new(AtomicBool::new(false));
        let clock = Arc::new(AtomicU64::new(0));
        let caps = caps_enabled.then(|| {
            let clock = clock.clone();
            CapsService::with_clock(&config, "fixture-host", move || Moment {
                at_us: clock.load(Ordering::Acquire) + 1_000_000,
                unix_ms: Some(WALL + clock.load(Ordering::Acquire) / 1000),
            })
            .unwrap()
        });
        let heard = bus
            .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
            .unwrap();
        let mut serving = server(&bus);
        let join = {
            let (control, stop, clock) = (control.clone(), stop.clone(), clock.clone());
            let health = health(&bus);
            std::thread::spawn(move || {
                let base = Instant::now();
                let now = || base + Duration::from_micros(clock.load(Ordering::Acquire));
                let speaker = Speaker {
                    sound: Some(Volume::new(Fake(control), 100)),
                    owed: None,
                    caps,
                    state: speaker,
                    said: None,
                    health: Some(health),
                };
                serve(&mut serving, speaker, &stop, &now)
            })
        };
        let running = Self {
            _home: home,
            bus,
            control,
            stop,
            health: RefCell::new((heard, None)),
            clock,
            join: Some(join),
        };
        if !block_initial {
            until("serving", || running.heard());
        }
        if enabled && !block_initial && !publication_failure {
            until("first confirmed read", || {
                running.latest().volume_raw == Some(if restored { level.min(40) } else { level })
            });
        }
        (running, barrier)
    }

    fn start(enabled: bool, level: u8) -> Self {
        Self::new(enabled, level, false).0
    }
    /// Whether it has said how it is.
    fn heard(&self) -> bool {
        let mut health = self.health.borrow_mut();
        let mut heard = false;
        while let Some(said) = health.0.recv(Duration::from_millis(1)).unwrap() {
            let said: Diagnostic = said.parse().unwrap();
            let ready = said.values.iter().find(|v| v.key == "output_caps_ready");
            health.1 = ready.map(|ready| ready.value == "true");
            heard = true;
        }
        heard
    }
    /// Whether the limits stand, by its health.
    fn ready(&self) -> bool {
        self.heard();
        self.health.borrow().1.unwrap_or(false)
    }
    fn latest(&self) -> SpeakerState {
        self.bus
            .latest(SpeakerState::TOPIC)
            .unwrap()
            .unwrap()
            .parse()
            .unwrap()
    }
    fn ask(&self, name: &str, args: Value) -> Value {
        ask(&self.bus, name, args)
    }
    fn private(&self, request: Value) -> Value {
        exchange(&self.bus, request)
    }
    fn begin_private(&self, request: Value) -> JoinHandle<Value> {
        let bus = self.bus.clone();
        std::thread::spawn(move || exchange(&bus, request))
    }
    fn begin(&self, name: &'static str, args: Value) -> JoinHandle<Value> {
        let bus = self.bus.clone();
        std::thread::spawn(move || ask(&bus, name, args))
    }
    fn finish(&mut self) -> io::Result<()> {
        self.stop.store(true, Ordering::Release);
        self.join.take().unwrap().join().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[test]
fn every_output_switch_combination_keeps_one_mixer_owner_and_off_paths_idle() {
    for speaker in [false, true] {
        for caps in [false, true] {
            let (running, _) = Running::outputs(speaker, caps, false, 80, false);
            assert_eq!(
                running.control.reads.load(Ordering::Acquire),
                usize::from(speaker)
            );
            assert_eq!(running.control.writes.load(Ordering::Acquire), 0);
            assert_eq!(running._home.path().join("caps").exists(), caps);
            assert_eq!(
                running.bus.root().join(SpeakerState::TOPIC).exists(),
                speaker
            );
            assert_eq!(running.bus.root().join(OutputCaps::TOPIC).exists(), caps);
            let response = running.private(json!({
                "op":"caps_put","cap":restriction("one", WALL, Some(40), None)
            }));
            assert_eq!(response["accepted"], caps);
            assert_eq!(
                running.control.reads.load(Ordering::Acquire),
                usize::from(speaker) + if caps { 2 } else { 0 }
            );
            assert_eq!(
                running.control.writes.load(Ordering::Acquire),
                usize::from(caps)
            );
            assert_eq!(
                running.control.level.load(Ordering::Acquire),
                if caps { 40 } else { 80 }
            );
            if speaker {
                assert_eq!(
                    running.latest().volume_raw,
                    Some(if caps { 40 } else { 80 })
                );
            }
        }
    }
}

#[test]
fn restored_volume_cap_is_confirmed_before_ready_without_a_second_speaker_read() {
    let (running, barrier) = Running::outputs(true, true, true, 80, true);
    let (entered, release) = barrier.unwrap();
    let before = entered
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    assert_eq!(before.volume_raw, None);
    assert!(!running.ready());
    release.send(()).unwrap();
    until("restored cap ready", || running.ready());
    assert_eq!(running.latest().volume_raw, Some(40));
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
}

#[test]
fn a_tighter_cap_withdraws_old_audio_before_blocking_mixer_io() {
    let (running, _) = Running::outputs(true, true, false, 80, false);
    let old = running.latest();
    let (entered, release) = running.control.block(Edge::Read);
    let call = running.begin_private(json!({
        "op":"caps_put","cap":restriction("one", WALL, Some(40), None)
    }));
    let during = entered
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    assert_eq!(during.volume_raw, None);
    assert!(during.mute_generation > old.mute_generation);
    assert_eq!(running.control.level.load(Ordering::Acquire), 80);
    release.send(()).unwrap();
    assert_eq!(call.join().unwrap()["volume"]["confirmed"], true);
    let after = running.latest();
    assert_eq!(after.volume_raw, Some(40));
    assert!(
        after.mute_generation > old.mute_generation,
        "coalescing cannot revive the old fence"
    );
}

#[test]
fn failed_caps_never_authorize_positive_out_of_limit_readback_and_a_valid_read_recovers() {
    let (running, _) = Running::outputs(true, true, false, 80, false);
    let old = running.latest();
    running.control.stuck.store(true, Ordering::Release);
    let reply = running.private(json!({
        "op":"caps_put","cap":restriction("one", WALL, Some(40), None)
    }));
    assert_eq!(reply["accepted"], true);
    assert_eq!(reply["volume"]["confirmed"], false);
    until("failed cap removes ready", || !running.ready());
    assert_eq!(running.control.level.load(Ordering::Acquire), 80);
    assert_eq!(running.latest().volume_raw, None);
    assert_eq!(
        running.ask("volume_level", json!({}))["result"]["level"]["raw"],
        80
    );
    assert_eq!(running.latest().volume_raw, None);
    let writes = running.control.writes.load(Ordering::Acquire);
    running.control.stuck.store(false, Ordering::Release);
    running.control.level.store(35, Ordering::Release);
    assert_eq!(
        running.ask("volume_level", json!({}))["result"]["level"]["raw"],
        35
    );
    until("actual compliant read restores ready", || running.ready());
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
    let recovered = running.latest();
    assert_eq!(recovered.volume_raw, Some(35));
    assert!(recovered.mute_generation > old.mute_generation);
}

#[test]
fn cap_only_zero_or_lost_observation_survives_recovery_and_latest_coalescing() {
    for lost in [false, true] {
        let (running, _) = Running::outputs(true, true, true, 40, false);
        let old = running.latest();
        running.control.level.store(0, Ordering::Release);
        running.control.fail_read.store(lost, Ordering::Release);
        // Release restores nothing it did not lower, but its real read can find zero
        // or a lost observation. No ordinary volume command runs here.
        let release = running.private(json!({"op":"caps_remove","source":"night","token":"one"}));
        assert_eq!(release["accepted"], true);
        assert_eq!(
            running.latest().volume_raw,
            if lost { None } else { Some(0) }
        );
        running.control.fail_read.store(false, Ordering::Release);
        running.control.level.store(30, Ordering::Release);
        running.clock.store(1_000, Ordering::Release);
        let replace = running.private(json!({
            "op":"caps_put","cap":restriction("two", WALL + 1, Some(40), None)
        }));
        assert_eq!(replace["accepted"], true);
        let recovered = running.latest();
        assert_eq!(recovered.volume_raw, Some(30));
        assert!(recovered.mute_generation > old.mute_generation);
        assert_eq!(running.control.writes.load(Ordering::Acquire), 0);
    }
}

#[test]
fn an_unrelated_light_publication_failure_does_not_withdraw_compliant_sound() {
    let (running, _) = Running::outputs(true, true, true, 40, false);
    let before = running.latest();
    let reads = running.control.reads.load(Ordering::Acquire);
    let latest = running.bus.root().join(OutputCaps::TOPIC).join("latest");
    std::fs::remove_file(&latest).unwrap();
    std::fs::create_dir(&latest).unwrap();
    let mut light = restriction("light", WALL, None, Some(12));
    light.source = "evening".into();
    let reply = running.private(json!({"op":"caps_put","cap":light}));
    assert_eq!(reply["accepted"], true);
    assert_eq!(reply["ring"]["published"], false);
    until("ring delivery removes readiness", || !running.ready());
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
    assert_eq!(running.latest(), before);
    assert_eq!(running.ask("volume_level", json!({}))["ok"], true);
    let after = running.latest();
    assert_eq!(after.volume_raw, Some(40));
    assert_eq!(after.mute_generation, before.mute_generation);
}

#[test]
fn explicit_mute_still_precedes_mixer_io_under_a_volume_cap_and_release_stays_muted() {
    let (running, _) = Running::outputs(true, true, true, 40, false);
    let old = running.latest();
    let (entered, release) = running.control.block(Edge::Write);
    let call = running.begin("volume_to", json!({"volume":0}));
    let during = entered
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    assert_eq!((during.volume_raw, during.muted), (None, true));
    assert!(during.mute_generation > old.mute_generation);
    release.send(()).unwrap();
    assert_eq!(call.join().unwrap()["ok"], true);
    let writes = running.control.writes.load(Ordering::Acquire);
    assert_eq!(
        running.private(json!({"op":"caps_remove","source":"night","token":"one"}))["accepted"],
        true
    );
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
    assert_eq!(
        (running.latest().volume_raw, running.latest().muted),
        (Some(0), true)
    );
}

#[test]
fn concurrent_stop_preserves_cap_failure_and_publishes_unknown_without_mixer_work() {
    let (mut running, _) = Running::outputs(true, true, true, 40, false);
    let saved = running
        .bus
        .latest(OutputCaps::TOPIC)
        .unwrap()
        .unwrap()
        .parse::<OutputCaps>()
        .unwrap();
    let reads = running.control.reads.load(Ordering::Acquire);
    let writes = running.control.writes.load(Ordering::Acquire);
    std::fs::rename(
        running._home.path().join("caps"),
        running._home.path().join("moved"),
    )
    .unwrap();
    let reply = running.private(json!({"op":"caps_remove","source":"night","token":"one"}));
    assert_eq!(reply["code"], "storage_uncertain");
    assert!(running.finish().is_err());
    assert_eq!(running.latest().volume_raw, None);
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
    assert_eq!(
        running
            .bus
            .latest(OutputCaps::TOPIC)
            .unwrap()
            .unwrap()
            .parse::<OutputCaps>()
            .unwrap(),
        saved
    );
}

#[test]
fn startup_is_unknown_before_the_first_mixer_read_and_restart_has_a_new_session() {
    let (mut running, barrier) = Running::new(true, 50, true);
    let (entered, release) = barrier.unwrap();
    let state = entered
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap();
    assert_eq!(
        (state.volume_raw, state.muted, state.mute_generation),
        (None, false, 0)
    );
    assert_eq!(running.control.reads.load(Ordering::Acquire), 0);
    release.send(()).unwrap();
    until("confirmed read", || running.latest().volume_raw == Some(50));
    let old = running.latest();
    running.finish().unwrap();
    let second =
        Service::new(Bus::new(running.bus.root()).unwrap(), "fixture-host".into()).unwrap();
    // A second run of the same service on the same host and bus.
    let speaker = Speaker {
        sound: None::<Volume<Fake>>,
        owed: None,
        caps: None,
        state: Some(second),
        said: None,
        health: None,
    };
    let mut serving = server(&running.bus);
    serve(&mut serving, speaker, &AtomicBool::new(true), &Instant::now).unwrap();
    let new = running.latest();
    assert_eq!(new.stamp.clock_id, old.stamp.clock_id);
    assert_ne!(new.session_id, old.session_id);
    assert_eq!((new.mute_generation, new.volume_raw), (0, None));
}

#[test]
fn model_and_app_mutes_publish_before_their_first_blocking_mixer_io() {
    for (name, args, edge) in [
        ("volume_mute", json!({}), Edge::Read),
        ("volume_to", json!({"volume":0}), Edge::Write),
    ] {
        let running = Running::start(true, 50);
        let (entered, release) = running.control.block(edge);
        let call = running.begin(name, args);
        let state = entered
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        assert_eq!(
            (state.mute_generation, state.volume_raw, state.muted),
            (1, None, true)
        );
        assert_eq!(running.control.reads.load(Ordering::Acquire), 1);
        assert_eq!(running.control.writes.load(Ordering::Acquire), 0);
        release.send(()).unwrap();
        assert_eq!(call.join().unwrap()["ok"], true);
        assert_eq!(running.latest().volume_raw, Some(0));
        assert!(running.latest().muted);
        assert_eq!(running.latest().mute_generation, 1);
    }
}

#[test]
fn already_muted_and_rapid_unmute_keep_the_consumed_generation() {
    let running = Running::start(true, 0);
    let initial = running.latest();
    for _ in 0..2 {
        assert_eq!(running.ask("volume_mute", json!({}))["ok"], true);
    }
    assert_eq!(running.control.writes.load(Ordering::Acquire), 0);
    assert_eq!(
        running.latest().mute_generation,
        initial.mute_generation + 2
    );
    assert_eq!(running.ask("volume_to", json!({"volume":30}))["ok"], true);
    let audible = running.latest();
    assert_eq!((audible.volume_raw, audible.muted), (Some(30), false));
    assert_eq!(audible.mute_generation, initial.mute_generation + 2);
    assert_eq!(audible.session_id, initial.session_id);
    assert_eq!(running.ask("volume_mute", json!({}))["ok"], true);
    assert_eq!(running.ask("volume_unmute", json!({}))["ok"], true);
    assert_eq!(
        running.latest().mute_generation,
        initial.mute_generation + 3
    );
    assert_eq!(running.latest().volume_raw, Some(30));
}

#[test]
fn failed_read_write_and_readback_cannot_erase_mute_intent() {
    for failure in 0..4 {
        let running = Running::start(true, 50);
        match failure {
            0 => running.control.fail_read.store(true, Ordering::Release),
            1 => running.control.fail_write.store(true, Ordering::Release),
            2 => running.control.fail_readback.store(true, Ordering::Release),
            _ => running.control.stuck.store(true, Ordering::Release),
        }
        let name = if failure == 1 {
            "volume_to"
        } else {
            "volume_mute"
        };
        let args = if failure == 1 {
            json!({"volume":0})
        } else {
            json!({})
        };
        assert_eq!(running.ask(name, args)["ok"], false);
        let state = running.latest();
        assert_eq!(
            (state.mute_generation, state.volume_raw, state.muted),
            (1, None, true)
        );
        running.control.fail_read.store(false, Ordering::Release);
        running.control.fail_write.store(false, Ordering::Release);
        running
            .control
            .fail_readback
            .store(false, Ordering::Release);
        running.control.stuck.store(false, Ordering::Release);
        assert_eq!(running.ask("volume_level", json!({}))["ok"], true);
        assert!(running.latest().muted, "observation is not unmute intent");
        assert_eq!(running.ask("volume_unmute", json!({}))["ok"], true);
        assert!(!running.latest().muted);
        assert_eq!(running.latest().mute_generation, 1);
    }
}

#[test]
fn all_volume_paths_publish_confirmed_state_without_extra_post_call_reads() {
    let running = Running::start(true, 50);
    let generation = running.latest().mute_generation;
    for (name, args, raw, reads) in [
        ("volume_up", json!({}), 70, 2),
        ("volume_down", json!({}), 50, 2),
        ("volume_level", json!({}), 50, 1),
        ("volume_to", json!({"volume":25}), 25, 1),
    ] {
        let before = running.control.reads.load(Ordering::Acquire);
        assert_eq!(running.ask(name, args)["ok"], true);
        assert_eq!(running.latest().volume_raw, Some(raw));
        assert_eq!(running.latest().mute_generation, generation);
        assert_eq!(
            running.control.reads.load(Ordering::Acquire) - before,
            reads
        );
    }
    let before = running.latest();
    assert_eq!(running.ask("volume_mute", json!({"by":1}))["ok"], false);
    assert_eq!(running.ask("volume_to", json!({"volume":101}))["ok"], false);
    assert_eq!(running.latest(), before);
}

#[test]
fn invalid_volume_arguments_leave_confirmed_caps_and_the_audio_fence_unchanged() {
    for speaker in [false, true] {
        let (running, _) = Running::outputs(speaker, true, true, 40, false);
        let before = speaker.then(|| running.latest());
        let reads = running.control.reads.load(Ordering::Acquire);
        let writes = running.control.writes.load(Ordering::Acquire);
        for (name, args) in [
            ("volume_mute", json!({"by":1})),
            ("volume_to", json!({"volume":101})),
        ] {
            assert_eq!(running.ask(name, args)["ok"], false);
            // A second socket reply proves the prior readiness update ran;
            // the frozen clock cannot mask a failure with an automatic retry.
            assert_eq!(running.private(json!({"op":"caps_get"}))["ok"], true);
            assert!(running.ready());
            assert_eq!(speaker.then(|| running.latest()), before);
            assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
            assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
        }
    }
}

#[test]
fn actual_mixer_failures_still_withdraw_confirmed_caps_and_audio_permission() {
    for speaker in [false, true] {
        for write in [false, true] {
            let (running, _) = Running::outputs(speaker, true, true, 40, false);
            let before = speaker.then(|| running.latest());
            let reads = running.control.reads.load(Ordering::Acquire);
            let writes = running.control.writes.load(Ordering::Acquire);
            let (name, args) = if write {
                running.control.fail_write.store(true, Ordering::Release);
                ("volume_to", json!({"volume":50}))
            } else {
                running.control.fail_read.store(true, Ordering::Release);
                ("volume_level", json!({}))
            };
            assert_eq!(running.ask(name, args)["ok"], false);
            assert_eq!(running.private(json!({"op":"caps_get"}))["ok"], true);
            assert!(!running.ready());
            assert_eq!(
                running.control.reads.load(Ordering::Acquire),
                reads + usize::from(!write)
            );
            assert_eq!(
                running.control.writes.load(Ordering::Acquire),
                writes + usize::from(write)
            );
            if let Some(before) = before {
                let after = running.latest();
                assert_eq!(after.volume_raw, None);
                assert!(after.mute_generation > before.mute_generation);
            }
        }
    }
}

#[test]
fn a_zero_observed_inside_up_or_unmute_cannot_disappear_from_the_audio_fence() {
    for (name, restored) in [("volume_up", 20), ("volume_unmute", 50)] {
        let running = Running::start(true, 50);
        let before = running.latest();
        let old_fence = (
            before.stamp.clock_id.clone(),
            before.session_id.clone(),
            before.mute_generation,
        );
        let reads = running.control.reads.load(Ordering::Acquire);
        // The physical control changed independently, between bounded owner
        // observations. This command sees zero and restores sound in one call.
        running.control.level.store(0, Ordering::Release);
        let (entered, release) = running.control.block(Edge::Write);
        let call = running.begin(name, json!({}));
        let during = entered
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        assert_eq!(running.control.reads.load(Ordering::Acquire), reads + 1);
        assert_eq!(running.control.level.load(Ordering::Acquire), 0);
        assert_eq!(during.mute_generation, before.mute_generation);
        release.send(()).unwrap();
        assert_eq!(call.join().unwrap()["ok"], true);

        // Observe only the final Latest snapshot, as a coalescing consumer may.
        let latest = running.latest();
        assert_eq!((latest.volume_raw, latest.muted), (Some(restored), false));
        assert_eq!(latest.mute_generation, before.mute_generation + 1);
        assert_ne!(
            (
                latest.stamp.clock_id.clone(),
                latest.session_id.clone(),
                latest.mute_generation,
            ),
            old_fence,
            "an old recording cannot regain its original audible fence"
        );
        assert_eq!(running.control.reads.load(Ordering::Acquire), reads + 2);
        assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
        assert_eq!(running.ask("volume_up", json!({}))["ok"], true);
        assert_eq!(running.latest().mute_generation, latest.mute_generation);
    }
}

#[test]
fn failed_readback_followed_by_rapid_success_keeps_the_revocation_in_latest() {
    let running = Running::start(true, 50);
    let before = running.latest();
    running.control.fail_readback.store(true, Ordering::Release);
    assert_eq!(running.ask("volume_to", json!({"volume":60}))["ok"], false);
    running
        .control
        .fail_readback
        .store(false, Ordering::Release);
    running.control.fail_read.store(false, Ordering::Release);
    assert_eq!(running.ask("volume_to", json!({"volume":30}))["ok"], true);
    // A consumer that missed the intermediate unknown snapshot still sees a
    // different revocation counter and cannot resume the old recording.
    let latest = running.latest();
    assert_eq!((latest.volume_raw, latest.muted), (Some(30), false));
    assert_eq!(latest.mute_generation, before.mute_generation + 1);
    assert_eq!(latest.session_id, before.session_id);
}

#[test]
fn heartbeat_is_bounded_and_missing_readback_is_unknown() {
    let running = Running::start(true, 50);
    running.clock.store(999_999, Ordering::Release);
    running.ask("not_a_tool", json!({}));
    assert_eq!(running.control.reads.load(Ordering::Acquire), 1);
    running.control.fail_read.store(true, Ordering::Release);
    running.clock.store(1_000_000, Ordering::Release);
    until("one heartbeat read", || {
        running.latest().volume_raw.is_none()
    });
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    for _ in 0..3 {
        running.ask("not_a_tool", json!({}));
    }
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    running.control.fail_read.store(false, Ordering::Release);
    running.clock.store(2_000_000, Ordering::Release);
    until("recovered observation", || {
        running.latest().volume_raw == Some(50)
    });
    assert_eq!(running.control.reads.load(Ordering::Acquire), 3);
}

#[test]
fn heartbeat_publication_failure_keeps_mute_and_ordinary_calls_serving() {
    let mut running = Running::start(true, 50);
    let (entered, release) = running.control.block(Edge::Read);
    running.clock.store(1_000_000, Ordering::Release);
    let previous = entered
        .recv_timeout(Duration::from_secs(2))
        .expect("heartbeat entered the mixer read")
        .unwrap();
    assert_eq!(previous.volume_raw, Some(50));
    // Fail publication without removing the retained positive snapshot. This
    // exposes the old snapshot's exact freshness bound after failed revocation.
    let writing = running
        .bus
        .root()
        .join(SpeakerState::TOPIC)
        .join(format!(".latest.{}.new", previous.session_id));
    std::fs::create_dir(&writing).unwrap();
    let queued = running.begin("not_a_tool", json!({}));
    release.send(()).unwrap();
    assert_eq!(queued.join().unwrap()["ok"], false);
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    // The heartbeat has completed and the server crossed a call boundary;
    // mute cannot win a race against the failing heartbeat in this test.
    assert_eq!(running.ask("volume_mute", json!({}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 0);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
    assert_eq!(running.ask("volume_unmute", json!({}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 50);

    std::fs::remove_dir(&writing).unwrap();
    assert_eq!(running.ask("volume_to", json!({"volume":30}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 30);
    let reads = running.control.reads.load(Ordering::Acquire);
    running.clock.store(30_000_000, Ordering::Release);
    running.ask("not_a_tool", json!({}));
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
    let retained = running.bus.latest(SpeakerState::TOPIC).unwrap().unwrap();
    assert_eq!(retained.parse::<SpeakerState>().unwrap(), previous);
    // Failed I/O cannot promise immediate remote revocation. Later commands
    // have not renewed the original stamp; Voice's virtual-time ticket tests
    // pin expiry without requiring this real-service test to finish before it.
    assert!(running.finish().is_ok());
}

#[test]
fn startup_publication_failure_keeps_serving_without_optional_mixer_work() {
    let (mut running, _) = Running::prepared_outputs(true, false, false, 50, false, true);
    assert_eq!(running.control.reads.load(Ordering::Acquire), 0);
    let latest = running.bus.root().join(SpeakerState::TOPIC).join("latest");
    std::fs::remove_dir(&latest).unwrap();
    assert_eq!(running.ask("volume_mute", json!({}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 0);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
    assert_eq!(running.ask("volume_to", json!({"volume":30}))["ok"], true);
    let reads = running.control.reads.load(Ordering::Acquire);
    running.clock.store(30_000_000, Ordering::Release);
    running.ask("not_a_tool", json!({}));
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
    assert!(running.bus.latest(SpeakerState::TOPIC).unwrap().is_none());
    assert!(running.finish().is_ok());
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
}

#[test]
fn failed_speaker_publication_keeps_cap_confirmation_and_storage_failure_authoritative() {
    let (mut running, _) = Running::prepared_outputs(true, true, true, 80, false, true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 40);
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
    running.control.fail_read.store(true, Ordering::Release);
    assert_eq!(running.ask("volume_level", json!({}))["ok"], false);
    running.ask("not_a_tool", json!({}));
    assert!(!running.ready());
    running.control.fail_read.store(false, Ordering::Release);
    running.control.level.store(35, Ordering::Release);
    assert_eq!(running.ask("volume_level", json!({}))["ok"], true);
    running.ask("not_a_tool", json!({}));
    assert!(running.ready());
    running.clock.store(1_000, Ordering::Release);
    let tightened = running.private(json!({
        "op":"caps_put","cap":restriction("two", WALL + 1, Some(30), None)
    }));
    assert_eq!(tightened["accepted"], true);
    assert_eq!(tightened["volume"]["confirmed"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 30);
    std::fs::rename(
        running._home.path().join("caps"),
        running._home.path().join("moved"),
    )
    .unwrap();
    let reply = running.private(json!({"op":"caps_remove","source":"night","token":"two"}));
    assert_eq!(reply["code"], "storage_uncertain");
    assert!(
        running.finish().is_err(),
        "cap storage failure remains fatal"
    );
}

#[test]
fn shutdown_publication_failure_does_not_turn_graceful_stop_into_a_failure() {
    let mut running = Running::start(true, 50);
    let reads = running.control.reads.load(Ordering::Acquire);
    let writes = running.control.writes.load(Ordering::Acquire);
    let latest = running.bus.root().join(SpeakerState::TOPIC).join("latest");
    std::fs::remove_file(&latest).unwrap();
    std::fs::create_dir(&latest).unwrap();
    assert!(running.finish().is_ok());
    assert_eq!(running.control.reads.load(Ordering::Acquire), reads);
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
}

#[test]
fn disabled_wrapper_keeps_original_mixer_counts_and_creates_no_speaker_topic() {
    let running = Running::start(false, 50);
    running.clock.store(30_000_000, Ordering::Release);
    for _ in 0..3 {
        running.ask("not_a_tool", json!({}));
    }
    assert_eq!(running.control.reads.load(Ordering::Acquire), 0);
    assert!(!running.bus.root().join(SpeakerState::TOPIC).exists());
    assert_eq!(running.ask("volume_mute", json!({}))["ok"], true);
    assert_eq!(running.control.reads.load(Ordering::Acquire), 2);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 1);
    assert_eq!(running.ask("volume_to", json!({"volume":30}))["ok"], true);
    assert_eq!(running.control.reads.load(Ordering::Acquire), 3);
    assert_eq!(running.control.writes.load(Ordering::Acquire), 2);
    assert!(!running.bus.root().join(SpeakerState::TOPIC).exists());
}

#[test]
fn a_kept_limit_stands_from_the_start_and_its_release_leaves_the_persons_newer_volume() {
    let (running, _) = Running::outputs(false, true, true, 80, false);
    until("the kept limit", || running.ready());
    assert_eq!(running.control.level.load(Ordering::Acquire), 40);
    let caps = running.private(json!({"op":"caps_get"}));
    assert_eq!(caps["snapshot"]["active"][0]["token"], "one");
    let level = running.ask("volume_to", json!({"volume":25}));
    assert_eq!(level["result"]["level"]["raw"], 10);
    let writes = running.control.writes.load(Ordering::Acquire);
    let release = running.private(json!({"op":"caps_remove","source":"night","token":"one"}));
    assert_eq!(release["accepted"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 10);
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
    let again = restriction("one", WALL, Some(40), None);
    let again = running.private(json!({"op":"caps_put","cap":again}));
    assert_eq!(again["active"], false);
    assert_eq!(running.ask("volume_up", json!({}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 30);
}

#[test]
fn a_limit_the_control_did_not_take_is_kept_and_tried_again_once_a_second() {
    let (running, _) = Running::outputs(false, true, false, 80, false);
    running.control.fail_write.store(true, Ordering::Release);
    let reply = running.private(json!({
        "op":"caps_put","cap":restriction("one", WALL, Some(40), None)
    }));
    assert_eq!(reply["accepted"], true);
    assert_eq!(reply["volume"]["confirmed"], false);
    until("said not to stand", || !running.ready());
    let writes = running.control.writes.load(Ordering::Acquire);
    for _ in 0..4 {
        running.private(json!({"op":"caps_get"}));
    }
    assert_eq!(running.control.writes.load(Ordering::Acquire), writes);
    running.control.fail_write.store(false, Ordering::Release);
    running.clock.store(1_000_000, Ordering::Release);
    until("tried again", || running.ready());
    assert_eq!(running.control.level.load(Ordering::Acquire), 40);
}

#[test]
fn with_no_limits_store_the_volume_is_served_and_no_limit_is_taken() {
    let (running, _) = Running::outputs(false, false, false, 80, false);
    for ask in [
        json!({"op":"caps_put","cap":restriction("one", WALL, Some(40), None)}),
        json!({"op":"caps_get"}),
    ] {
        assert_eq!(running.private(ask)["code"], "unavailable");
    }
    assert!(!running._home.path().join("caps").exists());
    assert_eq!(running.ask("volume_up", json!({}))["ok"], true);
    assert_eq!(running.control.level.load(Ordering::Acquire), 100);
}

/// Only the action layer may ask a change; another caller reads.
#[test]
fn a_change_that_did_not_come_through_the_action_layer_is_refused() {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(home.path()).unwrap();
    let app = "pai-cloud.service";
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(app.into()),
    };
    let callers = &[Writer::new(app, "root")];
    let mut server =
        Server::bind_private_for_test(&bus, VOLUME_CALL, TYPE, "volume", callers, caller).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let serving = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let speaker = Speaker {
                sound: Some(Volume::new(Plain(50), 100)),
                owed: None,
                caps: None,
                state: None,
                said: None,
                health: None,
            };
            serve(&mut server, speaker, &stop, &Instant::now)
        })
    };
    assert_eq!(ask(&bus, "volume_up", json!({}))["code"], "not_allowed");
    let level = ask(&bus, "volume_level", json!({}));
    assert_eq!(level["result"]["level"]["raw"], 50);
    stop.store(true, Ordering::Release);
    serving.join().unwrap().unwrap();
}

/// The developer kit's bridge reads the level here and asks nothing else: the limits, which a
/// skill sets, are not its to read or set, and its changes go by `act/ask`.
#[test]
fn the_kits_bridge_reads_the_level_and_nothing_else() {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(home.path()).unwrap();
    let bridge = "pai-bridge.service";
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(bridge.into()),
    };
    let callers = &[Writer::new(bridge, "root")];
    let mut server =
        Server::bind_private_for_test(&bus, VOLUME_CALL, TYPE, "volume", callers, caller).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let serving = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let speaker = Speaker {
                sound: Some(Volume::new(Plain(50), 100)),
                owed: None,
                caps: None,
                state: None,
                said: None,
                health: None,
            };
            serve(&mut server, speaker, &stop, &Instant::now)
        })
    };
    assert_eq!(
        ask(&bus, "volume_level", json!({}))["result"]["level"]["raw"],
        50
    );
    assert_eq!(ask(&bus, "volume_up", json!({}))["code"], "not_allowed");
    for op in ["caps_get", "caps_put"] {
        assert_eq!(exchange(&bus, json!({"op": op}))["code"], "not_allowed");
    }
    stop.store(true, Ordering::Release);
    serving.join().unwrap().unwrap();
}

struct Plain(u8);
impl Mixer for Plain {
    fn get(&mut self) -> io::Result<u8> {
        Ok(self.0)
    }
    fn set(&mut self, level: u8) -> io::Result<()> {
        self.0 = level;
        Ok(())
    }
}

/// The limits' store is from a later build: the volume is served, the limits are off and refused
/// as `held_back`, and the part's health warns why.
#[test]
fn limits_held_back_leave_the_volume_served_with_a_warning() {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let config = Config {
        directory: home.path().join("caps"),
        bus_root: home.path().join("bus"),
    };
    drop(caps::Controller::open(&config.directory, Some(WALL)).unwrap());
    pai_schedule::store::Store::open(&config.directory)
        .unwrap()
        .commit(b"{\"schema\":2}")
        .unwrap();
    let bus = Bus::new(&config.bus_root).unwrap();
    let limits = CapsService::with_clock(&config, "held-fixture", || Moment {
        at_us: 1_000_000,
        unix_ms: Some(WALL),
    })
    .unwrap();
    let why = limits.held_back().unwrap().to_owned();
    let mut heard = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut serving = server(&bus);
    let stop = Arc::new(AtomicBool::new(false));
    let speaker = Speaker {
        sound: Some(Volume::new(Plain(50), 100)),
        owed: None,
        caps: Some(limits),
        state: None,
        said: None,
        health: Some(health(&bus)),
    };
    let served = {
        let stop = stop.clone();
        std::thread::spawn(move || serve(&mut serving, speaker, &stop, &Instant::now))
    };
    let said = heard.recv(Duration::from_secs(5)).unwrap().unwrap();
    let said: Diagnostic = said.parse().unwrap();
    assert_eq!((said.level, said.message), (pai_msgs::Level::Warn, why));
    assert_eq!(ask(&bus, "volume_up", json!({}))["ok"], true);
    assert_eq!(
        exchange(&bus, json!({"op":"caps_get"}))["code"],
        "held_back"
    );
    stop.store(true, Ordering::Release);
    served.join().unwrap().unwrap();
}

/// What a person left is set back once the control is there, and a word of theirs meanwhile is
/// what stands.
#[test]
fn what_the_person_left_is_set_back_when_the_control_comes_unless_they_said_otherwise() {
    use pai_volume::kept_volume::Kept;
    for (owed, said, after) in [
        (Kept::Level(35), None, 35),
        (Kept::Muted(35), None, 0),
        (Kept::Muted(35), Some(60), 60),
    ] {
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(home.path()).unwrap();
        let mut serving = server(&bus);
        let control = Arc::new(Control {
            level: AtomicU8::new(70),
            reads: AtomicUsize::new(0),
            writes: AtomicUsize::new(0),
            fail_read: AtomicBool::new(true),
            fail_write: AtomicBool::new(true),
            fail_readback: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            barrier: Mutex::new(None),
            bus_root: home.path().into(),
        });
        let speaker = Speaker {
            sound: Some(Volume::new(Fake(control.clone()), 100)),
            owed: Some(owed),
            caps: None,
            state: None,
            said: None,
            health: None,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let clock = Arc::new(AtomicU64::new(0));
        let served = {
            let (stop, clock) = (stop.clone(), clock.clone());
            std::thread::spawn(move || {
                let base = Instant::now();
                let now = || base + Duration::from_micros(clock.load(Ordering::Acquire));
                serve(&mut serving, speaker, &stop, &now)
            })
        };
        assert_eq!(ask(&bus, "volume_level", json!({}))["ok"], false);
        control.fail_read.store(false, Ordering::Release);
        control.fail_write.store(false, Ordering::Release);
        if let Some(level) = said {
            assert_eq!(ask(&bus, "volume_to", json!({"volume":level}))["ok"], true);
        }
        // Long past the start's own tries.
        clock.store(60_000_000, Ordering::Release);
        until("set back", || {
            control.level.load(Ordering::Acquire) == after
        });
        ask(&bus, "volume_level", json!({}));
        assert_eq!(control.level.load(Ordering::Acquire), after);
        assert_eq!(ask(&bus, "volume_unmute", json!({}))["ok"], true);
        let back = said.unwrap_or(35);
        assert_eq!(control.level.load(Ordering::Acquire), back);
        stop.store(true, Ordering::Release);
        served.join().unwrap().unwrap();
    }
}

/// The volume asked as one of the lamp's settings (contract 0.167): told as it is now, and whether
/// it was so already or what it was. A setting that isn't the volume, and a value it doesn't take, change nothing.
#[test]
fn the_volume_as_a_setting_is_told_as_it_is_now() {
    let running = Running::start(true, 40);
    let set =
        |name: &str, value: &str| running.ask("set_setting", json!({"name": name, "value": value}));
    let now = |value: u8, was: u8| json!({"name": "volume", "value": value, "was": was});
    assert_eq!(set("volume", "40")["result"]["value"], 40);
    let again = set("volume", "40");
    assert_eq!(again["result"]["already"], true, "{again}");
    assert_eq!(set("volume", "mute")["result"], now(0, 40));
    assert_eq!(set("volume", "unmute")["result"], now(40, 0));
    assert_eq!(set("volume", "71")["result"], now(71, 40));
    assert_eq!(set("volume", "40")["result"], now(40, 71));
    for (name, value) in [("volume", "101"), ("usage_reports", "off")] {
        assert_eq!(set(name, value)["ok"], false, "{name} {value}");
    }
    assert_eq!(set("volume", "40")["result"]["already"], true);
}

#[test]
fn bedside_speaker() {
    let put: Value =
        serde_json::from_slice(&std::fs::read(std::env::var_os("NIGHT_REQUEST").unwrap()).unwrap())
            .unwrap();
    let start = (put["cap"]["issued_unix_ms"].as_u64().unwrap() - WALL) * 1000;
    let end = (put["cap"]["valid_until_unix_ms"].as_u64().unwrap() - WALL) * 1000;
    for (initial, ask) in [(80, false), (80, true), (25, false), (0, false)] {
        let (running, _) = Running::outputs(true, true, false, initial, false);
        let raw = || running.control.level.load(Ordering::Acquire);
        running.clock.store(start, Ordering::Release);
        let reply = running.private(put.clone());
        assert_eq!(reply["volume"]["confirmed"], true, "{reply}");
        let capped = raw();
        assert_eq!(capped, initial.min(35));
        running
            .clock
            .store(start + 24 * 60_000_000, Ordering::Release);
        let active = || {
            running.private(json!({"op":"caps_get"}))["snapshot"]["active"]
                .as_array()
                .unwrap()
                .len()
        };
        // Finish the turn on the serving thread before advancing both clocks by hours.
        assert_eq!(active(), 1);
        assert_eq!(active(), 1);
        println!(
            "initial {initial}, 21:00 {capped}, still {} before asking",
            raw()
        );
        assert_eq!(raw(), capped);
        if ask {
            let reply = running.ask("set_setting", json!({"name":"volume","value":"quieter"}));
            assert_eq!(reply["ok"], true, "{reply}");
            assert_eq!(raw(), 15);
            println!("quieter reply {reply}");
        }
        let after = raw();
        running.clock.store(end, Ordering::Release);
        until("morning", || active() == 0);
        assert_eq!(raw(), if ask { 15 } else { initial });
        println!(
            "initial {initial}, 21:00 {capped}, quieter {ask}, 21:24 {after}, 06:00 {}",
            raw()
        );
    }
}
