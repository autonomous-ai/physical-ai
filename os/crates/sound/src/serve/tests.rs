//! The whole program on a real bus: a stand-in of `pai-speak`, a gate, a card that plays by the clock, and a microphone
//! that hears it through the room. Nothing here asks a busy machine to keep time; what must hold to the sample is
//! tested in `player`, `card` and `reference`.
use super::*;
use pai_audio::{
    CAPTURE_SAMPLES, RENDER_SAMPLES,
    device::errno,
    soft_pcm::{SoftFaults, SoftPcm},
    testing::{CaptureControl, ScriptedCapture},
};
use pai_msgs::{PlayedEnd, SpeakerCheck, SpeakerCheckRequest};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// How late the room gives the speaker's sound back, in the microphone's blocks: 60 ms.
const ROOM: usize = 6;

struct Lamp {
    root: PathBuf,
    bus: Bus,
    name: String,
    microphone: CaptureControl,
    /// All the card was given.
    out: Arc<Mutex<Vec<i16>>>,
    /// The newest card's failures, and whether one opens.
    faults: Arc<Mutex<SoftFaults>>,
    there: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    program: Option<thread::JoinHandle<io::Result<()>>>,
    senses: Publisher,
    plays: Publisher,
    played: Subscriber,
    sound: Subscriber,
    over_voice: Subscriber,
    health: Subscriber,
    checks: Publisher,
    checked: Subscriber,
}

impl Lamp {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("snd-{}-{name}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let test = "test";
        let microphone = CaptureControl::register(name);
        Self {
            senses: bus
                .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), test)
                .unwrap(),
            plays: bus
                .publisher_declared(SpeakerPlay::TOPIC, &SpeakerPlay::declaration(), test)
                .unwrap(),
            played: bus.subscribe(SpeakerPlayed::TOPIC, test).unwrap(),
            sound: bus.subscribe(MICROPHONE, test).unwrap(),
            over_voice: bus.subscribe(Audio::OVER_VOICE_TOPIC, test).unwrap(),
            health: bus.subscribe(Diagnostic::TOPIC, test).unwrap(),
            checks: bus
                .publisher_declared(
                    SpeakerCheckRequest::TOPIC,
                    &SpeakerCheckRequest::declaration(),
                    test,
                )
                .unwrap(),
            checked: bus.subscribe(SpeakerCheck::TOPIC, test).unwrap(),
            name: name.into(),
            root,
            bus,
            microphone,
            out: Arc::default(),
            faults: Arc::default(),
            there: Arc::new(AtomicBool::new(true)),
            stop: Arc::default(),
            program: None,
        }
    }

    fn start(&mut self) {
        let (bus, name) = (self.bus.clone(), self.name.clone());
        let (stop, out) = (self.stop.clone(), self.out.clone());
        let (faults, there) = (self.faults.clone(), self.there.clone());
        self.program = Some(thread::spawn(move || {
            let open = || {
                if !there.load(Ordering::Relaxed) {
                    return Err(io::Error::other("no speaker"));
                }
                let out = out.clone();
                let queue = SoftPcm::real_time(move |taken: &[i16]| {
                    out.lock().unwrap().extend_from_slice(taken);
                });
                *faults.lock().unwrap() = queue.faults();
                Ok(Card {
                    queue: Box::new(queue),
                    ahead: RENDER_SAMPLES * 2,
                })
            };
            serve::<ScriptedCapture>(&bus, &name, open, &stop)
        }));
        until("the program reads its asks", || {
            let reads = |topic| !self.bus.subscribers(topic).unwrap().is_empty();
            reads(SpeakerPlay::TOPIC) && reads(GateSenses::TOPIC)
        });
    }

    fn gate(&mut self, open: bool) {
        let says = GateSenses {
            open,
            why: (!open).then(|| "muted".into()),
            name: false,
        };
        self.senses.publish_json(monotonic_us(), &says).unwrap();
    }

    fn play(&mut self, of: Option<&str>, from: u64, samples: &[i16], last: bool, drop: bool) {
        let header = SpeakerPlay {
            before: None,
            of: of.map(str::to_owned),
            from,
            last,
            drop,
        };
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let payload = header.block(&bytes).unwrap();
        self.plays
            .publish_bytes(monotonic_us(), Audio::ENCODING, &payload)
            .unwrap();
    }

    fn played(&mut self) -> Vec<SpeakerPlayed> {
        self.played_by_number().map(|(_, played)| played).collect()
    }

    /// What was told, each with its number on the bus: one is missing where the bus dropped what waited too long
    /// to be read, as it does on a busy computer.
    fn played_by_number(&mut self) -> impl Iterator<Item = (u64, SpeakerPlayed)> + '_ {
        std::iter::from_fn(|| self.played.recv(Duration::ZERO).unwrap()).map(|message| {
            let played: SpeakerPlayed = message.parse().unwrap();
            played.check().unwrap();
            (message.header.seq, played)
        })
    }

    /// What the self-test is told of the loudspeaker.
    fn check(&mut self, id: &str) -> SpeakerCheck {
        let asks = SpeakerCheckRequest {
            id: id.into(),
            occasion: "on_demand".into(),
        };
        self.checks.publish_json(monotonic_us(), &asks).unwrap();
        let mut says = None;
        until("the check is answered", || {
            says = self.checked.recv(Duration::ZERO).unwrap();
            says.is_some()
        });
        let says: SpeakerCheck = says.unwrap().parse().unwrap();
        assert_eq!(says.id, id);
        says
    }

    /// Until `of` has ended, all that was told.
    fn ended(&mut self, of: &str) -> Vec<SpeakerPlayed> {
        let mut all = Vec::new();
        until("the ask ends", || {
            all.extend(self.played());
            all.iter()
                .any(|told| told.of.as_deref() == Some(of) && told.ended.is_some())
        });
        all
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let ended = self.program.take().map(thread::JoinHandle::join);
        let _ = std::fs::remove_dir_all(&self.root);
        if !thread::panicking() {
            ended.unwrap().unwrap().unwrap();
        }
    }
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "waited for: {what}"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

