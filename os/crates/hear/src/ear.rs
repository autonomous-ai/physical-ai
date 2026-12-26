//! The program's loop: sound off the bus into [`Turn`], each line to its own reading ([`crate::reading`]), and what is
//! known of it back onto the bus ([`Lines`]).
//!
//! While `pai-voice` still hears for the lamp this says the same on topics of its own, which only the comparison
//! reads.
use crate::{
    again::{Again, Coming},
    care::Care,
    line::{Lines, Read},
    opened::Door,
    plain::Plain,
    reading::{self, LAST_WORDS, Live, Sound, Told},
    somebody::{Asked, Asker},
    stream::{Service, Stream},
    turn::{BLOCK, BLOCK_US, Beside, Step, Turn},
    whole::Whole,
    word::OverVoice,
};
use futures_util::future::BoxFuture;
use pai_bus::{Bus, Publisher, Subscriber, Writer, monotonic_us};
use pai_msgs::{
    Audio, CallPause, CallVerdict, Diagnostic, Finished, GateSenses, HeardBy, HearingHeard,
    HearingLine, HearingTurn, HearingWord, Level, MicrophoneSound, NameHeard, OpenLine, OpenedBy,
    SetupLanguage, SpeakerPlayed, StopHeard, WhoseVoice,
};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tokio::{
    runtime::Handle,
    sync::mpsc,
    task::{AbortHandle, JoinHandle},
};

/// The name it publishes under and reports as.
pub const NAME: &str = "hear";
/// What it listens to: the microphone with the lamp's own voice taken out.
pub const SOUND: &str = "mic2/audio";
/// The microphone a line out of the quiet is read from ([`crate::plain`]).
const PLAIN: &str = "mic1/audio";
/// Where its sound comes from, and where it says its lines and the turn.
#[derive(Clone, Copy)]
pub struct Topics {
    pub microphone: &'static str,
    pub line: &'static str,
    pub turn: &'static str,
}
/// It hears for the lamp.
pub const FOR_THE_LAMP: Topics = Topics {
    microphone: SOUND,
    line: HearingLine::TOPIC,
    turn: HearingTurn::TOPIC,
};
/// The old voice still does, and only the comparison reads these.
pub const BESIDE: Topics = Topics {
    microphone: SOUND,
    line: HearingLine::BESIDE,
    turn: "hear2/turn",
};
/// How the mind's judge calls itself where it reads the lines.
const JUDGE: &str = "call.";
/// How long it waits for sound before it looks at the rest: a block's own length.
const LOOK: Duration = Duration::from_millis(20);
const REPORT: Duration = Duration::from_millis(950);

/// Where sound becomes words, and where a computer opens the next line.
pub struct Services {
    pub door: Door,
    pub live: Service,
    pub by: HeardBy,
    /// The better reader, live, for a line that may be a call. None when it is the one that hears every line.
    pub better: Option<Service>,
    pub whole: Service,
}

fn log(line: &str) {
    eprintln!("pai-hear: {line}");
}

/// Subscribes to what one writer alone may say. Off Linux no kernel names a writer, and a test is no service.
fn from(bus: &Bus, topic: &str, of: &str, writers: &'static [Writer]) -> io::Result<Subscriber> {
    if cfg!(all(target_os = "linux", not(test))) {
        bus.subscribe_from(topic, NAME, of, writers)
    } else {
        bus.subscribe_typed(topic, NAME, of)
    }
}

/// What a reading tells the loop.
enum Heard {
    First(Told),
    /// The line's sound, after its first words.
    Sound(Vec<i16>),
    /// What the better reader has of it.
    Better(Told),
    Again(Read, Option<String>),
    /// How sure the ears are that a person speaks in it, up to its pause since then.
    Sure(u64, u8),
    /// Whose voice it is.
    Voice(u64),
    /// What stands in the sound a stop word was heard in, and why it couldn't be read.
    Word(HearingWord, Option<String>),
}

/// A line being read.
struct Reading {
    line: String,
    task: AbortHandle,
}

/// The better reader at one line, beside the first. It decides nothing: until the mind calls the line, what it has is
/// told to nobody, and if nobody calls it, it is let go.
struct Better {
    line: String,
    task: AbortHandle,
    /// Where the line's sound goes, while it is open.
    sound: Option<mpsc::UnboundedSender<Sound>>,
    /// Their words by the pause they are in, until those are told.
    paused: Option<(u64, String)>,
    /// How its reading of the whole line went.
    read: Option<Read>,
}

