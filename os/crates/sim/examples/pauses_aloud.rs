//! `cargo run --release -p pai-sim --example pauses_aloud -- DIR BIN CLIPS [SEED] [--part 1/4]`: when a line ends,
//! counted from its last word, with the real pai-voice (its end-of-turn model too), pai-mind, pai-act, pai-gate and
//! pai-controls on one bus. Made from Hear 2's `answers_aloud`. CLIPS holds `clips.tsv`, a line for each ask:
//! `KIND<TAB>FILE.wav|WORDS<TAB>SECONDS<TAB>FILE.wav|WORDS ...`: what is said, each part after that much silence,
//! 16 kHz mono 16-bit.
//!
//! Stood in for: speech to text (a part's words, to whoever sent its sound), text to speech (a tone as long as the
//! words), the models (scripted: words that a part breaks off with are "middle", all others "done"; every line is for
//! the lamp), pai-name (`name/heard` as "Hey Lamp" ends) and pai-world (one person near). No key, no speaker, no
//! network.
//!
//! Prints a line for each ask and, for each kind, how long after the last word its line ended and its answer began.
use pai_bus::Bus;
use pai_model_standin::{Script, Standin};
use pai_msgs::{Audio, NameHeard, Room, SlideState, TalkingTo, WorldState};
use pai_sim::{keys, kit_parts, listen, mic_feed, real_voice, speech, units, units::SpawnPart};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Quiet after an answer, before the next is asked.
const BETWEEN: Duration = Duration::from_millis(1_500);
/// Samples of tone a character of an answer: 15 characters a second, as the lamp's own voice.
const TONE: usize = 24_000 / 15;

/// A part of an ask: its sound and its words.
struct Part {
    words: String,
    sound: Vec<u8>,
}

struct Clip {
    kind: String,
    parts: Vec<Part>,
    /// The silence before each part, the first's none.
    gaps: Vec<f64>,
}

/// How loud each 20 ms is.
fn loudness(samples: &[i16]) -> Vec<f64> {
    let power = |frame: &[i16]| frame.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    samples
        .chunks_exact(320)
        .map(|frame| (power(frame) / 320.0).sqrt())
        .collect()
}

fn samples(bytes: &[u8]) -> Vec<i16> {
    let two = bytes.chunks_exact(2);
    two.map(|two| i16::from_le_bytes([two[0], two[1]]))
        .collect()
}

/// How alike two runs of loudness go, -1 to 1.
fn alike(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 1e-9, 1e-9);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma).powi(2);
        bb += (y - mb).powi(2);
    }
    ab / (aa.sqrt() * bb.sqrt())
}

/// The parts of the ask being said, their words and how loud they go: what is heard has a part's words when it holds
/// its sound, as a real service hears it.
struct Words(Arc<Mutex<Vec<Said>>>);

/// A part's words and how loud they go.
type Said = (String, Vec<f64>);

/// An ask as it went: in one line, whole; when that line ended and when its answer began, from the last word.
type Went = (bool, Option<f64>, Option<f64>);

impl listen::Recognizer for Words {
    fn words(&self, samples: &[i16]) -> io::Result<String> {
        let heard = loudness(samples);
        let holds = |part: &[f64]| {
            // Its beginning may have been cut a little by the voice.
            let part = &part[part.len() / 6..];
            heard
                .windows(part.len())
                .map(|at| alike(at, part))
                .fold(-1.0, f64::max)
                > 0.8
        };
        let parts = self.0.lock().unwrap();
        let said = parts.iter().filter(|(_, loud)| holds(loud));
        let words: Vec<&str> = said.map(|(words, _)| words.as_str()).collect();
        Ok(words.join(" "))
    }
}

