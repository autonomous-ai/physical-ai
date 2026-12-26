//! `cargo run --release -p pai-sim --example pauses_aloud -- DIR BIN CLIPS [SEED] [--part 1/4]`: when a line ends,
//! counted from its last word, with the real pai-voice (its end-of-turn model too), pai-mind, pai-act, pai-gate and
//! pai-controls on one bus. Made from Hear 2's `answers_aloud`. CLIPS holds `clips.tsv`, a line for each ask:
//! `KIND<TAB>FILE.wav|WORDS<TAB>SECONDS<TAB>FILE.wav|WORDS ...`: what is said, each part after that much silence,
//! 16 kHz mono 16-bit. A line may begin with a voice behind it all, `behind<TAB>FILE.wav|WORDS`: it talks from 4 s
//! before the ask to 12 s after it, as a radio does. Its last part may be `over<TAB>FILE.wav|WORDS`, said a second into the
//! answer (with `PAUSES_SAID` set), or `between<TAB>...`, the same while the voice behind makes a pause, or
//! `last<TAB>...`, just before the answer is over, the voice behind gone for good.
//!
//! Stood in for: speech to text (word by word, by where in the ask the sound it got lies; the voice behind is heard
//! where the asker is silent), text to speech (a tone as long as the words), the models (scripted: an ask's own words
//! whole are "done" and for the lamp, anything else is "middle" and the radio's), pai-name (`name/rising` as "Hey Lamp" is said, `name/heard` as it ends) and pai-world (one person near). No key, no speaker, no
//! network.
//!
//! Prints a line for each ask and, for each kind, how long after the last word its line ended and its answer began.
use pai_bus::Bus;
use pai_model_standin::{Script, Standin};
use pai_msgs::{Audio, NameHeard, Room, SlideState, StopHeard, TalkingTo, WorldState};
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
    /// Who talks behind it all.
    behind: Option<Part>,
    /// What is said into its answer, and how: `over`, `between` or `last`.
    over: Option<(Part, String)>,
}

/// How long the voice behind talks before the ask and after it, in blocks.
const BEHIND_BEFORE: usize = 4 * 50;
const BEHIND_AFTER: usize = 12 * 50;

/// An ask as it sounds, a word at a time.
#[derive(Default)]
struct Ask {
    blocks: Vec<Vec<i16>>,
    /// Each word and the block it is in the middle of.
    words: Vec<(usize, String)>,
    /// Where each part begins, and its last loud block.
    parts: Vec<(usize, usize)>,
}

/// The words of `sound` by where they are said: its loud blocks shared out by the words' length.
fn placed(sound: &[i16], words: &str) -> Vec<(usize, String)> {
    let loud: Vec<usize> = (loudness(sound).iter().enumerate())
        .filter(|(_, loud)| **loud > 300.0)
        .map(|(at, _)| at)
        .collect();
    let whole: usize = words.split(' ').map(|word| word.len() + 1).sum();
    let mut before = 0;
    let words = words.split(' ').map(|word| {
        let middle = before + word.len().div_ceil(2);
        before += word.len() + 1;
        (loud[loud.len() * middle / whole], word.to_owned())
    });
    words.collect()
}

impl Ask {
    fn of(clip: &Clip) -> Self {
        let mut ask = Self::default();
        let mut sound: Vec<i16> = Vec::new();
        let quiet =
            |sound: &mut Vec<i16>, blocks: usize| sound.resize(sound.len() + blocks * 320, 0);
        if clip.behind.is_some() {
            quiet(&mut sound, BEHIND_BEFORE);
        }
        for (part, gap) in clip.parts.iter().zip(&clip.gaps) {
            quiet(&mut sound, (gap * 50.0) as usize);
            let from = sound.len() / 320;
            let said = samples(&part.sound);
            let words = placed(&said, &part.words);
            let last = loudness(&said).iter().rposition(|loud| *loud > 300.0);
            ask.parts.push((from, from + last.unwrap_or(0)));
            ask.words
                .extend(words.into_iter().map(|(at, word)| (from + at, word)));
            sound.extend(said);
            let over = sound.len().div_ceil(320) * 320;
            sound.resize(over, 0);
        }
        if let Some(behind) = &clip.behind {
            quiet(&mut sound, BEHIND_AFTER);
            let voice = samples(&behind.sound);
            let words = placed(&voice, &behind.words);
            let (each, whole) = (voice.len() / 320, sound.len() / 320);
            for (at, sample) in sound.iter_mut().enumerate() {
                *sample = sample.saturating_add(voice[at % (each * 320)]);
            }
            let asks = |at: usize| {
                ask.parts
                    .iter()
                    .any(|(from, last)| (*from..=*last).contains(&at))
            };
            let again = (0..=whole / each)
                .flat_map(|n| words.iter().map(move |(at, word)| (n * each + at, word)));
            let heard: Vec<_> = again
                .filter(|(at, _)| *at < whole && !asks(*at))
                .map(|(at, word)| (at, word.clone()))
                .collect();
            ask.words.extend(heard);
            ask.words.sort_by_key(|(at, _)| *at);
        }
        ask.blocks = sound.chunks_exact(320).map(<[i16]>::to_vec).collect();
        ask
    }
}