/// Noise that comes and goes like syllables, with nothing above what a microphone at 16 kHz hears.
fn talk(frames: usize) -> Vec<i16> {
    let (mut seed, mut smooth) = (5u64, [0f32; 3]);
    (0..frames)
        .map(|at| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let mut sample = f32::from((seed >> 48) as i16);
            for stage in &mut smooth {
                *stage += (sample - *stage) * 0.25;
                sample = *stage;
            }
            (sample * (at as f32 / 2_400.0).sin().abs()) as i16 | 1
        })
        .collect()
}

/// What the microphone's two topics said while the lamp spoke.
#[derive(Default)]
struct Heard {
    blocks: u64,
    kept: u64,
}

impl Heard {
    /// The lamp says `words` as the ask `of`, handed over as `pai-speak` does, in a room that gives them back a quarter as loud. What
    /// was told of it until its end, each with its number on the bus.
    fn says(&mut self, lamp: &mut Lamp, of: &str, words: &[i16]) -> Vec<(u64, SpeakerPlayed)> {
        let mut handed = 0;
        let mut heard_from = lamp.out.lock().unwrap().len();
        let mut told: Vec<(u64, SpeakerPlayed)> = Vec::new();
        let mut gated = Instant::now();
        let began = Instant::now();
        let mut fed = 0;
        let mut asked_again = Instant::now();
        while !told.iter().any(|(_, told)| told.ended.is_some()) {
            assert!(began.elapsed() < Duration::from_secs(20));
            if gated.elapsed() > Duration::from_secs(1) {
                gated = Instant::now();
                lamp.gate(true);
            }
            // 100 ms ahead of what sounds, as `pai-speak` hands it over.
            let due = began.elapsed().as_millis() as usize * 24 + 2_400;
            while handed < words.len().min(due) {
                let to = (handed + 480).min(words.len());
                let last = to == words.len();
                lamp.play(Some(of), handed as u64, &words[handed..to], last, false);
                handed = to;
                asked_again = Instant::now();
            }
            // Its end is told once, and may be lost on the bus: `pai-speak` says the last block again then.
            if handed == words.len() && asked_again.elapsed() > Duration::from_secs(1) {
                let from = words.len() - 480;
                lamp.play(Some(of), from as u64, &words[from..], true, false);
                asked_again = Instant::now();
            }
            while fed < began.elapsed().as_millis() as usize / 10 {
                // The room: 16 kHz of the speaker's 24, a quarter as loud.
                let out = lamp.out.lock().unwrap();
                let at = heard_from + RENDER_SAMPLES;
                let echo: Vec<i16> = if fed < ROOM || at > out.len() {
                    vec![0; CAPTURE_SAMPLES]
                } else {
                    heard_from = at;
                    out[at - RENDER_SAMPLES..at]
                        .chunks_exact(3)
                        .flat_map(|of| [of[0] / 4, of[1] / 8 + of[2] / 8])
                        .collect()
                };
                drop(out);
                lamp.microphone.push(&echo);
                fed += 1;
            }
            self.takes(lamp);
            told.extend(lamp.played_by_number());
            thread::sleep(Duration::from_millis(1));
        }
        told
    }