/// One address for the judge's two questions: at a pause it is asked for "done" or "middle", else whom a line was for.
fn door(pause: SocketAddr, whom: SocketAddr) -> io::Result<SocketAddr> {
    let door = TcpListener::bind("127.0.0.1:0")?;
    let at = door.local_addr()?;
    let through = move |mut asks: TcpStream| -> io::Result<()> {
        let (mut head, mut block) = (Vec::new(), [0; 16 * 1024]);
        let length = |head: &[u8]| {
            let end = head.windows(4).position(|four| four == b"\r\n\r\n")?;
            let text = String::from_utf8_lossy(&head[..end]).to_lowercase();
            let length = text
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .map_or(0, |n| n.trim().parse().unwrap_or(0));
            Some(end + 4 + length)
        };
        while length(&head).is_none_or(|whole| head.len() < whole) {
            match asks.read(&mut block)? {
                0 => return Ok(()),
                n => head.extend_from_slice(&block[..n]),
            }
        }
        let paused = String::from_utf8_lossy(&head).contains("middle");
        let mut model = TcpStream::connect(if paused { pause } else { whom })?;
        model.write_all(&head)?;
        io::copy(&mut model, &mut asks)?;
        Ok(())
    };
    thread::spawn(move || {
        for asks in door.incoming().flatten() {
            thread::spawn(move || through(asks));
        }
    });
    Ok(at)
}

struct Tone(Arc<Mutex<Vec<String>>>);

impl speech::Engine for Tone {
    fn speak(&self, text: &str, out: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        self.0.lock().unwrap().push(text.to_owned());
        thread::sleep(Duration::from_millis(200));
        let samples: Vec<u8> = (0..text.chars().count() * TONE)
            .flat_map(|at| if at / 60 % 2 == 0 { 3_000i16 } else { -3_000 }.to_le_bytes())
            .collect();
        samples.chunks(4_800).try_for_each(out)
    }
}

fn clips(folder: &Path) -> io::Result<Vec<Clip>> {
    let bad = |line: &str| io::Error::other(format!("clips.tsv: {line}"));
    let part = |line: &str, of: &str| {
        let (file, words) = of.split_once('|').ok_or_else(|| bad(line))?;
        let wav = fs::read(folder.join(file))?;
        let at = wav.windows(4).position(|four| four == b"data");
        Ok::<_, io::Error>(Part {
            words: words.to_owned(),
            sound: wav[at.ok_or_else(|| bad(line))? + 8..].to_vec(),
        })
    };
    let read = |line: &str| {
        let mut of = line.split('\t');
        let kind = of.next().ok_or_else(|| bad(line))?.to_owned();
        let mut clip = Clip {
            kind,
            parts: vec![part(line, of.next().ok_or_else(|| bad(line))?)?],
            gaps: vec![0.0],
        };
        while let (Some(gap), Some(next)) = (of.next(), of.next()) {
            clip.gaps.push(gap.parse().map_err(|_| bad(line))?);
            clip.parts.push(part(line, next)?);
        }
        Ok(clip)
    };
    let text = fs::read_to_string(folder.join("clips.tsv"))?;
    text.lines().map(read).collect()
}

fn private(path: &Path, text: &str) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

