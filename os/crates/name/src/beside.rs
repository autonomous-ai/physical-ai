//! The pair beside the ear of today: it hears the same sound, and the ear tells the name by it for as
//! long as it hears (`told.rs`). It publishes nothing itself, and nothing it fails to do reaches the ear.
//!
//! It is a program of its own, this same file started again (`pai-name beside`), so that nothing
//! that ends it ends the ear: the larger model is run by a native library. The ear hands it each
//! block it heard, through a pipe, and never waits: what finds no room is lost to the pair alone.
//! It never subscribes to the ear's sounds itself: a sleeping lamp's is said for the ear alone, and
//! with a second listener not at all ([`Audio::SLEEP_TOPIC`]). Once it is gone it is started
//! again, each time after a longer wait.
//!
//! While the lamp speaks it hears the sound that keeps a person's voice instead (`mic2/over_voice`).
//! While the board is hot, or nobody says how warm it is, it rests and the ear hears alone. It hears
//! the name alone: "stop", "wait" and "hold on" stay with `pai-stop`.
use crate::{
    engine::{self, First, Unusable},
    follows::{Follows, Source},
    own::{self, take},
    pair::{Judge, Judged, Limits, Pair, Verdict},
    said::GAP,
    told::{Calls, SAYS, SILENT, Told},
};
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_msgs::{
    Acting, Audio, BoardHeat, BoardState, BodyNow, BodyPosture, CallVerdict, HearingLine,
    HeatLevel, MicrophoneSound, Voice as VoiceIs, VoiceState,
};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

/// Whose reader it is on the bus: its own queue on each topic.
const NAME: &str = "name_pair";
/// It hears over the lamp's voice this long after it, for a word begun in it.
const TAIL_US: u64 = 1_000_000;
/// From this warm on, by the board's warmest sensor and in this many readings in a row, the pair rests until it is this cool again. A call
/// sets its larger model to work, and a sensor beside it jumps and is cool at the next reading: on a test lamp each of 11 rests was one
/// reading, 6 of them begun by a call (31 Dec). The board slows its processors from 90. From 80 until under 75 the pair rested for a third of
/// the time beside a television, and the board stayed as warm; by the same readings from 85 it wouldn't have (one evening of one lamp, 31 Dec).
const HOT_C: f32 = 85.0;
const HOT_READINGS: u32 = 2;
const COOL_C: f32 = 80.0;
/// What was said of the board counts for this long, as both topics say ([`BoardState::declaration`], [`BoardHeat::LASTS`]).
const WARMTH_LASTS_US: u64 = 15_000_000;

/// Why it rests.
const HOT: &str = "the board is hot";
const HEALTH_SAYS_HOT: &str = "pai-health says the board is hot";
const UNKNOWN: &str = "nobody says how warm the board is";

/// Blocks of 20 ms that may wait for it: two seconds.
const WAITING: usize = 100;

/// How long after its end it is started again: the first time, and at most. The wait doubles, and
/// is short again after one that ran for [`RAN`].
const AGAIN: Duration = Duration::from_secs(5);
const AT_MOST: Duration = Duration::from_secs(300);
const RAN: Duration = Duration::from_secs(600);
/// How much lower it runs than the ear, and how much sooner the kernel ends it for want of memory.
const NICER: i32 = 5;
const LET_GO: &str = "500";
/// How it ends when its files can't be used: missing, or other bytes than this program's.
pub const REFUSED: u8 = 3;
/// The longest frame's header and payload: 20 ms of sound are 640 bytes.
const LONGEST: usize = 64 * 1024;

/// With no sound, how often the ear's side looks whether the program still runs, and how often the
/// program reads what the lamp is at.
const LOOKS_AT_LEAST: Duration = Duration::from_secs(1);
const READS_AT_LEAST: Duration = Duration::from_millis(100);
/// How often the journal has its counts.
const MINUTE: Duration = Duration::from_secs(60);

/// What it is started with.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// The folder with the pair's files ([`crate::pinned::FILES`]).
    pub models: PathBuf,
    /// ONNX Runtime's file.
    pub runtime: PathBuf,
    /// The bus's directory.
    pub bus: PathBuf,
    /// Threads the larger model reckons on ([`engine::THREADS`]).
    pub threads: usize,
}

/// A block of sound as the bus gave it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Block {
    topic: String,
    source: String,
    boot: String,
    at_us: u64,
    #[serde(skip)]
    payload: Vec<u8>,
}

impl From<&Message> for Block {
    fn from(message: &Message) -> Self {
        Self {
            topic: message.header.topic.clone(),
            source: message.header.source.clone(),
            boot: message.header.boot.clone(),
            at_us: message.header.at_us,
            payload: message.payload.clone(),
        }
    }
}

