//! A witness beside the lamp for the hours in which two ways of thinking are held against each other: every few seconds the camera's newest picture alone, asked of
//! the lamp's own model in the words with which the thinking writes down what it sees. The readers' lists are made of it and not of what the lamp happened to look at
//! (the PM on #13270, 30 December). The lamp knows nothing of it: it says nothing on the bus, asks none of the lamp's programs and tells its journal numbers alone.
//!
//!     nice -n 19 witness --bus-root /run/pai-bus --second-config /etc/pai/voice/second.json --out FILE --minutes 62 [--every 3] [--models FILE] [--longest 960] [--page FILE]
//!
//! **The picture** is the frame that `camera/image` names, for any program on the lamp, made as small as the thinking has it: 320 on its longest side. It is gone the
//! moment the camera closes. That topic asks nobody whether they want to be watched, so this does, by `consent/state`: **no yes heard is a no,** and an answer that
//! comes once the yes is gone is thrown away. A picture is held in memory for its one question, and never kept or said.
//!
//! **It may see better than the lamp** (31 December: of an office that seemed empty 173 of 178 answers told of somebody, as the lamp itself would have). `--longest` sends the picture
//! larger than the thinking has it, never larger than the camera's own; `--page` asks what stands in that file in place of the lamp's words. Each line says how large and which page.
//!
//! **Each is asked of, also where nothing seems to have changed and nobody to be there.** That no cell is another is the lamp's own reason not to look, and a smile
//! changes none; that everybody has left was wrong four times of six on 30 December. What leaned on either would miss just what the lamp misses.
//!
//! **The file**, new, for its owner alone (0600), has one JSON a line: `at_ms`, when the picture was taken; `text`, the whole answer; `pose`, how the arm stood then, as
//! a lamp that turns away has less to see; `faces` and `bodies`, how many of each the lamp's own eyes had then, as this model sees people in an empty room (31 December),
//! null where they said nothing near it; `took_ms`; `longest`; and `page`, null for the lamp's own words and else the first of the file's SHA-256. In brackets stands what is no answer: `(no answer)`, none in 8 s; `(forgotten)`, what stood before it is gone; `(no picture)`, once as it begins, for as
//! long as there is none or no yes: **then nobody knows, and it is no quiet minute.** What was written goes with a forget, of one thing too, as nobody can tell here
//! which line has it.
//!
//! One question at a time. What it can't: see where the camera isn't turned to, or what this model never sees.
use pai_bus::{Bus, Message};
use pai_mind::model::{Ask, Model, Piece};
use pai_mind::{door, route};
use pai_msgs::head_settle::{FRESH_MS, Pose};
use pai_msgs::{Bodies, Faces, FacesAged, ImageRef, JointState};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: witness --bus-root DIR --second-config FILE --out FILE --minutes N [--every SECONDS] [--models FILE] [--longest POINTS] [--page FILE]";
/// Its name as a reader.
const SOURCE: &str = "witness";
/// The one file a message may name, and who may name it (`pai_eyes::camera_image::PATH`, `bus_out::SOURCE`).
const PICTURE: &str = "/run/pai-eyes-image/camera.jpg";
const EYES: &str = "eyes";
/// As `camera/glimpse` makes the thinking's (`pai_eyes::glimpse`).
const LONGEST: usize = pai_thought::glimpse::LONGEST as usize;
const QUALITY: u8 = 75;
const MOST_BYTES: u64 = 8 << 20;
/// A picture older than this isn't what is to be seen now.
const FRESH: Duration = Duration::from_secs(2);
/// One that hasn't answered by then is let go.
const WITHIN: Duration = Duration::from_secs(8);
/// How often it looks whether it is time, was told to stop or has to forget.
const TICK: Duration = Duration::from_millis(50);

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// One of the camera's, small, when it was taken and how the arm stood.
#[derive(Clone)]
struct Seen {
    at_ms: u64,
    jpeg: Vec<u8>,
    pose: Option<Pose>,
}

/// The newest picture: none while the camera is shut. The file always has the newest frame, so what a message says of one may be read beside the next: taken
/// anew until the two belong together, or its time would be another's (Learn on #13270).
fn picture(bus: &Bus, file: &Path, arm: &Arm, longest: usize) -> Option<Seen> {
    (0..PAIRS)
        .find_map(|n| {
            std::thread::sleep(if n == 0 { Duration::ZERO } else { AGAIN });
            frame(bus, file)
        })
        .and_then(|(at_ms, jpeg)| {
            Some(Seen {
                at_ms,
                jpeg: small(&jpeg, longest)?,
                pose: arm.at(at_ms, FRESH_MS),
            })
        })
}

/// How often a frame and what was said of it are looked for together, a few milliseconds apart.
const PAIRS: u32 = 10;
const AGAIN: Duration = Duration::from_millis(15);