impl Ask {
    /// `said` from block `at` on, in a pause of the voice behind or over it: the block it is over at.
    fn also(&mut self, said: &Part, how: &str, at: usize) -> usize {
        let pause = how != "over";
        let sound = samples(&said.sound);
        let from = at + if pause { 25 } else { 0 };
        let last = from
            + loudness(&sound)
                .iter()
                .rposition(|loud| *loud > 300.0)
                .unwrap_or(0);
        let until = if how == "last" {
            self.blocks.len()
        } else {
            last + 25
        };
        if pause {
            for block in self.blocks.iter_mut().take(until).skip(at) {
                block.fill(0);
            }
        }
        for (block, more) in self.blocks.iter_mut().skip(from).zip(sound.chunks(320)) {
            for (sample, more) in block.iter_mut().zip(more) {
                *sample = sample.saturating_add(*more);
            }
        }
        let covered = if pause { at..=until } else { from..=last };
        self.words.retain(|(word, _)| !covered.contains(word));
        let words = placed(&sound, &said.words).into_iter();
        self.words
            .extend(words.map(|(word, text)| (from + word, text)));
        self.words.sort_by_key(|(word, _)| *word);
        last
    }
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

/// The ask being said, and how loud each of its blocks is: what is heard is laid along it, and has the words that are
/// said there, as a real service hears them.
struct Words(Arc<Mutex<Saying>>);

/// How loud each block of an ask is, and its words by their blocks.
type Saying = (Vec<f64>, Vec<(usize, String)>);

impl listen::Recognizer for Words {
    fn words(&self, samples: &[i16]) -> io::Result<String> {
        let said = self.timed(samples)?.into_iter();
        Ok(said.map(|(word, ..)| word).collect::<Vec<_>>().join(" "))
    }

    fn timed(&self, samples: &[i16]) -> io::Result<Vec<(String, f64, f64)>> {
        let heard = loudness(samples);
        let (ask, words) = &*self.0.lock().unwrap();
        if heard.iter().all(|loud| *loud < 200.0) {
            return Ok(Vec::new());
        }
        // Silence before the ask and after it, as far as what is heard may reach.
        let quiet = vec![0.0; heard.len()];
        let along: Vec<f64> = [&quiet, ask, &quiet]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let likeness = along.windows(heard.len()).map(|at| alike(at, &heard));
        let (at, _) = likeness
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let said = words
            .iter()
            .filter(|(middle, _)| (at..at + heard.len()).contains(&(middle + quiet.len())));
        // A word is some 0.2 s long.
        let second = |block: usize| block as f64 / 50.0;
        Ok(said
            .map(|(middle, word)| {
                let middle = second(middle + quiet.len() - at);
                (word.clone(), (middle - 0.1).max(0.0), middle + 0.1)
            })
            .collect())
    }
}

/// An ask as it went: in one line, whole; when that line ended and when its answer began, from the last word.
type Went = (bool, Option<f64>, Option<f64>);

/// The whole of one HTTP request, or what came of it before its sender went.
fn request(asks: &mut TcpStream) -> io::Result<Vec<u8>> {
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
            0 => break,
            n => head.extend_from_slice(&block[..n]),
        }
    }
    Ok(head)
}