    fn takes(&mut self, lamp: &mut Lamp) {
        while let Some(message) = lamp.sound.recv(Duration::ZERO).unwrap() {
            let (header, bytes) = MicrophoneSound::split(&message.payload).unwrap();
            assert_eq!(bytes.len(), 640);
            assert_eq!(header.audio.sequence, self.blocks, "none is lost");
            self.blocks += 1;
            // Whoever goes by mic2/audio finds the same moment of the other there already.
            let beside = lamp.over_voice.recv(Duration::ZERO).unwrap();
            let beside = beside.expect("the block of mic2/over_voice beside it");
            assert_eq!(beside.header.at_us, message.header.at_us);
            assert!(
                beside.header.at_unix_ms <= message.header.at_unix_ms,
                "told first"
            );
            let (of, _) = MicrophoneSound::split(&beside.payload).unwrap();
            assert_eq!((of.audio, of.own), (header.audio, header.own));
            self.kept += 1;
        }
    }
}

/// It speaks for five seconds with the gate open. What reaches the speaker is what was given, to the sample; all of it
/// is told as heard; and the microphone's two topics go on beside it. Then the self-test's check of the loudspeaker
/// knows what the microphone made of it.
#[test]
fn it_plays_what_it_is_given_and_hears_meanwhile() {
    let mut lamp = Lamp::new("whole");
    lamp.start();
    lamp.gate(true);
    until("the microphone opens", || lamp.microphone.counts().1 == 1);
    let before = lamp.check("before");
    assert_eq!(before.verdict, "not_checked", "it hasn't spoken yet");
    let words = talk(5 * 24_000);
    let mut heard = Heard::default();
    let mut spoke = Instant::now();
    let told = heard.says(&mut lamp, "a", &words);
    // No sample of it is 0, so what is left without the pauses is what was given.
    let out = lamp.out.lock().unwrap();
    let played: Vec<i16> = out.iter().copied().filter(|&sample| sample != 0).collect();
    assert!(played == words, "to the sample, and in order");
    drop(out);
    // Each goes on where the one before it ended, and none is told twice. Only where the bus dropped one is there a gap.
    let (mut next, mut at) = (1, 0);
    for (number, told) in &told {
        assert_eq!(told.of.as_deref(), Some("a"));
        let goes_on = if *number == next {
            told.from == at
        } else {
            *number > next && told.from > at
        };
        assert!(goes_on, "{number} after {next}: {} after {at}", told.from);
        (next, at) = (number + 1, told.to);
    }
    assert_eq!(
        at,
        words.len() as u64,
        "all of it was heard, each sample once"
    );
    let last = &told.last().unwrap().1;
    assert_eq!(last.ended, Some(PlayedEnd::Whole));
    let took = last.end_us - told[0].1.start_us;
    let lasts = (words.len() as u64 - told[0].1.from) * 1_000 / 24;
    assert!(took + 40_000 > lasts, "{took} us for {lasts}");
    let Heard { blocks, kept } = heard;
    assert!(blocks > 100 && kept >= blocks - 1, "{blocks} and {kept}");
    // The end of what it said is over once the speaker was silent for 0.64 s. It is measured only where the microphone gave four
    // seconds of it with no gap: on a busy computer one may be missing, and then no waiting brings it. It speaks once more, as a
    // lamp does.
    // A check tells of what was just spoken if its turn ended after the words were through: they take their own length
    // to say, less the 40 ms allowed above, and an age in whole seconds says no more than was. A slow computer only makes
    // the time since the ask longer; an end stamped at the turn's beginning, or of an older turn, stays too old.
    let lasts = Duration::from_millis(words.len() as u64 / 24 - 40);
    let of_it = |says: &SpeakerCheck, spoke: Instant| {
        says.turn_age_s
            .is_some_and(|age| Duration::from_secs(age.into()) + lasts <= spoke.elapsed())
    };
    let mut measured = false;
    for more in ["b", "c", "d"] {
        for _ in 0..100 {
            lamp.gate(true);
            lamp.microphone.push(&[0; CAPTURE_SAMPLES]);
            thread::sleep(Duration::from_millis(9));
        }
        let says = lamp.check("after");
        measured = says.verdict != "not_checked" && of_it(&says, spoke);
        if measured {
            break;
        }
        heard.takes(&mut lamp);
        spoke = Instant::now();
        heard.says(&mut lamp, more, &words);
    }
    assert!(measured, "{:?}", lamp.check("never"));
    let after = lamp.check("again");
    assert!(after.rise_db.unwrap() > 10.0, "it was heard: {after:?}");
    assert!(
        after.cancelled_median_db.is_some() && of_it(&after, spoke),
        "{after:?}"
    );
}