impl Block {
    /// Both lengths, the header and the sound.
    fn write(&self, to: &mut impl Write) -> io::Result<()> {
        let header = serde_json::to_vec(self)?;
        let mut frame = Vec::with_capacity(8 + header.len() + self.payload.len());
        for part in [&header, &self.payload] {
            let length = u32::try_from(part.len()).map_err(io::Error::other)?;
            frame.extend(length.to_le_bytes());
        }
        frame.extend(header);
        frame.extend(&self.payload);
        to.write_all(&frame)
    }

    /// The next block, or an error once there is none.
    fn read(from: &mut impl Read) -> io::Result<Self> {
        let mut length = || -> io::Result<usize> {
            let mut bytes = [0; 4];
            from.read_exact(&mut bytes)?;
            let length = u32::from_le_bytes(bytes) as usize;
            match length <= LONGEST {
                true => Ok(length),
                false => Err(io::Error::other("a block too long")),
            }
        };
        let (header, payload) = (length()?, length()?);
        let mut bytes = vec![0; header];
        from.read_exact(&mut bytes)?;
        let mut block: Self = serde_json::from_slice(&bytes)?;
        block.payload = vec![0; payload];
        from.read_exact(&mut block.payload)?;
        Ok(block)
    }
}

/// Keep the pair running beside the ear, whose program calls this. What the ear hears is given to
/// it with `try_send`: that never waits, and fails alone.
pub fn start(options: Options, log: fn(&str)) -> Beside {
    let (give, sound) = sync_channel(WAITING);
    let (tell, told) = sync_channel(WAITING);
    let beside = Beside { give, told };
    if let Some(file) = engine::missing(&options.models, &options.runtime) {
        log(&format!(
            "the pair isn't on this lamp, the ear hears alone: no {file}"
        ));
        return beside;
    }
    let keep = move || {
        let mut wait = AGAIN;
        loop {
            let began = Instant::now();
            let fed = feed(&options, &sound, &tell);
            // The ear hears for itself from here on.
            let _ = tell.send(Told::Gone);
            let why = match fed {
                Ok(()) => return,
                // Its files are other ones, which another try doesn't mend: it has said so.
                Err(End::Refused) => return,
                Err(End::Gone(why)) => why,
            };
            if began.elapsed() >= RAN {
                wait = AGAIN;
            }
            log(&format!(
                "the pair is gone, the ear goes on alone: {why}; again in {} s",
                wait.as_secs()
            ));
            std::thread::sleep(wait);
            wait = (wait * 2).min(AT_MOST);
            // What waited meanwhile is old.
            while sound.try_recv().is_ok() {}
        }
    };
    let begun = std::thread::Builder::new()
        .name("name-pair".into())
        .spawn(keep);
    if let Err(why) = begun {
        log(&format!(
            "the pair has no thread, the ear goes on alone: {why}"
        ));
    }
    beside
}

/// The ear's ends of the program it started.
pub struct Beside {
    /// Takes a block; what finds no room is lost to the pair alone.
    pub give: SyncSender<Block>,
    /// What the pair says it heard.
    pub told: Receiver<Told>,
}

/// How the program ended.
enum End {
    /// With [`REFUSED`].
    Refused,
    Gone(String),
}

impl From<io::Error> for End {
    fn from(why: io::Error) -> Self {
        Self::Gone(why.to_string())
    }
}

