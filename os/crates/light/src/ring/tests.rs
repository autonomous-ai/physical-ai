use super::*;
use pai_bus::caller::Caller;
use pai_bus::{Publisher, Writer};
use pai_msgs::{Claim, LightRequest, LightShow, LightSign, Priority, TurnState, VoiceLevel};
use pai_ring::{ChannelCeiling, EncodedFrame, FrameSink, GuardedRing, PrivacyLook};
use pai_ring_loop::ring_light::RingLight;
use pai_ring_loop::ring_worker::{Senses, run_with_sink_senses};
use std::sync::Mutex;
use std::time::Instant;

/// A ring that keeps the brightest channel of each frame, and when it came.
#[derive(Clone, Default)]
struct Film(Arc<Mutex<Vec<(Instant, u8)>>>);

impl FrameSink for Film {
    fn write_frame(&mut self, frame: &EncodedFrame) -> io::Result<()> {
        self.0.lock().unwrap().push((Instant::now(), frame.peak()));
        Ok(())
    }
}

/// What the lamp is told, by a test that has the gate's and the speaker's place.
fn told(bus: &Bus) -> Told {
    const TEST: &[Writer] = &[Writer::new("a-test.service", "root")];
    let mut told = Told::on(bus).unwrap();
    let from_the_test = |topic, kind| {
        let test = |_: Option<&Caller>| {
            Some(Caller {
                unit: Some("a-test.service".into()),
                uid: 0,
                pid: std::process::id(),
            })
        };
        bus.subscribe_from_naming(topic, "ring_test", kind, TEST, Box::new(test))
            .unwrap()
    };
    told.played = from_the_test(SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE);
    told.senses = from_the_test(GateSenses::TOPIC, GateSenses::TYPE);
    told
}

/// A lamp whose voice and gate the test is, and whose ring is a [`Film`].
struct Lamp {
    voice: Publisher,
    played: Publisher,
    gate: Publisher,
    film: Film,
    stop: Arc<AtomicBool>,
    ring: Option<std::thread::JoinHandle<io::Result<()>>>,
    root: tempfile::TempDir,
}

impl Lamp {
    fn on() -> Self {
        Self::with(|_| Senses::default())
    }

    /// With what else the loop reads from this bus.
    fn with(senses: impl Fn(&std::path::Path) -> Senses) -> Self {
        let root = tempfile::tempdir().unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let named = |topic: &str| {
            bus.publisher_declared(topic, &declared(topic), "test")
                .unwrap()
        };
        let mut lamp = Self {
            voice: named(VoiceState::TOPIC),
            played: named(SpeakerPlayed::TOPIC),
            gate: named(GateSenses::TOPIC),
            film: Film::default(),
            stop: Arc::default(),
            ring: None,
            root,
        };
        let mut told = told(&bus);
        lamp.may_hear(true, None);
        let begun = Instant::now();
        while told.hears(monotonic_us()) != Hears::Yes {
            assert!(begun.elapsed().as_secs() < 5, "the gate was not heard");
            told.look();
        }
        let (film, stop) = (lamp.film.clone(), Arc::clone(&lamp.stop));
        let senses = senses(lamp.root.path());
        lamp.ring = Some(std::thread::spawn(move || {
            let boot = BootId::new([7; 16]).unwrap();
            let link = Awake::new(&mut told, boot, 30, stop);
            run_with_sink_senses(link, boot, film, Some(30), senses)
        }));
        lamp
    }

    fn may_hear(&mut self, open: bool, why: Option<&str>) {
        let why = why.map(str::to_owned);
        let said = GateSenses {
            open,
            why,
            name: false,
        };
        self.gate.publish_json(monotonic_us(), &said).unwrap();
    }

    fn speaks(&mut self, state: Voice) {
        let said = VoiceState::of(state);
        self.voice.publish_json(monotonic_us(), &said).unwrap();
    }

    /// 20 ms of its voice sounded, this loud. The gate and the voice go on saying theirs.
    fn sounds(&mut self, from: u64, level: f32) {
        if from.is_multiple_of(25) {
            self.may_hear(true, None);
            self.speaks(Voice::Speaking);
        }
        let end_us = monotonic_us();
        let played = SpeakerPlayed {
            of: Some("say-1".into()),
            from: from * 480,
            to: (from + 1) * 480,
            start_us: end_us - 20_000,
            end_us,
            level,
            coming: Vec::new(),
            ended: None,
        };
        self.played.publish_json(end_us, &played).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }

    /// The brightest and the dimmest frame since `since`.
    fn drawn(&self, since: Instant) -> (u8, u8) {
        let film = self.film.0.lock().unwrap();
        let peaks = || {
            film.iter()
                .filter(|(at, _)| *at >= since)
                .map(|(_, peak)| *peak)
        };
        (peaks().max().unwrap_or(0), peaks().min().unwrap_or(0))
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn declared(topic: &str) -> pai_bus::Declaration {
    match topic {
        VoiceState::TOPIC => VoiceState::declaration(),
        SpeakerPlayed::TOPIC => SpeakerPlayed::declaration(),
        _ => GateSenses::declaration(),
    }
}

/// Somebody talks over an answer: `voice/state` still says that it speaks, but nothing of it sounds, and the ring shows
/// no speaking face until it goes on.
#[test]
fn an_answer_that_stands_still_has_no_speaking_face() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "test")
        .unwrap();
    let mut answers = bus
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "test")
        .unwrap();
    for (silent, shows) in [
        (false, Some(RingPhase::Speaking)),
        (true, None),
        (false, Some(RingPhase::Speaking)),
    ] {
        let now = VoiceNow {
            answers: Some("l-1".into()),
            at_us: 1,
            owed: false,
            silent,
            heard: None,
        };
        let begun = Instant::now();
        loop {
            let at = monotonic_us();
            voice
                .publish_json(at, &VoiceState::of(Voice::Speaking))
                .unwrap();
            answers.publish_json(at, &now).unwrap();
            told.look();
            if told.face(monotonic_us()) == shows {
                break;
            }
            assert!(begun.elapsed().as_secs() < 5, "silent: {silent}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Somebody speaks over an answer, and its voice stands still for them: within half a second the ring is drawn in its
/// light again, where the sign that they were heard shows. As it goes on, its speaking face is back.
#[test]
fn a_voice_that_stands_still_gives_the_ring_back_within_half_a_second() {
    use pai_msgs::Light;
    use pai_ring_loop::ring_light::RingLight;
    let mut lamp = Lamp::with(|root| Senses {
        light: Some(RingLight::on(root).unwrap()),
        ..Senses::default()
    });
    let bus = Bus::new(lamp.root.path()).unwrap();
    let mut drawn = bus
        .subscribe_typed("light/drawn", "test", Light::TYPE)
        .unwrap();
    let mut answers = bus
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "test")
        .unwrap();
    let mut n = 0;
    let mut frames = |lamp: &mut Lamp, many: u64| {
        for _ in 0..many {
            lamp.sounds(n, 0.8);
            n += 1;
        }
    };
    for round in 0..2 {
        for silent in [false, true] {
            let said = VoiceNow {
                answers: Some("l-1".into()),
                at_us: 1,
                owed: false,
                silent,
                heard: None,
            };
            let begun = Instant::now();
            answers.publish_json(monotonic_us(), &said).unwrap();
            if silent {
                while drawn.recv(Duration::ZERO).unwrap().is_none() {
                    frames(&mut lamp, 1);
                    assert!(begun.elapsed().as_secs() < 5, "never, round {round}");
                }
                let took = begun.elapsed();
                println!("its light again after {took:?}");
                assert!(took < Duration::from_millis(500), "{took:?}");
            } else {
                frames(&mut lamp, 25);
                while drawn.recv(Duration::ZERO).unwrap().is_some() {}
                frames(&mut lamp, 70);
                let covered = drawn.recv(Duration::ZERO).unwrap().is_none();
                assert!(covered, "the speaking face has the ring");
            }
        }
    }
}

/// In the middle of an answer its next words aren't there yet: it keeps its speaking face, or the ring would fall to a
/// dim light of their own and be back with the next sentence. Standing still for somebody, or thinking, it has none.
#[test]
fn a_gap_in_its_answer_does_not_take_its_face_away() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "test")
        .unwrap();
    for (state, holds, shows) in [
        (Voice::Speaking, false, Some(RingPhase::Speaking)),
        (Voice::Listening, true, None),
        (Voice::Thinking, true, Some(RingPhase::Speaking)),
        (Voice::Thinking, false, None),
    ] {
        let said = VoiceState {
            holds,
            ..VoiceState::of(state)
        };
        voice.publish_json(monotonic_us(), &said).unwrap();
        let begun = Instant::now();
        while told.face(monotonic_us()) != shows {
            assert!(begun.elapsed().as_secs() < 2, "{said:?}");
            std::thread::sleep(Duration::from_millis(2));
            told.look();
        }
    }
}

/// At rest it shows its light; while it speaks, the speaking face, which follows how loud its voice is; then its light
/// again. All in one run of the loop.
#[test]
fn it_rests_in_its_light_and_its_face_follows_its_voice() {
    let mut lamp = Lamp::on();
    std::thread::sleep(Duration::from_millis(600));
    let resting = Instant::now();
    std::thread::sleep(Duration::from_millis(200));
    assert!(lamp.drawn(resting).1 > 0, "it is lit at rest");

    lamp.speaks(Voice::Speaking);
    let mut said = 0..;
    let mut say = |lamp: &mut Lamp, level| {
        for n in said.by_ref().take(40) {
            lamp.sounds(n, level);
        }
        let last = Instant::now();
        for n in said.by_ref().take(10) {
            lamp.sounds(n, level);
        }
        lamp.drawn(last)
    };
    let quiet = say(&mut lamp, 0.02);
    let loud = say(&mut lamp, 0.9);
    assert!(loud.1 > quiet.0, "loud {loud:?}, quiet {quiet:?}");

    lamp.speaks(Voice::Resting);
    lamp.may_hear(true, None);
    std::thread::sleep(Duration::from_millis(600));
    let after = Instant::now();
    std::thread::sleep(Duration::from_millis(200));
    assert!(lamp.drawn(after).1 > 0, "it is lit again");
    assert!(!lamp.ring.as_ref().unwrap().is_finished());
}

/// The gate shuts the senses, and the light that says it hears is black within a moment, in the middle of a word too.
#[test]
fn a_shut_gate_ends_its_light_at_once() {
    let mut lamp = Lamp::on();
    lamp.speaks(Voice::Speaking);
    (0..25).for_each(|n| lamp.sounds(n, 0.9));
    let spoke = Instant::now();
    lamp.sounds(25, 0.9);
    assert!(lamp.drawn(spoke).1 > 0, "its face shows as it speaks");
    let shut = Instant::now();
    lamp.may_hear(false, Some("slide"));
    lamp.ring.take().unwrap().join().unwrap().unwrap();
    let film = lamp.film.0.lock().unwrap();
    let (at, peak) = *film.last().unwrap();
    assert_eq!(peak, 0, "black");
    let took = at.saturating_duration_since(shut);
    assert!(took < Duration::from_millis(250), "{took:?}");
}