/// With no word from the gate, and with the gate shut, the microphone is closed: the device itself is let go, and
/// nothing is said of the room. The speaker plays on.
#[test]
fn with_the_gate_shut_the_microphone_is_closed_and_the_speaker_plays() {
    let mut lamp = Lamp::new("gate");
    lamp.start();
    thread::sleep(Duration::from_millis(200));
    assert_eq!(lamp.microphone.counts().0, 0, "nobody opened the senses");
    lamp.gate(true);
    until("the microphone hears", || {
        lamp.microphone.push(&[100; CAPTURE_SAMPLES]);
        lamp.sound
            .recv(Duration::from_millis(10))
            .unwrap()
            .is_some()
    });
    // Reports from before it opened say closed too.
    while lamp.health.recv(Duration::ZERO).unwrap().is_some() {}
    lamp.gate(false);
    until("the microphone closes", || {
        let health = lamp.health.recv(Duration::from_millis(10)).unwrap();
        health.is_some_and(|says| {
            let says: Diagnostic = says.parse().unwrap();
            says.values
                .iter()
                .any(|of| of.key == "microphone" && of.value == "closed")
                && lamp.microphone.taken() > 0
        })
    });
    while lamp.sound.recv(Duration::ZERO).unwrap().is_some() {}
    lamp.microphone.push(&[100; CAPTURE_SAMPLES * 4]);
    lamp.play(Some("a"), 0, &talk(480), true, false);
    let told = lamp.ended("a");
    assert_eq!(told.last().unwrap().ended, Some(PlayedEnd::Whole));
    assert!(
        lamp.sound
            .recv(Duration::from_millis(50))
            .unwrap()
            .is_none()
    );
    lamp.gate(true);
    until("it opens anew", || lamp.microphone.counts().0 == 2);
    // The next sound says that some is missing before it.
    let mut next = None;
    until("it hears anew", || {
        lamp.microphone.push(&[100; CAPTURE_SAMPLES]);
        next = lamp.sound.recv(Duration::from_millis(10)).unwrap();
        next.is_some()
    });
}

