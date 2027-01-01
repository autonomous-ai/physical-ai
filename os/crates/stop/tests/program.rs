//! `pai-stop` itself, on a bus, with a clip of someone saying a stop word:
//!
//!     PAI_STOP_MODELS=DIR PAI_STOP_SOUND=stop.wav \
//!         cargo test -p pai-stop --test program -- --ignored --nocapture
//!
//! With `PAI_STOP_CALL` naming a built `pai-mind`, its judge runs beside it
//! and what it makes of each hearing is printed and checked too.
//!
//! The clip is 16 kHz, one channel, 16 bits, raw or WAV, and holds one word.
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{
    Audio, BodyPosture, CallVerdict, MicrophoneSound, SpeakerPlayed, StopHeard, VoiceSaying,
    VoiceSentence, VoiceState,
};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn without_the_front_end_it_says_why_and_fails() {
    let ended = Command::new(env!("CARGO_BIN_EXE_pai-stop"))
        .args(["--models", "/nonexistent", "--bus-root", "/nonexistent"])
        .output()
        .unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(said.contains("melspectrogram.onnx"), "{said}");
    let ended = Command::new(env!("CARGO_BIN_EXE_pai-stop"))
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(ended.code(), Some(2));
}

/// Where the program run as `name` writes its log.
fn log_of(name: &str) -> PathBuf {
    PathBuf::from(format!("/tmp/pstop-{}-{name}.log", std::process::id()))
}

/// Plays the clip after 1 s of silence, 20 ms at a time as the voice does,
/// while the lamp says `lamp` (its sound beginning with the silence) and its
/// body, when `moving` tells of it, moves or is still. `placed` is where the voice says a sentence of it lies. The hearings, and how long after the clip's first sample each came.
fn played(
    name: &str,
    lamp: &str,
    moving: Option<bool>,
    placed: Option<VoiceSentence>,
) -> (Vec<(StopHeard, Duration)>, Vec<serde_json::Value>) {
    played_as(None, name, lamp, moving, placed)
}

