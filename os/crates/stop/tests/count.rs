//! `pai-stop` counted by its own part of the work: what its model finds is
//! told once, at once, while the lamp talks, is cut, dances or moves, and the
//! lamp's own word never.
//!
//!     PAI_STOP_MODELS=DIR PAI_STOP_CLIPS=DIR \
//!         cargo test -p pai-stop --test count -- --ignored --nocapture
//!
//! The clips are 16 kHz, one channel, 16 bits, WAV, one stop word each, with a
//! `lines.tsv` of `file seconds word_start word_end …`. Each is played to the
//! real program on a bus of its own, 3 s apart. What the model finds in that
//! very sound is worked out beside it, so a word the model misses is no fault
//! of the program's: how well the model hears is counted elsewhere.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Audio, BodyPosture, SkillEvent, SpeakerPlayed, StopHeard, VoiceSaying, VoiceState};
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{
    LEAST, LEAST_OVER_A_MOVE, LEAST_OVER_ITS_VOICE, MODEL, Once, STEP_MS, speech::Speech as Speaks,
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Samples in a block of 20 ms, as the voice says them.
const BLOCK: usize = 320;
/// Quiet before each clip, longer than the model looks back and than the
/// program holds off after a word.
const GAP: usize = 3 * 16_000;
/// Told no later than this after the block that has the model sure of it.
const AT_ONCE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq)]
enum While {
    Talks,
    /// Its voice falls silent as the person begins.
    IsCut,
    Dances,
    Moves,
    /// The word is the lamp's: its sentence with that word sounds just then.
    SaysIt,
}

impl While {
    fn bar(self) -> f32 {
        match self {
            Self::Talks | Self::IsCut | Self::SaysIt => LEAST_OVER_ITS_VOICE,
            Self::Dances => LEAST_OVER_A_MOVE,
            Self::Moves => LEAST,
        }
    }
}