/// The slide is closed: the ring is red, and goes on breathing. In the look "off" it is dark, as was asked for.
#[test]
fn a_closed_slide_is_red_on_the_ring() {
    for (look, lit) in [
        (PrivacyLook::Red, true),
        (PrivacyLook::Dim, true),
        (PrivacyLook::Off, false),
    ] {
        let film = Film::default();
        let boot = BootId::new([7; 16]).unwrap();
        let mut ring = GuardedRing::new(film.clone(), boot).unwrap();
        let mut shut = Shut::new(boot);
        for _ in 0..20 {
            shut.show(&mut ring, look).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let film = film.0.lock().unwrap();
        assert_eq!(film.iter().any(|(_, peak)| *peak > 0), lit, "{film:?}");
    }
}

/// Why the senses are shut chooses the face; with no word of the gate it never looks as if it heard.
#[test]
fn the_gates_word_says_which_face_shows() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    assert_eq!(
        told.hears(monotonic_us()),
        Hears::No,
        "the gate said nothing"
    );
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    for (open, why, shows) in [
        (true, None, Hears::Yes),
        (true, Some("no_slide"), Hears::Yes),
        (false, Some("slide"), Hears::Slide),
        (false, Some("put_to_sleep"), Hears::Asleep),
        (false, Some("muted"), Hears::No),
        (false, Some("controls_gone"), Hears::No),
    ] {
        let why = why.map(str::to_owned);
        gate.publish_json(
            monotonic_us(),
            &GateSenses {
                open,
                why: why.clone(),
                name: false,
            },
        )
        .unwrap();
        let begun = Instant::now();
        while told.hears(monotonic_us()) != shows && begun.elapsed().as_secs() < 5 {
            told.look();
        }
        assert_eq!(told.hears(monotonic_us()), shows, "{why:?}");
    }
    let later = monotonic_us() + GateSenses::LASTS.as_micros() as u64 + 1;
    assert_eq!(told.hears(later), Hears::No, "the gate fell silent");
}

/// A night: they send the lamp to sleep with a bright light on, under the night's limit. Later they turn the light off in
/// the app, then want a little of it again, and in the morning the lamp may hear.
#[test]
fn a_sleeping_lamp_keeps_to_the_night_and_to_what_they_do_with_the_light() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    let mut app = bus
        .publisher_declared(
            pai_msgs::Light::TOPICS[1],
            &pai_msgs::Light::declaration(),
            ring_light::SOURCE,
        )
        .unwrap();
    let mut sets = |on, level| {
        let light = pai_msgs::Light {
            on,
            ..pai_msgs::Light::new(true, "white", level).unwrap()
        };
        app.publish_json(monotonic_us(), &light).unwrap();
        Instant::now()
    };
    let mut says = |open: bool| {
        let why = (!open).then(|| "put_to_sleep".to_owned());
        let senses = GateSenses {
            open,
            why,
            name: false,
        };
        gate.publish_json(monotonic_us(), &senses).unwrap();
    };
    says(false);
    let begun = sets(true, 5);
    let (film, stop) = (Film::default(), Arc::new(AtomicBool::new(false)));
    let mut signs = bus
        .subscribe_typed(
            pai_msgs::LightSign::TOPIC,
            "test",
            pai_msgs::LightSign::TYPE,
        )
        .unwrap();
    let mut told = told(&bus);
    let night = {
        let (bus, film, stop) = (bus.clone(), film.clone(), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                told.look();
                if told.hears(monotonic_us()) != Hears::Asleep {
                    std::thread::sleep(LOOK);
                    continue;
                }
                dim(&bus, &mut told, Hears::Asleep, &stop, None, |(off, lit)| {
                    let film = film.clone();
                    let ring = move || pai_ring::asleep::AsleepRing::new(film);
                    let lit = lit.filter(|_| !off)?;
                    let ceiling = ChannelCeiling::new(30).unwrap();
                    Some(ring_asleep::Asleep::light_within(
                        ring,
                        ceiling,
                        Box::new(|_| 24),
                        lit,
                        Way::default(),
                    ))
                });
            }
        })
    };
    // The gate says its own again each second.
    let mut sleeps = |ms: u64| {
        for _ in 0..ms / 100 {
            says(false);
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let peaks = |from: Instant| -> Vec<u8> {
        let film = film.0.lock().unwrap();
        film.iter()
            .filter(|(at, _)| *at >= from)
            .map(|(_, peak)| *peak)
            .collect()
    };
    sleeps(4_500);
    let bright = peaks(begun);
    let most = bright.iter().max().unwrap();
    assert!((20..=24).contains(most), "{bright:?}");
    // Turned down in the app it goes down, and is never dark on the way.
    let lower = sets(true, 3);
    sleeps(1_000);
    let lower = peaks(lower);
    assert!(lower.iter().all(|peak| *peak > 0), "{lower:?}");
    assert!(lower.last().unwrap() < most, "{lower:?}");
    let off = sets(false, 5);
    sleeps(1_000);
    let dark = peaks(off + Duration::from_millis(300));
    assert!(dark.iter().all(|peak| *peak == 0), "{dark:?}");
    assert_eq!(film.0.lock().unwrap().last().unwrap().1, 0, "it ends dark");
    let little = sets(true, 1);
    sleeps(1_000);
    let little = peaks(little);
    assert!(little.iter().any(|peak| *peak > 0), "{little:?}");
    // Through each change of its face it is one sleep, with one beginning.
    let mut asleep = std::collections::BTreeSet::new();
    while let Some(message) = signs.recv(Duration::ZERO).unwrap() {
        let sign: pai_msgs::LightSign = message.parse().unwrap();
        assert_eq!(sign.what, Some(SignWhat::Asleep));
        asleep.insert((sign.since_us, sign.looks.unwrap().moves == SignMoves::Dark));
    }
    let begun: std::collections::BTreeSet<_> = asleep.iter().map(|(since, _)| since).collect();
    assert_eq!(
        (begun.len(), asleep.len()),
        (1, 2),
        "lit and dark: {asleep:?}"
    );
    assert!(little.iter().all(|peak| *peak < 12), "{little:?}");
    says(true);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        film.0.lock().unwrap().last().unwrap().1,
        0,
        "let go in the morning"
    );
    stop.store(true, Ordering::Relaxed);
    night.join().unwrap();
}