/// `answers` each connection to a new address, on a thread of its own.
fn at_a_door(
    answers: impl Fn(TcpStream) -> io::Result<()> + Clone + Send + 'static,
) -> io::Result<SocketAddr> {
    let door = TcpListener::bind("127.0.0.1:0")?;
    let at = door.local_addr()?;
    thread::spawn(move || {
        for asks in door.incoming().flatten() {
            let answers = answers.clone();
            thread::spawn(move || answers(asks));
        }
    });
    Ok(at)
}

/// One address for the judge's three questions: whose words they are, whether they have finished at a pause, and else whom
/// a line was for. At a pause it is told how long they have been silent. The real model let 195 of 200 whole lines go within
/// 4 s, and half-said ones later (hear-m2): this one asks them after 4 s.
fn door([pause, whose, silent, whom]: [SocketAddr; 4]) -> io::Result<SocketAddr> {
    at_a_door(move |mut asks| {
        let head = request(&mut asks)?;
        let text = String::from_utf8_lossy(&head);
        let long = text
            .match_indices(" s by now")
            .filter_map(|(at, _)| text[..at].rsplit(' ').next()?.parse::<f64>().ok())
            .any(|quiet| quiet >= 4.0);
        let to = if text.contains("copied exactly") {
            whose
        } else if !text.contains("answer, ask or wait") {
            whom
        } else if long {
            silent
        } else {
            pause
        };
        let mut model = TcpStream::connect(to)?;
        model.write_all(&head)?;
        io::copy(&mut model, &mut asks)?;
        Ok(())
    })
}