/// The camera's own frame, and when it was taken, by the digest the eyes give with it.
fn frame(bus: &Bus, file: &Path) -> Option<(u64, Vec<u8>)> {
    let message = bus.latest(ImageRef::TOPIC).ok()??;
    let said = message.parse::<ImageRef>().ok()?;
    if message.expired
        || message.header.source != EYES
        || said.encoding != "jpeg"
        || Path::new(&said.path) != file
    {
        return None;
    }
    let at_ms = (said.stamp * 1_000.0) as u64;
    if unix_ms().saturating_sub(at_ms) > FRESH.as_millis() as u64 {
        return None;
    }
    // Never through a link.
    let open = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(NO_LINK)
        .open(file)
        .ok()?;
    let mut jpeg = Vec::new();
    open.take(MOST_BYTES).read_to_end(&mut jpeg).ok()?;
    let digest = message.parse::<Value>().ok()?["sha256"]
        .as_str()?
        .to_owned();
    (format!("{:x}", Sha256::digest(&jpeg)) == digest).then_some((at_ms, jpeg))
}

/// What was said of something lately, each with when it was so.
struct Lately<T>(Arc<Mutex<VecDeque<(u64, T)>>>);

/// How the arm stood.
type Arm = Lately<Pose>;
/// How many faces the eyes had in a look, or how many bodies. Every one, however unsure or small: whoever reads it judges.
type Many = Lately<usize>;

impl<T> Clone for Lately<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Lately<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T: Copy + Send + 'static> Lately<T> {
    /// Followed on a thread of its own: a question may take seconds.
    fn follow<M: serde::de::DeserializeOwned + 'static>(
        bus: &Bus,
        (topic, kind): (&str, &str),
        read: fn(&Message, &M) -> Option<(u64, T)>,
    ) -> std::io::Result<Self> {
        let mut said = bus.subscribe_typed(topic, SOURCE, kind)?;
        let lately = Self::default();
        let told = lately.clone();
        std::thread::Builder::new()
            .name("lately".into())
            .spawn(move || {
                loop {
                    match said.recv(Duration::from_secs(1)) {
                        Ok(Some(message)) => {
                            let said = message.parse::<M>().ok();
                            if let Some((at_ms, one)) = said.and_then(|said| read(&message, &said))
                            {
                                told.said(at_ms, one);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(Duration::from_secs(1)),
                    }
                }
            })?;
        Ok(lately)
    }

    fn said(&self, at_ms: u64, one: T) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.push_back((at_ms, one));
        // Asked for once the answer is there, of a picture that wasn't new as it was asked of, and what is near it may lie before it.
        let most = (FRESH + WITHIN + FRESH + Duration::from_secs(1)).as_millis() as u64;
        while (held.front()).is_some_and(|(first, _)| at_ms.saturating_sub(*first) > most) {
            held.pop_front();
        }
    }

    /// As a frame was taken: what was said nearest to it, before or behind, and none where nothing was within `near_ms`.
    fn at(&self, at_ms: u64, near_ms: u64) -> Option<T> {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (held.iter())
            .map(|(at, one)| (at.abs_diff(at_ms), *one))
            .filter(|(off, _)| *off <= near_ms)
            .min_by_key(|(off, _)| *off)
            .map(|(_, one)| one)
    }
}

/// How the arm stood, as it is said.
fn arm(message: &Message, said: &JointState) -> Option<(u64, Pose)> {
    Some((message.header.at_unix_ms, Pose::of(said)?))
}

/// How many faces a look had, by when its picture was taken and not by when it was said, which may be the next one's time (Learn on #13270). A look that
/// says no time of its own is none.
fn faces(message: &Message, said: &FacesAged) -> Option<(u64, usize)> {
    let taken_ms = (message.header.at_unix_ms).checked_sub(u64::from(said.age_ms?))?;
    Some((taken_ms, said.faces.faces.len()))
}

/// The same of bodies: its stamp is the picture's own.
fn bodies(_: &Message, said: &Bodies) -> Option<(u64, usize)> {
    Some(((said.stamp * 1_000.0) as u64, said.bodies.len()))
}

/// `O_NOFOLLOW`.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const NO_LINK: i32 = 0o100_000;
#[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
const NO_LINK: i32 = 0o400_000;
#[cfg(not(target_os = "linux"))]
const NO_LINK: i32 = 0x100;

/// Shrunk to `longest` by the mean of what each new point covers, and never enlarged.
fn small(jpeg: &[u8], longest: usize) -> Option<Vec<u8>> {
    use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(jpeg, options);
    let rgb = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    if rgb.len() != width * height * 3 {
        return None;
    }
    let side = width.max(height).max(1);
    let most = longest.min(side);
    let (wide, high) = ((width * most / side).max(1), (height * most / side).max(1));
    let mut out = Vec::with_capacity(wide * high * 3);
    for y in 0..high {
        let rows = y * height / high..((y + 1) * height / high).max(y * height / high + 1);
        for x in 0..wide {
            let columns = x * width / wide..((x + 1) * width / wide).max(x * width / wide + 1);
            let mut sum = [0u32; 3];
            for row in rows.clone() {
                for column in columns.clone() {
                    let at = (row * width + column) * 3;
                    for (total, light) in sum.iter_mut().zip(&rgb[at..at + 3]) {
                        *total += u32::from(*light);
                    }
                }
            }
            let n = (rows.len() * columns.len()) as u32;
            out.extend(sum.map(|total| ((total + n / 2) / n) as u8));
        }
    }
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, QUALITY)
        .encode(
            &out,
            u16::try_from(wide).ok()?,
            u16::try_from(high).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(jpeg)
}