/// What `pai-world` says of a body that stands so.
fn world_with(stand: &str) -> WorldView {
    let said = serde_json::json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
        "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
        "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
        "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1,
        "self": {"ready": true, "posture": {"stand": stand, "share": 50}},
    });
    serde_json::from_value(said).unwrap()
}

/// The gate says that it sleeps and the world that it folds: its light goes down from that word on. Something like its name
/// opens its ears for a moment and nothing of it shows. Woken it goes up again, and a new light of theirs ends the way.
#[test]
fn a_light_goes_along_with_the_body_by_the_gates_and_the_worlds_word() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let mut ring = bus
        .publisher_declared(Light::TOPICS[1], &Light::declaration(), ring_light::SOURCE)
        .unwrap();
    let mut gate_says = |open, why: Option<&str>| {
        let why = why.map(str::to_owned);
        let senses = GateSenses {
            open,
            why,
            name: false,
        };
        gate.publish_json(monotonic_us(), &senses).unwrap();
    };
    let mut body = |stand| {
        world
            .publish_json(monotonic_us(), &world_with(stand))
            .unwrap();
    };
    let mut sets = |level| {
        let light = Light::new(true, "warm", level).unwrap();
        ring.publish_json(monotonic_us(), &light).unwrap();
    };
    let later = |s: u64| monotonic_us() + s * 1_000_000;
    sets(3);
    body("standing");
    gate_says(false, Some(GateSenses::PUT_TO_SLEEP));
    told.look();
    assert_eq!(told.way.open(later(9)), 1.0, "it stands still");
    body("folding");
    told.look();
    assert!(told.way.open(later(1)) < 1.0);
    assert_eq!(told.way.open(later(9)), 0.0);
    body("folded");
    gate_says(true, Some(GateSenses::LIKE_ITS_NAME));
    told.look();
    assert_eq!(told.way.open(later(9)), 0.0, "it sleeps on");
    gate_says(false, Some(GateSenses::PUT_TO_SLEEP));
    told.look();
    assert_eq!(told.way.open(later(9)), 0.0);
    // Muted meanwhile, then asleep again where it lies folded: down at once, with no way to wait out here.
    gate_says(false, Some("muted"));
    told.look();
    assert_eq!(told.way.open(monotonic_us()), 1.0);
    gate_says(false, Some(GateSenses::PUT_TO_SLEEP));
    told.look();
    assert_eq!(told.way.open(monotonic_us()), 0.0);
    gate_says(true, None);
    told.look();
    assert!(told.way.open(monotonic_us()) < 0.5, "from where it is");
    assert_eq!(told.way.open(later(9)), 1.0);
    sets(3);
    told.look();
    assert!(told.way.open(monotonic_us()) < 0.5, "the same light again");
    sets(4);
    told.look();
    assert_eq!(told.way.open(monotonic_us()), 1.0, "theirs at once");
}

/// The lamp wakes: the first frames have its light a level down, never dark, and it is up as the body stands.
#[test]
fn a_waking_lamp_has_its_light_at_once_and_all_of_it_as_it_stands() {
    use pai_msgs::Stand;
    use pai_ring_loop::ring_light::RingLight;
    let way = Way::default();
    way.stands(Stand::Folded, 1);
    way.sleeps(Some(true), 1);
    let theirs = Light::new(true, "white", 5).unwrap();
    let mut lamp = Lamp::with(|root| {
        let bus = Bus::new(root).unwrap();
        bus.publisher_declared(Light::TOPICS[0], &Light::declaration(), "cloud")
            .unwrap()
            .publish_json(monotonic_us(), &theirs)
            .unwrap();
        Senses {
            light: Some(RingLight::on(root).unwrap()),
            way: Some(way.clone()),
            ..Senses::default()
        }
    });
    let mut waits = |ms: u64| {
        for _ in 0..ms / 100 {
            lamp.may_hear(true, None);
            std::thread::sleep(Duration::from_millis(100));
        }
        lamp.drawn(Instant::now() - Duration::from_millis(80))
    };
    let (down, dark) = waits(1_000);
    assert!(dark > 0);
    way.sleeps(Some(false), monotonic_us());
    way.stands(Stand::Rising, monotonic_us());
    let up = waits(6_500).0;
    // The level under theirs is three quarters of it.
    let share = f32::from(down) / f32::from(up);
    assert!((0.65..0.9).contains(&share), "{down} then {up}");
}