/// What is stopped however this ends.
struct Running(Vec<Child>);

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

    // Every ask, in an order made from the seed.
    let clips = clips(&folder)?;
    let mut asks: Vec<&Clip> = clips.iter().collect();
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
    let turns: Vec<Value> = (1..=asks.len() * 3)
        .map(|n| json!({"first_ms": 400, "every_ms": 30, "say": format!("This is answer {n}. It has a second sentence.")}))
        .collect();
    let script = |value: Value| Script::parse(&value.to_string()).map_err(io::Error::other);
    let mind = Standin::start_at(
        script(json!({"turns": turns}))?,
        here,
        token.clone(),
        Some(dir.join("mind.asked.jsonl")),
    )?;
    // 0.3 s to its one word, as the real one takes. A part that more follows, or that breaks off, is "middle".
    let judge = |turns: Vec<Value>, name: &str| {
        let script = script(json!({"model": "lamp-asked", "turns": turns}))?;
        let record = Some(dir.join(format!("{name}.asked.jsonl")));
        Standin::start_at(script, here, token.clone(), record)
    };
    let whom = judge(
        vec![json!({"again": true, "first_ms": 300, "say": "lamp"})],
        "whom",
    )?;
    let broken = clips.iter().filter(|clip| {
        let words = &clip.parts.last().unwrap().words;
        clip.parts.len() > 1 && clip.kind != "called" || !words.ends_with(['.', '?', '!'])
    });
    let mut pause: Vec<Value> = broken
        .map(|clip| format!("said: \"{}\"", clip.parts[0].words))
        .map(|cut| json!({"when": cut, "again": true, "first_ms": 300, "say": "middle"}))
        .collect();
    pause.push(json!({"again": true, "first_ms": 300, "say": "done"}));
    let pause = judge(pause, "pause")?;
    let asked = door(pause.address(), whom.address())?;

    // Speech to text and text to speech.
    let words = Arc::new(Mutex::new(Vec::new()));
    let spoken = Arc::new(Mutex::new(Vec::new()));
    let hears = listen::bind(here)?;
    let speaks = speech::bind(here)?;
    let (hears_at, speaks_at) = (hears.local_addr()?, speaks.local_addr()?);
    let (one, two) = (token.clone(), token.clone());
    let recognizer = Arc::new(Words(words.clone()));
    let engine = Arc::new(Tone(spoken.clone()));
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
        &format!(
            "pai-thought lamp-asked {}\n",
            whom.base_url()
                .replace(&whom.address().to_string(), &asked.to_string())
        ),
    )?;

    let mut running = Running(Vec::new());
    let controls = pai_sim::controls::launch(&bin, &bus_root, &pai_sim::boot_id())
        .map_err(io::Error::other)?;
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
    for topic in [
        "hearing/line",
        "hearing/turn",
        "call/pause",
        "call/verdict",
        "robot/outcome",
        "voice/now",
    ] {
        told.follow(&bus, topic)?;
    }
    let sound_us = Arc::new(AtomicU64::new(0));
    let counted = sound_us.clone();
    let mut speaker = bus.subscribe(Audio::PLAY_TOPIC, "answers_aloud")?;
    thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = speaker.recv(Duration::from_millis(100))
                && let Ok((_, bytes)) = Audio::split(&message.payload)
                && bytes.iter().any(|byte| *byte != 0)
            {
                counted.fetch_add(
                    bytes.len() as u64 / 2 * 1_000_000 / 24_000,
                    Ordering::Relaxed,
                );
            }
        }
    });

    // As the lamp's own unit starts it.
    launch.args.extend(
        ["--endpoint", "smart-turn-fast", "--call-wait-ms", "2000"].map(std::convert::Into::into),
    );
    let voice = real_voice::environment(&launch, std::env::vars_os());
    running.0.push(start(
        &launch.program,
        &launch.args,
        &dir.join("pai-voice.log"),
        &mut |command| {
            command.env_clear().envs(voice.iter().cloned());
        },
    )?);
    let ready = Instant::now();
    while !fs::read_to_string(dir.join("pai-voice.log"))?.contains("listening_ready") {
        if ready.elapsed() > Duration::from_secs(60)
            || running.0.last_mut().unwrap().try_wait()?.is_some()
        {
            return Err(io::Error::other("the voice did not listen: pai-voice.log"));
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
    let mut counts: std::collections::BTreeMap<String, Vec<Went>> =
        std::collections::BTreeMap::new();
    for (number, clip) in asks.iter().enumerate() {
        if let Some(status) = running.0.last_mut().unwrap().try_wait()? {
            return Err(io::Error::other(format!(
                "the voice ended before ask {}: {status}, pai-voice.log",
                number + 1
            )));
        }
        let from = Instant::now();
        let written_before = written(&mind);
        *words.lock().unwrap() = clip
            .parts
            .iter()
            .map(|part| (part.words.clone(), loudness(&samples(&part.sound))))
            .collect();
        let mut block_at = 0;
        let give = |block: &[u8], block_at: &mut u32| {
            feed.give(block.to_vec());
            *block_at += 1;
            thread::sleep(
                (from + mic_feed::PERIOD * *block_at).saturating_duration_since(Instant::now()),
            );
        };
        // When the last loud sound of each part was over.
        let mut over = Vec::new();
        for (at, (part, gap)) in clip.parts.iter().zip(&clip.gaps).enumerate() {
            for _ in 0..(gap * 50.0) as u32 {
                give(&[0; mic_feed::BLOCK_BYTES], &mut block_at);
            }
            let blocks: Vec<&[u8]> = part.sound.chunks_exact(mic_feed::BLOCK_BYTES).collect();
            let loud = loudness(&samples(&part.sound));
            let last = loud.iter().rposition(|loud| *loud > 300.0).unwrap_or(0);
            for (n, block) in blocks.iter().enumerate() {
                // "Hey Lamp" is over about 0.7 s in.
                if n == 40 && at == 0 && part.words.starts_with("Hey Lamp") {
                    let heard = NameHeard {
                        score: 0.97,
                        ago_ms: 500,
                    };
                    name.publish_json(pai_ipc::monotonic_us(), &heard)?;
                }
                give(block, &mut block_at);
                if n == last {
                    over.push(Instant::now());
                }
            }
        }
        let ended = *over.last().unwrap();
        // Until its answer is over and the speaker is quiet; whatever comes, 16 s.
        let mut began = None;
        let mut quiet = (Instant::now(), sound_us.load(Ordering::Relaxed));
        while ended.elapsed() < Duration::from_secs(16) {
            thread::sleep(Duration::from_millis(10));
            let sound = sound_us.load(Ordering::Relaxed);
            if sound != quiet.1 {
                quiet = (Instant::now(), sound);
                began.get_or_insert_with(|| ended.elapsed().as_secs_f64());
            }
            if quiet.0.elapsed() > BETWEEN && began.is_some() {
                break;
            }
        }
        // The lines with words that ended, each by when, from the last word.
        let after = |at: &Instant| {
            at.checked_duration_since(ended).map_or_else(
                || -ended.duration_since(*at).as_secs_f64(),
                |d| d.as_secs_f64(),
            )
        };
        let finals: Vec<(f64, String)> = told
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(at, topic, value)| {
                *at >= from && *topic == "hearing/line" && value["final"] == true
            })
            .filter_map(|(at, _, value)| Some((after(at), value["words"].as_str()?.to_owned())))
            .collect();
        let whole = finals.len() == 1
            && clip
                .parts
                .iter()
                .all(|part| finals[0].1.contains(&part.words));
        let line = finals.last().map(|(at, _)| *at);
        println!(
            "{} {:3} {:7} line {} answer {} written {} heard {:?}",
            if whole { "one  " } else { "PARTS" },
            number + 1,
            clip.kind,
            line.map_or("none".into(), |at| format!("{at:.2} s")),
            began.map_or("none".into(), |at| format!("{at:.2} s")),
            written(&mind) - written_before,
            finals
                .iter()
                .map(|(at, words)| format!("{at:.2} {words}"))
                .collect::<Vec<_>>(),
        );
        counts
            .entry(clip.kind.clone())
            .or_default()
            .push((whole, line, began));
        // Past the voice's and the mind's wait for more of the same.
        thread::sleep(Duration::from_secs(3));
    }
    for (kind, of) in &counts {
        let times = |which: &dyn Fn(&Went) -> Option<f64>| {
            let mut all: Vec<f64> = of.iter().filter_map(which).collect();
            all.sort_by(f64::total_cmp);
            let at = |of: usize| all.get((all.len() * of / 10).min(all.len().saturating_sub(1)));
            let told = |s: Option<&f64>| s.map_or("none".into(), |s| format!("{s:.2}"));
            format!(
                "{} of {}, middle {}, nine in ten {}, last {}",
                all.len(),
                of.len(),
                told(at(5)),
                told(at(9)),
                told(all.last())
            )
        };
        println!(
            "SUM {kind}: one line {} of {} | line's end {} | answer {}",
            of.iter().filter(|of| of.0).count(),
            of.len(),
            times(&|of| of.1),
            times(&|of| of.2),
        );
    }
    fs::write(
        dir.join("told.jsonl"),
        told.0
            .lock()
            .unwrap()
            .iter()
            .map(|(at, topic, value)| {
                let ms = at.duration_since(ready).as_millis();
                format!(
                    "{}\n",
                    json!({"ms": ms as u64, "topic": topic, "value": value})
                )
            })
            .collect::<String>(),
    )?;
    drop(running);
    Ok(())
}

/// Answers the scripted model wrote.
fn written(mind: &Standin) -> usize {
    mind.asked()
        .iter()
        .filter(|asked| asked.turn.is_some())
        .count()
}

fn free_address() -> io::Result<SocketAddr> {
    std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()
}
