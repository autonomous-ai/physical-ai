//! `cargo run --release -p pai-sim --example answers_aloud -- DIR BIN CLIPS [SEED] [--part 1/4] [--echo DB [--late MS]]`: every answer
//! the mind writes is spoken, or its end says who stopped it. The real pai-voice, pai-mind, pai-act, pai-gate and
//! pai-controls on one bus, asked aloud: 40 times by the bare name, 40 questions by name, 40 with no name in them, in an
//! order made from the seed. A scene (`made-scene.py`) puts the lines on the bus itself, so it can't show an
//! answer the voice loses; here the voice hears sound and speaks sound.
//!
//! Stood in for: speech to text (the words of the clip that plays), text to speech (a tone as long as the words), both
//! models (scripted), pai-name (`name/heard` as the clip's name ends) and pai-world (one person near, who hasn't turned). CLIPS holds `clips.tsv`, a line for each:
//! `KIND<TAB>FILE.wav<TAB>WORDS`, KIND `bare`, `named` or `unnamed`, 16 kHz mono 16-bit. No key, no speaker, no network.
//!
//! With `pai-hear` in BIN it runs beside the voice on the same sound, and each ask shows what both heard and when.
//!
//! `--echo DB`: the lamp's own sound comes back into its microphone, that much quieter (`--echo -10`).
//!
//! With `pai-sound` in BIN, `pai-sound`, `pai-hear` and `pai-speak` run in the voice's place (docs/hear-and-speak.md).
//!
//! `--over-a-story`: instead, somebody speaks over a story it tells, or taps its head (`answers_aloud/story.rs`).
//!
//! `--turns`: instead, sentences as people say them, and where each line began, paused and ended (`answers_aloud/turns.rs`).
//!
//! Prints a line for each ask and the counts; exits 1 when an answer was lost or none was written.
use pai_bus::Bus;
use pai_model_standin::{Script, Standin};
use pai_msgs::{Audio, NameHeard, Room, SlideState, TalkingTo, WorldState};
use pai_sim::{keys, kit_parts, listen, mic_feed, real_voice, speech, units, units::SpawnPart};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs, io,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[path = "answers_aloud/story.rs"]
mod story;
#[path = "answers_aloud/turns.rs"]
mod turns;

const EACH: usize = 40;
/// How long the lamp may take to begin its answer, and then to end it: past any the voice or the mind gives itself.
const TO_ANSWER: Duration = Duration::from_secs(12);
/// Quiet after an answer, before the next is asked.
const BETWEEN: Duration = Duration::from_millis(1_500);
/// Samples of tone a character of an answer: 15 characters a second, as the lamp's own voice.
const TONE: usize = 24_000 / 15;

/// Where `pai-hear` says its lines while the old voice still hears for the lamp.
const HEAR: &str = "hear2/line";

struct Clip {
    kind: String,
    words: String,
    sound: Vec<u8>,
    /// Its parts after each of which somebody would think that they are done (`|` in the words).
    done: Vec<String>,
    /// Its fourth column.
    note: String,
    /// Its fifth: the sample in the middle of each word. Without it they are spread over its sound.
    at: Vec<usize>,
}

/// The clip that plays.
#[derive(Default)]
struct Playing {
    words: String,
    sound: Vec<i16>,
    at: Vec<usize>,
    /// When its last word was first written: what ends later than this and not than the word itself waited for this
    /// stand-in.
    all_written: Option<Instant>,
}

impl Playing {
    fn of(clip: &Clip) -> Self {
        let samples = clip.sound.chunks_exact(2);
        let samples = samples.map(|two| i16::from_le_bytes([two[0], two[1]]));
        Self {
            words: clip.words.clone(),
            sound: samples.collect(),
            at: clip.at.clone(),
            all_written: None,
        }
    }
}

/// Whoever sends a piece of the clip that plays gets the words said in that piece, as from a real service, whether it
/// asks once or at each pause.
struct Words(Arc<Mutex<Playing>>, bool, usize);

/// Samples of speech, not of the quiet around it.
fn loud(sample: i16) -> bool {
    sample.unsigned_abs() > 1_000
}

/// Where `piece` begins to be loud, and where in `clip` that speech begins and ends; none when it has none of it.
fn place(piece: &[i16], clip: &[i16]) -> Option<(usize, usize, usize)> {
    const ALIKE: usize = 64;
    let find = |part: &[i16]| clip.windows(part.len()).position(|of| of == part);
    let first = piece.iter().position(|sample| loud(*sample))?;
    let last = piece.iter().rposition(|sample| loud(*sample))? + 1;
    let begins = find(&piece[first..(first + ALIKE).min(piece.len())])?;
    let ends = find(&piece[last.saturating_sub(ALIKE)..last])? + ALIKE.min(last);
    Some((first, begins, ends))
}