/// Start the program and give it the sound until it is gone: why. `Ok` once the ear is.
fn feed(options: &Options, sound: &Receiver<Block>, tell: &SyncSender<Told>) -> Result<(), End> {
    // This very file, though an update has put another in its place by now.
    let this = match cfg!(target_os = "linux") {
        true => "/proc/self/exe".into(),
        false => std::env::current_exe()?,
    };
    let mut child = Command::new(this)
        .arg("beside")
        .args([&options.models, &options.runtime, &options.bus])
        .arg(options.threads.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let Some(mut to) = child.stdin.take() else {
        return Err(End::Gone("it has no pipe".into()));
    };
    let says = child.stdout.take().map(|says| {
        let tell = tell.clone();
        std::thread::Builder::new()
            .name("pair-says".into())
            .spawn(move || {
                for line in io::BufReader::new(says).lines().map_while(Result::ok) {
                    if let Ok(told) = line.parse()
                        && tell.send(told).is_err()
                    {
                        break;
                    }
                }
            })
    });
    let gone = loop {
        match sound.recv_timeout(LOOKS_AT_LEAST) {
            Ok(block) => {
                if block.write(&mut to).is_err() {
                    break true;
                }
            }
            Err(RecvTimeoutError::Timeout) if child.try_wait()?.is_some() => break true,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break false,
        }
    };
    drop(to);
    let _ = child.kill();
    let ended = child.wait()?;
    // Its last line is heard before its end is told.
    if let Some(Ok(says)) = says {
        let _ = says.join();
    }
    match gone {
        true if ended.code() == Some(REFUSED.into()) => Err(End::Refused),
        true => Err(End::Gone(ended.to_string())),
        false => Ok(()),
    }
}

/// The program the ear started: hear what comes on standard input, until that is closed.
/// An error with whether another try is of use: not where its files can't be used.
pub fn run(options: &Options, log: fn(&str)) -> Result<(), (String, bool)> {
    // They share two cores and the memory: the ear comes first. Neither is needed to hear.
    let nice = rustix::process::nice(NICER).map(drop);
    let last = std::fs::write("/proc/self/oom_score_adj", LET_GO);
    // By its own name in what counts heat and memory, and not "exe".
    let _ = std::fs::write("/proc/self/comm", "pai-name-pair");
    if nice.is_err() || last.is_err() {
        log("the pair runs as high as the ear");
    }
    let again = |why: io::Error| (why.to_string(), true);
    let (give, sound) = sync_channel(WAITING);
    // Read from the beginning, and let go until it is loaded: it begins on the sound of then.
    let loaded = Arc::new(AtomicBool::new(false));
    let hears = loaded.clone();
    std::thread::Builder::new()
        .name("pair-sound".into())
        .spawn(move || {
            let mut from = io::stdin().lock();
            while let Ok(block) = Block::read(&mut from) {
                if hears.load(Ordering::Acquire) && give.send(block).is_err() {
                    break;
                }
            }
            // The ear is gone, or wants another: at once, whatever is still being worked on.
            std::process::exit(0);
        })
        .map_err(again)?;
    let began = Instant::now();
    let models =
        engine::load(&options.models, &options.runtime, options.threads).map_err(|unusable| {
            match unusable {
                Unusable::Files(why) => (why, false),
                Unusable::Now(why) => (why, true),
            }
        })?;
    log(&format!(
        "the pair is loaded: ms={}",
        began.elapsed().as_millis()
    ));
    let bus = Bus::new(&options.bus).map_err(again)?;
    loaded.store(true, Ordering::Release);
    listen(&bus, models, &sound, log).map_err(|why| (why, true))
}

/// Where the lamp says its own name: any "lamp", as the pair may take "I'm Lamp" for a call.
fn any_lamp(text: &str) -> Vec<(usize, usize)> {
    let words = own::words_in(text).into_iter();
    let lamps = words.filter(|(_, _, word)| word == "lamp");
    lamps.map(|(from, to, _)| (from, to)).collect()
}

/// What the lamp is at.
struct Lamp {
    says: own::Voice,
    state: Subscriber,
    posture: Subscriber,
    body: Subscriber,
    board: Subscriber,
    heat: Subscriber,
    acting: Acting,
    speaking: bool,
    spoke_us: Option<u64>,
    /// The board is hot, by the warmer of what its two topics said last, each with when that came. Not when it was stamped: pai-health
    /// stamps `board/state` by the time since its own start, and by that no lamp's warmth was ever known. What is too old the bus keeps back.
    hot: bool,
    warmth: [Warmth; 2],
    /// `pai-health`'s own word that the board is hot, and when it came: no reading of ours, so one is enough.
    said_hot_us: Option<u64>,
    /// Lines that are over, and what was judged of them, for their times alone.
    lines: Subscriber,
    verdicts: Subscriber,
}

impl Lamp {
    fn on(bus: &Bus) -> std::io::Result<Self> {
        Ok(Self {
            says: own::Voice::on(bus, NAME, any_lamp)?,
            state: bus.subscribe_typed(VoiceState::TOPIC, NAME, VoiceState::TYPE)?,
            posture: bus.subscribe_typed(BodyPosture::TOPIC, NAME, BodyPosture::TYPE)?,
            body: bus.subscribe_typed(BodyNow::TOPIC, NAME, BodyNow::TYPE)?,
            board: bus.subscribe_typed(BoardState::TOPIC, NAME, BoardState::TYPE)?,
            heat: bus.subscribe_typed(BoardHeat::TOPIC, NAME, BoardHeat::TYPE)?,
            acting: Acting::new(),
            speaking: false,
            spoke_us: None,
            hot: false,
            warmth: [Warmth::default(); 2],
            said_hot_us: None,
            lines: bus.subscribe_typed(HearingLine::TOPIC, NAME, HearingLine::TYPE)?,
            verdicts: bus.subscribe_typed(CallVerdict::TOPIC, NAME, CallVerdict::TYPE)?,
        })
    }

    fn read(&mut self) {
        let (speaking, acting) = (&mut self.speaking, &mut self.acting);
        let ([by_state, by_heat], said_hot_us) = (&mut self.warmth, &mut self.said_hot_us);
        let now_us = monotonic_us();
        take(&mut self.state, |message| {
            if let Ok(state) = message.parse::<VoiceState>() {
                *speaking = state.with_what_it_holds() == VoiceIs::Speaking;
            }
        });
        take(&mut self.posture, |message| {
            if let Ok(posture) = message.parse::<BodyPosture>() {
                acting.posture(&posture, monotonic_us());
            }
        });
        take(&mut self.body, |message| {
            if let Ok(now) = message.parse::<BodyNow>() {
                acting.body(&now, monotonic_us());
            }
        });
        take(&mut self.board, |message| {
            if let Ok(board) = message.parse::<BoardState>()
                && let Some(warmest) = board.temperature_c.values().copied().reduce(f32::max)
            {
                by_state.reads(warmest, now_us);
            }
        });
        take(&mut self.heat, |message| {
            if let Ok(heat) = message.parse::<BoardHeat>()
                && heat.check().is_ok()
            {
                by_heat.reads(heat.c, now_us);
                *said_hot_us = (heat.level == HeatLevel::Hot).then_some(now_us);
            }
        });
        if let Some(warmest) = self.warmest(now_us) {
            let again = self.warmth.iter().any(|by| by.is_hot_again(now_us));
            self.hot = is_hot(self.hot, warmest, again);
        }
        self.says.read();
        let now_us = monotonic_us();
        let sounds_until_us = self.says.own.sounds_until_us();
        if self.speaking || sounds_until_us.is_some_and(|until_us| now_us <= until_us) {
            self.spoke_us = Some(now_us);
        }
    }

    /// The warmest of what was said of the board and still counts.
    fn warmest(&self, now_us: u64) -> Option<f32> {
        (self.warmth.iter())
            .filter_map(|by| by.now(now_us))
            .reduce(f32::max)
    }

    /// Why it rests and leaves the hearing to the ear, if it does. Not knowing how warm the board is
    /// counts as too warm.
    fn rests(&self, now_us: u64) -> Option<&'static str> {
        match self.warmest(now_us) {
            None => Some(UNKNOWN),
            Some(_)
                if self
                    .said_hot_us
                    .is_some_and(|came_us| lasts(came_us, now_us)) =>
            {
                Some(HEALTH_SAYS_HOT)
            }
            Some(_) => self.hot.then_some(HOT),
        }
    }

    /// When a line's speech ended and when it was judged for good, on the clock the pair's yes is
    /// dated by: whether the larger model's answer came in time for the judge. No word of it.
    fn times(&mut self, log: fn(&str)) {
        take(&mut self.lines, |message| {
            if let Ok(line) = message.parse::<HearingLine>()
                && line.r#final
            {
                let spoke_us = line.sound.map(|sound| u64::from(sound.for_ms) * 1_000);
                log(&format!(
                    "a line is over: line={} start_us={} ended_us={} told_us={}",
                    line.line,
                    line.start_us,
                    spoke_us.map_or("-".into(), |us| (line.start_us + us).to_string()),
                    message.header.at_us,
                ));
            }
        });
        take(&mut self.verdicts, |message| {
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && (verdict.settled || verdict.called.open)
            {
                log(&format!(
                    "a line is judged: line={} called={} settled={} judged_us={}",
                    verdict.line, verdict.called.open, verdict.settled, message.header.at_us,
                ));
            }
        });
    }

    /// Whether it speaks, or did a moment ago.
    fn speaks(&self, now_us: u64) -> bool {
        self.spoke_us
            .is_some_and(|spoke_us| now_us <= spoke_us + TAIL_US)
    }

    fn moves(&self, now_us: u64) -> bool {
        self.acting.moves(now_us) == Some(true)
    }

    fn doing(&self, now_us: u64) -> &'static str {
        match (self.speaks(now_us), self.moves(now_us)) {
            (true, _) => "speaking",
            (false, true) => "moving",
            (false, false) => "quiet",
        }
    }
}