/// After a start the waking face keeps the ring until the lamp hears, understands and speaks. What somebody did to shut its
/// senses shows at once.
#[test]
fn its_light_waits_for_a_lamp_that_is_ready() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    assert!(told.wakes(monotonic_us()), "nothing is said yet");
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    for (open, why, ready, wakes) in [
        (false, Some("unknown"), None, true),
        (true, None, None, true),
        (true, None, Some(false), true),
        (false, Some("slide"), Some(false), false),
        (false, Some("put_to_sleep"), Some(false), false),
        (false, Some("muted"), Some(false), false),
        (true, None, Some(false), true),
        (true, None, Some(true), false),
    ] {
        let senses = GateSenses {
            open,
            why: why.map(str::to_owned),
            name: false,
        };
        gate.publish_json(monotonic_us(), &senses).unwrap();
        // As `pai-world` says it.
        let said = serde_json::json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1,
            "self": ready.map_or(serde_json::json!({}), |ready| serde_json::json!({ "ready": ready })),
        });
        let said: WorldView = serde_json::from_value(said).unwrap();
        world.publish_json(monotonic_us(), &said).unwrap();
        // Both are taken before it is asked: the last word of each is there to read.
        told.look();
        assert_eq!(
            told.may_hear.as_ref().map(|(senses, _)| senses),
            Some(&senses)
        );
        assert_eq!(told.ready, ready == Some(true));
        assert_eq!(
            told.wakes(monotonic_us()),
            wakes,
            "{open} {why:?} {ready:?}"
        );
    }
}

/// The name's ear doesn't come up, so the lamp is never ready. The light it kept from before the start waits. One that
/// somebody asks for now takes the ring, also for a program that begins after they asked.
#[test]
fn a_light_somebody_asks_for_waits_for_no_part_of_the_lamp() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    let open = GateSenses {
        open: true,
        why: None,
        name: false,
    };
    gate.publish_json(monotonic_us(), &open).unwrap();
    let light = |topic, source: &str, colour: &str| {
        let light = Light::new(true, colour, 3).unwrap();
        bus.publisher_declared(topic, &Light::declaration(), source)
            .unwrap()
            .publish_json(monotonic_us(), &light)
            .unwrap();
    };
    light(Light::TOPICS[1], ring_light::SOURCE, "warm");
    told.look();
    assert!(told.theirs.is_some(), "the kept one is known");
    assert!(told.wakes(monotonic_us()), "and waits");
    light(Light::TOPICS[0], "cloud", "blue");
    told.look();
    assert_eq!(told.hears(monotonic_us()), Hears::Yes);
    assert!(!told.ready && !told.wakes(monotonic_us()), "theirs shows");
    assert!(!Told::on(&bus).unwrap().wakes(monotonic_us()));
}