/// The same by how loud each 10 ms is, for sound that a canceller or a level has changed since the clip.
/// `least`: how many of them there have to be.
fn place_by_loudness(piece: &[i16], clip: &[i16], least: usize) -> Option<(usize, usize, usize)> {
    const FRAME: usize = 160;
    /// As alike as the same words are after the canceller: other words stay under it.
    const ALIKE: f64 = 0.93;
    let levels = |of: &[i16]| -> Vec<f64> {
        of.chunks(FRAME)
            .map(|f| f.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>().sqrt())
            .collect()
    };
    let (piece_at, clip_at) = (levels(piece), levels(clip));
    let most = piece_at.iter().copied().fold(0.0, f64::max);
    let first = piece_at.iter().position(|&l| l > most / 10.0)?;
    let last = piece_at.iter().rposition(|&l| l > most / 10.0)? + 1;
    let said = &piece_at[first..last];
    if said.len() < least || said.len() > clip_at.len() {
        return None;
    }
    let length = |of: &[f64]| of.iter().map(|l| l * l).sum::<f64>().sqrt();
    let alike = |of: &[f64]| {
        let both: f64 = said.iter().zip(of).map(|(a, b)| a * b).sum();
        both / (length(said) * length(of)).max(1.0)
    };
    let of = clip_at.windows(said.len()).map(alike).enumerate();
    let (at, best) = of.max_by(|a, b| a.1.total_cmp(&b.1))?;
    (best > ALIKE).then_some((first * FRAME, at * FRAME, (at + said.len()) * FRAME))
}

impl listen::Recognizer for Words {
    fn words(&self, samples: &[i16]) -> io::Result<String> {
        let mut playing = self.0.lock().unwrap();
        let Playing {
            words,
            sound: clip,
            at,
            all_written,
        } = &mut *playing;
        // A sound with no words in it.
        if words.is_empty() {
            return Ok(String::new());
        }
        let found = place(samples, clip).or_else(|| place_by_loudness(samples, clip, self.2));
        let Some((first, begins, ends)) = found else {
            // With the lamp's own sound in the room, what can't be found may be that: no words of a person's.
            if self.1 {
                return Ok(String::new());
            }
            // Not to be found: most of the clip is all of it.
            let count = |of: &[i16]| {
                of.chunks(320)
                    .filter(|frame| frame.iter().any(|s| loud(*s)))
                    .count()
            };
            let heard = count(samples);
            let most = heard > 0 && heard * 2 >= count(clip);
            if !most {
                return Ok(String::new());
            }
            all_written.get_or_insert_with(Instant::now);
            return Ok(words.clone());
        };
        // The whole piece, also what is too quiet to be found by, holds the words whose middle is in it.
        let known = (begins + samples.len()).saturating_sub(first);
        let within = begins.saturating_sub(first)..known;
        // Else each letter takes as long as the next, and a pause takes none.
        let spoken = |to: usize| clip[..to].iter().filter(|sample| loud(**sample)).count();
        let ends = ends.min(clip.len());
        let (all, spread) = (spoken(clip.len()), spoken(begins)..spoken(ends));
        let letters = words.len();
        let (mut to, mut last) = (0, false);
        let said = words.split(' ').enumerate().filter(|(nth, word)| {
            let middle = (to + word.len() / 2) * all / letters;
            to += word.len() + 1;
            last = at
                .get(*nth)
                .map_or_else(|| spread.contains(&middle), |at| within.contains(at));
            last
        });
        let said = said.map(|(_, word)| word);
        let said = said.collect::<Vec<_>>().join(" ");
        if last {
            all_written.get_or_insert_with(Instant::now);
        }
        Ok(said)
    }
}

/// What was asked of it, and the speech it answers with (`lamp.wav` in CLIPS, 24 kHz): a tone without one.
struct Tone(Arc<Mutex<Vec<String>>>, Vec<i16>);

impl speech::Engine for Tone {
    fn speak(&self, text: &str, out: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        self.0.lock().unwrap().push(text.to_owned());
        thread::sleep(Duration::from_millis(200));
        let tone = |at: usize| {
            if (at / 60).is_multiple_of(2) {
                3_000
            } else {
                -3_000
            }
        };
        let speech = |at: usize| self.1.get(at % self.1.len().max(1)).copied();
        let samples: Vec<u8> = (0..text.chars().count() * TONE)
            .flat_map(|at| speech(at).unwrap_or_else(|| tone(at)).to_le_bytes())
            .collect();
        samples.chunks(4_800).try_for_each(out)
    }
}

/// The room at the microphone: what is said there, and the lamp's own sound come back, as much quieter as `--echo` says.
#[derive(Clone, Default)]
struct RoomSound {
    said: Arc<Mutex<VecDeque<Vec<u8>>>>,
    echo: Arc<Mutex<VecDeque<i16>>>,
    gain: f64,
    /// How late it comes, in samples: a card's queue, the air and the microphone's own.
    late: usize,
}