impl Drop for Better {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Ear {
    runtime: Handle,
    services: Services,
    /// The language the settings file names, for a lamp whose owner chose none.
    language: String,
    whole: Whole,
    turn: Turn,
    beside: Beside,
    plain: Plain,
    over_voice: OverVoice,
    /// The newest stop word told, and those whose sound is being read.
    word_us: u64,
    words: Vec<u64>,
    says_word: Publisher,
    lines: Lines,
    /// When the newest line's sound begins, and when its first speech.
    began_us: u64,
    spoke_us: u64,
    /// The connection the next line takes, opened before it begins.
    next: Option<JoinHandle<Option<Stream>>>,
    /// Where the open line's sound goes.
    sound: Option<mpsc::UnboundedSender<Sound>>,
    /// All of the open line that its reader was given, and since when they pause and had spoken: for a better reader that
    /// begins now.
    said: Vec<i16>,
    pauses: Option<Sound>,
    /// Which hearing of the name was the newest, and when it began, for the line that begins next.
    hearing: u64,
    named_us: Option<u64>,
    better: Vec<Better>,
    readings: Vec<Reading>,
    /// Read, and waiting for its sound, which comes with it.
    over: Vec<HearingLine>,
    again: Again,
    care: Care,
    /// The pause the mind is asked about, and which judges were there to read it.
    asked: Option<(u64, Vec<String>)>,
    /// Who asks the ears whether a person speaks.
    somebody: Asker,
    /// Who asks whose voice it is, and of which line that has been asked.
    whose: Asker,
    whose_asked: bool,
    bus: Bus,
    topics: Topics,
    tells: mpsc::UnboundedSender<(String, Heard)>,
    told: mpsc::UnboundedReceiver<(String, Heard)>,
    turns: Publisher,
    says: Publisher,
    turn_said: Instant,
    /// Until when it has heard the microphone.
    heard_us: u64,
    /// Who says up to where it has listened; none beside the old voice, which hears for the lamp.
    listens: Option<Publisher>,
    listened_said: Instant,
    listened_line: Option<OpenLine>,
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    lines: u64,
    /// Of these, read from the plain microphone.
    plain: u64,
    /// Lines a word heard over the lamp\'s voice began.
    words: u64,
    unread: u64,
    /// The better reader listened from the lamp's name on.
    named: u64,
    again: u64,
    lost: u64,
}

async fn open(service: Service) -> Option<Stream> {
    let opened = Stream::open(&service).await;
    opened
        .inspect_err(|error| log(&format!("{error}: the next line is read whole")))
        .ok()
}

impl Ear {
    fn say_turn(&mut self, turn: &HearingTurn) {
        self.turn_said = Instant::now();
        if let Err(error) = self.turns.publish_json(monotonic_us(), turn) {
            log(&format!("{}: {error}", self.topics.turn));
        }
    }

    fn say_line(&mut self, line: &HearingLine) {
        let mut line = line.clone();
        self.care.mark(&mut line);
        if let Err(error) = self.says.publish_json(monotonic_us(), &line) {
            log(&format!("{}: {error}", self.topics.line));
        }
    }

    /// The owner chose the lamp's language: every line from the next on is heard in it.
    fn speaks(&mut self, set: &SetupLanguage) -> io::Result<()> {
        let chosen = set.language.as_ref().filter(|_| set.other_than_english());
        let language = chosen.unwrap_or(&self.language);
        if *language == self.services.live.language {
            return Ok(());
        }
        log(&format!("lines are heard in {language}"));
        self.services.live.language.clone_from(language);
        self.services.whole.language.clone_from(language);
        if let Some(better) = &mut self.services.better {
            better.language.clone_from(language);
        }
        self.whole = Whole::new(&self.services.whole)?;
        // The one that is open already was told the language before.
        if let Some(next) = self.next.take() {
            next.abort();
            self.ready();
        }
        Ok(())
    }

    /// A connection for the next line, unless there is one.
    fn ready(&mut self) {
        if self.next.is_none() {
            let service = self.services.live.clone();
            self.next = Some(self.runtime.spawn(open(service)));
        }
    }

    /// To each reader of the open line.
    fn give(&mut self, sound: Sound) {
        let over = matches!(sound, Sound::Over { .. });
        if self.services.better.is_some() {
            match &sound {
                Sound::Heard(samples) => self.said.extend_from_slice(samples),
                Sound::Pause { .. } => self.pauses = Some(sound.clone()),
                Sound::Speaks | Sound::Over { .. } => self.pauses = None,
            }
        }
        for better in &mut self.better {
            if let Some(to) = &better.sound {
                let _ = to.send(sound.clone());
            }
            if over {
                better.sound = None;
            }
            if !matches!(sound, Sound::Heard(_)) {
                better.paused = None;
            }
        }
        if let Some(to) = &self.sound {
            // Its reading ends only once the line is over.
            let _ = to.send(sound);
        }
        if over {
            self.sound = None;
            self.said = Vec::new();
        }
    }

    fn give_heard(&mut self, sound: Option<Vec<i16>>) {
        if let Some(sound) = sound.filter(|sound| !sound.is_empty()) {
            self.give(Sound::Heard(sound));
        }
    }