/// What is asked of each picture, and by which name each line has it.
struct Page {
    words: String,
    name: Option<String>,
}

impl Page {
    /// The lamp's own.
    fn lamps() -> Self {
        Self {
            words: pai_thought::describe::PROMPT.trim().to_owned(),
            name: None,
        }
    }

    fn of(file: &Path) -> Result<Self, String> {
        let said = |why: &dyn std::fmt::Display| format!("{}: {why}", file.display());
        let words = std::fs::read_to_string(file).map_err(|error| said(&error))?;
        let words = words.trim();
        if words.is_empty() {
            return Err(said(&"it asks nothing"));
        }
        let mut name = format!("{:x}", Sha256::digest(words));
        name.truncate(8);
        Ok(Self {
            words: words.to_owned(),
            name: Some(name),
        })
    }
}

/// The question the thinking asks of a picture that has none beside it (`Describer::show`), to the letter where the page is the lamp's.
fn question(page: &Page, jpeg: &[u8]) -> Ask {
    let url = format!("data:image/jpeg;base64,{}", base64(jpeg));
    Ask {
        messages: vec![
            json!({"role": "system", "content": page.words}),
            json!({"role": "user", "content": [
                {"type": "text", "text": "What you see now:"},
                {"type": "image_url", "image_url": {"url": url}},
            ]}),
        ],
        what: "what it sees",
        ..Ask::default()
    }
}

fn base64(bytes: &[u8]) -> String {
    const OF: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = (three.iter().chain([0, 0].iter()).take(3))
            .fold(0u32, |n, byte| n << 8 | u32::from(*byte));
        for at in 0..4 {
            let sign = OF[(n >> (18 - 6 * at)) as usize & 63] as char;
            out.push(if at <= three.len() { sign } else { '=' });
        }
    }
    out
}

/// The whole answer, once it came whole and has a word in it.
async fn answer(model: &dyn Model, ask: Ask) -> Option<String> {
    let mut pieces = model.ask(ask);
    let mut text = String::new();
    loop {
        match pieces.recv().await? {
            Piece::Text(more) => text.push_str(&more),
            Piece::Done => return (!text.trim().is_empty()).then(|| text.trim().to_owned()),
            Piece::Calls(_) => {}
            Piece::Failed(_) | Piece::UsageLimit(_) => return None,
        }
    }
}

/// What it counts, for its journal: never a word of an answer.
#[derive(Debug, Default, PartialEq, Eq)]
struct Told {
    answers: u32,
    unanswered: u32,
    /// Times it was due and there was no picture, or no yes.
    without: u32,
    /// Times it was due and the camera had no other picture than the one asked of last.
    again: u32,
    /// Answers that came once the yes was gone, or after a forget.
    dropped: u32,
    forgets: u32,
    longest_ms: u64,
}

struct Witness<'a> {
    every: Duration,
    minutes: Duration,
    within: Duration,
    page: &'a Page,
    longest: usize,
    /// The newest picture and when it was taken.
    picture: &'a dyn Fn() -> Option<Seen>,
    /// How many faces, and how many bodies, the eyes had then.
    eyes: &'a dyn Fn(u64) -> [Option<usize>; 2],
    /// Whether they let the lamp look at them now.
    may_look: &'a dyn Fn() -> bool,
    /// Whether something was forgotten since it was asked last.
    forgot: &'a mut dyn FnMut() -> bool,
    stop: &'a AtomicBool,
}

impl Witness<'_> {
    /// Until its minutes are over or it is stopped; why it ended.
    async fn watch(
        &mut self,
        model: &dyn Model,
        out: &mut std::fs::File,
        told: &mut Told,
    ) -> std::io::Result<&'static str> {
        let began = Instant::now();
        let mut due = began;
        let (mut blind, mut last_ms) = (false, None);
        while began.elapsed() < self.minutes {
            if self.stop.load(Ordering::Relaxed) {
                return Ok("it was told to stop");
            }
            self.forgets(out, told)?;
            if Instant::now() < due {
                tokio::time::sleep(TICK).await;
                continue;
            }
            // From this one on: what a long answer took isn't made up for.
            due = Instant::now() + self.every;
            let seen = (self.may_look)().then(self.picture).flatten();
            let Some(seen) = seen else {
                told.without += 1;
                if !std::mem::replace(&mut blind, true) {
                    write(out, &json!({"at_ms": unix_ms(), "text": "(no picture)"}))?;
                }
                continue;
            };
            blind = false;
            if last_ms.replace(seen.at_ms) == Some(seen.at_ms) {
                // The camera has taken no other since.
                told.again += 1;
                continue;
            }
            let asked = Instant::now();
            let answer =
                tokio::time::timeout(self.within, answer(model, question(self.page, &seen.jpeg)))
                    .await;
            let took_ms = asked.elapsed().as_millis() as u64;
            told.longest_ms = told.longest_ms.max(took_ms);
            let forgot = self.forgets(out, told)?;
            // The slide may have been shut meanwhile, too.
            if forgot || !(self.may_look)() || (self.picture)().is_none() {
                told.dropped += 1;
                continue;
            }
            let text = answer.ok().flatten();
            match text {
                Some(_) => told.answers += 1,
                None => told.unanswered += 1,
            }
            // Asked now and not with the picture: the eyes' word on that look comes behind it.
            let [faces, bodies] = (self.eyes)(seen.at_ms);
            let line = json!({"faces": faces, "bodies": bodies, "at_ms": seen.at_ms, "text": text.as_deref().unwrap_or("(no answer)"),
                "pose": seen.pose, "took_ms": took_ms, "longest": self.longest, "page": self.page.name});
            write(out, &line)?;
        }
        Ok("its minutes are over")
    }

    fn forgets(&mut self, out: &mut std::fs::File, told: &mut Told) -> std::io::Result<bool> {
        if !(self.forgot)() {
            return Ok(false);
        }
        out.set_len(0)?;
        out.seek(SeekFrom::Start(0))?;
        told.forgets += 1;
        // Or the readers would think that it began late.
        write(out, &json!({"at_ms": unix_ms(), "text": "(forgotten)"}))?;
        Ok(true)
    }
}