impl RoomSound {
    /// The speaker's 24 kHz at the microphone's 16 kHz.
    fn plays(&self, bytes: &[u8]) {
        if self.gain == 0.0 {
            return;
        }
        let samples: Vec<f64> = bytes
            .chunks_exact(2)
            .map(|two| f64::from(i16::from_le_bytes([two[0], two[1]])) * self.gain)
            .collect();
        let of_three = |three: &[f64]| [three[0], f64::midpoint(three[1], three[2])];
        let heard = samples.chunks_exact(3).flat_map(of_three);
        let mut echo = self.echo.lock().unwrap();
        if echo.is_empty() {
            echo.extend(std::iter::repeat_n(0, self.late));
        }
        echo.extend(heard.map(|s| s as i16));
    }

    /// Gives `feed` a block each 20 ms.
    fn follow(self, feed: mic_feed::Feed) {
        let began = Instant::now();
        for block in 1_u32.. {
            let said = self.said.lock().unwrap().pop_front();
            let mut said = said.unwrap_or_else(|| vec![0; mic_feed::BLOCK_BYTES]);
            let mut echo = self.echo.lock().unwrap();
            for two in said.chunks_exact_mut(2) {
                let back = echo.pop_front().unwrap_or(0);
                let both = i16::from_le_bytes([two[0], two[1]]).saturating_add(back);
                two.copy_from_slice(&both.to_le_bytes());
            }
            drop(echo);
            feed.give(said);
            thread::sleep(
                (began + mic_feed::PERIOD * block).saturating_duration_since(Instant::now()),
            );
        }
    }
}

/// A WAV file's samples, as bytes.
fn sound_of(file: &Path) -> io::Result<Vec<u8>> {
    let wav = fs::read(file)?;
    let data = wav.windows(4).position(|four| four == b"data");
    let at = data.ok_or_else(|| io::Error::other("no data"))?;
    Ok(wav[at + 8..].to_vec())
}

fn clips(folder: &Path) -> io::Result<Vec<Clip>> {
    fs::read_to_string(folder.join("clips.tsv"))?
        .lines()
        .map(|line| {
            let mut parts = line.split('\t').map(str::to_owned);
            let (Some(kind), Some(file), Some(words)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(io::Error::other(format!("clips.tsv: {line}")));
            };
            Ok(Clip {
                kind,
                words: words.replace('|', " "),
                sound: sound_of(&folder.join(file))?,
                done: words.split('|').map(str::to_owned).collect(),
                note: parts.next().unwrap_or_default(),
                at: parts
                    .next()
                    .iter()
                    .flat_map(|at| at.split(','))
                    .filter_map(|at| at.parse().ok())
                    .collect(),
            })
        })
        .collect()
}

fn private(path: &Path, text: &str) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

/// What is stopped however this ends.
struct Running(Vec<Child>);

