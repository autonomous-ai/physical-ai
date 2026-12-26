//! `--over-a-story`: the lamp tells a story, and four seconds in somebody says "stop", asks it something, hums without
//! words, speaks to somebody else, or taps its head. What came of the story and of what was said over it.
use super::{Clip, TONE, Told, asked_so_far};
use pai_model_standin::Standin;
use pai_sim::mic_feed;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// The kinds of clip that are said over it. A tap has no clip.
const SAID: [&str; 4] = ["stop", "question", "hum", "others"];
const TAP: &str = "tap";
/// How often each is played.
const EACH: usize = 6;
/// Of the story, before anybody does anything.
const INTO_IT: Duration = Duration::from_secs(4);
/// No sound for this long: nothing more comes.
const OVER: Duration = Duration::from_secs(6);
/// The longest a story may take with all that happens in it.
const MOST: Duration = Duration::from_secs(60);

const STORY: [&str; 6] = [
    "Once there was an owl who was afraid of the dark.",
    "Each evening it sat by the window of a small house and looked at the light inside.",
    "One night the light went out, and the owl heard somebody cry.",
    "It flew in at the window and sat down beside the bed.",
    "The two of them told each other what they could hear until the morning came.",
    "Since then neither of them has been afraid of the dark.",
];

/// The scripted mind's answers: the story whenever one is asked for, and a short one to all else.
pub fn turns() -> Vec<Value> {
    vec![
        json!({"when": "tell me a story", "again": true, "first_ms": 400, "every_ms": 30, "say": STORY.join(" ")}),
        json!({"again": true, "first_ms": 400, "every_ms": 30, "say": ANSWER}),
    ]
}
const ANSWER: &str = "That is a short answer.";

/// Whom the scripted judge takes a line said over the story to be for, before its answer to any other.
pub fn judged(clips: &[Clip]) -> Vec<Value> {
    let others = clips.iter().filter(|clip| clip.kind == "others");
    others
        .filter_map(|clip| {
            // By its last words: over the lamp's own voice the stand-in that writes them loses a short first one.
            let last: Vec<&str> = clip.words.rsplitn(3, ' ').take(2).collect();
            let ends = format!("{} {}\"", last.get(1)?, last[0]);
            Some(json!({"ends": ends, "again": true, "first_ms": 200, "say": "person"}))
        })
        .collect()
}

/// When a block was heard, and whether it was taken for the lamp's own.
type Whose = (Instant, Option<bool>);

/// What the run needs of the lamp it plays on.
pub struct Lamp<'a> {
    pub told: &'a Told,
    pub mind: &'a Standin,
    /// The words and the sound of the clip that plays.
    pub words: &'a Mutex<(String, Vec<i16>)>,
    pub room: &'a Mutex<VecDeque<Vec<u8>>>,
    /// What the speaker played, when it was read and how long it is in microseconds.
    pub sound: Arc<Mutex<Vec<(Instant, u64)>>>,
    /// The microphone's blocks with sound in them, after the canceller: when, and whether each was taken for the
    /// lamp's own.
    pub whose: Arc<Mutex<Vec<Whose>>>,
    /// Says `name/heard`.
    pub named: &'a mut dyn FnMut() -> io::Result<()>,
    /// The file that names the pads touched now.
    pub pads: PathBuf,
}

impl Lamp<'_> {
    pub fn say(&mut self, clip: &Clip) -> io::Result<()> {
        let samples = clip.sound.chunks_exact(2);
        let samples = samples.map(|two| i16::from_le_bytes([two[0], two[1]]));
        *self.words.lock().unwrap() = (clip.words.clone(), samples.collect());
        let from = Instant::now();
        for (at, block) in clip.sound.chunks_exact(mic_feed::BLOCK_BYTES).enumerate() {
            if at == 40 && clip.words.starts_with("Hey Lamp") {
                (self.named)()?;
            }
            self.room.lock().unwrap().push_back(block.to_vec());
            let next = from + mic_feed::PERIOD * (at as u32 + 1);
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        Ok(())
    }

    /// The sound of the lamp's between the two, in milliseconds.
    fn sounded(&self, from: Instant, to: Instant) -> u64 {
        let sound = self.sound.lock().unwrap();
        let within = sound.iter().filter(|(at, _)| (from..to).contains(at));
        within.map(|(_, us)| us).sum::<u64>() / 1_000
    }

    fn last_sound(&self) -> Option<Instant> {
        self.sound.lock().unwrap().last().map(|(at, _)| *at)
    }

    /// Until the lamp has been silent for [`OVER`], or [`MOST`] is over.
    fn until_over(&self, from: Instant) {
        while from.elapsed() < MOST {
            thread::sleep(Duration::from_millis(100));
            let last = self.last_sound().map_or(from, |at| at.max(from));
            if last.elapsed() > OVER {
                return;
            }
        }
    }
}

/// Whether there is something to hear in `bytes`: louder than -50 dBFS.
pub fn audible(bytes: &[u8]) -> bool {
    let samples = bytes.chunks_exact(2);
    let square = |two: &[u8]| (f64::from(i16::from_le_bytes([two[0], two[1]])) / 32_768.0).powi(2);
    let long = samples.len().max(1) as f64;
    samples.map(square).sum::<f64>() / long > 1e-5
}

