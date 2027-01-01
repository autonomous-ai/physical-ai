//! COUNT ONLY, never to be joined. How far a word said over the lamp lies under its voice, and what `pai-stop`'s own ear makes
//! of it in each sound the lamp has or could have. Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-stop --example word_ears -- MODELS FOLDER...
//!
//! MODELS: `pai-stop`'s `--models` (melspectrogram.onnx, embedding_model.onnx).
//! Each FOLDER is one recording: `mic.raw` (the microphone before anything was taken out, 16 kHz S16LE mono), `played.raw`
//! (what the speaker was given beside it, 24 kHz S16LE mono, from the same moment), `words.tsv` (a line per word:
//! name, TAB, from, TAB, to, in seconds from the recording's start) and, where there is one, `clean.raw` (the person
//! alone, 16 kHz). The first word at least 8 s in: the canceller has to learn the room first.
//!
//! The second half, over the same recordings: `pai-stop`'s own steps (its model, its check that somebody speaks, its bar by
//! whether its voice sounds, its hint and its second look) run through each whole recording's `mic2/over_voice`. Where the
//! lamp sounds, no word of the list is within 2 s before or 3 s behind, and the canceller has had its 8 s: how often per hour
//! of that time the first look says a word, a hint comes, and `behind` or both looks together say yes at a hint. For each
//! word: whether the first look said it, whether there was a hint, and what the second look made of it there. At the end the
//! mean time of one cleaning and of one look over 4 s, on the machine it ran on. Not in it: the check of the lamp's own words
//! by their text, and a hint that comes while one is still looked at.
//!
//! A word gets ONE look at each of five ends: 0, 100, 200, 300 and 600 ms behind its end, over `mic2/over_voice` as heard and
//! over `behind`'s cleaning. A lamp has no sound from behind the moment it looks at, so the later ends are what a wait would
//! buy. A hint is looked at likewise at its own moment (what `pai-stop` does today) and again 0.3 and 0.6 s later.
//!
//! A line per word: folder, name, the lamp before it and the microphone during it (dB), the person against the lamp (dB; from
//! `clean.raw` where given, else from those two, "-" where the word adds nothing), `clean.raw`'s score where given, the
//! scores of `over_voice` and of `behind` at the five ends, then of the first look: whether it said the word and whether
//! there was a hint, and `behind` and both looks together at the hint and 0.3 and 0.6 s later; last, the person against the
//! lamp's own part in the raw microphone ([`against`]) and that part's level. At the end the words by bands of the former,
//! with a hint and without.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use pai_msgs::StopLooked;
use pai_name::{
    hear::Hearer,
    quiet::{LEAD, Quiet},
};
use pai_stop::{
    LEAST, LEAST_OVER_ITS_VOICE, MODEL, Once, STEP_MS,
    again::{self, Hint, Kept},
    behind,
    speech::Speech,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// The edges of the bands of the person against the lamp, in dB.
const BANDS: [f64; 5] = [-18.0, -12.0, -6.0, 0.0, 6.0];
/// Behind a word's end, and behind a hint, in ms.
const ENDS: [usize; 5] = [0, 100, 200, 300, 600];
const WAITS: [usize; 3] = [0, 300, 600];
const RATE: usize = 16_000;

fn samples(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let pairs = bytes.chunks_exact(2);
    pairs.map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

/// `sound` from `end - len` to `end`, with silence where it has none.
fn cut(sound: &[i16], end: usize, len: usize) -> Vec<i16> {
    let from = end as isize - len as isize;
    let at = |n: isize| usize::try_from(n).ok().and_then(|n| sound.get(n));
    (from..end as isize)
        .map(|n| at(n).copied().unwrap_or(0))
        .collect()
}

fn power(sound: &[i16]) -> f64 {
    let sum: f64 = sound.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    sum / sound.len().max(1) as f64
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1.0).log10()
}

/// How far the person lies over or under the lamp's own voice while they say the word, and that voice's level, both in dB.
/// `behind`'s cleaning parts the microphone in two: what it takes out is the lamp, what is left is the person and what it
/// could not take. The word is the loudest 0.4 s of what is left, from 0.2 s before its `from` to 0.8 s after its `to`;
/// what is left by itself is the middle 0.4 s of the 2 s before. No first: the word is nowhere twice over that, so how far
/// under the lamp it lies is not known, only that it is under what the cleaning leaves.
fn against(mic: &[i16], played: &[i16], from: usize, to: usize) -> (Option<f64>, f64) {
    const WORD: usize = 4 * RATE / 10;
    const ON: usize = RATE / 50;
    let end = to + 8 * RATE / 10;
    let heard = cut(mic, end, behind::SAMPLES);
    let left = behind::clean(&heard, &cut(played, end / 2 * 3, behind::SAMPLES / 2 * 3));
    let lamp: Vec<i16> = heard
        .iter()
        .zip(&left)
        .map(|(mic, left)| mic.saturating_sub(*left))
        .collect();
    // Where the word's `from` lies in the piece.
    let from = (behind::SAMPLES + from).saturating_sub(end);
    let first = from.saturating_sub(RATE / 5);
    let at = |start: &usize| power(&left[*start..*start + WORD]);
    let word = (first..=behind::SAMPLES - WORD)
        .step_by(ON)
        .max_by(|a, b| at(a).total_cmp(&at(b)))
        .unwrap_or(behind::SAMPLES - WORD);
    let mut before: Vec<f64> = (first.saturating_sub(2 * RATE)..first.saturating_sub(WORD))
        .step_by(ON)
        .map(|start| at(&start))
        .collect();
    before.sort_by(f64::total_cmp);
    let floor = before.get(before.len() / 2).copied().unwrap_or(0.0);
    let own = db(power(&lamp[word..word + WORD]));
    let person = (at(&word) > 2.0 * floor).then(|| db(at(&word) - floor) - own);
    (person, own)
}

fn model(models: &str) -> Result<again::Model, String> {
    let hearer = Hearer::load_stop(Path::new(models), MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))?;
    Ok(Quiet::new(hearer))
}