struct Clip {
    samples: Vec<i16>,
    /// The middle of its word, in ms from its beginning.
    word_ms: u64,
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn clips(folder: &Path) -> Vec<Clip> {
    let lines = std::fs::read_to_string(folder.join("lines.tsv")).unwrap();
    let clip = |line: &str| {
        let row: Vec<&str> = line.split('\t').collect();
        let second = |at: usize| row[at].parse::<f64>().unwrap();
        let bytes = std::fs::read(folder.join(row[0])).unwrap();
        Clip {
            samples: bytes[44..]
                .chunks_exact(2)
                .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
                .collect(),
            word_ms: ((second(2) + second(3)) * 500.0) as u64,
        }
    };
    lines.lines().skip(1).map(clip).collect()
}

/// The blocks at which the model finds a word in `sound`, with speech beside
/// it, under `bar`.
fn found(models: &Path, sound: &[i16], bar: f32) -> Vec<usize> {
    let hearer = Hearer::load_stop(models, MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .unwrap();
    let (mut hearer, mut speaks, mut once) = (Quiet::new(hearer), Speaks::new(), Once::default());
    let began = Instant::now();
    let mut found = Vec::new();
    for (at, block) in sound.chunks(BLOCK).enumerate() {
        speaks.hear(block, None);
        for score in hearer.hear(block).unwrap().scores {
            let score = if speaks.spoke() { score.name } else { 0.0 };
            if once.score(score, bar, began + Duration::from_millis(20 * at as u64)) {
                found.push(at);
            }
        }
    }
    found
}

/// Plays the clips to the program while the lamp does `doing`: how many words
/// the model finds in them, what the program did wrong with those, and how
/// long after its block each was told.
fn count(
    models: &Path,
    clips: &[Clip],
    doing: While,
    name: &str,
) -> (usize, Vec<String>, Vec<Duration>) {
    let (mut sound, mut begins) = (Vec::new(), Vec::new());
    for clip in clips {
        sound.extend(vec![0i16; GAP]);
        begins.push(sound.len() / BLOCK);
        sound.extend(&clip.samples);
        sound.extend(vec![0i16; (BLOCK - sound.len() % BLOCK) % BLOCK]);
    }
    sound.extend(vec![0i16; GAP / 2]);
    let finds = found(models, &sound, doing.bar());

    let root = std::env::temp_dir().join(format!("pstopn-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut stops = bus
        .subscribe_typed(StopHeard::TOPIC, "test", StopHeard::TYPE)
        .unwrap();
    macro_rules! says {
        ($topic:expr, $of:ty, $who:expr) => {
            bus.publisher_declared($topic, &<$of>::declaration(), $who)
                .unwrap()
        };
    }
    let mut microphone = says!(Audio::OVER_VOICE_TOPIC, Audio, "voice");
    let mut playout = says!(SpeakerPlayed::TOPIC, SpeakerPlayed, "voice");
    let mut state = says!(VoiceState::TOPIC, VoiceState, "voice");
    let mut sentences = says!(VoiceSaying::TOPIC, VoiceSaying, "voice");
    let mut posture = says!(BodyPosture::TOPIC, BodyPosture, "posture");
    let mut skills = says!(SkillEvent::TOPIC, SkillEvent, "skills");
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-stop"))
            .args(["--models", models.to_str().unwrap()])
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(20);
    while bus.subscribers(Audio::OVER_VOICE_TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-stop never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    if doing == While::Dances {
        let event = serde_json::json!({"skill": "dance", "stage": "answered", "why": "asked", "allowed": true});
        skills.publish_json(monotonic_us(), &event).unwrap();
    }
    let speaks = matches!(doing, While::Talks | While::IsCut | While::SaysIt);
    let (start, start_us) = (Instant::now(), monotonic_us());
    // By the program's own stamp, and when each block really went out: a busy
    // machine that sends late is no lateness of the program's.
    let (mut told, mut sent): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
    let mut was_speaking = None;
    for (at, block) in sound.chunks(BLOCK).enumerate() {
        let due = Duration::from_millis(20 * at as u64);
        while let Some(wait) = due.checked_sub(start.elapsed()) {
            if let Some(message) = stops.recv(wait).unwrap() {
                told.push(message.header.at_us);
            }
        }
        // The clip this block is of, or of the second before it.
        let clip = begins.partition_point(|&begin| begin <= at + 50);
        if speaks {
            let within = clip > 0 && at >= begins[clip - 1];
            let over = clip > 0 && at >= begins[clip - 1] + 100;
            let sounds = doing != While::IsCut || !within || over;
            if was_speaking.replace(sounds) != Some(sounds) {
                let is = if sounds { "speaking" } else { "listening" };
                state
                    .publish_json(monotonic_us(), &serde_json::json!({"state": is}))
                    .unwrap();
            }
            // An answer for each clip, begun a second before it.
            let request = clip as u64 + 1;
            if at == 0 || begins.contains(&(at + 50)) {
                let text = match doing {
                    While::SaysIt => "Now please stop again, and go on.",
                    _ => "The little boat went slowly down the river.",
                };
                let sentence = VoiceSaying {
                    warns: false,
                    private_read: false,
                    of: format!("clip-{request}"),
                    at: 0,
                    words: text.into(),
                    from: 0,
                    to: (doing == While::SaysIt && clip > 0).then(|| {
                        (1_000 + clips[clip - 1].word_ms)
                            * 33
                            * u64::from(Audio::SPEAKER_SAMPLE_RATE)
                            / 13_000
                    }),
                };
                sentences.publish_json(monotonic_us(), &sentence).unwrap();
            }
            if sounds {
                let piece_us = start_us + 20_000 * at as u64;
                let step = u64::from(Audio::SPEAKER_SAMPLE_RATE) / 50;
                let begin = if clip == 0 {
                    0
                } else {
                    begins[clip - 1].saturating_sub(50)
                };
                let from = (at - begin) as u64 * step;
                let piece = SpeakerPlayed {
                    of: Some(format!("clip-{request}")),
                    from,
                    to: from + step,
                    start_us: piece_us,
                    end_us: piece_us + 20_000,
                    level: 0.5,
                    coming: vec![],
                    ended: None,
                };
                playout.publish_json(monotonic_us(), &piece).unwrap();
            }
        }
        if at % 25 == 0 {
            let moving = matches!(doing, While::Dances | While::Moves);
            let body = serde_json::json!({"stand": "standing", "share": 100,
                "aim": {"yaw_rad": 0.0, "pitch_rad": 0.0}, "moving": moving,
                "at_us": monotonic_us()});
            posture.publish_json(monotonic_us(), &body).unwrap();
        }
        let header = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: at as u64,
        };
        let bytes: Vec<u8> = block
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        sent.push(monotonic_us());
        microphone
            .publish_bytes(
                monotonic_us(),
                Audio::ENCODING,
                &header.block(&bytes).unwrap(),
            )
            .unwrap();
    }
    let _ = std::fs::remove_dir_all(&root);
    let late = |(at, &us): (usize, &u64)| us.saturating_sub(start_us + 20_000 * at as u64);
    let latest = sent.iter().enumerate().map(late).max().unwrap_or(0);
    assert!(
        latest < 500_000,
        "this machine is too busy to count on: a block went out {} ms late",
        latest / 1000
    );
    let since = |us: u64| Duration::from_micros(us.saturating_sub(start_us));

    let (mut wrong, mut took) = (Vec::new(), Vec::new());
    if doing == While::SaysIt {
        wrong.extend(
            told.iter()
                .map(|&at| format!("its own word told at {:.2?}", since(at))),
        );
        return (finds.len(), wrong, took);
    }
    for find in &finds {
        let due_us = sent[*find];
        let due = since(due_us);
        let mut of_it: Vec<Duration> = Vec::new();
        told.retain(|&at| {
            // The program's steps may lie up to one beside those worked out here.
            let is = at + STEP_MS as u64 * 1000 >= due_us && at < due_us + 2_000_000;
            if is {
                of_it.push(Duration::from_micros(at.saturating_sub(due_us)));
            }
            !is
        });
        match of_it[..] {
            [once] if once <= AT_ONCE => took.push(once),
            [once] => wrong.push(format!("told only after {once:.2?}")),
            [] => wrong.push(format!("the word at {due:.2?} was never told")),
            _ => wrong.push(format!(
                "the word at {due:.2?} was told {} times",
                of_it.len()
            )),
        }
    }
    wrong.extend(
        told.iter()
            .map(|&at| format!("told at {:.2?} with no word there", since(at))),
    );
    (finds.len(), wrong, took)
}

#[test]
#[ignore = "needs the front-end models and the clips: PAI_STOP_MODELS and PAI_STOP_CLIPS"]
fn what_its_model_finds_is_told_once_and_at_once_and_its_own_words_never() {
    let folder =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("{name}")));
    let (models, clips) = (folder("PAI_STOP_MODELS"), clips(&folder("PAI_STOP_CLIPS")));
    let all = [
        While::Talks,
        While::IsCut,
        While::Dances,
        While::Moves,
        While::SaysIt,
    ];
    // Each kind in two parts at the same time, on a bus of its own; one kind
    // after the other, so that the programs don't take the machine from each other.
    let part = clips.len().div_ceil(2).max(1);
    let kind = |doing: While| {
        std::thread::scope(|scope| {
            let runs: Vec<_> = clips
                .chunks(part)
                .enumerate()
                .map(|(n, some)| {
                    let models = &models;
                    scope.spawn(move || count(models, some, doing, &format!("{doing:?}{n}")))
                })
                .collect();
            runs.into_iter()
                .map(|run| (doing, run.join().unwrap()))
                .collect::<Vec<_>>()
        })
    };
    let results: Vec<_> = all.into_iter().flat_map(kind).collect();
    let mut bad = 0;
    for doing in all {
        let of_it = || {
            results
                .iter()
                .filter(|(is, _)| *is == doing)
                .map(|(_, result)| result)
        };
        let words: usize = of_it().map(|(found, _, _)| found).sum();
        let wrong: Vec<&String> = of_it().flat_map(|(_, wrong, _)| wrong).collect();
        let slowest = of_it().flat_map(|(_, _, took)| took).max();
        println!(
            "{doing:?}: played {}, found by the model {words}, right {}, slowest {slowest:.0?} {wrong:?}",
            clips.len(),
            words.saturating_sub(wrong.len())
        );
        bad += wrong.len();
        assert!(words > 0, "nothing to count while the lamp {doing:?}");
    }
    assert_eq!(bad, 0);
}
