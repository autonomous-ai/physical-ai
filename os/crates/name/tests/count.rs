//! `pai-name` counted by its own part of the work: each name its model finds
//! has its first sign told at once, and is told once when it is over;
//! the lamp's own words never.
//!
//!     PAI_NAME_MODELS=DIR PAI_NAME_CLIPS=DIR \
//!         cargo test -p pai-name --test count -- --ignored --nocapture
//!
//! The clips are 16 kHz, one channel, 16 bits, WAV, one name each, listed in a
//! `lines.tsv` of `file …`. Each is played to the real program, as the lamp
//! runs it, on a bus of its own, 3 s apart. What the model finds in that very
//! sound is worked out beside it, so a name the model misses is no fault of
//! the program's: how well the model hears is counted elsewhere.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Audio, NameHeard, SpeakerPlayed, VoiceSaying, VoiceState};
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
    said::Hearings,
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Samples in a block of 20 ms, as the voice says them.
const BLOCK: usize = 320;
const GAP: usize = 3 * 16_000;
/// Told no later than this after the block that has the model sure of it.
const AT_ONCE_US: u64 = 200_000;
/// Where `pai-mind` takes a hearing for the name by itself. What is one at that bar is worked out by
/// [`Hearings`], which the program doesn't use.
const SURE: f32 = 0.9;
const STEP_MS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
enum While {
    Rests,
    /// What is left of the lamp's voice lies under the name.
    Talks,
    /// Its motors do.
    Dances,
    /// The name is the lamp's own word, and its sentence sounds just then.
    SaysIt,
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn clips(folder: &Path) -> Vec<Vec<i16>> {
    let lines = std::fs::read_to_string(folder.join("lines.tsv")).unwrap();
    let clip = |line: &str| {
        let bytes = std::fs::read(folder.join(line.split('\t').next().unwrap())).unwrap();
        bytes[44..]
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect()
    };
    lines.lines().skip(1).map(clip).collect()
}

/// What lies under the names, at `at`: a voice's hum that comes and goes, or a
/// motor's whine. Made up, and quiet, as after the canceller.
fn beside(doing: While, at: usize) -> f64 {
    let s = at as f64 / 16_000.0;
    let tone = |hz: f64| (s * hz * std::f64::consts::TAU).sin();
    match doing {
        While::Talks => {
            let syllable = (s * 4.0 * std::f64::consts::PI).sin().abs();
            90.0 * syllable * (tone(140.0) + 0.6 * tone(280.0) + 0.4 * tone(700.0))
        }
        While::Dances => 60.0 * (tone(310.0) + 0.5 * tone(930.0)) * (0.6 + 0.4 * tone(1.5)),
        While::Rests | While::SaysIt => 0.0,
    }
}

/// The blocks at which the model is first sure of a name in `sound`. A clip has one name: what is found
/// again within a second is the same word. With each, the surest it was of it.
fn found(models: &Path, model: &Path, sound: &[i16]) -> Vec<(usize, f32)> {
    let hearer = Hearer::load_with_name(models, Some(model))
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .unwrap();
    let (mut hearer, mut hearings) = (Quiet::new(hearer), Hearings::new(SURE));
    let began = Instant::now();
    let mut found: Vec<(usize, f32)> = Vec::new();
    for (at, block) in sound.chunks(BLOCK).enumerate() {
        let now = began + Duration::from_millis(20 * at as u64);
        for score in hearer.hear(block).unwrap().scores {
            hearings.score(score.name, now);
            let another = found.last().is_none_or(|(last, _)| at - last > 50);
            if hearings.rising(now).is_some() && another {
                found.push((at, 0.0));
            }
            if let Some((began, best)) = found.last_mut()
                && at - *began <= 50
            {
                *best = best.max(score.name);
            }
        }
        hearings.tick(now);
    }
    found
}

/// Plays the clips to the program while the lamp does `doing`: how many names
/// the model finds in them, what the program did wrong with those, and how
/// long after its block each first sign was told, in microseconds.
fn count(
    models: &Path,
    model: &Path,
    clips: &[Vec<i16>],
    doing: While,
    part: usize,
) -> (usize, Vec<String>, Vec<u64>) {
    let (mut sound, mut begins) = (Vec::new(), Vec::new());
    for clip in clips {
        sound.extend(vec![0i16; GAP]);
        begins.push(sound.len() / BLOCK);
        sound.extend(clip);
        sound.extend(vec![0i16; (BLOCK - sound.len() % BLOCK) % BLOCK]);
    }
    sound.extend(vec![0i16; GAP / 2]);
    for (at, sample) in sound.iter_mut().enumerate() {
        *sample = (f64::from(*sample) + beside(doing, at)) as i16;
    }
    let finds = found(models, model, &sound);

    let root = std::env::temp_dir().join(format!("pn-{}-{doing:?}{part}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut heard = bus
        .subscribe_typed(NameHeard::TOPIC, "test", NameHeard::TYPE)
        .unwrap();
    macro_rules! says {
        ($topic:expr, $of:ty) => {
            bus.publisher_declared($topic, &<$of>::declaration(), "voice")
                .unwrap()
        };
    }
    let mut microphone = says!("mic2/audio", Audio);
    let mut playout = says!(SpeakerPlayed::TOPIC, SpeakerPlayed);
    let mut state = says!(VoiceState::TOPIC, VoiceState);
    let mut sentences = says!(VoiceSaying::TOPIC, VoiceSaying);
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-name"))
            .args(["--models", models.to_str().unwrap()])
            .args(["--name-model", model.to_str().unwrap()])
            .args(["--microphone", "mic2", "--least", "0.5", "--step-ms", "10"])
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(20);
    while bus.subscribers("mic2/audio").unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-name never listened");
        std::thread::sleep(Duration::from_millis(10));
    }
    let speaks = matches!(doing, While::Talks | While::SaysIt);
    if speaks {
        let speaking = serde_json::json!({"state": "speaking"});
        state.publish_json(monotonic_us(), &speaking).unwrap();
    }
    // By the program's own stamps, and when each block really went out: a busy
    // machine that sends late is no lateness of the program's.
    let (start, start_us) = (Instant::now(), monotonic_us());
    let (mut signs, mut told, mut sent) = (Vec::new(), Vec::new(), Vec::new());
    // Told from its first weak sign, and again as it gets surer: here from where it is sure.
    let (mut sure, mut surest) = (false, Vec::new());
    for (at, block) in sound.chunks(BLOCK).enumerate() {
        while let Some(wait) = Duration::from_millis(20 * at as u64).checked_sub(start.elapsed()) {
            let Some(message) = heard.recv(wait).unwrap() else {
                continue;
            };
            let name = message.parse::<NameHeard>().unwrap();
            let was = sure;
            sure = name.score >= SURE;
            match (sure, name.rising) {
                (true, true) if !was => signs.push(message.header.at_us),
                (true, false) => {
                    told.push(message.header.at_us);
                    surest.push((message.header.at_us, name.score));
                }
                _ => {}
            }
            sure &= name.rising;
        }
        if speaks {
            // An answer for each clip, whose one sentence begins with it.
            let request = begins.partition_point(|&begin| begin <= at) as u64 + 1;
            if at == 0 || begins.contains(&at) {
                let text = match doing {
                    While::SaysIt => "Hey Lamp.",
                    _ => "The little boat went slowly down the river.",
                };
                let sentence = VoiceSaying {
                    private_read: false,
                    of: format!("clip-{request}"),
                    at: 0,
                    words: text.into(),
                    from: 0,
                    to: (request > 1).then(|| {
                        clips[request as usize - 2].len() as u64
                            * u64::from(Audio::SPEAKER_SAMPLE_RATE)
                            / 16_000
                    }),
                };
                sentences.publish_json(monotonic_us(), &sentence).unwrap();
            }
            let piece_us = start_us + 20_000 * at as u64;
            let step = u64::from(Audio::SPEAKER_SAMPLE_RATE) / 50;
            let begin = if request == 1 {
                0
            } else {
                begins[request as usize - 2]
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

    let since = |us: u64| us.saturating_sub(start_us) as f64 / 1e6;
    let (mut wrong, mut took) = (Vec::new(), Vec::new());
    if doing == While::SaysIt {
        let own = |at: &u64| format!("its own name told at {:.2} s", since(*at));
        return (finds.len(), signs.iter().map(own).collect(), took);
    }
    for (n, (find, best)) in finds.iter().enumerate() {
        let due = sent[*find];
        let next = finds.get(n + 1).map_or(u64::MAX, |&(next, _)| sent[next]);
        let its = surest.iter().filter(|(at, _)| (due..next).contains(at));
        let said = its.map(|&(_, score)| score).fold(0.0, f32::max);
        if said + 0.001 < *best {
            wrong.push(format!(
                "the name at {:.2} s: told {said}, was {best}",
                since(due)
            ));
        }
        let of_it = |told: &mut Vec<u64>| {
            let is = |&at: &u64| at + 20_000 >= due && at + 20_000 < next && at < due + 3_000_000;
            let of_it: Vec<u64> = told.iter().copied().filter(|at| is(at)).collect();
            told.retain(|at| !is(at));
            of_it
        };
        let (sign, whole) = (of_it(&mut signs), of_it(&mut told));
        match (&sign[..], whole.len()) {
            (&[sign], 1) if sign.saturating_sub(due) <= AT_ONCE_US => {
                took.push(sign.saturating_sub(due));
            }
            (&[sign], 1) => wrong.push(format!(
                "the name at {:.2} s told only after {} ms",
                since(due),
                sign.saturating_sub(due) / 1000
            )),
            (signs, whole) => wrong.push(format!(
                "the name at {:.2} s: {} first signs, told {whole} times",
                since(due),
                signs.len()
            )),
        }
    }
    wrong.extend(
        signs
            .iter()
            .chain(&told)
            .map(|&at| format!("told at {:.2} s with no name there", since(at))),
    );
    (finds.len(), wrong, took)
}

#[test]
#[ignore = "needs the front-end models and the clips: PAI_NAME_MODELS and PAI_NAME_CLIPS"]
fn each_name_its_model_finds_is_told_once_and_at_once_and_its_own_never() {
    let folder =
        |name: &str| PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("{name}")));
    let (models, clips) = (folder("PAI_NAME_MODELS"), clips(&folder("PAI_NAME_CLIPS")));
    // The repository's model, which no lamp runs (its SOURCE.md): what is counted here is the program's telling, not the hearing.
    let model = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../models/name/name.onnx")
        .canonicalize()
        .unwrap();
    let mut bad = 0;
    for doing in [While::Rests, While::Talks, While::Dances, While::SaysIt] {
        // Two parts at the same time, one kind after the other, so that the
        // programs don't take the machine from each other.
        let (mut names, mut wrong, mut took) = (0, Vec::new(), Vec::new());
        std::thread::scope(|scope| {
            let runs: Vec<_> = clips
                .chunks(clips.len().div_ceil(2).max(1))
                .enumerate()
                .map(|(part, some)| {
                    let (models, model) = (&models, &model);
                    scope.spawn(move || count(models, model, some, doing, part))
                })
                .collect();
            for run in runs {
                let (found, bad, times) = run.join().unwrap();
                names += found;
                wrong.extend(bad);
                took.extend(times);
            }
        });
        println!(
            "{doing:?}: played {}, found by the model {names}, right {}, slowest {:?} ms {wrong:?}",
            clips.len(),
            names.saturating_sub(wrong.len()),
            took.iter().max().map(|us| us / 1000)
        );
        bad += wrong.len();
        assert!(names > 0, "nothing to count while the lamp {doing:?}");
    }
    assert_eq!(bad, 0);
}