    fn hears(&mut self, at_us: u64, block: &[i16; BLOCK], own: Option<bool>) {
        let step = self.turn.hear(at_us, block, own);
        if self.sound.is_some() && step != Step::Resumed {
            let sound = self.plain.other(at_us + BLOCK_US, block);
            self.give_heard(sound);
        }
        match step {
            Step::Quiet => {}
            // Its voice is known before it is over.
            Step::Goes => self.asks_whose(WhoseVoice::ASKED_SAMPLES),
            Step::Began {
                at_us,
                spoke_us,
                sound,
            } => {
                // Nobody may say when the lamp sounds, as beside the old voice.
                let known =
                    (self.bus.publishers(SpeakerPlayed::TOPIC)).is_ok_and(|by| !by.is_empty());
                let hears = self.beside.speaks(spoke_us);
                let plain = self.plain.begins(at_us, known && hears);
                self.counts.plain += u64::from(plain.is_some());
                (self.began_us, self.whose_asked) = (at_us, false);
                self.began(spoke_us, plain.unwrap_or(sound));
                if self
                    .named_us
                    .take()
                    .is_some_and(|named_us| self.names(named_us))
                {
                    self.begins_better(true);
                }
            }
            Step::Pauses { since_us } => {
                let missing = self.plain.spoke(since_us);
                self.give_heard(missing);
                self.pauses(true, since_us);
                self.asks_the_ears(since_us);
                self.asks_whose(WhoseVoice::LEAST_SAMPLES);
                if !self.judges().is_empty() {
                    self.turn.ask(since_us);
                }
                let spoke = self.turn.spoke();
                self.give(Sound::Pause { since_us, spoke });
            }
            Step::Resumed => {
                self.asked = None;
                self.give(Sound::Speaks);
                let sound = self.plain.other(at_us + BLOCK_US, block);
                self.give_heard(sound);
                self.pauses(false, at_us);
            }
            Step::Ended { spoke_us } => {
                let missing = self.plain.spoke(spoke_us);
                self.give_heard(missing);
                self.plain.over();
                let spoke = self.turn.spoke();
                self.give(Sound::Over { spoke });
                if let Some(turn) = self.lines.ended(spoke_us, monotonic_us()) {
                    self.say_turn(&turn);
                }
            }
        }
    }

    /// Whether the name, begun to be heard at `named_us`, opens the open line.
    fn names(&self, named_us: u64) -> bool {
        self.lines.open().is_some() && NameHeard::opens(named_us, self.spoke_us)
    }

    /// Something like the lamp's name was heard from `named_us` on, however unsure. That is no call, but the better reader
    /// begins to listen: if the mind makes one of it, that one's words needn't be begun then.
    fn named(&mut self, hearing: u64, named_us: u64) {
        // One hearing is told again as it gets surer.
        if hearing != 0 && std::mem::replace(&mut self.hearing, hearing) == hearing {
            return;
        }
        if self.names(named_us) {
            self.begins_better(true);
        } else {
            self.named_us = Some(named_us);
        }
    }