/// What one topic says of the board's warmth.
#[derive(Clone, Copy, Debug, Default)]
struct Warmth {
    /// Its last reading, and when that came.
    last: Option<(f32, u64)>,
    /// How many readings in a row were at [`HOT_C`] or more.
    hot: u32,
}

impl Warmth {
    fn reads(&mut self, c: f32, now_us: u64) {
        let before = self.now(now_us).map_or(0, |_| self.hot);
        self.hot = if c >= HOT_C { before + 1 } else { 0 };
        self.last = Some((c, now_us));
    }

    /// Its last reading, while that counts.
    fn now(&self, now_us: u64) -> Option<f32> {
        self.last
            .filter(|&(_, came_us)| lasts(came_us, now_us))
            .map(|(c, _)| c)
    }

    fn is_hot_again(&self, now_us: u64) -> bool {
        self.hot >= HOT_READINGS && self.now(now_us).is_some()
    }
}

fn lasts(came_us: u64, now_us: u64) -> bool {
    now_us.saturating_sub(came_us) <= WARMTH_LASTS_US
}

/// Whether the board is too warm for more work, by its warmest sensor, and was so before: it begins with a second hot reading in a row.
fn is_hot(was: bool, warmest: f32, again: bool) -> bool {
    if was { warmest >= COOL_C } else { again }
}