fn write(out: &mut std::fs::File, line: &Value) -> std::io::Result<()> {
    writeln!(out, "{line}")
}

fn run() -> Result<(), String> {
    let mut given = std::env::args().skip(1);
    let (mut root, mut second, mut out, mut minutes) = (None, None, None, None);
    let mut every = 3.0f64;
    let mut models = PathBuf::from(door::OWNER);
    let (mut longest, mut page) = (LONGEST, Page::lamps());
    while let Some(name) = given.next() {
        let value = given.next().ok_or(USAGE)?;
        let number = || value.parse::<f64>().ok().filter(|n| *n > 0.0).ok_or(USAGE);
        match name.as_str() {
            "--bus-root" => root = Some(PathBuf::from(value)),
            "--second-config" => second = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--minutes" => minutes = Some(number()?),
            "--every" => every = number()?,
            "--models" => models = PathBuf::from(value),
            "--longest" => {
                longest = (value.parse().ok().filter(|points| *points > 0)).ok_or(USAGE)?;
            }
            "--page" => page = Page::of(Path::new(&value))?,
            _ => return Err(USAGE.into()),
        }
    }
    let (Some(root), Some(second), Some(out), Some(minutes)) = (root, second, out, minutes) else {
        return Err(USAGE.into());
    };
    let (line, from) = door::line(door::PROGRAM, &models)?.ok_or("no line for pai-thought")?;
    let (model, path) = route::chat(&second, None, &line).map_err(|error| error.to_string())?;
    let bus = Bus::new(&root).map_err(|error| format!("bus: {error}"))?;
    let consent = pai_msgs::ConsentFollow::start(&bus, SOURCE)
        .map_err(|error| format!("consent/state: {error}"))?;
    let told_of = |error: std::io::Error| format!("a forget: {error}");
    let mut all = pai_thought::day::forgets(&bus, SOURCE).map_err(told_of)?;
    let mut one = pai_thought::day::forgets_one(&bus, SOURCE).map_err(told_of)?;
    let arm = Arm::follow(&bus, (JointState::TOPIC, JointState::TYPE), arm)
        .map_err(|error| format!("{}: {error}", JointState::TOPIC))?;
    let faces = Many::follow(&bus, (Faces::TOPIC, Faces::TYPE), faces)
        .map_err(|error| format!("{}: {error}", Faces::TOPIC))?;
    let bodies = Many::follow(&bus, (Bodies::TOPIC, Bodies::TYPE), bodies)
        .map_err(|error| format!("{}: {error}", Bodies::TOPIC))?;
    let near_ms = FRESH.as_millis() as u64;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&out)
        .map_err(|error| format!("{}: {error}", out.display()))?;
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGHUP,
    ] {
        signal_hook::flag::register(signal, Arc::clone(&stop))
            .map_err(|error| error.to_string())?;
    }
    // A forget from before it began is none of what it writes.
    let mut forgot = move || {
        let mut any = false;
        for topic in [&mut all, &mut one] {
            // One that can't be read is one: rather an hour lost than a line kept that somebody wanted gone.
            loop {
                match topic.recv(Duration::ZERO) {
                    Ok(Some(message)) => any |= !message.expired,
                    Ok(None) => break,
                    Err(_) => {
                        any = true;
                        break;
                    }
                }
            }
        }
        any
    };
    // The first yes comes within its second.
    std::thread::sleep(Duration::from_millis(1_500));
    forgot();
    eprintln!(
        "witness: {} on {path} ({from}), every {every} s for {minutes} minutes, {longest} points, page {}",
        model.told(),
        page.name.as_deref().unwrap_or("the lamp's own")
    );
    let mut told = Told::default();
    let mut witness = Witness {
        every: Duration::from_secs_f64(every),
        minutes: Duration::from_secs_f64(minutes * 60.0),
        within: WITHIN,
        page: &page,
        longest,
        picture: &|| picture(&bus, Path::new(PICTURE), &arm, longest),
        eyes: &|at_ms| [faces.at(at_ms, near_ms), bodies.at(at_ms, near_ms)],
        may_look: &|| consent.allowed(pai_msgs::consent::SEEN_ACTIVITY),
        forgot: &mut forgot,
        stop: &stop,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))?;
    let ended = runtime.block_on(witness.watch(&model, &mut file, &mut told));
    let why = ended.map_err(|error| format!("{}: {error}", out.display()))?;
    eprintln!("witness: ended, {why}: {told:?}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("witness: {why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::sync::Mutex;
    use tokio::sync::mpsc;

    /// A desk, 1280 by 960, with a white cup on it or without.
    fn desk(cup: bool) -> Vec<u8> {
        let mut rgb = vec![90u8; 1280 * 960 * 3];
        if cup {
            for row in 400..560 {
                rgb[(row * 1280 + 600) * 3..(row * 1280 + 720) * 3].fill(250);
            }
        }
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 90)
            .encode(&rgb, 1280, 960, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        jpeg
    }

    /// Says what is there by the picture's own light, as it stands in the question.
    #[derive(Default)]
    struct Sees {
        asked: Mutex<Vec<Ask>>,
        silent: AtomicBool,
    }

    impl Model for Sees {
        fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
            let (to, from) = mpsc::channel(4);
            let shown = ask.messages[1]["content"][1]["image_url"]["url"].to_string();
            let cup = shown.contains(&base64(&small(&desk(true), LONGEST).unwrap()));
            self.asked.lock().unwrap().push(ask);
            if self.silent.load(Ordering::Relaxed) {
                // Kept open, and never a word.
                Box::leak(Box::new(to));
                return from;
            }
            let says = if cup { "a cup" } else { "a desk" };
            to.try_send(Piece::Text("seen: ".into())).unwrap();
            to.try_send(Piece::Text(says.into())).unwrap();
            to.try_send(Piece::Done).unwrap();
            from
        }
    }

    #[derive(Default)]
    struct Room {
        step: Cell<u64>,
        no: RefCell<Vec<u64>>,
        shut: RefCell<Vec<u64>>,
        cup: RefCell<Vec<u64>>,
        forgot: RefCell<Vec<u64>>,
    }

    /// So many looks, five milliseconds apart; what comes when, by the look's number.
    fn watched(room: &Room, model: &Sees, looks: u64) -> (Vec<(u64, String)>, Told) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("out");
        let mut out = std::fs::File::create(&path).unwrap();
        let (with, without) = (desk(true), desk(false));
        let stop = AtomicBool::new(false);
        let (small_with, small_without) = (
            small(&with, LONGEST).unwrap(),
            small(&without, LONGEST).unwrap(),
        );
        let picture = || {
            let step = room.step.get();
            let shown = if room.cup.borrow().contains(&step) {
                &small_with
            } else {
                &small_without
            };
            (!room.shut.borrow().contains(&step)).then(|| Seen {
                at_ms: 1_000 * step,
                jpeg: shown.clone(),
                pose: None,
            })
        };
        // Asked before a picture and behind its answer: a look is new where no question is under way.
        let answered = Cell::new(0);
        let under_way = || model.asked.lock().unwrap().len() > answered.get();
        let done = || answered.set(model.asked.lock().unwrap().len());
        let may_look = || {
            if under_way() {
                done();
            } else {
                room.step.set(room.step.get() + 1);
                if room.step.get() >= looks {
                    stop.store(true, Ordering::Relaxed);
                }
            }
            !room.no.borrow().contains(&room.step.get())
        };
        let mut forgot = || {
            let step = room.step.get();
            let now = under_way() && room.forgot.borrow().contains(&step);
            if now {
                done();
            }
            now
        };
        let mut told = Told::default();
        let mut witness = Witness {
            every: Duration::from_millis(5),
            minutes: Duration::from_secs(60),
            within: Duration::from_millis(100),
            page: &Page::lamps(),
            longest: LONGEST,
            picture: &picture,
            eyes: &|at_ms| [Some(usize::from(at_ms >= 3_000)), None],
            may_look: &may_look,
            forgot: &mut forgot,
            stop: &stop,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let why = runtime
            .block_on(witness.watch(model, &mut out, &mut told))
            .unwrap();
        assert_eq!(why, "it was told to stop");
        let lines = std::fs::read_to_string(&path).unwrap();
        let lines = lines.lines().map(|line| {
            let line: serde_json::Value = serde_json::from_str(line).unwrap();
            assert!(
                line["text"] == "(no picture)"
                    || line["text"] == "(forgotten)"
                    || line["took_ms"].is_u64()
                        && line.get("pose").is_some()
                        && line["faces"] == u64::from(line["at_ms"].as_u64().unwrap() >= 3_000)
                        && line.get("bodies") == Some(&Value::Null)
            );
            (
                line["at_ms"].as_u64().unwrap(),
                line["text"].as_str().unwrap().to_owned(),
            )
        });
        (lines.collect(), told)
    }

    fn texts(lines: &[(u64, String)]) -> Vec<&str> {
        lines.iter().map(|(_, text)| text.as_str()).collect()
    }

    /// A cup comes, stays for two looks and goes: it stands there with its time. And each look is asked of, though no cell is another than in the one before:
    /// what changes none, as a smile does, is lost to the lamp and mustn't be to its witness.
    #[test]
    fn a_cup_that_comes_and_goes_is_in_it_and_what_seems_the_same_is_asked_of_too() {
        let room = Room::default();
        room.cup.borrow_mut().extend([3, 4]);
        let model = Sees::default();
        let (lines, told) = watched(&room, &model, 6);
        let (cup, desk) = ("seen: a cup", "seen: a desk");
        assert_eq!(texts(&lines), [desk, desk, cup, cup, desk, desk]);
        assert_eq!((lines[2].0, lines[4].0), (3_000, 5_000));
        let asked = model.asked.lock().unwrap();
        assert_eq!((told.answers, asked.len()), (6, 6));
        assert_eq!(
            asked[0].messages[0]["content"],
            pai_thought::describe::PROMPT.trim()
        );
    }

    /// Without a yes nothing is asked and no picture taken, a shut camera gives none, and an answer that comes once the yes is gone isn't written.
    #[test]
    fn no_yes_heard_is_a_no_and_a_shut_camera_is_no_quiet_minute() {
        let room = Room::default();
        room.no.borrow_mut().extend([1, 2]);
        room.shut.borrow_mut().extend([4, 5]);
        let model = Sees::default();
        let (lines, told) = watched(&room, &model, 6);
        assert_eq!(
            texts(&lines),
            [
                "(no picture)",
                "seen: a desk",
                "(no picture)",
                "seen: a desk"
            ]
        );
        assert_eq!((told.without, model.asked.lock().unwrap().len()), (4, 2));
    }

    /// What was written goes with a forget, and so does the answer that was on its way.
    #[test]
    fn a_forget_takes_what_was_written() {
        let room = Room::default();
        room.cup.borrow_mut().extend([2, 4]);
        room.forgot.borrow_mut().push(3);
        let model = Sees::default();
        let (lines, told) = watched(&room, &model, 5);
        assert_eq!(
            texts(&lines),
            ["(forgotten)", "seen: a cup", "seen: a desk"]
        );
        assert_eq!((told.forgets, told.dropped), (1, 1));
    }

    /// One that doesn't answer is let go, and nobody takes it for the same.
    #[test]
    fn no_answer_is_said_as_that() {
        let model = Sees::default();
        model.silent.store(true, Ordering::Relaxed);
        let (lines, told) = watched(&Room::default(), &model, 3);
        assert_eq!(texts(&lines), ["(no answer)"; 3]);
        assert_eq!(told.unanswered, 3);
        assert!(told.longest_ms >= 100);
    }

    /// Only the eyes' own file, said by them, not older than it may be; and it is small then.
    #[test]
    fn the_picture_is_the_eyes_own_and_small() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path().join("bus")).unwrap();
        let arm = Arm::follow(&bus, (JointState::TOPIC, JointState::TYPE), arm).unwrap();
        let file = folder.path().join("camera.jpg");
        std::fs::write(&file, desk(true)).unwrap();
        assert!(
            picture(&bus, &file, &arm, LONGEST).is_none(),
            "nobody said it"
        );
        let say = |source: &str, path: &Path, ago_s: f64| {
            let mut eyes = bus
                .publisher_declared(ImageRef::TOPIC, &ImageRef::declaration(), source)
                .unwrap();
            let image = ImageRef {
                path: path.to_str().unwrap().into(),
                width: 1280,
                height: 960,
                encoding: "jpeg".into(),
                stamp: unix_ms() as f64 / 1_000.0 - ago_s,
            };
            let digest = format!("{:x}", Sha256::digest(desk(true)));
            let mut said = json!(image);
            said["sha256"] = json!(digest);
            eyes.publish_json(pai_mind::clock::now_us(), &said).unwrap();
        };
        say("eyes", &file, 5.0);
        assert!(picture(&bus, &file, &arm, LONGEST).is_none(), "too old");
        say("eyes", &folder.path().join("other.jpg"), 0.0);
        assert!(
            picture(&bus, &file, &arm, LONGEST).is_none(),
            "another file"
        );
        say("eyes", &file, 0.0);
        let seen = picture(&bus, &file, &arm, LONGEST).unwrap();
        assert!(unix_ms() - seen.at_ms < 1_000 && seen.pose.is_none());
        let mut decoder = zune_jpeg::JpegDecoder::new(&seen.jpeg);
        decoder.decode_headers().unwrap();
        assert_eq!(decoder.dimensions(), Some((320, 240)));
        // Where the arm stood, by its own word.
        let names = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"];
        let mut body = bus
            .publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
            .unwrap();
        let joints = JointState {
            name: names.map(String::from).into(),
            position: vec![0.5, 0.0, 0.0, 0.0, -0.1],
            velocity: Vec::new(),
            effort: Vec::new(),
            commanded: Vec::new(),
        };
        body.publish_json(pai_mind::clock::now_us(), &joints)
            .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while arm.0.lock().unwrap().is_empty() && Instant::now() < until {
            std::thread::sleep(TICK);
        }
        say("eyes", &file, 0.0);
        let pose = picture(&bus, &file, &arm, LONGEST).unwrap().pose.unwrap();
        assert_eq!((pose.base_yaw, pose.head_pitch), (0.5, -0.1));
        // The next frame lies there already, and the message is still of the one before: neither goes with the other.
        std::fs::write(&file, desk(false)).unwrap();
        assert!(
            picture(&bus, &file, &arm, LONGEST).is_none(),
            "another's time"
        );
        std::fs::write(&file, desk(true)).unwrap();
        assert!(picture(&bus, &file, &arm, LONGEST).is_some());
        let link = folder.path().join("link.jpg");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        say("eyes", &link, 0.0);
        assert!(
            picture(&bus, &link, &arm, LONGEST).is_none(),
            "through a link"
        );
        std::fs::remove_file(&file).unwrap();
        say("eyes", &file, 0.0);
        assert!(
            picture(&bus, &file, &arm, LONGEST).is_none(),
            "the camera is shut"
        );
        assert_eq!(base64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw==");
    }

    /// How many the eyes had in that very picture, by when it was taken: the look before it is said when it is there already, and its own only later. None in
    /// view is 0; nothing said near it, or a look with no time of its own, is not known.
    #[test]
    fn the_eyes_own_word_on_that_picture_stands_beside_the_answer() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path().join("bus")).unwrap();
        let faces = Many::follow(&bus, (Faces::TOPIC, Faces::TYPE), faces).unwrap();
        let bodies = Many::follow(&bus, (Bodies::TOPIC, Bodies::TYPE), bodies).unwrap();
        let mut eyes = bus
            .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
            .unwrap();
        let mut seen = bus
            .publisher_declared(Bodies::TOPIC, &Bodies::declaration(), "eyes")
            .unwrap();
        let face = json!({"id": "f1", "xmin": 0.4, "ymin": 0.4, "xmax": 0.5, "ymax": 0.6, "confidence": 0.9});
        let one = json!({"score": 0.9, "keypoints": []});
        let mut look = |taken_ms: u64, there: bool, aged: bool| {
            let now_us = pai_mind::clock::now_us();
            let mut said = json!({"faces": if there { vec![&face] } else { vec![] }});
            if aged {
                said["age_ms"] = json!(unix_ms() - taken_ms);
            }
            eyes.publish_json(now_us, &said).unwrap();
            if !aged {
                return;
            }
            let stamp = taken_ms as f64 / 1_000.0;
            let body = json!({"stamp": stamp, "bodies": if there { vec![&one] } else { vec![] }, "model": "m"});
            seen.publish_json(now_us, &body).unwrap();
        };
        // One every 250 ms, each said 300 ms behind its picture: somebody, nobody, somebody.
        let first_ms = unix_ms() - 800;
        for (n, there) in [(0, true), (1, false), (2, true)] {
            look(first_ms + 250 * n, there, true);
            std::thread::sleep(Duration::from_millis(30));
        }
        // Says no time of its own.
        look(first_ms + 30_000, true, false);
        let until = Instant::now() + Duration::from_secs(5);
        while (faces.0.lock().unwrap().len() < 3 || bodies.0.lock().unwrap().len() < 3)
            && Instant::now() < until
        {
            std::thread::sleep(TICK);
        }
        for (n, there) in [(0, 1), (1, 0), (2, 1)] {
            let at_ms = first_ms + 250 * n;
            let both = [faces.at(at_ms, 2_000), bodies.at(at_ms, 2_000)];
            assert_eq!(both, [Some(there); 2], "{n}");
        }
        assert_eq!(faces.at(first_ms - 2_500, 2_000), None);
        assert_eq!(
            faces.0.lock().unwrap().len(),
            3,
            "a look with no time is none"
        );
        // A word 1.9 s before a picture is still held once its answer came 8 s behind it, and the next look with it.
        let sparse = Many::default();
        sparse.said(8_100, 1);
        sparse.said(19_900, 0);
        assert_eq!(sparse.at(10_000, 2_000), Some(1));
    }

    /// The arm as the frame was taken and not as it is by now, and unknown where nothing was said near it.
    #[test]
    fn the_arm_stands_as_it_did_when_the_picture_was_taken() {
        let arm = Arm::default();
        let turned = |base_yaw: f64| Pose {
            base_yaw,
            shoulder: 0.0,
            elbow: 0.0,
            head_roll: 0.0,
            head_pitch: 0.0,
        };
        for (at_ms, yaw) in [(10_000, 0.0), (10_100, 0.1), (10_500, 0.5)] {
            arm.said(at_ms, turned(yaw));
        }
        assert_eq!(arm.at(10_060, FRESH_MS), Some(turned(0.1)));
        assert_eq!(arm.at(10_010, FRESH_MS), Some(turned(0.0)));
        assert_eq!(arm.at(10_500 + FRESH_MS, FRESH_MS), Some(turned(0.5)));
        assert_eq!(arm.at(10_501 + FRESH_MS, FRESH_MS), None);
        arm.said(30_000, turned(1.0));
        assert_eq!(arm.0.lock().unwrap().len(), 1);
    }

    /// A slow answer brings no second question about the same moment behind it, and a frame that stands still is asked of once.
    /// Larger than the lamp has it, and never larger than it was; another page in place of the lamp's, by its name on each line; one that asks nothing is refused before the hour begins.
    #[test]
    fn it_may_see_better_than_the_lamp_and_ask_something_else() {
        let size = |jpeg: &[u8]| {
            let mut decoder = zune_jpeg::JpegDecoder::new(jpeg);
            decoder.decode_headers().unwrap();
            decoder.dimensions().unwrap()
        };
        let frame = desk(true);
        for (longest, seen) in [
            (LONGEST, (320, 240)),
            (960, (960, 720)),
            (5_000, (1_280, 960)),
        ] {
            assert_eq!(size(&small(&frame, longest).unwrap()), seen);
        }
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("page.md");
        assert!(Page::of(&file).is_err(), "there is none");
        std::fs::write(&file, " \n").unwrap();
        assert!(Page::of(&file).is_err(), "it asks nothing");
        std::fs::write(&file, "What in this picture looks like a person?\n").unwrap();
        let (page, jpeg) = (Page::of(&file).unwrap(), small(&frame, 960).unwrap());
        assert_eq!(page.name.as_ref().map(String::len), Some(8));
        let out_file = folder.path().join("out");
        let mut out = std::fs::File::create(&out_file).unwrap();
        let (model, began) = (Sees::default(), Instant::now());
        let mut witness = Witness {
            every: Duration::from_millis(5),
            minutes: Duration::from_millis(60),
            within: WITHIN,
            page: &page,
            longest: 960,
            picture: &|| {
                Some(Seen {
                    at_ms: began.elapsed().as_millis() as u64,
                    jpeg: jpeg.clone(),
                    pose: None,
                })
            },
            eyes: &|_| [None; 2],
            may_look: &|| true,
            forgot: &mut || false,
            stop: &AtomicBool::new(false),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime
            .block_on(witness.watch(&model, &mut out, &mut Told::default()))
            .unwrap();
        let asked = model.asked.lock().unwrap();
        let messages = &asked[0].messages;
        assert_eq!(
            messages[0]["content"],
            "What in this picture looks like a person?"
        );
        let url = messages[1]["content"][1]["image_url"]["url"].as_str();
        assert!(url.unwrap().ends_with(&base64(&jpeg)), "the larger one");
        let line: Value = serde_json::from_str(
            std::fs::read_to_string(&out_file)
                .unwrap()
                .lines()
                .next()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(line["longest"], 960);
        assert_eq!(line["page"].as_str(), page.name.as_deref());
    }

    #[test]
    fn a_long_answer_is_not_made_up_for_and_one_picture_is_one_question() {
        struct Slow(Mutex<Vec<Instant>>);
        impl Model for Slow {
            fn ask(&self, _: Ask) -> mpsc::Receiver<Piece> {
                let (to, from) = mpsc::channel(2);
                let first = {
                    let mut asked = self.0.lock().unwrap();
                    asked.push(Instant::now());
                    asked.len() == 1
                };
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(if first { 650 } else { 1 })).await;
                    let _ = to.send(Piece::Text("seen: a desk".into())).await;
                    let _ = to.send(Piece::Done).await;
                });
                from
            }
        }
        let folder = tempfile::tempdir().unwrap();
        let mut out = std::fs::File::create(folder.path().join("out")).unwrap();
        let (jpeg, began) = (small(&desk(false), LONGEST).unwrap(), Instant::now());
        for stands in [false, true] {
            let model = Slow(Mutex::default());
            let mut told = Told::default();
            let at_ms = || {
                if stands {
                    1
                } else {
                    began.elapsed().as_millis() as u64
                }
            };
            let mut witness = Witness {
                every: Duration::from_millis(300),
                minutes: Duration::from_millis(1_400),
                within: WITHIN,
                page: &Page::lamps(),
                longest: LONGEST,
                picture: &|| {
                    Some(Seen {
                        at_ms: at_ms(),
                        jpeg: jpeg.clone(),
                        pose: None,
                    })
                },
                eyes: &|_| [None; 2],
                may_look: &|| true,
                forgot: &mut || false,
                stop: &AtomicBool::new(false),
            };
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime
                .block_on(witness.watch(&model, &mut out, &mut told))
                .unwrap();
            let asked = model.0.lock().unwrap();
            if stands {
                assert_eq!(asked.len(), 1);
                assert!(told.again > 0);
            } else {
                assert!(asked.len() >= 3 && told.again == 0, "{told:?}");
                let apart = asked.windows(2).map(|two| two[1] - two[0]);
                assert!(apart.min().unwrap() >= Duration::from_millis(290));
            }
        }
    }
}