/// Speech to text's one address: whole sound comes as a WAV file in a POST, as the relay takes it, and all else is the
/// live socket's.
fn ear_door(live: SocketAddr, ear: Words) -> io::Result<SocketAddr> {
    let ear = Arc::new(ear);
    at_a_door(move |mut asks| {
        let mut four = [0; 4];
        while asks.peek(&mut four)? < 4 {
            thread::sleep(Duration::from_millis(1));
        }
        if &four == b"POST" {
            let asked = request(&mut asks)?;
            let at = asked.windows(4).position(|four| four == b"data");
            let sound = samples(&asked[at.map_or(asked.len(), |at| at + 8)..]);
            let transcript = listen::Recognizer::words(&*ear, &sound)?;
            // As long as a short line takes the relay, about.
            thread::sleep(Duration::from_millis(500));
            let body =
                json!({"results": {"channels": [{"alternatives": [{"transcript": transcript}]}]}})
                    .to_string();
            return write!(
                asks,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
        let mut to = TcpStream::connect(live)?;
        let (mut from, mut back) = (to.try_clone()?, asks.try_clone()?);
        thread::spawn(move || {
            let _ = io::copy(&mut from, &mut back);
            let _ = back.shutdown(std::net::Shutdown::Both);
        });
        let went = io::copy(&mut asks, &mut to);
        let _ = to.shutdown(std::net::Shutdown::Both);
        went.map(|_| ())
    })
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
        let mut kind = of.next().ok_or_else(|| bad(line))?.to_owned();
        let mut behind = None;
        if kind == "behind" {
            behind = Some(part(line, of.next().ok_or_else(|| bad(line))?)?);
            kind = of.next().ok_or_else(|| bad(line))?.to_owned();
        }
        let mut clip = Clip {
            kind,
            parts: vec![part(line, of.next().ok_or_else(|| bad(line))?)?],
            gaps: vec![0.0],
            behind,
            over: None,
        };
        while let (Some(gap), Some(next)) = (of.next(), of.next()) {
            if ["over", "between", "last"].contains(&gap) {
                clip.over = Some((part(line, next)?, gap.to_owned()));
                continue;
            }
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
/// The lamp's own unit's switches for how a line is heard, each set as it is there. Without PAI_EXPRESSION_OUT no line is
/// said before its end, and without PAI_SPOKEN_TO nobody is asked at a pause.
const HEARING_SWITCHES: &[&str] = &[
    "PAI_ATTENTION",
    "PAI_CUT_KEEPS_NAME",
    "PAI_EXPRESSION_OUT",
    "PAI_FIRST_SECONDS_QUIET",
    "PAI_FIRST_WORDS",
    "PAI_FOLLOW_UPS",
    "PAI_JOIN_CUT_WORDS",
    "PAI_JOIN_SAME_VOICE",
    "PAI_ONE_AS_LAMP",
    "PAI_SAID_TO_ME",
    "PAI_SAID_TO_ME_NAME_IN_LINE",
    "PAI_SAME_VOICE_FOR",
    "PAI_SECOND_OWN_ECHO",
    "PAI_SHORT_SOUNDS",
    "PAI_SPOKEN_STOP_ENDS",
    "PAI_SPOKEN_TO",
];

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

    // The made ear first: an ask cut in two anywhere has each of its words once, whichever half it gets.
    for clip in &clips {
        let ask = Ask::of(clip);
        let sound: Vec<i16> = ask.blocks.concat();
        let saying = (loudness(&sound), ask.words.clone());
        let ear = Words(Arc::new(Mutex::new(saying)));
        let own: Vec<&str> = ask.words.iter().map(|(_, word)| word.as_str()).collect();
        for cut in (1..8).map(|n| ask.blocks.len() * n / 8 * 320) {
            let (one, two) = sound.split_at(cut);
            let halves = [
                listen::Recognizer::words(&ear, one)?,
                listen::Recognizer::words(&ear, two)?,
            ];
            let heard = halves.join(" ");
            if heard.split_whitespace().ne(own.iter().copied()) {
                return Err(io::Error::other(format!(
                    "the made ear: {own:?} was heard as {halves:?}"
                )));
            }
        }
    }

    let bus_root = dir.join("bus");
    fs::create_dir_all(&dir)?;
    units::open(&bus_root)?;
    units::standing_in("pai-name.service", "root");
    units::standing_in("pai-ears.service", "root");
    units::standing_in("pai-world.service", "pai");
    units::standing_in("pai-stop.service", "pai");
    let bus = Bus::new(&bus_root)?;
    let feed = mic_feed::start(&bus)?;

    // The models: each request has the next answer, so no two are alike, and every ask with no name is for the lamp.
    let token = pai_model_standin::fresh_token()?;
    let here = SocketAddr::from(([127, 0, 0, 1], 0));
    let turns: Vec<Value> = (1..=asks.len() * 9)
        .map(|n| json!({"first_ms": 400, "every_ms": 30, "say": format!("This is answer {n}. It has a second sentence. A third one comes after that. Then it says one more, and is over.")}))
        .collect();
    let script = |value: Value| Script::parse(&value.to_string()).map_err(io::Error::other);
    let mind = Standin::start_at(
        script(json!({"turns": turns}))?,
        here,
        token.clone(),
        Some(dir.join("mind.asked.jsonl")),
    )?;
    // 0.3 s to its one word, as the real one takes. What an ask says whole, all of it or a part that is a call or the
    // rest of one, is done and for the lamp. A part that breaks off is for the lamp too, and not done.
    let judge = |turns: Vec<Value>, name: &str| {
        let script = script(json!({"model": "lamp-asked", "turns": turns}))?;
        let record = Some(dir.join(format!("{name}.asked.jsonl")));
        Standin::start_at(script, here, token.clone(), record)
    };
    // At a pause a build of 26 Dec, 17:01 leaves out the mark speech to text wrote there.
    let unmarked = |words: String| {
        let bare = words.trim_end_matches(['.', '?', '!']).to_owned();
        [words, bare]
    };
    let answers = |words: Vec<String>, yes: &str, no: &str| {
        // What a radio said just before the name may come with it, as the name's beginning isn't known to the word.
        let said = |words: String| json!({"ends": format!("{words}\""), "again": true, "first_ms": 300, "say": yes});
        let mut turns: Vec<Value> = words.into_iter().flat_map(unmarked).map(said).collect();
        turns.push(json!({"again": true, "first_ms": 300, "say": no}));
        turns
    };
    let whole = |clip: &Clip| {
        clip.parts
            .iter()
            .map(|part| part.words.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let parts = || {
        clips
            .iter()
            .flat_map(|clip| clip.parts.iter().map(|part| part.words.clone()))
    };
    let wholes = || clips.iter().map(whole);
    // The end of a bare "Hey Lamp" goes again before the line after it, and a model reads past that.
    let again = || parts().map(|words| format!("Lamp. {words}"));
    let done: Vec<String> = parts()
        .chain(wholes())
        .chain(again())
        .filter(|words| words.ends_with(['.', '?', '!']))
        .collect();
    // Beside a voice that goes on: whose the words are, once all of an ask's are there.
    let theirs = wholes()
        .map(|words| {
            let say = json!({"theirs": &words, "finished": true}).to_string();
            json!({"holds": [words], "again": true, "first_ms": 500, "say": say})
        })
        .chain([json!({"again": true, "first_ms": 500, "say": "{\"theirs\": \"\", \"finished\": false}"})])
        .collect();
    let at_a_pause = done
        .into_iter()
        .flat_map(unmarked)
        .map(|words| json!({"holds": [format!("{words}\"\nThen silence")], "again": true, "first_ms": 300, "say": "answer"}))
        .chain([json!({"again": true, "first_ms": 300, "say": "wait"})])
        .collect();
    let whom = judge(
        answers(
            parts().chain(wholes()).chain(again()).collect(),
            "lamp",
            "radio",
        ),
        "whom",
    )?;
    let pause = judge(at_a_pause, "pause")?;
    let silent = judge(answers(Vec::new(), "ask", "ask"), "silent")?;
    let whose = judge(theirs, "whose")?;
    let asked = door([&pause, &whose, &silent, &whom].map(Standin::address))?;

    // Speech to text and text to speech.
    let words = Arc::new(Mutex::new((Vec::new(), Vec::new())));
    let spoken = Arc::new(Mutex::new(Vec::new()));
    let hears = listen::bind(here)?;
    let speaks = speech::bind(here)?;
    let (hears_at, speaks_at) = (
        ear_door(hears.local_addr()?, Words(words.clone()))?,
        speaks.local_addr()?,
    );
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
        "stt_model": "split",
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
        "gate/hold",
        "act/now",
    ] {
        told.follow(&bus, topic)?;
    }
    // The microphone as `pai-hear` gets it, each block: when it was heard, how loud it is, and whether it is the lamp's own.
    if let Ok(mut cleaned) = bus.subscribe("mic2/audio", "answers_aloud") {
        let mut table = io::BufWriter::new(fs::File::create(dir.join("mic2.tsv"))?);
        thread::spawn(move || {
            loop {
                if let Ok(Some(message)) = cleaned.recv(Duration::from_millis(100))
                    && let Ok((header, bytes)) = pai_msgs::MicrophoneSound::split(&message.payload)
                {
                    let sound = samples(bytes);
                    let power: f64 = sound.iter().map(|s| f64::from(*s).powi(2)).sum();
                    let loud = (power / sound.len().max(1) as f64).sqrt();
                    let (at_us, own) = (message.header.at_us, header.own);
                    let _ = writeln!(table, "{at_us}\t{}\t{loud:.0}\t{own:?}", sound.len());
                    let _ = table.flush();
                }
            }
        });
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
    launch.set.extend(
        include_str!("../../voice/pai-voice.service")
            .lines()
            .filter_map(|line| line.strip_prefix("Environment=")?.split_once('='))
            .filter(|(name, _)| HEARING_SWITCHES.contains(name))
            .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
    launch.set.push((
        "PAI_SAME_VOICE_MODEL".into(),
        bin.join("3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx")
            .display()
            .to_string(),
    ));
    launch.args.extend(
        ["--endpoint", "smart-turn-fast", "--call-wait-ms", "2000"].map(std::convert::Into::into),
    );
    let voice = real_voice::environment(&launch, std::env::vars_os());
    // With `pai-sound` in BIN the new programs are in the voice's place, as `answers_aloud` starts them.
    let in_its_place = bin.join("pai-sound").exists();
    let (log, listens) = if in_its_place {
        let settings = launch.key_home.join("second.json").display().to_string();
        let root = bus_root.display().to_string();
        let of =
            |list: &[&str]| -> Vec<String> { list.iter().map(|&word| word.to_owned()).collect() };
        let model = bin
            .join("3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx")
            .display()
            .to_string();
        let to = ["--bus-root", &root];
        let parts = [
            (
                "pai-sound",
                of(&[
                    "--microphone",
                    "bus:mic1",
                    "--speaker",
                    "bus:speaker1",
                    to[0],
                    to[1],
                ]),
            ),
            ("pai-speak", of(&["--config", &settings, to[0], to[1]])),
            ("pai-same-voice", of(&["whose", &model])),
            (
                "pai-hear",
                of(&[
                    "--second-config",
                    &settings,
                    "--turn-end",
                    &bin.display().to_string(),
                    to[0],
                    to[1],
                ]),
            ),
        ];
        let none = bin.join("no-same-voice").exists();
        let parts = parts.into_iter();
        for (name, args) in parts.filter(|(name, _)| !none || *name != "pai-same-voice") {
            let log = dir.join(format!("{name}.log"));
            let child = start(&bin.join(name), &args, &log, &mut |command| {
                command.env("PAI_BUS_ROOT", &bus_root);
            })?;
            running.0.push(child);
        }
        (dir.join("pai-sound.log"), "the microphone hears")
    } else {
        running.0.push(start(
            &launch.program,
            &launch.args,
            &dir.join("pai-voice.log"),
            &mut |command| {
                command.env_clear().envs(voice.iter().cloned());
            },
        )?);
        (dir.join("pai-voice.log"), "listening_ready")
    };
    let ready = Instant::now();
    while !fs::read_to_string(&log)?.contains(listens) {
        if ready.elapsed() > Duration::from_secs(60)
            || running.0.last_mut().unwrap().try_wait()?.is_some()
        {
            return Err(io::Error::other("the voice did not listen: its log"));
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

    let name = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")?;
    let name = Arc::new(Mutex::new(name));
    // Somebody says "stop" into each answer over a radio: heard by its sound, its words never written down.
    let stops = std::env::var_os("PAUSES_STOP").is_some();
    // Or says something into it, as the clip has it.
    let says = std::env::var_os("PAUSES_SAID").is_some();
    let mut stop = bus.publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), "stop")?;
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
        let mut ask = Ask::of(clip);
        let sound: Vec<i16> = ask.blocks.concat();
        *words.lock().unwrap() = (loudness(&sound), ask.words.clone());
        // When the ask's last loud sound was over; a voice behind it goes on meanwhile.
        let ended = Arc::new(Mutex::new(None));
        let last = ask.parts.last().unwrap().1;
        let called = clip.parts[0].words.starts_with("Hey Lamp");
        // "Hey Lamp" is over about 0.7 s in.
        let named = called.then_some(ask.parts[0].0 + 40);
        let (of, feed) = (ended.clone(), feed.clone());
        let names = name.clone();
        // Asked for as its answer sounds; then when it was over.
        let over = Arc::new(Mutex::new((false, None::<Instant>)));
        let (saying, tell) = (over.clone(), words.clone());
        let (into, blocks) = (
            clip.over.as_ref().map(|(part, how)| {
                let part = Part {
                    words: part.words.clone(),
                    sound: part.sound.clone(),
                };
                (part, how.clone())
            }),
            ask.blocks.len(),
        );
        thread::spawn(move || {
            let mut said_last = None;
            let mut hearing = 0;
            for n in 0..blocks {
                if said_last.is_none()
                    && saying.lock().unwrap().0
                    && let Some((part, how)) = &into
                {
                    said_last = Some(ask.also(part, how, n));
                    let sound: Vec<i16> = ask.blocks.concat();
                    *tell.lock().unwrap() = (loudness(&sound), ask.words.clone());
                }
                let block = &ask.blocks[n];
                // Its first sign while it is still being said, and its last word.
                let rising = Some(n + 10) == named;
                if rising || Some(n) == named {
                    let now_us = pai_ipc::monotonic_us();
                    if rising {
                        hearing = now_us;
                    }
                    // Dated 0.45 s into "Hey Lamp", as on the test lamp (hear-m2, 24 Dec).
                    let (score, ago_ms) = if rising { (0.7, 150) } else { (0.97, 350) };
                    let heard = json!({"hearing": hearing, "score": score, "ago_ms": ago_ms, "rising": rising});
                    let _ = names.lock().unwrap().publish_json(now_us, &heard);
                }
                feed.give(
                    block
                        .iter()
                        .flat_map(|sample| sample.to_le_bytes())
                        .collect(),
                );
                thread::sleep(
                    (from + mic_feed::PERIOD * (n as u32 + 1))
                        .saturating_duration_since(Instant::now()),
                );
                if n == last {
                    *of.lock().unwrap() = Some(Instant::now());
                }
                if Some(n) == said_last {
                    saying.lock().unwrap().1 = Some(Instant::now());
                }
            }
        });
        let ended = loop {
            if let Some(ended) = *ended.lock().unwrap() {
                break ended;
            }
            thread::sleep(Duration::from_millis(5));
        };
        // Until its answer is over and the speaker is quiet; whatever comes, 24 s: a care answer takes 13.
        let mut began = None;
        // How far into the answer, of some 7.4 s, its words begin: the last ones end some 0.2 s before it.
        let into_it = match &clip.over {
            Some((part, how)) if how == "last" => {
                let long = samples(&part.sound).len() as f64 / 16_000.0;
                (7.2 - 0.5 - long).max(1.0)
            }
            _ => 1.0,
        };
        let mut quiet = (Instant::now(), sound_us.load(Ordering::Relaxed));
        // When it was stopped, and what had sounded by then.
        let mut stopped: Option<(Instant, u64)> = None;
        while ended.elapsed() < Duration::from_secs(24) {
            thread::sleep(Duration::from_millis(10));
            let sound = sound_us.load(Ordering::Relaxed);
            if sound != quiet.1 {
                quiet = (Instant::now(), sound);
                began.get_or_insert_with(|| ended.elapsed().as_secs_f64());
            }
            if stops
                && clip.kind == "radio"
                && stopped.is_none()
                && began.is_some_and(|began| ended.elapsed().as_secs_f64() > began + 1.0)
            {
                let over = pai_msgs::StopOver::default();
                let heard = json!({"score": 0.95, "ago_ms": 0, "over": over, "word_us": pai_ipc::monotonic_us()});
                stop.publish_json(pai_ipc::monotonic_us(), &heard)
                    .map_err(io::Error::other)?;
                stopped = Some((Instant::now(), sound));
            }
            if says && began.is_some_and(|began| ended.elapsed().as_secs_f64() > began + into_it) {
                over.lock().unwrap().0 = true;
            }
            if quiet.0.elapsed() > BETWEEN && began.is_some() {
                break;
            }
        }
        if let Some((at, sound)) = stopped {
            println!(
                "STOP {:3}: its sound ended {} ms after, {} ms more of it",
                number + 1,
                quiet.0.saturating_duration_since(at).as_millis(),
                (quiet.1 - sound) / 1_000
            );
        }
        if says && let (Some((part, how)), Some(at)) = (&clip.over, over.lock().unwrap().1) {
            let ms = |to: Instant| to.saturating_duration_since(at).as_millis();
            println!(
                "SAID {:3} {} {:?}: sound until {} ms after it | {:?}",
                number + 1,
                how,
                part.words,
                ms(quiet.0),
                told.0
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|(when, topic, value)| *when >= at - Duration::from_secs(2)
                        && (*topic == "call/verdict"
                            || *topic == "robot/outcome"
                            || value["final"] == true))
                    .map(|(when, _, value)| format!("{} {value}", ms(*when)))
                    .collect::<Vec<_>>(),
            );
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
        let own = whole(clip);
        // Its line: the one with all its words and no other's; else the last that has any of them.
        let line = (finals.iter())
            .find(|(_, words)| *words == own || clip.behind.is_some() && words.ends_with(&own));
        let whole = line.is_some();
        let some = |words: &String| clip.parts.iter().any(|part| words.contains(&part.words));
        let line = line.or_else(|| finals.iter().rev().find(|(_, words)| some(words)));
        let line = line.map(|(at, _)| *at);
        println!(
            "{} {:3} {:7} line {} answer {} written {} heard {:?}",
            if whole { "one  " } else { "OTHER" },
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
        // Past the voice behind it, and the voice's and the mind's wait for more of the same.
        let behind = if clip.behind.is_some() { 12 } else { 0 };
        let quiet = Duration::from_secs(behind + 3);
        thread::sleep(quiet.saturating_sub(if behind > 0 {
            ended.elapsed()
        } else {
            Duration::ZERO
        }));
        // Every answer since the ask was begun, and how it went: whoever talks behind it all is given none.
        let ends: Vec<String> = told
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(at, topic, value)| {
                *at >= from && *topic == "robot/outcome" && value["what"] == "say"
            })
            .map(|(at, _, value)| {
                let why = value["why"].as_str().unwrap_or("-");
                format!(
                    "{:.2} {} {why} heard {}",
                    after(at),
                    value["outcome"],
                    value["heard"]
                )
            })
            .collect();
        println!(
            "ENDS {:3} {:7} {} {ends:?}",
            number + 1,
            clip.kind,
            ends.len()
        );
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