/// Through the loop that draws: at rest it tells no sign, called it tells that and which ask it was, and as it speaks it tells
/// its voice. Each one is told with the time of its first frame, never before the ring has taken that.
#[test]
fn what_the_ring_shows_is_told_with_its_reason() {
    use pai_msgs::{Claim, LightRequest, LightShow, LightSign, Priority};
    use pai_ring_loop::ring_light::RingLight;
    let mut lamp = Lamp::with(|root| {
        let bus = Bus::new(root).unwrap();
        // The test has pai-light's place.
        let show = bus.subscribe_typed(LightShow::TOPIC, "ring", LightShow::TYPE);
        let (mut light, begins) = RingLight::reading(root, None, show.ok()).unwrap();
        light.take_requests(root, "boot").unwrap();
        Senses {
            light: Some((light, begins)),
            signs: Some(Signs::on(root).unwrap()),
            ..Senses::default()
        }
    });
    let bus = Bus::new(lamp.root.path()).unwrap();
    let mut told = bus
        .subscribe_typed(LightSign::TOPIC, "test", LightSign::TYPE)
        .unwrap();
    let mut show = bus
        .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
        .unwrap();
    let theirs = Light::new(true, "blue", 2).unwrap();
    let mut shows = |source: Option<&str>| {
        let now = monotonic_us();
        let request = source.map(|source| LightRequest {
            claim: Claim {
                source: source.into(),
                priority: Priority::Conversation,
                clock_id: "boot".into(),
                until_us: now + 10_000_000,
            },
            light: Light::new(true, "blue", 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: Some("ask-1".into()),
            cause: Some("called".into()),
            gone: None,
        });
        let said = LightShow {
            person: Some(theirs.clone()),
            person_at_ms: Some(1),
            taken_at_us: request.as_ref().map(|_| now),
            request,
            chosen: None,
            more_at_ms: None,
            hears: None,
            under: None,
        };
        show.publish_json(now, &said).unwrap();
    };
    // The newest told since, after a while in which the lamp goes on as it is.
    let mut n = 0;
    let mut after = |lamp: &mut Lamp, speaks: bool| {
        let begun_us = monotonic_us();
        for _ in 0..30 {
            if speaks {
                lamp.sounds(n, 0.8);
                n += 1;
            } else {
                lamp.may_hear(true, None);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let mut last = None;
        while let Some(message) = told.recv(Duration::ZERO).unwrap() {
            let sign: LightSign = message.parse().unwrap();
            sign.check().unwrap();
            last = Some(sign);
        }
        let sign = last.expect("said once a second at least");
        let since = sign.since_us;
        assert!(since.is_none_or(|since| since > begun_us && since <= monotonic_us()));
        (sign.what, sign.of, sign.looks)
    };
    let looks = |moves| {
        Some(pai_msgs::SignLooks {
            colour: None,
            moves,
        })
    };
    shows(None);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(after(&mut lamp, false), (None, None, None));
    shows(Some("expression-called"));
    let called = (Some(SignWhat::Called), Some("ask-1".to_owned()));
    assert_eq!(
        after(&mut lamp, false),
        (called.0, called.1, looks(SignMoves::Brighter))
    );
    // The same light of somebody else's is no sign, whatever it was asked for.
    shows(Some("skill:tea"));
    assert_eq!(after(&mut lamp, false), (None, None, None));
    let speaks = (Some(SignWhat::Speaks), None, looks(SignMoves::WithVoice));
    assert_eq!(after(&mut lamp, true), speaks);
}

/// Why it doesn't hear is what its sign says; where the gate gives no reason it has none.
#[test]
fn a_lamp_that_does_not_hear_says_why_its_ring_is_dim() {
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut told = told(&bus);
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
        .unwrap();
    let lit = Some(Lit::of(true, "blue", 3).unwrap());
    let (asleep, muted) = (Some(SignWhat::Asleep), Some(SignWhat::Muted));
    for (why, theirs, face, what, moves) in [
        (
            "put_to_sleep",
            (false, None),
            true,
            asleep,
            Some(SignMoves::Breathes),
        ),
        (
            "put_to_sleep",
            (false, lit),
            true,
            asleep,
            Some(SignMoves::Still),
        ),
        (
            "put_to_sleep",
            (true, lit),
            false,
            asleep,
            Some(SignMoves::Dark),
        ),
        ("muted", (false, lit), false, muted, Some(SignMoves::Dark)),
        ("unknown", (false, lit), false, None, None),
    ] {
        let senses = GateSenses {
            open: false,
            why: Some(why.into()),
            name: false,
        };
        gate.publish_json(monotonic_us(), &senses).unwrap();
        told.look();
        let sign = told.dim_sign(told.hears(monotonic_us()), theirs, face);
        assert_eq!(sign.as_ref().map(|sign| sign.what), what, "{why}");
        assert_eq!(sign.map(|sign| sign.looks.moves), moves, "{why}");
    }
    let slide = |look| slide_sign(look).looks;
    assert_eq!(slide(PrivacyLook::Dim).colour.as_deref(), Some("red"));
    assert_eq!(slide(PrivacyLook::Off).moves, SignMoves::Dark);
}

/// The button as Controls has it: a finger on it for so long, or none.
fn button(at_us: u64, held_us: Option<u64>) -> pai_msgs::TouchSourceState {
    pai_msgs::TouchSourceState {
        source: pai_msgs::TouchSource::Primary,
        name: "button".into(),
        reader_session_id: Some("test".into()),
        ready: true,
        fault: None,
        observed_us: Some(at_us),
        armed: true,
        active: Some(held_us.is_some()),
        contact_id: held_us.map(|_| 1),
        began_us: held_us.map(|held| at_us - held),
        held_us,
        active_mask: Some(u16::from(held_us.is_some())),
        active_names: Vec::new(),
        position: None,
        toward_pad: None,
        distance: 0.0,
        speed: 0.0,
    }
}

/// A press on the button of 40 ms, over before the loop may have looked: the ring answers within 200 ms of the finger.
#[test]
fn a_short_press_lights_the_ring_within_200_ms() {
    use pai_msgs::{ClockStamp, TouchSource, TouchState};
    use pai_ring_loop::ring_head::RingHead;
    let mut lamp = Lamp::with(|root| Senses {
        button: Some(RingHead::on_source(root, TouchSource::Primary).unwrap()),
        ..Senses::default()
    });
    let bus = Bus::new(lamp.root.path()).unwrap();
    let mut controls = bus
        .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "controls")
        .unwrap();
    let mut sequence = 0;
    let mut says = |held_us: Option<u64>| {
        sequence += 1;
        let at_us = monotonic_us();
        let state = TouchState {
            stamp: ClockStamp {
                clock_id: "test".into(),
                at_us,
                sequence,
            },
            session_id: "test".into(),
            enabled: true,
            sources: vec![button(at_us, held_us)],
            latest: Vec::new(),
            event_sequence: 0,
            rejected_inputs: 0,
        };
        state.check().unwrap();
        controls.publish_json(at_us, &state).unwrap();
    };
    let mut slowest = Duration::ZERO;
    for _ in 0..5 {
        lamp.may_hear(true, None);
        says(None);
        for _ in 0..3 {
            std::thread::sleep(GateSenses::EVERY);
            lamp.may_hear(true, None);
        }
        let calm = lamp.drawn(Instant::now() - Duration::from_millis(100)).0;
        let pressed = Instant::now();
        says(Some(0));
        std::thread::sleep(Duration::from_millis(40));
        says(None);
        std::thread::sleep(Duration::from_millis(300));
        let film = lamp.film.0.lock().unwrap();
        let first = film
            .iter()
            .find(|(at, peak)| *at >= pressed && *peak > calm + 1);
        slowest = slowest.max(first.expect("the ring felt nothing").0 - pressed);
    }
    println!("the slowest of five: {slowest:?}");
    assert!(slowest < Duration::from_millis(200), "{slowest:?}");
}

/// Somebody speaks to it and it can't reach the internet: the offline breath, so they see that they were heard. With the
/// internet there, or the line over, its own light.
#[test]
fn a_line_said_to_a_lamp_offline_gets_the_offline_breath() {
    use pai_ring_loop::ring_face::Mood;
    let root = tempfile::tempdir().unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let named = |topic: &str, declared: pai_bus::Declaration| {
        bus.publisher_declared(topic, &declared, "test").unwrap()
    };
    let mut gate = named(GateSenses::TOPIC, GateSenses::declaration());
    let mut line = named(HearingTurn::TOPIC, HearingTurn::declaration());
    let mut health = named(Online::TOPIC, Online::declaration());
    let mut told = told(&bus);
    let offline = Some(Mood::Offline);
    for (online, line_id, state, shows) in [
        (Some(false), "one", TurnState::Speaking, offline),
        (Some(false), "one", TurnState::Pausing, offline),
        (Some(false), "one", TurnState::Ended, None),
        // The next one speaks already as the words of the first are read.
        (Some(false), "two", TurnState::Speaking, offline),
        (Some(false), "one", TurnState::Ended, offline),
        (Some(false), "two", TurnState::Ended, None),
        (Some(false), "three", TurnState::GoesOn, None),
        (Some(true), "three", TurnState::Speaking, None),
        (None, "three", TurnState::Speaking, None),
    ] {
        let now = monotonic_us();
        let said = Online {
            online,
            from: online.map_or(String::new(), |_| "reach".into()),
            down_for_s: None,
        };
        health.publish_json(now, &said).unwrap();
        let turn = HearingTurn {
            line: line_id.into(),
            state,
            since_us: now,
            request: None,
            words: None,
            began_after: false,
            faint: false,
        };
        line.publish_json(now, &turn).unwrap();
        let senses = GateSenses {
            open: true,
            why: None,
            name: false,
        };
        gate.publish_json(now, &senses).unwrap();
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(100) {
            told.look();
            std::thread::sleep(Duration::from_millis(5));
        }
        let boot = BootId::new([7; 16]).unwrap();
        let mut ring = Awake::new(&mut told, boot, 30, Arc::default());
        ring.receive_control().unwrap();
        let frame = ring.receive_frame().unwrap();
        assert_eq!(
            frame.map(|frame| frame.mood()),
            shows,
            "{online:?} {line_id} {state:?}"
        );
    }
}

/// A dead drawing is no secret: the program is told, and one that only waits for the ring says that it draws nothing.
#[test]
fn a_drawing_that_died_is_an_error_and_one_that_waits_says_it_is_dark() {
    let soon = |drawing: &Drawing, wanted: fn(&io::Result<bool>) -> bool| {
        let begun = Instant::now();
        while !wanted(&drawing.draws()) {
            assert!(begun.elapsed().as_secs() < 5, "{:?}", drawing.draws());
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let (go, goes) = std::sync::mpsc::channel::<()>();
    let drawing = Drawing::of(move |dark| {
        dark.store(true, Ordering::Relaxed);
        let _ = goes.recv();
        dark.store(false, Ordering::Relaxed);
        let _ = goes.recv();
        panic!("a fault in the drawing");
    })
    .unwrap();
    soon(&drawing, |now| matches!(now, Ok(false)));
    go.send(()).unwrap();
    soon(&drawing, |now| matches!(now, Ok(true)));
    drop(go);
    soon(&drawing, Result::is_err);
}

/// A voice, and `pai-light` that says that the lamp hears it.
struct Somebody {
    show: Publisher,
    levels: Publisher,
}

impl Somebody {
    fn on(bus: &Bus) -> Self {
        let on = |topic, declared: &_| bus.publisher_declared(topic, declared, "test").unwrap();
        Self {
            show: on(LightShow::TOPIC, &LightShow::declaration()),
            levels: on(VoiceLevel::TOPIC, &VoiceLevel::declaration()),
        }
    }

    /// 20 ms of it, this loud.
    fn speaks(&mut self, level: u8) {
        let now = monotonic_us();
        let said = LightShow {
            person: Some(Light::new(true, "blue", 3).unwrap()),
            person_at_ms: Some(1),
            request: None,
            taken_at_us: None,
            chosen: None,
            more_at_ms: None,
            hears: Some(Claim {
                source: LightRequest::HEARS.into(),
                priority: Priority::Idle,
                clock_id: "boot".into(),
                until_us: now + 1_000_000,
            }),
            under: None,
        };
        self.show.publish_json(now, &said).unwrap();
        let level = VoiceLevel {
            level,
            clock_id: "boot".into(),
            at_us: now,
        };
        self.levels.publish_json(now, &level).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The light, which reads what [`Somebody`] says.
fn light_hearing(root: &Path) -> (RingLight, Lit) {
    let bus = Bus::new(root).unwrap();
    let show = bus.subscribe_typed(LightShow::TOPIC, "ring", LightShow::TYPE);
    let voice = bus.subscribe_typed(VoiceLevel::TOPIC, "ring", VoiceLevel::TYPE);
    let (light, begins) = RingLight::reading(root, None, show.ok()).unwrap();
    let mut light = light.with_voice(voice.unwrap());
    light.take_requests(root, "boot").unwrap();
    (light, begins)
}

/// A ring that keeps each whole frame.
#[derive(Clone, Default)]
struct Whole(Arc<Mutex<Vec<EncodedFrame>>>);

impl FrameSink for Whole {
    fn write_frame(&mut self, frame: &EncodedFrame) -> io::Result<()> {
        self.0.lock().unwrap().push(frame.clone());
        Ok(())
    }
}

/// With its ears shut no voice moves the ring, loud or soft: their light, where it stays on asleep, breathes on as it always
/// does there, all of it alike, and a muted ring is given no frame. What its sign says is why it doesn't hear.
#[test]
fn with_its_ears_shut_no_voice_moves_the_ring() {
    for (why, hears, what) in [
        ("put_to_sleep", Hears::Asleep, SignWhat::Asleep),
        ("muted", Hears::No, SignWhat::Muted),
    ] {
        let root = tempfile::tempdir().unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut told = told(&bus);
        told.signs = Some(Signs::on(root.path()).unwrap());
        let mut signs = bus
            .subscribe_typed(LightSign::TOPIC, "test", LightSign::TYPE)
            .unwrap();
        let mut gate = bus
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test")
            .unwrap();
        let mut shut = || {
            let senses = GateSenses {
                open: false,
                why: Some(why.into()),
                name: false,
            };
            gate.publish_json(monotonic_us(), &senses).unwrap();
        };
        shut();
        let (film, stop) = (Whole::default(), AtomicBool::new(false));
        let mut light = light_hearing(root.path()).0;
        let mut somebody = Somebody::on(&bus);
        // Awake, it has said their light.
        while ring_asleep::persons_light(&bus).is_none() {
            somebody.speaks(0);
            light.tick(monotonic_us());
        }
        std::thread::scope(|threads| {
            threads.spawn(|| {
                let face = |_| {
                    let (film, lit) = (film.clone(), Lit::of(true, "blue", 3)?);
                    let ring = move || pai_ring::asleep::AsleepRing::new(film);
                    let ceiling = ChannelCeiling::new(30).unwrap();
                    let within = Box::new(|_| 24);
                    (hears == Hears::Asleep).then(|| {
                        ring_asleep::Asleep::light_within(
                            ring,
                            ceiling,
                            within,
                            lit,
                            Way::default(),
                        )
                    })
                };
                dim(&bus, &mut told, hears, &stop, Some(light), face);
            });
            for beat in 0..250_u32 {
                if beat % 10 == 0 {
                    shut();
                }
                somebody.speaks(if beat % 20 < 10 { 255 } else { 0 });
            }
            let frames = film.0.lock().unwrap().clone();
            stop.store(true, Ordering::Relaxed);
            // From where it has come up on.
            let up = &frames[frames.len() * 4 / 5..];
            assert_eq!(up.is_empty(), hears == Hears::No, "{why}");
            for frame in up {
                // The blue of each pixel, off the wire: their light breathes as one, and no part of it goes by itself.
                let blue: Vec<u8> = (frame.bytes()[pai_ring::PRIMER_BYTES..].chunks(24))
                    .take(pai_ring::PIXEL_COUNT)
                    .map(|pixel| {
                        (pixel[16..].iter()).fold(0, |all, bit| all << 1 | u8::from(*bit == 0xFC))
                    })
                    .collect();
                let (most, least) = (blue.iter().max().unwrap(), blue.iter().min().unwrap());
                assert!(*least > 0 && most - least <= 1, "{why}: {blue:?}");
            }
        });
        let mut last = None;
        while let Some(message) = signs.recv(Duration::ZERO).unwrap() {
            last = message.parse::<LightSign>().unwrap().what;
            assert_ne!(last, Some(SignWhat::Hears), "{why}");
        }
        assert_eq!(last, Some(what), "{why}");
    }
}

/// Somebody speaks, and `pai-light` says that the lamp hears them: the ring tells so. Once the microphone is muted, or the
/// ears are shut for whatever reason, that sign is over and this loop's light is black, though the claim holds on
/// and a voice level still comes.
#[test]
fn as_its_ears_shut_the_sign_that_it_hears_is_over() {
    for why in [Some("muted"), Some("put_to_sleep"), Some("slide"), None] {
        shut_as_somebody_speaks(why);
    }
}

fn shut_as_somebody_speaks(why: Option<&str>) {
    let mut lamp = Lamp::with(|root| Senses {
        light: Some(light_hearing(root)),
        signs: Some(Signs::on(root).unwrap()),
        ..Senses::default()
    });
    let bus = Bus::new(lamp.root.path()).unwrap();
    let mut told = bus
        .subscribe_typed(LightSign::TOPIC, "test", LightSign::TYPE)
        .unwrap();
    let mut somebody = Somebody::on(&bus);
    let mut speaks = || somebody.speaks(200);
    let mut hears = || {
        let mut last = None;
        while let Some(message) = told.recv(Duration::ZERO).unwrap() {
            last = Some(message.parse::<LightSign>().unwrap().what);
        }
        last
    };
    for _ in 0..40 {
        lamp.may_hear(true, None);
        speaks();
    }
    assert_eq!(hears(), Some(Some(SignWhat::Hears)));
    lamp.may_hear(false, why);
    lamp.ring.take().unwrap().join().unwrap().unwrap();
    hears();
    let shut = Instant::now();
    (0..10).for_each(|_| speaks());
    assert_eq!(hears(), None, "{why:?}: it tells no more of it");
    let film = lamp.film.0.lock().unwrap();
    let (at, peak) = *film.last().unwrap();
    assert!(
        peak == 0 && at < shut,
        "{why:?}: black, and no frame after it"
    );
}