impl Running {
    /// How the first of its `last` programs that is over ended.
    fn ended(&mut self, last: usize) -> io::Result<Option<ExitStatus>> {
        for child in self.0.iter_mut().rev().take(last) {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
        }
        Ok(None)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        for child in &mut self.0 {
            // Each leads its own group, and the voice has its workers in it.
            let _ = Command::new("kill")
                .arg("--")
                .arg(format!("-{}", child.id()))
                .stderr(Stdio::null())
                .status();
        }
        thread::sleep(Duration::from_millis(1_500));
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn start(
    program: &Path,
    args: &[String],
    log: &Path,
    set: &mut dyn FnMut(&mut Command),
) -> io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let log = fs::File::create(log)?;
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    set(&mut command);
    command.spawn_part()
}

/// The `n`th answer's sentences.
fn answer(n: usize) -> [String; 2] {
    [
        format!("This is answer {n}."),
        "It has a second sentence.".to_owned(),
    ]
}

/// What the bus said, in order: the topic's messages as JSON, with when they were read.
#[derive(Default)]
struct Told(Mutex<Vec<(Instant, &'static str, Value)>>);

impl Told {
    fn follow(self: &Arc<Self>, bus: &Bus, topic: &'static str) -> io::Result<()> {
        let mut read = bus.subscribe(topic, "answers_aloud")?;
        let told = self.clone();
        thread::spawn(move || {
            loop {
                if let Ok(Some(message)) = read.recv(Duration::from_millis(100))
                    && let Ok(value) = message.json()
                {
                    told.0.lock().unwrap().push((Instant::now(), topic, value));
                }
            }
        });
        Ok(())
    }

    /// The lines of `topic` that were over since `from`: how long after it, and the line.
    fn over(&self, from: Instant, topic: &str) -> Vec<(Duration, Value)> {
        let told = self.0.lock().unwrap();
        told.iter()
            .filter(|(at, of, line)| *at >= from && *of == topic && line["final"] == true)
            .map(|(at, _, line)| (*at - from, line.clone()))
            .collect()
    }

    fn since(&self, from: Instant, topic: &str) -> Vec<Value> {
        let told = self.0.lock().unwrap();
        told.iter()
            .filter(|(at, of, _)| *at >= from && *of == topic)
            .map(|(_, _, value)| value.clone())
            .collect()
    }
}

#[allow(clippy::too_many_lines)]
fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut path = |name: &str| {
        args.next()
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other(name.to_owned()))
    };
    let (dir, bin, folder) = (path("DIR")?, path("BIN")?, path("CLIPS")?);
    let (dir, bin) = (std::path::absolute(dir)?, std::path::absolute(bin)?);
    let rest: Vec<String> = args.collect();
    let mut seed: u64 = rest.first().and_then(|n| n.parse().ok()).unwrap_or(1);
    let part: (usize, usize) = rest
        .iter()
        .position(|arg| arg == "--part")
        .and_then(|at| rest.get(at + 1)?.split_once('/'))
        .and_then(|(at, of)| Some((at.parse::<usize>().ok()?.checked_sub(1)?, of.parse().ok()?)))
        .unwrap_or((0, 1));

    let echo_db: Option<f64> = rest
        .iter()
        .position(|arg| arg == "--echo")
        .and_then(|at| rest.get(at + 1)?.parse().ok());
    let room = RoomSound {
        gain: echo_db.map_or(0.0, |db| 10f64.powf(db / 20.0)),
        late: rest
            .iter()
            .position(|arg| arg == "--late")
            .and_then(|at| rest.get(at + 1)?.parse::<usize>().ok())
            .map_or(0, |ms| ms * 16),
        ..RoomSound::default()
    };

    let turns_alone = rest.iter().any(|arg| arg == "--turns");
    let over_a_story = turns_alone || rest.iter().any(|arg| arg == "--over-a-story");

    // The asks: EACH of a kind, their order from the seed.
    let clips = clips(&folder)?;
    let mut asks = Vec::new();
    for kind in ["paused", "named", "unnamed"] {
        let of: Vec<&Clip> = clips.iter().filter(|clip| clip.kind == kind).collect();
        if of.is_empty() {
            return Err(io::Error::other(format!("no {kind} clip")));
        }
        asks.extend((0..EACH).map(|n| of[n % of.len()]));
    }
    for at in (1..asks.len()).rev() {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        asks.swap(at, (seed >> 33) as usize % (at + 1));
    }
    // One lamp's share of them, when several are run beside each other.
    let asks: Vec<&Clip> = asks.into_iter().skip(part.0).step_by(part.1).collect();

    let bus_root = dir.join("bus");
    fs::create_dir_all(&dir)?;
    units::open(&bus_root)?;
    units::standing_in("pai-name.service", "root");
    units::standing_in("pai-ears.service", "root");
    units::standing_in("pai-world.service", "pai");
    let bus = Bus::new(&bus_root)?;
    let feed = mic_feed::start(&bus)?;

    // The models: each request has the next answer, so no two are alike, and every ask with no name is for the lamp.
    let token = pai_model_standin::fresh_token()?;
    let here = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut turns: Vec<Value> = (1..=asks.len() * 3)
        .map(|n| json!({"first_ms": 400, "every_ms": 30, "say": answer(n).join(" ")}))
        .collect();
    if over_a_story {
        turns = story::turns();
    }
    let script = |value: Value| Script::parse(&value.to_string()).map_err(io::Error::other);
    let mind = Standin::start_at(
        script(json!({"turns": turns}))?,
        here,
        token.clone(),
        Some(dir.join("mind.asked.jsonl")),
    )?;
    // At a pause: they are done once all their words are there, else in the middle. A line that is over is the lamp's.
    let paused = "has just paused";
    let whole = clips.iter().filter(|clip| !clip.words.is_empty());
    let whole = whole.map(|clip| {
        let ends = format!("{}\"", clip.words);
        json!({"first": paused, "ends": ends, "again": true, "first_ms": 200, "say": "done"})
    });
    let mut judged: Vec<Value> = whole.collect();
    if turns_alone {
        judged.splice(0..0, turns::judged(&clips));
    }
    // The end of a sentence that began in another line.
    let rest = asks.iter().filter(|clip| clip.kind == "paused");
    judged.extend(rest.filter_map(|clip| {
        let end: Vec<&str> = clip.words.rsplitn(3, ' ').take(2).collect();
        let end = format!("{} {}\"", end.get(1)?, end[0]);
        Some(json!({"first": paused, "ends": end, "again": true, "first_ms": 200, "say": "done"}))
    }));
    judged.push(json!({"first": paused, "again": true, "first_ms": 200, "say": "middle"}));
    if over_a_story {
        judged.extend(story::judged(&clips));
    }
    // Of the turns nothing is answered: what is looked at is the hearing alone, with no voice of the lamp's in it.
    let whose = if turns_alone { "person" } else { "lamp" };
    judged.push(json!({"again": true, "first_ms": 200, "say": whose}));
    let asked = Standin::start_at(
        script(json!({"model": "lamp-asked", "turns": judged}))?,
        here,
        token.clone(),
        Some(dir.join("asked.asked.jsonl")),
    )?;

    // Speech to text and text to speech.
    let words = Arc::new(Mutex::new(Playing::default()));
    let spoken = Arc::new(Mutex::new(Vec::new()));
    let hears = listen::bind(here)?;
    let speaks = speech::bind(here)?;
    let (hears_at, speaks_at) = (hears.local_addr()?, speaks.local_addr()?);
    let (one, two) = (token.clone(), token.clone());
    let recognizer = Arc::new(Words(
        words.clone(),
        echo_db.is_some(),
        // Less than 0.4 s is no word that could be told from another, but in sentences of words said one by one.
        if turns_alone { 12 } else { 40 },
    ));
    let speech = folder.join("lamp.wav");
    let speech = if speech.exists() {
        sound_of(&speech)?
    } else {
        Vec::new()
    };
    let speech = speech.chunks_exact(2);
    let speech = speech.map(|two| i16::from_le_bytes([two[0], two[1]]));
    let engine = Arc::new(Tone(spoken.clone(), speech.collect()));
    thread::spawn(move || listen::serve(hears, one, recognizer));
    thread::spawn(move || speech::serve(speaks, two, engine));

    // The voice's settings, as pai-sim makes them for the relay, the addresses these ones'.
    let environment = |name: &str| (name == "LAMPOS_VOICE_RELAY_KEY").then(|| token.clone().into());
    let given =
        keys::load_in(&environment, None, &[]).map_err(|refusal| io::Error::other(refusal.0))?;
    let home = real_voice::key_home(&dir, None);
    let setup = real_voice::Setup {
        dir: &dir,
        bin: &bin,
        bus_root: &bus_root,
        model: real_voice::DEFAULT_MODEL,
        speaker: pai_sim::bus_speaker::DEVICE,
        unix_ms: 1,
        home: &home,
    };
    let mut launch = match real_voice::second_route(&given).map_err(io::Error::other)? {
        real_voice::SecondRoute::Relay(relay) => real_voice::prepare_second_relay(&setup, &relay)?,
        real_voice::SecondRoute::Own(_) => return Err(io::Error::other("own keys given")),
    };
    // The voice asks no model of its own here, and takes only an https address for one.
    let settings = json!({
        "llm_base_url": "https://model.invalid",
        "llm_model": "lamp-mind",
        "llm_credential_file": launch.key_home.join("relay.key"),
        "deepseek_base_url": "https://model.invalid",
        "stt_base_url": format!("http://{hears_at}"),
        "tts_provider": "openai",
        "tts_base_url": format!("http://{speaks_at}"),
    });
    private(&launch.key_home.join("second.json"), &settings.to_string())?;
    pai_sim::brain::hand_voice_to_mind(&mut launch.set);
    launch
        .set
        .retain(|(name, _)| name != "PAI_SECOND_SPEECH_MODEL");
    launch.set.extend(real_voice::say_environment(&dir));
    launch.set.extend(real_voice::name_environment());
    launch
        .set
        .push(("PAI_VOICE_LOOPBACK_SERVICES".into(), "on".into()));
    // As the lamp's own unit has it: without it no line is on the bus before it is over.
    launch.set.push(("PAI_EXPRESSION_OUT".into(), "on".into()));

    let mind_settings = dir.join("mind.json");
    let mut own = settings.clone();
    own.as_object_mut()
        .unwrap()
        .retain(|name, _| name.starts_with("llm_"));
    let key = dir.join("mind.token");
    private(&key, &token)?;
    own["llm_credential_file"] = json!(key);
    own["llm_base_url"] = json!(mind.base_url());
    private(&mind_settings, &own.to_string())?;
    let door = dir.join("asked.models");
    private(
        &door,
        &format!("pai-thought lamp-asked {}\n", asked.base_url()),
    )?;

    let mut running = Running(Vec::new());
    let mut controls = pai_sim::controls::launch(&bin, &bus_root, &pai_sim::boot_id())
        .map_err(io::Error::other)?;
    if over_a_story {
        controls = pai_sim::controls::with_pads(controls, &dir)?;
    }
    running.0.push(start(
        &controls.program,
        &controls.args,
        &dir.join("pai-controls.log"),
        &mut |command| {
            command.envs(controls.env.iter().cloned());
        },
    )?);
    for part in [
        kit_parts::gate(&bin, &bus_root, &dir.join("gate")),
        kit_parts::act(&bin, &bus_root),
    ] {
        let part = part.map_err(io::Error::other)?;
        fs::create_dir_all(dir.join("gate"))?;
        running.0.push(start(
            &part.program,
            &part.args,
            &dir.join(format!("{}.log", part.name)),
            &mut |command| {
                command.envs(part.env.iter().copied());
            },
        )?);
    }
    let (parts, missing) = pai_sim::brain::parts(
        &bin,
        &bus_root,
        free_address()?,
        &mind_settings,
        Some(&door),
        &dir,
    );
    if let Some(line) = missing.first() {
        return Err(io::Error::other(line.clone()));
    }
    for part in parts {
        running.0.push(start(
            &part.program,
            &part.args,
            &dir.join(format!("{}.log", part.name)),
            &mut |command| {
                command.envs(part.env.iter().copied());
            },
        )?);
    }

    let told = Arc::new(Told::default());
    let beside = bin.join("pai-hear");
    let in_its_place = bin.join("pai-sound").exists();
    let beside_it = beside.exists() && !in_its_place;
    if beside_it {
        running.0.push(start(
            &beside,
            &[
                "--second-config".into(),
                launch.key_home.join("second.json").display().to_string(),
                // The room's sound as the voice has it here: with no speaker in the room there is no echo to take out.
                "--microphone".into(),
                "mic1".into(),
                "--turn-end".into(),
                bin.display().to_string(),
                "--bus-root".into(),
                bus_root.display().to_string(),
            ],
            &dir.join("pai-hear.log"),
            &mut |_| {},
        )?);
        told.follow(&bus, HEAR)?;
    }
    for topic in [
        "hearing/line",
        "hearing/turn",
        "call/verdict",
        "robot/outcome",
        "voice/now",
        "speaker/played",
    ] {
        told.follow(&bus, topic)?;
    }
    let sound_us = Arc::new(AtomicU64::new(0));
    let counted = sound_us.clone();
    let sound = Arc::new(Mutex::new(Vec::new()));
    let kept = sound.clone();
    let mut speaker = bus.subscribe(Audio::PLAY_TOPIC, "answers_aloud")?;
    let (hears, follows) = (room.clone(), room.clone());
    thread::spawn(move || follows.follow(feed));
    thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = speaker.recv(Duration::from_millis(100))
                && let Ok((_, bytes)) = Audio::split(&message.payload)
                && bytes.iter().any(|byte| *byte != 0)
            {
                hears.plays(bytes);
                let long_us = bytes.len() as u64 / 2 * 1_000_000 / 24_000;
                counted.fetch_add(long_us, Ordering::Relaxed);
                kept.lock().unwrap().push((Instant::now(), long_us));
            }
        }
    });

    // Whose sound `pai-sound` takes each block of the microphone for, where there is something to hear.
    let whose = Arc::new(Mutex::new(Vec::new()));
    let kept = whose.clone();
    let mut heard_by = bus.subscribe("mic2/audio", "answers_aloud")?;
    thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = heard_by.recv(Duration::from_millis(100))
                && let Ok((header, bytes)) = pai_msgs::MicrophoneSound::split(&message.payload)
                && story::audible(bytes)
            {
                kept.lock().unwrap().push((Instant::now(), header.own));
            }
        }
    });

    // How many of the programs just started are the voice.
    let voices = if in_its_place {
        let settings = launch.key_home.join("second.json").display().to_string();
        let root = bus_root.display().to_string();
        let words = |list: &[&str]| list.iter().map(|&word| word.to_owned()).collect();
        let sound = ["--microphone", "bus:mic1", "--speaker", "bus:speaker1"];
        let parts: [(&str, Vec<String>); 3] = [
            ("pai-sound", words(&sound)),
            ("pai-speak", words(&["--config", &settings])),
            (
                "pai-hear",
                words(&[
                    "--second-config",
                    &settings,
                    "--turn-end",
                    &bin.display().to_string(),
                ]),
            ),
        ];
        for (name, mut args) in parts {
            args.extend(["--bus-root".to_owned(), root.clone()]);
            running.0.push(start(
                &bin.join(name),
                &args,
                &dir.join(format!("{name}.log")),
                &mut |_| {},
            )?);
        }
        3
    } else {
        1
    };
    // The end-of-turn model, as the lamp's unit has it, when it is beside the voice.
    if bin.join("pai-turn-end").exists() {
        launch
            .args
            .extend(["--endpoint".into(), "smart-turn-fast".into()]);
    }
    let voice = real_voice::environment(&launch, std::env::vars_os());
    let names = voice.iter().map(|(name, _)| name.to_string_lossy());
    let mut names: Vec<_> = names.filter(|name| name.starts_with("PAI_")).collect();
    names.sort();
    println!("the voice's settings: {}", names.join(" "));
    if !in_its_place {
        running.0.push(start(
            &launch.program,
            &launch.args,
            &dir.join("pai-voice.log"),
            &mut |command| {
                command.env_clear().envs(voice.iter().cloned());
            },
        )?);
    }
    let (log, listens) = if in_its_place {
        (dir.join("pai-sound.log"), "the microphone hears")
    } else {
        (dir.join("pai-voice.log"), "listening_ready")
    };
    let ready = Instant::now();
    while !fs::read_to_string(&log)?.contains(listens) {
        if ready.elapsed() > Duration::from_secs(60) || running.ended(voices)?.is_some() {
            return Err(io::Error::other(format!(
                "the voice did not listen: {}",
                log.display()
            )));
        }
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_secs(3));

    // The room, once a second as pai-world says it: with none the mind asks nobody whom a line was for.
    let mut world = bus.publisher_declared(
        WorldState::TOPIC,
        &WorldState::declaration(),
        WorldState::SOURCE,
    )?;
    thread::spawn(move || {
        for seq in 1_u64.. {
            let now_us = pai_ipc::monotonic_us();
            let view = WorldState {
                people_in_view: 1,
                known_in_view: 0,
                facing_lamp: 0,
                someone_talking: false,
                talking_to: TalkingTo::Unknown,
                voices_recent: 0,
                lamp_last_spoke_ms_ago: None,
                lamp_last_spoke_kind: None,
                conversation_open: false,
                window_left_ms: 0,
                tasks_running: 0,
                privacy: SlideState::Open,
                muted: false,
                quiet_hours: false,
                room: Room::Quiet,
                at_ms: now_us / 1_000,
                seq,
            };
            if let Err(error) = world.publish_json(now_us, &view) {
                eprintln!("world/state: {error}");
            }
            thread::sleep(WorldState::EVERY);
        }
    });

    let mut name = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")?;
    if over_a_story {
        let heard = NameHeard {
            score: 0.97,
            ago_ms: 500,
        };
        let mut lamp = story::Lamp {
            told: &told,
            mind: &mind,
            words: &words,
            room: &room.said,
            sound,
            whose,
            named: &mut || {
                let said = name.publish_json(pai_ipc::monotonic_us(), &heard);
                said.map(drop).map_err(io::Error::other)
            },
            pads: dir.join(pai_sim::controls::PADS),
        };
        let wrong = if turns_alone {
            turns::play(&mut lamp, &clips, part)?
        } else {
            story::play(&mut lamp, &clips, seed, part)?
        };
        keep(&dir, &told)?;
        drop(running);
        std::process::exit(i32::from(wrong > 0));
    }
    let (mut lost, mut written_all, mut none) = (0, 0, 0);
    let (mut answered, mut over) = (0, 0);
    for (number, clip) in asks.iter().enumerate() {
        if let Some(status) = running.ended(voices)? {
            // Not a count: a computer too busy for the voice, or a fault of its own.
            return Err(io::Error::other(format!(
                "the voice ended before ask {}: {status}, its log",
                number + 1
            )));
        }
        let from = Instant::now();
        let (written_before, sound_before) =
            (asked_so_far(&mind), sound_us.load(Ordering::Relaxed));
        *words.lock().unwrap() = Playing::of(clip);
        for (at, block) in clip.sound.chunks_exact(mic_feed::BLOCK_BYTES).enumerate() {
            // "Hey Lamp" is over about 0.7 s in.
            if at == 40 && clip.kind != "unnamed" {
                name.publish_json(
                    pai_ipc::monotonic_us(),
                    &NameHeard {
                        score: 0.97,
                        ago_ms: 500,
                    },
                )?;
            }
            room.said.lock().unwrap().push_back(block.to_vec());
            thread::sleep(
                (from + mic_feed::PERIOD * (at as u32 + 1))
                    .saturating_duration_since(Instant::now()),
            );
        }
        let ended = Instant::now();
        // What the lamp said while they still spoke, or paused.
        let over_ms = (sound_us.load(Ordering::Relaxed) - sound_before) / 1_000;
        // Until every answer written has its end, and the speaker is quiet.
        let says = |value: &Value| value["what"] == "say";
        let mut quiet = (Instant::now(), sound_us.load(Ordering::Relaxed));
        loop {
            thread::sleep(Duration::from_millis(50));
            let sound = sound_us.load(Ordering::Relaxed);
            if sound != quiet.1 {
                quiet = (Instant::now(), sound);
            }
            let answers = written(&mind, written_before).len();
            let ends = told
                .since(from, "robot/outcome")
                .iter()
                .filter(|value| says(value))
                .count();
            if quiet.0.elapsed() > BETWEEN && answers > 0 && ends >= answers {
                break;
            }
            if ended.elapsed() > TO_ANSWER && quiet.0.elapsed() > BETWEEN {
                break;
            }
        }
        let turns = written(&mind, written_before);
        let answers = turns.len();
        let ends: Vec<Value> = told
            .since(from, "robot/outcome")
            .into_iter()
            .filter(says)
            .collect();
        let sound_ms = (sound_us.load(Ordering::Relaxed) - sound_before) / 1_000;
        // Spoken: its end says so and its sound was played. Else its end names who stopped it.
        let spoken = ends.iter().filter(|end| end["outcome"] == "did").count();
        let stopped = ends
            .iter()
            .filter(|end| end["outcome"] != "did" && end["by"].is_string())
            .count();
        // As long as its words take, or it was cut whatever its end says. A block of the speaker's is 10 ms.
        let words = turns.into_iter().flat_map(answer);
        let whole_ms = words.map(|part| part.len()).sum::<usize>() * TONE / 24;
        let played = spoken < answers || sound_ms as usize + 20 >= whole_ms;
        let is_lost = answers > spoken + stopped || !played;
        lost += usize::from(is_lost);
        let whole = ends.last().is_some_and(|end| end["outcome"] == "did") && !is_lost;
        answered += usize::from(whole);
        over += usize::from(over_ms > 0);
        written_all += answers;
        none += usize::from(answers == 0);
        let lines = told.since(from, "hearing/line");
        let heard: Vec<&str> = lines
            .iter()
            .filter(|line| line["final"] == true)
            .filter_map(|line| line["words"].as_str())
            .collect();
        if beside_it {
            let both = ["hearing/line", HEAR].map(|topic| {
                let told = told.over(from, topic);
                let lines = told.iter().map(|(at, line)| {
                    let said_ms = clip.sound.len() / 32;
                    let after_ms = at.as_millis() as i64 - said_ms as i64;
                    json!({"words": line["words"], "after_ms": after_ms, "for_ms": line["sound"]["for_ms"]})
                });
                Value::from(lines.collect::<Vec<_>>())
            });
            println!(
                "BESIDE {}",
                json!({"ask": number + 1, "kind": clip.kind, "said": clip.words, "voice": both[0], "hear": both[1]})
            );
        }
        println!(
            "{} {:3} {:7} heard {heard:?} written {answers} spoken {spoken} stopped {stopped} sound {sound_ms} ms over them {over_ms} ms{}",
            if is_lost { "LOST" } else { "ok  " },
            number + 1,
            clip.kind,
            ends.iter()
                .filter(|end| end["outcome"] != "did")
                .map(|end| format!(" [{} why {} by {}]", end["outcome"], end["why"], end["by"]))
                .collect::<String>()
        );
    }
    println!(
        "{} asked, {answered} answered whole at the end, {over} with the lamp over them; {written_all} answers written, {lost} asks with an answer lost, {none} with none written",
        asks.len()
    );
    keep(&dir, &told)?;
    drop(running);
    std::process::exit(i32::from(lost > 0 || none > 0))
}