/// While the gate is shut the microphone's topic has its writer, though nothing comes on it. A microphone that should hear
/// and isn't there has none: who waits for the end of a line knows that no more comes.
#[test]
fn a_closed_microphone_has_its_writer_and_one_that_is_gone_has_none() {
    let mut lamp = Lamp::new("unplugged");
    lamp.name = "nobody-plugged-it-in".into();
    lamp.start();
    let mut writes_for = |open: bool, most: Duration| {
        let (began, mut writes) = (Instant::now(), true);
        while writes && began.elapsed() < most {
            lamp.gate(open);
            thread::sleep(Duration::from_millis(200));
            writes = !lamp.bus.publishers(MICROPHONE).unwrap().is_empty();
        }
        writes
    };
    let twice = pai_bus::DEFAULT_LEASE * 2;
    assert!(writes_for(false, twice), "closed, and there");
    assert!(!writes_for(true, twice * 3), "it should hear and can't");
}

/// The word of a gate that is gone is good for its time and no longer.
#[test]
fn a_gate_that_says_nothing_more_shuts_the_microphone() {
    let mut lamp = Lamp::new("gone-gate");
    lamp.start();
    lamp.gate(true);
    let since_us = monotonic_us();
    let (mut last_us, mut heard) = (since_us, Instant::now());
    while heard.elapsed() < Duration::from_secs(1) {
        lamp.microphone.push(&[100; CAPTURE_SAMPLES]);
        while let Some(message) = lamp.sound.recv(Duration::from_millis(10)).unwrap() {
            (last_us, heard) = (message.header.at_us, Instant::now());
        }
    }
    let lasted = Duration::from_micros(last_us - since_us);
    let apart = lasted.abs_diff(GateSenses::LASTS);
    assert!(apart < Duration::from_secs(1), "{lasted:?}");
}

/// A drop ends the sound, and `speaker/played` says how much of it was heard.
#[test]
fn a_drop_ends_it_and_what_was_heard_is_told() {
    let mut lamp = Lamp::new("drop");
    lamp.start();
    let words = talk(5 * 24_000);
    for from in (0..words.len()).step_by(480) {
        lamp.play(
            Some("a"),
            from as u64,
            &words[from..from + 480],
            false,
            false,
        );
    }
    let mut told = Vec::new();
    until("it sounds", || {
        told.extend(lamp.played());
        !told.is_empty()
    });
    lamp.play(Some("a"), 0, &[], false, true);
    told.extend(lamp.ended("a"));
    let end = told.last().unwrap();
    assert_eq!(end.ended, Some(PlayedEnd::Dropped));
    let heard = told.iter().map(|told| told.to).max().unwrap() as usize;
    assert!(
        heard < words.len(),
        "five seconds, and it was dropped at the start"
    );
    thread::sleep(Duration::from_millis(50));
    let out = lamp.out.lock().unwrap();
    let played: Vec<i16> = out.iter().copied().filter(|&sample| sample != 0).collect();
    assert!(
        played == words[..heard],
        "{heard} told, {} played",
        played.len()
    );
}