/// The longest time without sound that began since `from` and was followed by more, and when it began.
fn silence(sound: &[(Instant, u64)], from: Instant) -> Option<(Instant, Duration)> {
    let both = sound.windows(2).filter(|two| two[1].0 > from);
    both.map(|two| (two[0].0, two[1].0 - two[0].0))
        .max_by_key(|(_, long)| *long)
}

/// How long `parts` take to say, in milliseconds.
fn long(parts: &[&str]) -> u64 {
    (parts.iter().map(|part| part.len()).sum::<usize>() * TONE / 24) as u64
}

/// Plays them all, a line for each; how many went wrong.
pub fn play(lamp: &mut Lamp, clips: &[Clip], seed: u64, part: (usize, usize)) -> io::Result<usize> {
    let of = |kind: &str| -> Vec<&Clip> { clips.iter().filter(|clip| clip.kind == kind).collect() };
    let story = of("story");
    let Some(ask) = story.first() else {
        return Err(io::Error::other("no story clip"));
    };
    // One of each kind in turn, so each part has as many of each.
    let mut plays: Vec<(&str, Option<&Clip>)> = Vec::new();
    for round in 0..EACH {
        for kind in SAID {
            let clips = of(kind);
            let at = (round + seed as usize) % clips.len().max(1);
            let clip = clips.get(at).copied();
            plays.push((
                kind,
                Some(clip.ok_or_else(|| io::Error::other(format!("no {kind} clip")))?),
            ));
        }
        plays.push((TAP, None));
    }
    let (mut wrong, mut count) = (0, 0);
    for (number, (kind, clip)) in plays.into_iter().enumerate() {
        if number % part.1 != part.0 {
            continue;
        }
        let from = Instant::now();
        lamp.say(ask)?;
        // Until it is so far into the story.
        while lamp.sounded(from, Instant::now()) < INTO_IT.as_millis() as u64 {
            if from.elapsed() > MOST {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let asked = asked_so_far(lamp.mind);
        let over_it = Instant::now();
        if let Some(clip) = clip {
            lamp.say(clip)?;
        } else {
            fs::write(&lamp.pads, "head-2")?;
            thread::sleep(Duration::from_millis(150));
            fs::write(&lamp.pads, "none")?;
        }
        let done = Instant::now();
        lamp.until_over(done);
        let ends: Vec<Value> = lamp.told.since(from, "robot/outcome");
        let ends: Vec<Value> = ends
            .into_iter()
            .filter(|end| end["what"] == "say")
            .collect();
        let first = ends.first().cloned().unwrap_or_default();
        let whole = first["outcome"] == "did";
        let after = &ends[ends.len().min(1)..];
        // An answer of no words is silence, as the mind means it after a stop.
        let answers = |end: &&Value| end["outcome"] == "did" && end["heard"] != 0;
        let answered = after.iter().filter(answers).count();
        let sound_ms = lamp.sounded(from, Instant::now());
        let story_ms = long(&STORY);
        let sound = lamp.sound.lock().unwrap().clone();
        let gap = silence(&sound, over_it);
        let stopped_ms = match (whole, gap) {
            (false, None) => lamp.last_sound().map(|at| at.max(over_it) - over_it),
            (false, Some((at, long))) if long > Duration::from_millis(300) => {
                Some(at.max(over_it) - over_it)
            }
            (false, _) => lamp.last_sound().map(|at| at.max(over_it) - over_it),
            (true, _) => None,
        };
        let right = match kind {
            // It ends there, and nothing more is said.
            "stop" | TAP => {
                // By a person, and not taken back for another reason.
                !whole && first["by"] == "person" && answered == 0
            }
            // It ends there, and the question has its answer.
            "question" => !whole && first["by"] == "person" && answered == 1,
            // It goes on where it stopped, all of it once, and answers nobody.
            _ => whole && after.is_empty() && sound_ms.abs_diff(story_ms) < 500,
        };
        count += 1;
        wrong += usize::from(!right);
        let whose = lamp.whose.lock().unwrap();
        let taken = |own| {
            let over = whose.iter().filter(|(at, _)| (over_it..done).contains(at));
            over.filter(|(_, of)| *of == own).count()
        };
        println!(
            "{} {:3} {kind:8} story {} why {} by {}, silent after {:?} ms, longest silence {} ms, then answered {answered}, asked the mind {} more, sound {sound_ms} of the story's {story_ms} ms, said for {} ms, heard as theirs {} blocks, as its own {}, not known {}",
            if right { "ok   " } else { "WRONG" },
            number + 1,
            first["outcome"],
            first["why"],
            first["by"],
            stopped_ms.map(|long| long.as_millis()),
            gap.map_or(0, |(_, long)| long.as_millis()),
            asked_so_far(lamp.mind) - asked,
            (done - over_it).as_millis(),
            taken(Some(false)),
            taken(Some(true)),
            taken(None),
        );
    }
    println!("{count} stories spoken over, {wrong} went wrong");
    Ok(wrong)
}