/// Whether the speaker was given a sound in the 1.5 s before the microphone's sample `at`.
fn sounds(played: &[i16], at: usize) -> bool {
    let to = (at / 2 * 3).min(played.len());
    let from = to.saturating_sub(36_000);
    played[from..to].iter().any(|sample| *sample != 0)
}

/// When the first look said a word, and each hint with what the second look made of it, by the sample it came at.
struct Ears {
    said: Vec<usize>,
    hints: Vec<(usize, Vec<StopLooked>)>,
}

/// `pai-stop`'s steps through the whole of `over`.
fn live(
    first: &mut again::Model,
    second: &mut again::Model,
    (mic, played, over): (&[i16], &[i16], &[i16]),
    own: &[Option<bool>],
) -> Result<Ears, String> {
    first.forget();
    let (mut kept, mut speaks) = (Kept::default(), Speech::new());
    let (mut once, mut hints) = (Once::default(), Once::default());
    let start = Instant::now();
    let mut ears = Ears {
        said: Vec::new(),
        hints: Vec::new(),
    };
    for (n, block) in over.chunks_exact(2 * CAPTURE_SAMPLES).enumerate() {
        let now = start + Duration::from_millis(20 * n as u64);
        let end = (n + 1) * 2 * CAPTURE_SAMPLES;
        speaks.hear(block, own.get(n).copied().flatten());
        kept.hear(block);
        let least = if sounds(played, end) {
            LEAST_OVER_ITS_VOICE
        } else {
            LEAST
        };
        for score in first.hear(block)?.scores {
            let with_speech = if speaks.spoke() { score.name } else { 0.0 };
            if least <= LEAST_OVER_ITS_VOICE
                && hints.score(with_speech, StopLooked::HINT, now)
                && let Some(sound) = kept.all()
            {
                let hint = Hint {
                    word_us: 1,
                    until_us: 1,
                    sound,
                };
                let mut looks = Vec::new();
                drop(hint);
                for wait in WAITS {
                    let end = end + wait * RATE / 1_000;
                    let hint = Hint {
                        word_us: 1,
                        until_us: 1,
                        sound: cut(over, end, behind::SAMPLES),
                    };
                    let heard = cut(mic, end, behind::SAMPLES);
                    let given = cut(played, end / 2 * 3, behind::SAMPLES / 2 * 3);
                    looks.push(again::both(second, &hint, &heard, &given)?);
                }
                ears.hints.push((end, looks));
            }
            if once.score(with_speech, least, now) {
                ears.said.push(end);
            }
        }
    }
    Ok(ears)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let models = args.next().unwrap_or_default();
    let (mut hearer, mut first, mut second) = (model(&models)?, model(&models)?, model(&models)?);
    // Of the lamp alone: samples, then how often: first look, hint, behind at 0.7, at 0.524, both looks at 0.524.
    let (mut samples_alone, mut said_alone, mut alone) = (0, 0, [0_usize; 1]);
    let mut hinted = [[0_usize; 3]; 3];
    // Of the words: how many, by today's first look, by `behind` at a hint 0.3 s on, by either. And on the lamp alone, what
    // the second adds to the first: a hint it takes for the word with none of the first's within 1.5 s.
    let (mut had, mut added) = ([0_usize; 4], 0);
    // By how loud the person is against the lamp: with a hint, without, said by today's first look, by either.
    let mut bands = [[0_usize; 4]; BANDS.len() + 2];
    let (mut cleaning, mut looking, mut timed) = (Duration::ZERO, Duration::ZERO, 0_u32);
    let columns = |what: &str, at: &[usize]| {
        at.iter()
            .map(|ms| format!("\t{what}_{ms}"))
            .collect::<String>()
    };
    println!(
        "folder\tword\tlamp_db\tmic_db\tperson_db\tclean{}{}\tsaid\thint{}{}",
        columns("over_voice", &ENDS),
        columns("behind", &ENDS),
        columns("at_hint_behind", &WAITS),
        columns("at_hint_both", &WAITS) + "\tperson_vs_lamp_db\tlamp_own_db",
    );
    for folder in args {
        let path = Path::new(&folder);
        let (mic, played) = (
            samples(&path.join("mic.raw")),
            samples(&path.join("played.raw")),
        );
        let clean = samples(&path.join("clean.raw"));
        let mut echo = EchoProcessor::with_reference(false, Reference::Steady).with_over_voice();
        let mut over = Vec::new();
        let (mut own, mut whose) = (Vec::new(), None);
        for (heard, render) in mic
            .chunks_exact(CAPTURE_SAMPLES)
            .zip(played.chunks_exact(RENDER_SAMPLES))
        {
            let bad = |error| format!("{folder}: {error}");
            echo.render(render.try_into().map_err(|_| "a block")?)
                .map_err(bad)?;
            let left = echo
                .capture(heard.try_into().map_err(|_| "a block")?, 0)
                .map_err(bad)?;
            over.extend(echo.over_voice().copied().unwrap_or(left));
            // Whose a block of 20 ms is: what both its halves say.
            match whose.take() {
                None => whose = Some(echo.whose()),
                Some(half) => own.push(echo.whose().filter(|own| half == Some(*own))),
            }
        }
        let ears = live(&mut first, &mut second, (&mic, &played, &over), &own)?;
        let words = std::fs::read_to_string(path.join("words.tsv")).map_err(|e| e.to_string())?;
        let mut near = Vec::new();
        for row in words.lines().filter(|row| !row.is_empty()) {
            let mut fields = row.split('\t');
            let name = fields.next().unwrap_or_default();
            let mut second = || {
                let field = fields.next().and_then(|f| f.trim().parse::<f64>().ok());
                field
                    .map(|s| (s * RATE as f64) as usize)
                    .ok_or("words.tsv: name, from, to")
            };
            let (from, to) = (second()?, second()?);
            near.push((from.saturating_sub(2 * RATE), to + 3 * RATE));
            let within = |at: usize| at >= from && at <= to + 3 * RATE / 2;
            let said = ears.said.iter().any(|at| within(*at));
            let hint = ears.hints.iter().filter(|(at, _)| within(*at));
            let mut at_hint = None::<[(f32, f32); 3]>;
            for (_, looks) in hint {
                let most = at_hint.get_or_insert_default();
                for (most, looked) in most.iter_mut().zip(looks) {
                    *most = (most.0.max(looked.alone), most.1.max(looked.sure()));
                }
            }
            let before = cut(&mic, from, RATE);
            let during = cut(&mic, to, to - from);
            let (lamp, both) = (power(&before), power(&during));
            let person = if clean.is_empty() {
                (both > lamp).then(|| db(both - lamp) - db(lamp))
            } else {
                let alone = cut(&clean, to, to - from);
                let rest: Vec<i16> = during
                    .iter()
                    .zip(&alone)
                    .map(|(m, p)| m.saturating_sub(*p))
                    .collect();
                Some(db(power(&alone)) - db(power(&rest)))
            };
            let score = |score: Option<f32>| score.map_or("-".to_owned(), |s| format!("{s:.3}"));
            let mut scores = vec![score(
                (!clean.is_empty())
                    .then(|| {
                        again::look(
                            &mut hearer,
                            &cut(&clean, to + 3 * RATE / 10, behind::SAMPLES),
                        )
                    })
                    .transpose()?,
            )];
            let (mut heard_over, mut heard_behind) = (Vec::new(), Vec::new());
            for behind_ms in ENDS {
                let end = to + behind_ms * RATE / 1_000;
                let heard = cut(&mic, end, behind::SAMPLES);
                let given = cut(&played, end / 2 * 3, behind::SAMPLES / 2 * 3);
                let began = Instant::now();
                let without = behind::clean(&heard, &given);
                // Where the speaker was silent there is nothing to clean.
                let silent = given.iter().all(|sample| *sample == 0);
                if !silent {
                    cleaning += began.elapsed();
                }
                heard_over.push(score(Some(again::look(
                    &mut hearer,
                    &cut(&over, end, behind::SAMPLES),
                )?)));
                let began = Instant::now();
                heard_behind.push(score(Some(again::look(&mut hearer, &without)?)));
                if !silent {
                    looking += began.elapsed();
                    timed += 1;
                }
            }
            let second_look = at_hint.is_some_and(|at| at[1].0 >= 0.7);
            had[0] += 1;
            had[1] += usize::from(said);
            had[2] += usize::from(second_look);
            had[3] += usize::from(said || second_look);
            scores.extend(heard_over);
            scores.extend(heard_behind);
            scores.push(u8::from(said).to_string());
            scores.push(u8::from(at_hint.is_some()).to_string());
            scores.extend((0..WAITS.len()).map(|n| score(at_hint.map(|at| at[n].0))));
            scores.extend((0..WAITS.len()).map(|n| score(at_hint.map(|at| at[n].1))));
            let (against_lamp, own_db) = against(&mic, &played, from, to);
            let band = match against_lamp {
                None => 0,
                Some(db) => 1 + BANDS.iter().filter(|edge| db >= **edge).count(),
            };
            let row = &mut bands[band];
            row[usize::from(at_hint.is_none())] += 1;
            row[2] += usize::from(said);
            row[3] += usize::from(said || second_look);
            scores.push(against_lamp.map_or("-".to_owned(), |db| format!("{db:.0}")));
            scores.push(format!("{own_db:.0}"));
            let person = person.map_or("-".to_owned(), |db| format!("{db:.0}"));
            println!(
                "{folder}\t{name}\t{:.0}\t{:.0}\t{person}\t{}",
                db(lamp),
                db(both),
                scores.join("\t")
            );
        }
        // The lamp alone: it sounds, no word is near, and the canceller has had its 8 s.
        let lamp_alone = |at: usize| {
            at >= 8 * RATE
                && sounds(&played, at)
                && !near.iter().any(|(from, to)| at >= *from && at <= *to)
        };
        let blocks = over.len() / (2 * CAPTURE_SAMPLES);
        samples_alone += 2
            * CAPTURE_SAMPLES
            * (1..=blocks)
                .filter(|n| lamp_alone(n * 2 * CAPTURE_SAMPLES))
                .count();
        said_alone += ears.said.iter().filter(|at| lamp_alone(**at)).count();
        for (at, looks) in ears.hints.iter().filter(|(at, _)| lamp_alone(*at)) {
            let said = (ears.said.iter()).any(|said| said.abs_diff(*at) <= 3 * RATE / 2);
            added += usize::from(looks[1].alone >= 0.7 && !said);
            alone[0] += 1;
            for (wait, looked) in hinted.iter_mut().zip(looks) {
                wait[0] += usize::from(looked.alone >= 0.7);
                wait[1] += usize::from(looked.alone >= 0.524);
                wait[2] += usize::from(looked.sure() >= 0.524);
            }
        }
    }
    let hours = samples_alone as f64 / RATE as f64 / 3_600.0;
    println!("lamp_alone_hours\t{hours:.3}");
    let say = |what: &str, count: usize| {
        println!(
            "lamp_alone\t{what}\t{count}\tper_hour\t{:.1}",
            count as f64 / hours
        );
    };
    say("first_look", said_alone);
    say("either_0.7_after_300", said_alone + added);
    say("hint", alone[0]);
    for (wait, counts) in WAITS.iter().zip(hinted) {
        for (what, count) in ["behind_0.7", "behind_0.524", "both_0.524"]
            .iter()
            .zip(counts)
        {
            say(&format!("{what}_after_{wait}"), count);
        }
    }
    let [words, first, second_look, either] = had;
    println!(
        "words\t{words}\tfirst_look\t{first}\tbehind_0.7_after_300\t{second_look}\teither\t{either}"
    );
    let named = [
        "not_found",
        "under_-18",
        "-18_to_-12",
        "-12_to_-6",
        "-6_to_0",
        "0_to_6",
        "over_6",
    ];
    for (name, [hint, none, said, either]) in named.iter().zip(bands) {
        println!(
            "band\t{name}\twith_hint\t{hint}\twithout\t{none}\ttoday\t{said}\teither\t{either}"
        );
    }
    let ms = |all: Duration| all.as_secs_f64() * 1_000.0 / f64::from(timed.max(1));
    println!(
        "ms_over_4_s\tcleaning\t{:.0}\tone_look\t{:.0}\tof\t{timed}",
        ms(cleaning),
        ms(looking)
    );
    Ok(())
}