/// The card goes in the middle of a word: that ask has failed, an ask meanwhile fails at once, and once the card is
/// back the next one sounds.
#[test]
fn a_speaker_that_goes_is_told_and_comes_back() {
    let mut lamp = Lamp::new("gone");
    lamp.start();
    let words = talk(24_000);
    for from in (0..words.len()).step_by(480) {
        lamp.play(
            Some("a"),
            from as u64,
            &words[from..from + 480],
            false,
            false,
        );
    }
    until("it sounds", || !lamp.played().is_empty());
    lamp.there.store(false, Ordering::Relaxed);
    let faults = lamp.faults.lock().unwrap().clone();
    faults.fail_next("snd_pcm_avail_delay", errno::NODEV);
    assert_eq!(
        lamp.ended("a").last().unwrap().ended,
        Some(PlayedEnd::Failed)
    );
    lamp.play(Some("b"), 0, &words[..480], true, false);
    assert_eq!(
        lamp.ended("b").last().unwrap().ended,
        Some(PlayedEnd::Failed)
    );
    lamp.there.store(true, Ordering::Relaxed);
    let mut ended = None;
    for ask in 0..50 {
        let of = format!("c{ask}");
        lamp.play(Some(&of), 0, &words[..480], true, false);
        ended = lamp.ended(&of).last().unwrap().ended;
        if ended == Some(PlayedEnd::Whole) {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(ended, Some(PlayedEnd::Whole));
}

/// The card ran dry in the middle of an ask, as when the lamp is held up: a pause, and not a sample is lost.
#[test]
fn a_card_that_ran_dry_goes_on_where_it_was() {
    let mut lamp = Lamp::new("dry");
    lamp.start();
    let words = talk(12_000);
    for from in (0..words.len()).step_by(480) {
        let last = from + 480 == words.len();
        lamp.play(
            Some("a"),
            from as u64,
            &words[from..from + 480],
            last,
            false,
        );
    }
    until("it sounds", || !lamp.played().is_empty());
    let faults = lamp.faults.lock().unwrap().clone();
    faults.fail_next("snd_pcm_avail_delay", errno::PIPE);
    let told = lamp.ended("a");
    assert_eq!(told.last().unwrap().ended, Some(PlayedEnd::Whole));
    let played: Vec<i16> = lamp
        .out
        .lock()
        .unwrap()
        .iter()
        .copied()
        .filter(|&s| s != 0)
        .collect();
    assert_eq!(played, words);
}

/// A lamp put to sleep: the microphone opens for its name, and the room's sound goes to `pai-name` and to nobody else,
/// neither beside it nor once the lamp wakes. With another listener there, nothing is said at all.
#[test]
fn asleep_the_rooms_sound_goes_to_the_name_listener_alone() {
    let mut lamp = Lamp::new("asleep");
    let mut name = lamp.bus.subscribe(Audio::SLEEP_TOPIC, "name").unwrap();
    lamp.start();
    let gate = |lamp: &mut Lamp, name: bool| {
        let says = GateSenses {
            open: !name,
            why: name.then(|| GateSenses::PUT_TO_SLEEP.into()),
            name,
        };
        lamp.senses.publish_json(monotonic_us(), &says).unwrap();
    };
    // By when it was heard: the canceller may make anything of what it was.
    let heard_us = |message: pai_bus::Message| {
        MicrophoneSound::split(&message.payload).unwrap();
        message.header.at_us
    };
    gate(&mut lamp, true);
    let mut asleep = 0;
    until("the name listener hears", || {
        gate(&mut lamp, true);
        lamp.microphone.push(&[100; CAPTURE_SAMPLES]);
        while let Some(message) = name.recv(Duration::from_millis(2)).unwrap() {
            heard_us(message);
            asleep += 1;
        }
        asleep > 20
    });
    let room = |lamp: &mut Lamp| {
        let mut all = Vec::new();
        for topic in [&mut lamp.sound, &mut lamp.over_voice] {
            while let Some(message) = topic.recv(Duration::ZERO).unwrap() {
                all.push(heard_us(message));
            }
        }
        all
    };
    assert!(
        room(&mut lamp).is_empty(),
        "nobody else heard the sleeping room"
    );
    // Somebody else listens there: not a word more.
    let mut another = lamp.bus.subscribe(Audio::SLEEP_TOPIC, "recorder").unwrap();
    for _ in 0..40 {
        gate(&mut lamp, true);
        lamp.microphone.push(&[100; CAPTURE_SAMPLES]);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(another.recv(Duration::ZERO).unwrap().is_none());
    drop(another);
    while name.recv(Duration::from_millis(20)).unwrap().is_some() {}
    // It wakes: from then on all hear, and nothing of before.
    let woke_us = monotonic_us();
    let mut all = Vec::new();
    until("all hear", || {
        gate(&mut lamp, false);
        lamp.microphone.push(&[200; CAPTURE_SAMPLES]);
        thread::sleep(Duration::from_millis(2));
        all.extend(room(&mut lamp));
        all.len() > 20
    });
    assert!(
        all.iter().all(|at_us| *at_us >= woke_us),
        "{woke_us}: {all:?}"
    );
    while name.recv(Duration::ZERO).unwrap().is_some() {}
    lamp.microphone.push(&[200; CAPTURE_SAMPLES]);
    assert!(name.recv(Duration::from_millis(50)).unwrap().is_none());
    // Shut for a mute, it is closed for its name as well.
    let muted = GateSenses {
        open: false,
        why: Some("muted".into()),
        name: false,
    };
    lamp.senses.publish_json(monotonic_us(), &muted).unwrap();
    until("the microphone closes", || {
        let health = lamp.health.recv(Duration::from_millis(10)).unwrap();
        health.is_some_and(|says| String::from_utf8_lossy(&says.payload).contains("closed"))
    });
}

/// `pai-stop` is given what the microphone heard and what was played beside it, as they were kept, and hears "not that sound" of
/// what isn't there. What it asks wrongly is refused too, and the next ask is answered.
#[test]
fn whoever_looks_again_is_given_both_sounds() {
    use pai_bus::service::{Caller, Client};
    let root = std::env::temp_dir().join(format!("snd-{}-pair", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap().boot_id(Some("pair"));
    let (service, of) = (sound_pair::SERVICE, sound_pair::TYPE);
    let asker = sound_pair::CALLERS[0];
    let caller = Caller {
        uid: 0,
        pid: 1,
        unit: Some(asker.unit.into()),
    };
    let callers = [Writer::new(asker.unit, "root")];
    let asks = Server::bind_private_for_test(&bus, service, of, NAME, &callers, caller).unwrap();
    let (pairs, over) = (Pairs::default(), AtomicBool::new(false));
    for n in 1..=420_u64 {
        let of = |by: i16| n as i16 * by;
        pairs.keep(
            n * 10_000,
            &[of(1); CAPTURE_SAMPLES],
            &[of(-2); RENDER_SAMPLES],
        );
    }
    thread::scope(|scope| {
        scope.spawn(|| gives_pairs(asks, &pairs, &over));
        let mut client = Client::new_private(&bus, service, of, "stop").unwrap();
        let mut ask = |id: &str, body: serde_json::Value| {
            let within = Duration::from_secs(5);
            client.call_attached(id, &body, None, sound_pair::BYTES, within)
        };
        let until = |until_us: u64| serde_json::json!(sound_pair::SoundPair { until_us });
        let (said, both) = ask("a", until(4_100_000)).unwrap();
        assert_eq!(said, until(4_100_000));
        let (heard, played) = sound_pair::both(&both.unwrap()).unwrap();
        assert_eq!((heard[0], *heard.last().unwrap()), (11, 410));
        assert_eq!((played[0], *played.last().unwrap()), (-22, -820));
        let none = ask("b", until(4_105_000)).unwrap_err();
        assert!(none.to_string().contains(sound_pair::NONE), "{none}");
        assert!(ask("c", serde_json::json!({"since_us": 1})).is_err());
        assert!(ask("d", until(4_200_000)).is_ok());
        pairs.forget();
        assert!(ask("e", until(4_200_000)).is_err(), "the senses shut");
        over.store(true, Ordering::Relaxed);
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// Where the ask for both sounds can't begin, as in a folder that is somebody else's, the lamp hears and speaks as ever.
#[test]
fn without_the_ask_for_both_sounds_it_still_hears_and_speaks() {
    let mut lamp = Lamp::new("nopair");
    // No folder can be made where a file is.
    let place = sound_pair::SERVICE.split('/').next().unwrap();
    std::fs::write(lamp.root.join(place), b"").unwrap();
    lamp.start();
    lamp.gate(true);
    until("the microphone opens", || lamp.microphone.counts().1 == 1);
    until("it hears", || {
        lamp.gate(true);
        lamp.microphone.push(&[9; CAPTURE_SAMPLES]);
        thread::sleep(Duration::from_millis(5));
        lamp.sound.recv(Duration::ZERO).unwrap().is_some()
    });
    let words = talk(2_400);
    lamp.play(Some("a"), 0, &words, true, false);
    let told = lamp.ended("a");
    assert_eq!(told.last().unwrap().ended, Some(PlayedEnd::Whole));
    assert!(lamp.bus.root().join(place).is_file());
}