    /// The better reader begins at the open line, unless it is there: `live` from its name on. By a verdict alone much may
    /// have been said, and it takes sound live hardly faster than it is spoken: then it reads the line whole at a pause.
    fn begins_better(&mut self, live: bool) {
        let (Some(service), Some(line)) = (&self.services.better, self.lines.open()) else {
            return;
        };
        if self.better.iter().any(|better| better.line == line) {
            return;
        }
        self.counts.named += u64::from(live);
        let line = line.to_owned();
        let (to, sounds) = mpsc::unbounded_channel();
        let _ = to.send(Sound::Heard(self.said.clone()));
        if let Some(pause) = &self.pauses {
            let _ = to.send(pause.clone());
        }
        let service = service.clone();
        let opening: Option<BoxFuture<'static, _>> =
            live.then(|| Box::pin(open(service)) as BoxFuture<'static, _>);
        let (whole, tells, of) = (self.whole.clone(), self.tells.clone(), line.clone());
        let task = self.runtime.spawn(async move {
            let tell = |told| {
                let _ = tells.send((of.clone(), Heard::Better(told)));
            };
            reading::read(Live::Better(opening), &whole, sounds, tell).await;
        });
        self.better.push(Better {
            line,
            task: task.abort_handle(),
            sound: Some(to),
            paused: None,
            read: None,
        });
    }

    fn better_told(&mut self, line: &str, told: Told) {
        let Some(better) = self.better.iter_mut().find(|better| better.line == line) else {
            return;
        };
        match told {
            Told::Grew(_) | Told::Paused(_, None) => {}
            Told::Paused(until_us, Some(words)) => {
                better.paused = Some((until_us, words));
                self.tells_better();
            }
            Told::Broke(why) => log(&format!("line {line}, the better reader: {why}")),
            Told::Read(read) | Told::Whole(read) => {
                if let Some(line) = self.again.read(line, read.clone()) {
                    self.say_line(&line);
                } else {
                    better.read = Some(read);
                }
            }
        }
    }

    /// The better words at the pause they are in, if the line is called by now.
    fn tells_better(&mut self) {
        let Some(line) = self.lines.open().filter(|line| self.again.comes(line)) else {
            return;
        };
        let better = self.better.iter_mut().find(|better| better.line == line);
        if let Some((until_us, words)) = better.and_then(|better| better.paused.take())
            && let Some(line) = self.lines.better(until_us, &words)
        {
            self.say_line(&line);
        }
    }

    /// "Stop" or "wait" was heard at `word_us`, over something of the lamp's. The sound it was heard in is read for that word
    /// alone, whatever line is open: a line begins by `mic2/audio`, where a person over the lamp's voice is taken out, and
    /// beside a radio it can go on for minutes.
    fn word(&mut self, word_us: u64) {
        if word_us <= self.word_us {
            return;
        }
        self.word_us = word_us;
        let Some(around) = self.over_voice.around(word_us) else {
            // Nobody can say what it was.
            let unknown = HearingWord {
                word_us,
                from_us: word_us,
                until_us: word_us,
                words: None,
                words_unknown: true,
            };
            self.word_read("", &unknown, Some("it isn't there".into()));
            return;
        };
        self.counts.words += 1;
        self.words.push(word_us);
        let (whole, tells) = (self.whole.clone(), self.tells.clone());
        let line = format!("word-{word_us}");
        let of = line.clone();
        let task = self.runtime.spawn(async move {
            let (read, why) = reading::whole_read(&whole, &around.sound).await;
            let (words, words_unknown) = match read {
                Read::Words(words) => (crate::line::kept(&words), false),
                Read::Early(_) | Read::Nothing => (None, false),
                Read::Failed => (None, true),
            };
            let word = HearingWord {
                word_us,
                from_us: around.from_us,
                until_us: around.until_us,
                words,
                words_unknown,
            };
            let _ = tells.send((of, Heard::Word(word, why)));
        });
        self.readings.push(Reading {
            line,
            task: task.abort_handle(),
        });
    }

    fn word_read(&mut self, of: &str, word: &HearingWord, why: Option<String>) {
        self.readings.retain(|reading| reading.line != of);
        self.words.retain(|waits| *waits != word.word_us);
        if let Some(why) = why {
            log(&format!("a stop word's sound: {why}"));
        }
        if let Err(error) = self.says_word.publish_json(monotonic_us(), word) {
            log(&format!("{}: {error}", HearingWord::TOPIC));
        }
    }

    /// Whose voice the open line is said in, asked once, when so much of it has been spoken. Not of one the lamp sounded in: what
    /// it left is in the sound, too.
    fn asks_whose(&mut self, least: usize) {
        let sound = self.turn.spoken();
        if self.whose_asked || sound.len() < least {
            return;
        }
        if let Some(line) = self.lines.open() {
            self.whose_asked = true;
            if !self.plain.lamp_sounded_since(self.began_us) {
                self.whose.ask(Asked {
                    line: line.to_owned(),
                    since_us: 0,
                    sound: sound[..sound.len().min(WhoseVoice::ASKED_SAMPLES)].to_vec(),
                });
            }
        }
    }

    /// Whether a person speaks in the open line, which pauses since `since_us`: mostly known as soon as its words are.
    fn asks_the_ears(&self, since_us: u64) {
        if let Some(line) = self.lines.open() {
            self.somebody.ask(Asked {
                line: line.to_owned(),
                since_us,
                sound: self.turn.sound().to_vec(),
            });
        }
    }

    fn pauses(&mut self, pauses: bool, since_us: u64) {
        if let Some(turn) = self.lines.pauses(pauses, since_us) {
            self.say_turn(&turn);
        }
    }

    fn began(&mut self, spoke_us: u64, sound: Vec<i16>) {
        self.counts.lines += 1;
        self.spoke_us = spoke_us;
        let opened = if self.services.door.opens(&self.lines.next()) {
            OpenedBy::Computer
        } else {
            OpenedBy::Person
        };
        let (line, turn) = self.lines.began(spoke_us, self.services.by, opened);
        self.say_turn(&turn);
        self.say_line(&line);
        let (to, sounds) = mpsc::unbounded_channel();
        self.sound = Some(to);
        self.give(Sound::Heard(sound));
        let id = line.line;
        let (next, service) = (self.next.take(), self.services.live.clone());
        let (whole, tells) = (self.whole.clone(), self.tells.clone());
        let line = id.clone();
        let task = self.runtime.spawn(async move {
            let kept = match next {
                Some(next) => next.await.ok().flatten(),
                None => None,
            };
            // One kept open while nobody spoke may have gone meanwhile.
            let live = match kept.filter(Stream::there) {
                Some(live) => Some(live),
                None => open(service).await,
            };
            let tell = |told| {
                let _ = tells.send((line.clone(), Heard::First(told)));
            };
            if let Some(sound) = reading::read(Live::First(live), &whole, sounds, tell).await {
                let _ = tells.send((line, Heard::Sound(sound)));
            }
        });
        self.readings.push(Reading {
            line: id,
            task: task.abort_handle(),
        });
        self.ready();
    }

    fn tells(&mut self) {
        while let Ok((line, told)) = self.told.try_recv() {
            match told {
                Heard::First(Told::Grew(words)) => {
                    // Only the open line grows: one that is over has its words with its end.
                    if self.lines.open() == Some(line.as_str())
                        && let Some(line) = self.lines.grew(&words)
                    {
                        self.say_line(&line);
                    }
                }
                Heard::First(Told::Paused(until_us, words)) => {
                    if self.lines.open() == Some(line.as_str()) {
                        self.asks(until_us, words.as_deref());
                    }
                }
                Heard::First(Told::Broke(why)) => log(&format!("line {line}: {why}")),
                Heard::First(Told::Read(read)) => self.first(&line, read),
                Heard::First(Told::Whole(read)) => {
                    self.lines.read_by(&line, HeardBy::Nova);
                    self.first(&line, read);
                }
                Heard::Better(told) => self.better_told(&line, told),
                Heard::Sound(sound) => {
                    self.readings.retain(|reading| reading.line != line);
                    if let Some(at) = self.over.iter().position(|over| over.line == line) {
                        let line = self.over.swap_remove(at);
                        let coming = self.again.over(line, sound);
                        if coming.sound.is_empty() {
                            self.say_line(&coming.line);
                        } else {
                            self.read_again(coming);
                        }
                    }
                }
                Heard::Sure(since_us, sure) => self.lines.sure(&line, since_us, sure),
                Heard::Voice(voice) => self.lines.voice(&line, voice),
                Heard::Word(word, why) => self.word_read(&line, &word, why),
                Heard::Again(read, why) => {
                    self.readings.retain(|reading| reading.line != line);
                    if let Some(why) = why {
                        log(&format!("line {line}: not read again: {why}"));
                    }
                    if let Some(line) = self.again.read(&line, read) {
                        self.say_line(&line);
                    }
                }
            }
        }
        // One whose line nobody waits for any more is let go.
        let waits = |line: &str| {
            self.lines.waits(line)
                || self.over.iter().any(|over| over.line == line)
                || self.again.waits(line)
        };
        self.better.retain(|better| waits(&better.line));
    }

    /// Up to where it has listened. A line is told of until its last message is out, so nobody takes a word in it for one
    /// that no line had. With two of them, it is decided up to where the second begins. And a stop word is decided
    /// once its own sound is read (`hearing/word`).
    fn listened(&self) -> HearingHeard {
        let read = self.over.iter().map(|line| OpenLine {
            id: line.line.clone(),
            start_us: line.start_us,
        });
        let mut untold = read.chain(self.lines.untold());
        let line = untold.next();
        let decided_us = self.turn.decided_us(self.heard_us);
        let next_us = untold.next().map(|next| next.start_us);
        let word_us = self.words.iter().map(|word_us| word_us - 1).min();
        let until_us = (next_us.into_iter().chain(word_us)).fold(decided_us, u64::min);
        HearingHeard { until_us, line }
    }

    /// Says it as often as it is to be said, and at once when the line is another.
    fn say_listened(&mut self) {
        let listened = self.listened();
        let due = self.listened_said.elapsed() >= HearingHeard::EVERY;
        if !due && listened.line == self.listened_line {
            return;
        }
        if let Some(says) = &mut self.listens {
            if let Err(error) = says.publish_json(monotonic_us(), &listened) {
                log(&format!("{}: {error}", HearingHeard::TOPIC));
            }
            (self.listened_said, self.listened_line) = (Instant::now(), listened.line);
        }
    }

    /// The judges that read these lines now, each by its own socket: one that began anew is another. None beside the old
    /// voice, whose lines they read.
    fn judges(&self) -> Vec<String> {
        let readers = self.bus.subscribers(self.topics.line).unwrap_or_default();
        (readers.into_iter())
            .filter(|reader| reader.listening && reader.socket.starts_with(JUDGE))
            .map(|reader| reader.socket)
            .collect()
    }

    /// Asks the mind whether they have finished, with all their words by the pause since `until_us`. With no words, or
    /// nobody to ask, how it sounded decides.
    fn asks(&mut self, until_us: u64, words: Option<&str>) {
        let judges = self.judges();
        let line = (words.filter(|_| !judges.is_empty()))
            .and_then(|words| self.lines.paused(until_us, words));
        match line {
            Some(line) => {
                self.say_line(&line);
                self.asked = Some((until_us, judges));
            }
            None => self.turn.judged(until_us, Finished::NotKnown),
        }
    }

    /// Whoever was asked is gone, and what began since wasn't: nobody can say.
    fn asked_is_gone(&mut self) {
        let Some((until_us, asked)) = &self.asked else {
            return;
        };
        if !self.judges().iter().any(|judge| asked.contains(judge)) {
            self.turn.judged(*until_us, Finished::NotKnown);
            self.asked = None;
        }
    }

    /// The first words of a line that is over are in. Its last message goes with its sound, which follows at once.
    fn first(&mut self, line: &str, read: Read) {
        self.counts.unread += u64::from(read == Read::Failed);
        if let Some((line, turn)) = self.lines.read(line, read) {
            self.over.push(line);
            self.say_turn(&turn);
        }
    }

    fn judged(&mut self, verdict: &CallVerdict) {
        let waits = self.lines.waits(&verdict.line)
            || self.over.iter().any(|over| over.line == verdict.line);
        if let Some(coming) = self.again.judged(verdict, waits) {
            self.read_again(coming);
        }
        if verdict.called.open && self.lines.open() == Some(verdict.line.as_str()) {
            self.begins_better(false);
            self.tells_better();
        }
    }

    /// Says that a line is being read again, and has it read whole, unless the better reader was at it already.
    fn read_again(&mut self, Coming { line, sound }: Coming) {
        self.counts.again += 1;
        self.say_line(&line);
        let better = self
            .better
            .iter_mut()
            .find(|better| better.line == line.line);
        if let Some(better) = better {
            // It says so once it is through, if it isn't yet.
            if let Some(read) = better.read.take()
                && let Some(line) = self.again.read(&line.line, read)
            {
                self.say_line(&line);
            }
            return;
        }
        let (id, whole, tells) = (line.line.clone(), self.whole.clone(), self.tells.clone());
        let task = self.runtime.spawn(async move {
            let (read, why) = reading::whole_read(&whole, &sound).await;
            let _ = tells.send((id, Heard::Again(read, why)));
        });
        self.readings.push(Reading {
            line: line.line,
            task: task.abort_handle(),
        });
    }

    /// The senses shut: no sound is kept, and none goes out any more.
    fn shut(&mut self) {
        self.sound = None;
        self.better.clear();
        (self.said, self.pauses, self.named_us) = (Vec::new(), None, None);
        self.somebody.forget();
        self.whose.forget();
        if let Some(next) = self.next.take() {
            next.abort();
        }
        for reading in self.readings.drain(..) {
            reading.task.abort();
        }
        self.turn.forget();
        self.beside.forget();
        self.plain.shut();
        self.over_voice.shut();
        self.words.clear();
        // Told, and nothing more may be read of them.
        let over = std::mem::take(&mut self.over);
        for line in over.iter().chain(&self.again.shut()) {
            self.say_line(line);
        }
        for (line, turn) in self.lines.shut(monotonic_us()) {
            self.say_line(&line);
            self.say_turn(&turn);
        }
    }

    /// Sound was lost, so what comes isn't what followed: the open line is over with what it has.
    fn broken(&mut self) {
        self.counts.lost += 1;
        if let Some(spoke_us) = self.turn.forget() {
            self.plain.over();
            let spoke = self.turn.spoke();
            self.give(Sound::Over { spoke });
            if let Some(turn) = self.lines.ended(spoke_us, monotonic_us()) {
                self.say_turn(&turn);
            }
        }
    }
}

/// 16 kHz, one channel, 16 bits.
fn heard_as_wanted(header: &Audio) -> bool {
    header.sample_rate == 16_000 && header.channels == 1 && header.sample_format == Audio::S16LE
}

fn samples_of(bytes: &[u8]) -> Vec<i16> {
    let pairs = bytes.chunks_exact(2);
    pairs
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

/// Hears until `stop`.
pub fn serve(
    bus: &Bus,
    topics: Topics,
    run: String,
    services: Services,
    turn: Turn,
    runtime: &Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let turns = bus.publisher_declared(topics.turn, &HearingTurn::declaration(), NAME)?;
    let says = bus.publisher_declared(topics.line, &HearingLine::declaration(), NAME)?;
    let writers = GateSenses::WRITERS;
    let mut senses = from(bus, GateSenses::TOPIC, GateSenses::TYPE, writers)?;
    let writers = CallVerdict::WRITERS;
    let mut verdicts = from(bus, CallVerdict::TOPIC, CallVerdict::TYPE, writers)?;
    let mut pauses = from(bus, CallPause::TOPIC, CallPause::TYPE, CallPause::WRITERS)?;
    let mut sound = bus.subscribe_typed(topics.microphone, NAME, Audio::TYPE)?;
    let mut plain = bus.subscribe_typed(PLAIN, NAME, Audio::TYPE)?;
    let mut over_voice = bus.subscribe_typed(Audio::OVER_VOICE_TOPIC, NAME, Audio::TYPE)?;
    let mut words = from(bus, StopHeard::TOPIC, StopHeard::TYPE, StopHeard::WRITERS)?;
    let writers = SpeakerPlayed::WRITERS;
    let mut played = from(bus, SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE, writers)?;
    // Kept, and said by programs that end once they have: nobody there to check.
    let mut language = bus.subscribe_typed(SetupLanguage::TOPIC, NAME, SetupLanguage::TYPE)?;
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, NAME, NameHeard::TYPE)?;
    let whole = Whole::new(&services.whole)?;
    let (tells, told) = mpsc::unbounded_channel();
    let somebody = {
        let tells = tells.clone();
        Asker::of_somebody(bus, LAST_WORDS, move |line, since_us, sure| {
            let _ = tells.send((line, Heard::Sure(since_us, sure)));
        })?
    };
    let whose = {
        let tells = tells.clone();
        Asker::of_whose(bus, LAST_WORDS, move |line, voice| {
            let _ = tells.send((line, Heard::Voice(voice)));
        })?
    };
    let says_word =
        bus.publisher_declared(HearingWord::TOPIC, &HearingWord::declaration(), NAME)?;
    let listens = (topics.line == HearingLine::TOPIC)
        .then(|| bus.publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), NAME))
        .transpose()?;
    let mut ear = Ear {
        runtime: runtime.clone(),
        language: services.live.language.clone(),
        services,
        whole,
        turn,
        beside: Beside::default(),
        plain: Plain::default(),
        over_voice: OverVoice::default(),
        word_us: 0,
        words: Vec::new(),
        says_word,
        lines: Lines::new(run),
        began_us: 0,
        spoke_us: 0,
        next: None,
        sound: None,
        said: Vec::new(),
        pauses: None,
        hearing: 0,
        named_us: None,
        better: Vec::new(),
        readings: Vec::new(),
        over: Vec::new(),
        again: Again::default(),
        care: Care::default(),
        asked: None,
        somebody,
        whose,
        whose_asked: false,
        bus: bus.clone(),
        topics,
        tells,
        told,
        turns,
        says,
        turn_said: Instant::now(),
        heard_us: 0,
        listens,
        listened_said: Instant::now(),
        listened_line: None,
        counts: Counts::default(),
    };
    log(&format!("started, listening to {}", topics.microphone));
    // Shut until the gate says open, and again when it hasn't said so for as long as its word is good.
    let mut open_until: Option<Instant> = None;
    let mut open = false;
    let mut follows: Option<(String, u64)> = None;
    let mut reported: Option<Instant> = None;
    let mut again_said = Instant::now();
    let mut heard_at: Option<Instant> = None;
    let mut plain_us = 0;
    let mut gone = true;
    while !stop.load(Ordering::Relaxed) {
        let message = sound.recv(LOOK)?;
        while let Some(message) = senses.recv(Duration::ZERO)? {
            if let Ok(says) = message.parse::<GateSenses>() {
                let until = Instant::now() + GateSenses::LASTS;
                open_until = (says.open && !message.expired).then_some(until);
            }
        }
        while let Some(message) = language.recv(Duration::ZERO)? {
            if let Ok(set) = message.parse::<SetupLanguage>()
                && set.check().is_ok()
            {
                ear.speaks(&set)?;
            }
        }
        let now = Instant::now();
        let opens = open_until.is_some_and(|until| now < until);
        if opens != open {
            open = opens;
            log(if open { "senses open" } else { "senses shut" });
            follows = None;
            if open {
                ear.ready();
            } else {
                ear.shut();
            }
        }
        ear.services.door.look(open);
        match &message {
            // Nothing is heard of it, and so nobody spoke in it.
            Some(message) if !open => ear.heard_us = message.header.at_us,
            Some(_) => gone = false,
            // No sound comes any more, or whoever gives it is gone: an open line is over, and all there was is decided.
            None if !gone
                && heard_at.is_none_or(|at| at.elapsed() >= HearingHeard::EVERY)
                && (heard_at.is_none_or(|at| at.elapsed() >= GateSenses::LASTS)
                    || bus.publishers(topics.microphone)?.is_empty()) =>
            {
                gone = true;
                ear.broken();
            }
            None => {}
        }
        while let Some(message) = played.recv(Duration::ZERO)? {
            if let Ok(played) = message.parse::<SpeakerPlayed>()
                && played.check().is_ok()
            {
                let sound = ear.plain.lamp_sounded(played.end_us);
                ear.give_heard(sound);
            }
        }
        // In the order they were heard, so neither runs ahead: as much of this one as came of the other.
        let until_us = message.as_ref().map_or(0, |message| message.header.at_us);
        while plain_us < until_us
            && let Some(message) = plain.recv(Duration::ZERO)?
        {
            plain_us = message.header.at_us;
            if let Ok((header, samples)) = Audio::split(&message.payload)
                && open
                && heard_as_wanted(&header)
            {
                let samples = samples_of(samples);
                let (boot, at_us) = (&message.header.boot, message.header.at_us);
                ear.beside.hear(at_us, &samples);
                let sound = ear.plain.heard(boot, header.sequence, at_us, samples);
                ear.give_heard(sound);
            }
        }
        if let Some(message) = message.filter(|_| open) {
            match MicrophoneSound::split(&message.payload) {
                Ok((MicrophoneSound { audio: header, own }, samples))
                    if heard_as_wanted(&header) =>
                {
                    let boot = &message.header.boot;
                    let on = (follows.as_ref())
                        .is_none_or(|(of, next)| of == boot && *next == header.sequence);
                    heard_at = Some(Instant::now());
                    if !on {
                        log(&format!(
                            "sound lost before block {} of {boot}, expected {follows:?}",
                            header.sequence
                        ));
                        ear.broken();
                    }
                    follows = Some((boot.clone(), header.sequence + 1));
                    let blocks = samples.chunks_exact(BLOCK * 2);
                    let began_us =
                        (message.header.at_us).saturating_sub(blocks.len() as u64 * BLOCK_US);
                    for (n, bytes) in blocks.enumerate() {
                        let mut block = [0; BLOCK];
                        block.copy_from_slice(&samples_of(bytes));
                        ear.hears(began_us + n as u64 * BLOCK_US, &block, own);
                    }
                    ear.heard_us = message.header.at_us;
                }
                // Not sound of the kind this listens to.
                _ => ear.counts.lost += 1,
            }
        }
        while let Some(message) = names.recv(Duration::ZERO)? {
            if let Ok(name) = message.parse::<NameHeard>()
                && name.check().is_ok()
                && open
            {
                let ago_us = u64::from(name.ago_ms) * 1_000;
                ear.named(name.hearing, message.header.at_us.saturating_sub(ago_us));
            }
        }
        while let Some(message) = over_voice.recv(Duration::ZERO)? {
            if let Ok((header, samples)) = Audio::split(&message.payload)
                && open
                && heard_as_wanted(&header)
            {
                (ear.over_voice).heard(message.header.at_us, samples_of(samples));
            }
        }
        while let Some(message) = words.recv(Duration::ZERO)? {
            if let Ok(heard) = message.parse::<StopHeard>()
                && heard.check().is_ok()
                // One that names itself is known as it is heard.
                && heard.word.is_none()
                && !heard.over.is_nothing()
                && open
            {
                ear.word(heard.word_us);
            }
        }
        ear.tells();
        while let Some(message) = verdicts.recv(Duration::ZERO)? {
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.check().is_ok()
            {
                ear.judged(&verdict);
            }
        }
        if again_said.elapsed() >= HearingTurn::EVERY {
            again_said = Instant::now();
            // Who reads its lines sees that it still runs, and that a second reading still comes.
            let _ = ear.says.alive();
            for line in ear.again.told().cloned().collect::<Vec<_>>() {
                ear.say_line(&line);
            }
        }
        while let Some(message) = pauses.recv(Duration::ZERO)? {
            if let Ok(answer) = message.parse::<CallPause>()
                && answer.check().is_ok()
                && ear.lines.open() == Some(answer.line.as_str())
            {
                ear.turn.judged(answer.until_us, answer.finished);
            }
        }
        if ear.turn_said.elapsed() >= HearingTurn::EVERY {
            ear.asked_is_gone();
        }
        if ear.turn_said.elapsed() >= HearingTurn::EVERY
            && let Some(turn) = ear.lines.turn()
        {
            ear.say_turn(&turn);
        }
        ear.say_listened();
        if reported.is_none_or(|at| at.elapsed() >= REPORT) {
            reported = Some(Instant::now());
            let sound = heard_at.is_some_and(|at| at.elapsed() < GateSenses::LASTS);
            let how = Diagnostic::new(Level::Ok, NAME, "")
                .with("sound", if sound { "comes" } else { "none" })
                .with("senses", if open { "open" } else { "shut" })
                .with("lines", ear.counts.lines)
                .with("from_mic1", ear.counts.plain)
                .with("by_a_word", ear.counts.words)
                .with("unread", ear.counts.unread)
                .with("from_its_name", ear.counts.named)
                .with("read_again", ear.counts.again)
                .with("sound_lost", ear.counts.lost);
            let _ = health.publish_json(monotonic_us(), &how);
        }
    }
    ear.shut();
    let _ = health.publish_json(monotonic_us(), &Diagnostic::stopping(NAME));
    log("stopped on purpose");
    Ok(())
}

#[cfg(test)]
mod tests;