/// Whether a rest for `why` begins only once the open call is decided: a second at most, and the caller isn't left half heard. Not where
/// nobody says how warm it is, nor where `pai-health` itself calls it hot.
fn waits_for_a_call(leads: bool, why: Option<&str>, decides: bool) -> bool {
    leads && decides && why == Some(HOT)
}

/// What the ear is told as the pair begins or ceases to hear: that it rests first of all, so that what the ear heard and kept for the pair's
/// word is told as it was, and not as half sure.
fn in_order(says: Told, shuts: Vec<Told>) -> Vec<Told> {
    match says {
        Told::Rests => [vec![says], shuts].concat(),
        _ => [shuts, vec![says]].concat(),
    }
}

/// One sound and the pair on it.
struct Ear {
    pair: Pair<First>,
    source: Source,
    calls: Calls,
}

impl Ear {
    fn new(first: &First, limits: &Limits, judge: &Judge) -> Result<Self, String> {
        let mut pair = Pair::new(first, limits, judge.clone(), false)?;
        // The name alone: `pai-stop` hears "stop", and a question about an order while the lamp
        // speaks heats the board for nothing.
        pair.busy = false;
        Ok(Self {
            pair,
            source: Source::default(),
            calls: Calls::default(),
        })
    }

    fn hear(&mut self, first: &mut First, message: &Block) -> Result<Vec<Judged>, String> {
        let Ok((MicrophoneSound { audio, .. }, samples)) = MicrophoneSound::split(&message.payload)
        else {
            return Ok(Vec::new());
        };
        let known = audio.sample_rate == 16_000
            && audio.channels == 1
            && audio.sample_format == Audio::S16LE
            && samples.len().is_multiple_of(2);
        if !known {
            return Ok(Vec::new());
        }

        let follows = self.source.block(
            &message.source,
            &message.boot,
            audio.sequence,
            message.at_us,
        );
        if follows != Follows::On {
            self.pair.forget(first)?;
        }
        let samples: Vec<i16> = samples
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        self.pair.hear(first, &samples)
    }
}

/// What a minute's line counts.
#[derive(Default)]
struct Minute {
    blocks: u64,
    small: Duration,
    small_longest: Duration,
    behind: Duration,
}