/// What the bus said, kept beside the run.
fn keep(dir: &Path, told: &Told) -> io::Result<()> {
    fs::write(
        dir.join("told.jsonl"),
        told.0
            .lock()
            .unwrap()
            .iter()
            .map(|(_, topic, value)| format!("{}\n", json!({"topic": topic, "value": value})))
            .collect::<String>(),
    )
}

/// How often the scripted model was asked for an answer.
fn asked_so_far(mind: &Standin) -> usize {
    let asked = mind.asked();
    asked.iter().filter(|asked| asked.turn.is_some()).count()
}

/// The turns after `before` whose answer the mind took. It thinks ahead at a pause, and asks again as soon as it knows
/// more, more words or that it was cut off: an ask whose words the next one goes on with was for nobody to hear.
fn written(mind: &Standin, before: usize) -> Vec<usize> {
    let words = |asked: &pai_model_standin::Asked| -> Option<String> {
        let messages = asked.body["messages"].as_array()?;
        let last = messages.iter().rfind(|message| message["role"] == "user")?;
        let words = last["content"].as_str()?;
        Some(words.trim_end_matches([',', '.', '?', '!']).to_owned())
    };
    let asked = mind.asked();
    let turns = asked
        .iter()
        .filter_map(|asked| Some((asked.turn? + 1, words(asked)?)));
    let turns: Vec<_> = turns.filter(|(turn, _)| *turn > before).collect();
    let next = turns.iter().skip(1).map(Some).chain([None]);
    let kept = turns
        .iter()
        .zip(next)
        .filter(|(this, next)| next.is_none_or(|next| !next.1.starts_with(&this.1)));
    kept.map(|(this, _)| this.0).collect()
}

fn free_address() -> io::Result<SocketAddr> {
    std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()
}