/// The same, the microphone's program saying whether the sound is the lamp's `own`.
fn played_as(
    own: Option<bool>,
    name: &str,
    lamp: &str,
    moving: Option<bool>,
    placed: Option<VoiceSentence>,
) -> (Vec<(StopHeard, Duration)>, Vec<serde_json::Value>) {
    let models = std::env::var("PAI_STOP_MODELS").expect("PAI_STOP_MODELS");
    let clip = std::fs::read(std::env::var("PAI_STOP_SOUND").expect("PAI_STOP_SOUND")).unwrap();
    let clip = if clip.starts_with(b"RIFF") {
        clip[44..].to_vec()
    } else {
        clip
    };
    // A look is of four seconds: the test of one has five of silence before.
    let lead = if name.starts_with("look") { 5 } else { 1 };
    let mut sound = vec![0u8; 32_000 * lead];
    sound.extend(&clip);
    sound.extend(vec![0u8; 32_000]);
    let root = PathBuf::from(format!("/tmp/pstop-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut stops: Subscriber = bus
        .subscribe_typed(StopHeard::TOPIC, "test", StopHeard::TYPE)
        .unwrap();
    let mut microphone = bus
        .publisher_declared(Audio::OVER_VOICE_TOPIC, &Audio::declaration(), "voice")
        .unwrap();
    let mut saying = bus
        .publisher_declared(VoiceSaying::TOPIC, &VoiceSaying::declaration(), "speak")
        .unwrap();
    let mut playout = bus
        .publisher_declared(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "sound")
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-stop"))
            .args(["--models", &models, "--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(log_of(name)).unwrap())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(20);
    // The last topic it subscribes to.
    while bus.subscribers(Audio::OVER_VOICE_TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-stop never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut state = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let _call = std::env::var("PAI_STOP_CALL").ok().map(|call| {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let listen = door.local_addr().unwrap().to_string();
        drop(door);
        let call = Command::new(call)
            .args(["--bus-root", root.to_str().unwrap()])
            .args(["--listen", &listen])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // The last topic it subscribes to.
        while bus.subscribers("hearing/line").unwrap().is_empty() {
            assert!(Instant::now() < up_by, "pai-mind never listened");
            std::thread::sleep(Duration::from_millis(10));
        }
        Running(call)
    });
    // With nothing to say the lamp is silent.
    let speaks = !lamp.is_empty();
    let mut posture = bus
        .publisher_declared(BodyPosture::TOPIC, &BodyPosture::declaration(), "posture")
        .unwrap();
    let is = if speaks { "speaking" } else { "listening" };
    state
        .publish_json(monotonic_us(), &serde_json::json!({"state": is}))
        .unwrap();
    if speaks {
        let samples = |ms| ms * u64::from(Audio::SPEAKER_SAMPLE_RATE) / 1000;
        let tell = |at, words: String, from, to| VoiceSaying {
            private_read: false,
            of: "test-1".into(),
            at,
            words,
            from,
            to,
        };
        if let Some(sentence) = placed {
            let (before, words) = lamp.split_at(sentence.at as usize);
            if !before.is_empty() {
                saying
                    .publish_json(
                        monotonic_us(),
                        &tell(0, before.into(), 0, Some(samples(sentence.from_ms))),
                    )
                    .unwrap();
            }
            saying
                .publish_json(
                    monotonic_us(),
                    &tell(
                        sentence.at,
                        words.into(),
                        samples(sentence.from_ms),
                        sentence.to_ms.map(samples),
                    ),
                )
                .unwrap();
        } else {
            saying
                .publish_json(monotonic_us(), &tell(0, lamp.into(), 0, None))
                .unwrap();
        }
    }
    // Once, before the sound: it is good for 3 s, longer than the clip, and
    // said between two blocks it could make the next one late.
    if let Some(moving) = moving {
        let body = serde_json::json!({"stand": "standing", "share": 100,
            "aim": {"yaw_rad": 0.0, "pitch_rad": 0.0}, "moving": moving,
            "at_us": monotonic_us()});
        posture.publish_json(monotonic_us(), &body).unwrap();
    }
    let (start, start_us) = (Instant::now(), monotonic_us());
    let mut heard = Vec::new();
    for (count, block) in sound.chunks(640).enumerate() {
        let due = Duration::from_millis(20 * count as u64);
        while let Some(wait) = due.checked_sub(start.elapsed()) {
            if let Some(message) = stops.recv(wait).unwrap() {
                heard.push((message.parse().unwrap(), start.elapsed()));
            }
        }
        let piece_us = start_us + 20_000 * count as u64;
        let step = u64::from(Audio::SPEAKER_SAMPLE_RATE) / 50;
        let from = count as u64 * step;
        let piece = SpeakerPlayed {
            of: Some("test-1".into()),
            from,
            to: from + step,
            start_us: piece_us,
            end_us: piece_us + 20_000,
            level: 0.5,
            coming: vec![],
            ended: None,
        };
        if speaks {
            playout.publish_json(monotonic_us(), &piece).unwrap();
        }
        let audio = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: count as u64,
        };
        let header = MicrophoneSound { audio, own };
        microphone
            .publish_bytes(
                monotonic_us(),
                Audio::ENCODING,
                &header.block(block).unwrap(),
            )
            .unwrap();
    }
    let mut asked = Vec::new();
    while let Some(verdict) = verdicts.recv(Duration::from_millis(50)).unwrap() {
        asked.push(verdict.parse().unwrap());
    }
    let _ = std::fs::remove_dir_all(&root);
    let heard = heard
        .into_iter()
        .map(|(stop, at)| (stop, at.saturating_sub(Duration::from_secs(lead as u64))))
        .collect();
    (heard, asked)
}

#[test]
#[ignore = "needs the front-end models and a clip: PAI_STOP_MODELS and PAI_STOP_SOUND"]
fn a_persons_stop_is_heard_once_and_the_lamps_own_is_not() {
    let story = "The little boat went slowly down the river to the old mill.";
    let (persons, asked) = played("person", story, Some(false), None);
    println!("a person's word over a story: {persons:?} {asked:?}");
    let with_call = std::env::var_os("PAI_STOP_CALL").is_some();
    assert_eq!(asked.len(), usize::from(with_call));
    assert_eq!(persons.len(), 1);
    assert_eq!(persons[0].0.check(), Ok(()));
    assert_eq!(persons[0].0.word, None);
    let (persons, _) = played_as(Some(false), "known", story, Some(false), None);
    println!("known not to be the lamp's: {persons:?}");
    assert_eq!(persons.len(), 1);
    // The same word as the lamp's own sound left over, though no word it says is like it.
    let (own, _) = played_as(Some(true), "left", story, Some(false), None);
    println!("known to be the lamp's: {own:?}");
    assert!(own.is_empty());
    let (own, asked) = played(
        "own",
        "The little boat waited, and the river went on.",
        Some(false),
        None,
    );
    println!("the lamp's own: {own:?} {asked:?}");
    assert!(own.is_empty() && asked.is_empty());
    // The voice says that sentence sounds later: the word is a person's.
    let later = VoiceSentence {
        request: 1,
        at: 0,
        characters: 46,
        from_ms: 10_000,
        to_ms: Some(13_000),
    };
    let waited = "The little boat waited, and the river went on.";
    let (persons, _) = played("later", waited, Some(false), Some(later));
    println!("the lamp's own is later: {persons:?}");
    assert_eq!(persons.len(), 1);
    // And one far into the words that sounds now is its own.
    let now = VoiceSentence {
        at: 10 * 60,
        from_ms: 500,
        to_ms: Some(3_500),
        ..later
    };
    let far = format!("{}{waited}", format!("{story} ").repeat(10));
    let (own, _) = played("now", &far, Some(false), Some(now));
    println!("the lamp's own, far into its words: {own:?}");
    assert!(own.is_empty());
    let (still, _) = played("still", "", Some(false), None);
    assert!(still.is_empty(), "it rests while the lamp is still");
    let (moving, asked) = played("moving", "", Some(true), None);
    println!("a silent, moving lamp: {moving:?} {asked:?}");
    assert_eq!(moving.len(), 1, "it listens while the lamp moves");
    assert_eq!(asked.len(), usize::from(with_call));
    let (unsaid, _) = played("unsaid", "", None, None);
    assert_eq!(unsaid.len(), 1, "it listens when no one tells of the body");
}

/// Over the lamp's own voice the sound is looked at again once for each word told on `stop/heard`, when it is told, and the
/// look is that word's own (`word_us`). No `pai-sound` runs here, so the log says of each look that it didn't get its sound.
#[test]
#[ignore = "needs the front-end models and a clip: PAI_STOP_MODELS and PAI_STOP_SOUND"]
fn the_second_look_is_of_the_word_that_was_told() {
    let story = "The little boat went slowly down the river to the old mill.";
    let looks = |name: &str| -> Vec<u64> {
        let log = std::fs::read_to_string(log_of(name)).unwrap();
        let _ = std::fs::remove_file(log_of(name));
        log.lines()
            .filter_map(|line| line.split("not looked at again: word_us=").nth(1))
            .map(|rest| rest.split(' ').next().unwrap().parse().unwrap())
            .collect()
    };
    // The lamp's own word, sounding just when the clip does, is told to nobody, and not looked at either.
    let own = "The little boat waited, and the river went on.";
    let now = VoiceSentence {
        request: 1,
        at: 0,
        characters: 46,
        from_ms: 4_500,
        to_ms: Some(7_500),
    };
    let (heard, _) = played("look-own", own, Some(false), Some(now));
    assert!(heard.is_empty(), "{heard:?}");
    assert_eq!(looks("look-own"), Vec::<u64>::new());
    let (heard, _) = played("look", story, Some(false), None);
    assert_eq!(heard.len(), 1);
    assert_eq!(looks("look"), vec![heard[0].0.word_us]);
}