fn listen(
    bus: &Bus,
    (mut first, second, limits): (First, engine::Second, Limits),
    sound: &Receiver<Block>,
    log: fn(&str),
) -> Result<(), String> {
    let said = |why: std::io::Error| why.to_string();
    let judge = Judge::start(second)?;
    let mut ear = Ear::new(&first, &limits, &judge)?;
    let mut over = Ear::new(&first, &limits, &judge)?;
    let mut lamp = Lamp::on(bus).map_err(said)?;
    let topic = Audio::OVER_VOICE_TOPIC;
    let mut over_voice = bus
        .subscribe_typed(topic, NAME, Audio::TYPE)
        .map_err(said)?;
    log(&format!("the pair listens beside: over_its_voice={topic}"));
    let (mut told, mut minute) = (Instant::now(), Minute::default());
    let mut hears_over = false;
    // Whether it rests, and why, as the journal said last.
    let mut rested: Option<Option<&str>> = None;
    let mut said_at: Option<Instant> = None;
    let mut heard_at = Instant::now();
    loop {
        let message = match sound.recv_timeout(READS_AT_LEAST) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            // The ear is gone, and the program with it.
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // Sound that comes no more, as when the microphone is closed: nothing stays open for it.
        match message {
            Some(_) => heard_at = Instant::now(),
            // An answer still to come is let go as well: no more sound comes to take it with.
            None if heard_at.elapsed() >= GAP => {
                for ear in [&mut ear, &mut over] {
                    if ear.calls.is_open() || ear.pair.waits_for_an_answer() {
                        ear.pair.forget(&first)?;
                        ear.calls.shuts().into_iter().for_each(tell);
                    }
                }
            }
            None => {}
        }
        lamp.read();
        lamp.times(log);
        let now_us = monotonic_us();
        if told.elapsed() >= MINUTE {
            told = Instant::now();
            let Minute {
                blocks,
                small,
                small_longest,
                behind,
            } = std::mem::take(&mut minute);
            let of_ear = std::mem::take(&mut ear.pair.spent);
            let of_over = std::mem::take(&mut over.pair.spent);
            log(&format!(
                "pair, last minute: blocks={blocks} small_ms={} small_longest_ms={} answers={} larger_ms={} longest_ms={} behind_ms={} asked_in_all={} not_free_in_all={} passed_over_in_all={} name_opened_in_all={} name_refused_in_all={} rests={}",
                small.as_millis(),
                small_longest.as_millis(),
                of_ear.answers + of_over.answers,
                (of_ear.took + of_over.took).as_millis(),
                of_ear.longest.max(of_over.longest).as_millis(),
                behind.as_millis(),
                ear.pair.asked + over.pair.asked,
                ear.pair.not_free + over.pair.not_free,
                ear.pair.passed_over + over.pair.passed_over,
                ear.pair.openings + over.pair.openings,
                ear.pair.refused + over.pair.refused,
                lamp.rests(now_us).is_some(),
            ));
        }
        // Until its one verdict, and not while any answer is still to come: where something like the name goes on, as beside a television, one
        // question follows the other, and it would never rest.
        let decides = ear.calls.is_open() || over.calls.is_open();
        let rests = lamp.rests(now_us);
        let rests = rests.filter(|why| !waits_for_a_call(rested == Some(None), Some(why), decides));
        let says = if rests.is_some() {
            Told::Rests
        } else {
            Told::Hears
        };
        if said_at.is_none_or(|at| at.elapsed() >= SAYS) {
            said_at = Some(Instant::now());
            tell(says);
        }
        // An answer that doesn't come, where one takes under a second: only another program helps.
        for ear in [&ear, &over] {
            if ear.pair.waited().is_some_and(|waited| waited >= SILENT) {
                return Err("the larger model doesn't answer".into());
            }
        }
        let was = hears_over;
        // An answer still to come is waited for, either way: a name said at the very end of its
        // voice, or just before it began.
        hears_over = match was {
            true => lamp.speaks(now_us) || over.pair.waits_for_an_answer(),
            false => lamp.speaks(now_us) && !ear.pair.waits_for_an_answer(),
        };
        let mut waiting = Vec::new();
        take(&mut over_voice, |message| {
            waiting.push(Block::from(message))
        });
        // Hot, or nobody knows, it rests altogether until the board is cool.
        if rested.replace(rests) != Some(rests) {
            match rests {
                Some(why) => log(&format!("the pair rests, the ear hears alone: {why}")),
                None => log("the board is cool: the pair hears"),
            }
            let mut shuts = Vec::new();
            for ear in [&mut ear, &mut over] {
                ear.pair.forget(&first)?;
                shuts.extend(ear.calls.shuts());
            }
            in_order(says, shuts).into_iter().for_each(tell);
            hears_over = false;
        }
        if rests.is_some() {
            hears_over = false;
            continue;
        }
        // While it speaks the name is heard in the sound over its voice alone.
        if hears_over != was {
            // The one that is left is given no more sound to take an answer with.
            let left = if was { &mut over } else { &mut ear };
            left.pair.forget(&first)?;
            left.calls.shuts().into_iter().for_each(tell);
        }
        if hears_over && !was {
            over.pair.forget(&first)?;
        }
        for message in waiting.iter().filter(|_| hears_over) {
            hear(&mut over, &mut first, message, &lamp, &mut minute, log)?
                .into_iter()
                .for_each(tell);
        }
        // While it speaks, the sound over its voice is enough: heard twice, each question would be
        // put twice.
        if let Some(message) = message.filter(|_| !hears_over) {
            hear(&mut ear, &mut first, &message, &lamp, &mut minute, log)?
                .into_iter()
                .for_each(tell);
        }
    }
}

/// To the ear. It is gone if nobody reads this, and this program with it.
fn tell(told: Told) {
    let _ = writeln!(io::stdout().lock(), "{told}");
}

fn hear(
    ear: &mut Ear,
    first: &mut First,
    message: &Block,
    lamp: &Lamp,
    minute: &mut Minute,
    log: fn(&str),
) -> Result<Vec<Told>, String> {
    let began = Instant::now();
    let judged = ear.hear(first, message)?;
    minute.blocks += 1;
    let took = began.elapsed();
    minute.small += took;
    minute.small_longest = minute.small_longest.max(took);
    let now_us = monotonic_us();
    // Sound that waited in its queue is that much older.
    let behind_us = now_us.saturating_sub(message.at_us);
    minute.behind = minute.behind.max(Duration::from_micros(behind_us));
    for heard in &judged {
        let word_us = now_us.saturating_sub(began_us_ago(heard, behind_us));
        log(&line(
            now_us,
            heard,
            &message.topic,
            behind_us,
            lamp.doing(now_us),
            lamp.says.own.is_saying(word_us),
        ));
    }
    let since = |steps: u64| now_us.saturating_sub(steps * 80_000 + behind_us);
    let called = ear.pair.called().map(|(steps, best)| (since(steps), best));
    let surest = ear.pair.name_surest().unwrap_or(u64::MAX);
    let answers = judged.into_iter().map(|judged| {
        let word_us = since(judged.back + judged.open);
        // It is asked at the first sound of the name, which goes on while the answer is reckoned.
        let at_us = since(judged.back.min(surest));
        (judged, word_us, at_us)
    });
    let own = |at_us| lamp.says.own.is_saying(at_us);
    let waits = ear.pair.waits_for_an_answer();
    Ok(ear.calls.heard(answers, called, waits, own))
}

/// How long ago the word opened, which is when the small model first heard it.
fn began_us_ago(heard: &Judged, behind_us: u64) -> u64 {
    (heard.back + heard.open) * 80_000 + behind_us
}

fn line(now_us: u64, heard: &Judged, topic: &str, behind_us: u64, lamp: &str, own: bool) -> String {
    let verdict = match heard.verdict {
        Verdict::Yes => "yes",
        Verdict::No => "no",
    };
    format!(
        "pair heard: word={:?} verdict={verdict} score={:.3} first={:.3} second={:.3} word_us={} answered_us={now_us} took_ms={} sound={topic} lamp={lamp} own={own} to={}",
        heard.word,
        heard.score,
        heard.first,
        heard.second,
        now_us.saturating_sub(began_us_ago(heard, behind_us)),
        heard.took.as_millis(),
        heard.to.as_deref().unwrap_or("-"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::HeatLevel;

    #[test]
    fn a_warm_board_stays_warm_until_it_has_cooled() {
        assert!(!is_hot(false, 87.0, false));
        assert!(is_hot(false, 85.0, true));
        assert!(is_hot(true, 80.0, false));
        assert!(!is_hot(true, 79.9, false));
    }

    #[test]
    fn it_rests_while_the_board_is_hot_and_while_nobody_says_how_warm_it_is() {
        let root = std::env::temp_dir().join(format!("name-warmth-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let declared = BoardState::declaration();
        let mut board = bus
            .publisher_declared(BoardState::TOPIC, &declared, "health")
            .unwrap();
        let mut lamp = Lamp::on(&bus).unwrap();
        lamp.read();
        let unknown = Some("nobody says how warm the board is");
        assert_eq!(lamp.rests(monotonic_us()), unknown);
        let mut says = |degrees: Option<f32>| {
            let state = BoardState {
                temperature_c: degrees.map(|c| ("cpu".to_owned(), c)).into_iter().collect(),
                cpu_load: 0.1,
                memory_used: 0.1,
                disk_free: 0.9,
                uptime_s: 1,
                wifi_dbm: None,
                clock_synced: None,
            };
            board.publish_json(monotonic_us(), &state).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            lamp.read();
            let now_us = monotonic_us();
            (lamp.rests(now_us), lamp.rests(now_us + WARMTH_LASTS_US + 1))
        };
        // Said, it hears; said no more, it rests.
        assert_eq!(says(Some(60.0)), (None, unknown));
        let hot = Some(HOT);
        assert_eq!(says(Some(85.0)), (None, unknown), "one hot reading");
        assert_eq!(says(Some(85.0)), (hot, unknown));
        assert_eq!(says(Some(81.0)).0, hot);
        // A board without a sensor says nothing: what was said before still counts for its time.
        assert_eq!(says(None).0, hot);
        assert_eq!(says(Some(79.0)).0, None);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// As on the test lamp: 70, 87, 70.
    #[test]
    fn one_hot_reading_is_no_rest_and_two_in_a_row_are() {
        let mut by = Warmth::default();
        let mut hot = false;
        let mut now_us = 100_000_000;
        let mut reads = |c: f32, after_us: u64| {
            now_us += after_us;
            by.reads(c, now_us);
            hot = is_hot(hot, by.now(now_us).unwrap(), by.is_hot_again(now_us));
            hot
        };
        let five = 5_000_000;
        assert_eq!(
            [70.0, 87.1, 70.0, 86.0, 84.9].map(|c| reads(c, five)),
            [false; 5]
        );
        assert_eq!(
            [85.0, 85.0, 81.0, 79.9].map(|c| reads(c, five)),
            [false, true, true, false]
        );
        // Two that are far apart aren't in a row.
        assert_eq!(
            [reads(86.0, five), reads(86.0, WARMTH_LASTS_US + 1)],
            [false, false]
        );
    }

    #[test]
    fn no_rest_begins_in_the_middle_of_a_call_but_where_nobody_knows() {
        assert!(waits_for_a_call(true, Some(HOT), true));
        assert!(!waits_for_a_call(true, Some(HOT), false));
        assert!(
            !waits_for_a_call(false, Some(HOT), true),
            "it rests already"
        );
        assert!(!waits_for_a_call(true, Some(UNKNOWN), true));
        assert!(!waits_for_a_call(true, Some(HEALTH_SAYS_HOT), true));
    }

    /// Today's ear was sure and waited for the pair's word as the rest began.
    #[test]
    fn what_todays_ear_kept_is_told_as_it_was_where_a_rest_begins() {
        use crate::told::{Leads, News};
        use pai_msgs::NameHeard;
        let now = Instant::now();
        let (mut leads, mut news) = (Leads::default(), Vec::new());
        leads.told(Told::Hears, now, 1_000_000, &mut news);
        let since_us = 60_000_000;
        leads.told(
            Told::Opens {
                since_us,
                score: 0.3,
            },
            now,
            since_us,
            &mut news,
        );
        let name = NameHeard {
            hearing: since_us + 1,
            score: 0.944,
            ago_ms: 400,
            rising: false,
            greeted: None,
        };
        leads.beside(name, since_us + 300_000, &mut news);
        news.clear();
        for told in in_order(Told::Rests, vec![Told::No { since_us }]) {
            leads.told(told, now, since_us + 500_000, &mut news);
        }
        let told = |news: &News| matches!(news, News::Name(name) if name.score == 0.944);
        assert!(news.iter().any(told), "{news:?}");
    }

    /// As pai-health says it on a real lamp: `board/state` stamped by the time since its own start, `board/heat` by the bus's clock. Every
    /// test before this one stamped both by the bus's, and on a lamp the pair rested for good (31 Dec).
    #[test]
    fn it_knows_the_warmth_however_it_is_stamped() {
        let root = std::env::temp_dir().join(format!("name-heat-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut board = bus
            .publisher_declared(BoardState::TOPIC, &BoardState::declaration(), "health")
            .unwrap();
        let mut heat = bus
            .publisher_declared(BoardHeat::TOPIC, &BoardHeat::declaration(), "health")
            .unwrap();
        let mut lamp = Lamp::on(&bus).unwrap();
        let state = |c: f32| BoardState {
            temperature_c: [("npu".to_owned(), c)].into(),
            cpu_load: 0.1,
            memory_used: 0.1,
            disk_free: 0.9,
            uptime_s: 1,
            wifi_dbm: None,
            clock_synced: None,
        };
        let said = |c: f32| BoardHeat {
            level: HeatLevel::Ok,
            zone: "cpub".into(),
            c,
            trip_c: 90.0,
        };
        let hears = |lamp: &mut Lamp| {
            std::thread::sleep(Duration::from_millis(50));
            lamp.read();
            lamp.rests(monotonic_us())
        };
        assert_eq!(hears(&mut lamp), Some("nobody says how warm the board is"));
        board.publish_json(1_000_000, &state(55.0)).unwrap();
        assert_eq!(hears(&mut lamp), None);
        for rests in [None, Some(HOT)] {
            heat.publish_json(monotonic_us(), &said(85.0)).unwrap();
            assert_eq!(hears(&mut lamp), rests);
        }
        heat.publish_json(monotonic_us(), &said(60.0)).unwrap();
        assert_eq!(hears(&mut lamp), None);
        // The warmer of the two counts: here a sensor that is no processor's.
        for rests in [None, Some(HOT)] {
            board.publish_json(2_000_000, &state(86.0)).unwrap();
            assert_eq!(hears(&mut lamp), rests);
        }
        board.publish_json(3_000_000, &state(60.0)).unwrap();
        assert_eq!(hears(&mut lamp), None);
        // pai-health's own word is enough at once, whatever the number.
        let hot = BoardHeat {
            level: HeatLevel::Hot,
            ..said(79.0)
        };
        heat.publish_json(monotonic_us(), &hot).unwrap();
        assert_eq!(hears(&mut lamp), Some(HEALTH_SAYS_HOT));
        // As long as it says so, and no longer.
        heat.publish_json(monotonic_us(), &hot).unwrap();
        assert_eq!(hears(&mut lamp), Some(HEALTH_SAYS_HOT));
        heat.publish_json(monotonic_us(), &said(79.0)).unwrap();
        assert_eq!(hears(&mut lamp), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_block_comes_through_the_pipe_as_it_was() {
        let block = |at_us, payload: &[u8]| Block {
            topic: "mic2/audio".into(),
            source: "sound".into(),
            boot: "0".into(),
            at_us,
            payload: payload.into(),
        };
        let sent = [block(1, b"{}\n\x01\x02"), block(2, b"")];
        let mut pipe = Vec::new();
        for block in &sent {
            block.write(&mut pipe).unwrap();
        }
        let mut from = &pipe[..];
        assert_eq!([(); 2].map(|()| Block::read(&mut from).unwrap()), sent);
        assert!(Block::read(&mut from).is_err());
        assert!(Block::read(&mut &[0xff; 16][..]).is_err());
    }

    #[test]
    fn every_lamp_it_says_is_its_own_name() {
        assert_eq!(
            any_lamp("I'm Lamp. As a lamp, no lamplight."),
            [(4, 8), (15, 19)]
        );
    }
}
