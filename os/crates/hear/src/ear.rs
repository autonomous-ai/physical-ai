//! The program's loop: sound off the bus into [`Turn`], each line to its own reading ([`crate::reading`]), and what is
//! known of it back onto the bus ([`Lines`]).
//!
//! While `pai-voice` still hears for the lamp this says the same on topics of its own, which only the comparison
//! reads.
use crate::{
    again::{Again, Coming},
    care::Care,
    goes_on::Voices,
    line::{Lines, Read},
    opened::Door,
    plain::Plain,
    reading::{self, Ahead, LAST_WORDS, Sound, Told},
    somebody::{Asked, Asker},
    stream::{Service, Stream},
    turn::{BLOCK, BLOCK_US, Beside, Step, Turn},
    whole::Whole,
};
use pai_bus::{Bus, Publisher, Subscriber, Writer, monotonic_us};
use pai_msgs::{
    Audio, CallPause, CallVerdict, Diagnostic, Finished, GateSenses, HeardBy, HearingLine,
    HearingTurn, Level, MicrophoneSound, NameHeard, OpenedBy, SetupLanguage, SpeakerPlayed,
    VoiceOf, WhoseVoice,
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
    Sound(Vec<i16>, Ahead),
    Again(Read, Option<String>),
    /// How sure the ears are that a person speaks in it, up to its pause since then.
    Sure(u64, u8),
    /// Whose voice it is.
    Voice(u64),
    /// Which of its two voices goes on in it, if somebody could say.
    GoesOn(Option<VoiceOf>),
    /// What was said in it up to then, where the voice of who called the lamp went.
    Asker(u64, Read, Option<String>),
}

/// The voice of who called the lamp is gone from the open line, and another goes on in it.
struct Gone {
    /// They spoke up to here.
    until_us: u64,
    /// What they said, once it has been read.
    words: Option<String>,
}

/// A line being read.
struct Reading {
    line: String,
    task: AbortHandle,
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
    lines: Lines,
    /// When the newest line's sound begins.
    began_us: u64,
    /// The connection the next line takes, opened before it begins.
    next: Option<JoinHandle<Option<Stream>>>,
    /// Where the open line's sound goes.
    sound: Option<mpsc::UnboundedSender<Sound>>,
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
    /// Who asks which voice goes on, the voices of the open line if the lamp was called in it, and since when the asker's is
    /// gone.
    goes_on: Asker,
    voices: Option<Voices>,
    gone: Option<Gone>,
    bus: Bus,
    topics: Topics,
    tells: mpsc::UnboundedSender<(String, Heard)>,
    told: mpsc::UnboundedReceiver<(String, Heard)>,
    turns: Publisher,
    says: Publisher,
    turn_said: Instant,
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    lines: u64,
    /// Of these, read from the plain microphone.
    plain: u64,
    unread: u64,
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

    fn give(&self, sound: Sound) {
        if let Some(to) = &self.sound {
            // Its reading ends only once the line is over.
            let _ = to.send(sound);
        }
    }

    fn give_heard(&self, sound: Option<Vec<i16>>) {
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
            Step::Goes => {
                self.asks_whose(WhoseVoice::ASKED_SAMPLES);
                self.asks_who_goes_on();
            }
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
            }
            Step::Pauses { since_us } => self.paused(since_us),
            Step::Resumed => {
                self.asked = None;
                self.give(Sound::Speaks);
                let sound = self.plain.other(at_us + BLOCK_US, block);
                self.give_heard(sound);
                if self.gone.is_none() {
                    self.pauses(false, at_us);
                }
            }
            Step::Ended { spoke_us } => {
                let missing = self.plain.spoke(spoke_us);
                self.give_heard(missing);
                self.plain.over();
                // With the asker gone, what came after them is the other's.
                let (spoke_us, sound) = match self.gone.take() {
                    None => (
                        spoke_us,
                        Sound::Over {
                            spoke: self.turn.spoke(),
                        },
                    ),
                    Some(Gone { until_us, words }) => {
                        let spoke = until_us.saturating_sub(self.began_us) as f64 / 1e6;
                        (until_us, Sound::Another { spoke, words })
                    }
                };
                self.give(sound);
                (self.sound, self.voices) = (None, None);
                if let Some(turn) = self.lines.ended(spoke_us, monotonic_us()) {
                    self.say_turn(&turn);
                }
            }
        }
    }

    /// Which voice goes on in a line the lamp was called in, as soon as there is a piece to ask about.
    fn asks_who_goes_on(&mut self) {
        let voices = self.voices.as_mut();
        if let Some((ask, sound)) = voices.and_then(|voices| voices.next(self.turn.spoken())) {
            self.goes_on.ask(Asked {
                line: ask.line.clone(),
                since_us: 0,
                sound,
                body: serde_json::json!(ask),
            });
        }
    }

    /// The answer about a piece of `line`.
    fn goes_on(&mut self, line: &str, voice: Option<VoiceOf>) {
        let voices = self.voices.as_mut().filter(|voices| voices.line() == line);
        match voices.and_then(|voices| voices.answered(voice)) {
            Some(crate::goes_on::Asker::Gone(until)) => self.reads_the_asker(until),
            Some(crate::goes_on::Asker::Back) => {
                let paused = self.gone.take().is_some_and(|gone| gone.words.is_some());
                if paused {
                    self.pauses(false, monotonic_us());
                }
            }
            None => {}
        }
    }

    /// Reads what who called the lamp said, up to sample `until` of the open line: another voice goes on from there.
    fn reads_the_asker(&mut self, until: usize) {
        let sound = self.turn.sound();
        let (Some(line), Some(sound)) = (self.lines.open(), sound.get(..until)) else {
            return;
        };
        let until_us = self.began_us + until as u64 * 1_000_000 / 16_000;
        let (line, sound) = (line.to_owned(), sound.to_vec());
        self.gone = Some(Gone {
            until_us,
            words: None,
        });
        let (whole, tells, id) = (self.whole.clone(), self.tells.clone(), line.clone());
        let task = self.runtime.spawn(async move {
            let (read, why) = reading::whole_read(&whole, &sound).await;
            let _ = tells.send((id, Heard::Asker(until_us, read, why)));
        });
        self.readings.push(Reading {
            line,
            task: task.abort_handle(),
        });
    }

    /// Who called the lamp said this until `until_us`, and their voice is gone since: a pause of theirs. Words of self-harm
    /// wait for nobody's judgement (contract 0.153).
    fn asker_said(&mut self, until_us: u64, words: String) {
        let gone = self.gone.as_mut().filter(|gone| gone.until_us == until_us);
        let Some(gone) = gone else {
            return;
        };
        gone.words = Some(words.clone());
        self.pauses(true, until_us);
        if pai_care::said_harm(&words) {
            self.asker_finished();
        } else {
            self.asks(until_us, Some(&words));
        }
    }

    /// Their line is over where their voice went, and what followed is another's.
    fn asker_finished(&mut self) {
        if let Some(Gone { until_us, words }) = self.gone.take() {
            self.another(until_us, words);
        }
    }

    /// The mind's answer about the pause since `until_us`.
    fn finished(&mut self, until_us: u64, finished: Finished) {
        if (self.gone.as_ref()).is_none_or(|gone| gone.until_us != until_us) {
            self.turn.judged(until_us, finished);
            return;
        }
        match finished {
            // With no judgement a pause ends its line after 0.6 s, and of the other's voice more than that is heard by now.
            Finished::Yes | Finished::NotKnown => self.asker_finished(),
            Finished::No => {
                if let Some(until) = self.voices.as_mut().and_then(Voices::not_all) {
                    self.reads_the_asker(until);
                }
            }
        }
    }

    /// They pause since `since_us`.
    fn paused(&mut self, since_us: u64) {
        let missing = self.plain.spoke(since_us);
        self.give_heard(missing);
        // The other's own pause: nobody is asked about it, and how it sounded decides.
        if self.gone.is_some() {
            return;
        }
        self.pauses(true, since_us);
        self.asks_the_ears(since_us);
        self.asks_whose(WhoseVoice::LEAST_SAMPLES);
        if !self.judges().is_empty() {
            self.turn.ask(since_us);
        }
        let first = self.services.by == HeardBy::Parakeet;
        let called = first && self.lines.open().is_some_and(|line| self.again.comes(line));
        let spoke = self.turn.spoke();
        self.give(Sound::Pause {
            since_us,
            spoke,
            called,
        });
    }

    /// The lamp's name was heard to begin at `began_us`. Too late to be the opening of the line that is open, it is somebody
    /// speaking into another's: a radio's, or two people's talk. Theirs is a line of its own, from the name on. Whether it
    /// calls the lamp is the mind's to say.
    fn named(&mut self, began_us: u64) {
        let late = self
            .lines
            .start_us()
            .is_some_and(|line_us| began_us > line_us && !NameHeard::opens(line_us, began_us));
        let said_us = began_us.saturating_sub(NameHeard::SAID_BEFORE_US);
        if late {
            self.another(said_us, None);
        } else if self.voices.is_some() {
            // The call this line is known by, told again: as it begins, and as it is over.
            return;
        }
        if let (Some(line), Some((from_us, before))) =
            (self.lines.open(), self.turn.before(said_us))
        {
            let called = began_us.saturating_sub(from_us) / BLOCK_US;
            self.voices = Voices::new(line.to_owned(), &before, called as usize * BLOCK);
            self.gone = None;
        }
    }

    /// Somebody else spoke from `at_us` on in the open line: it was over there, with `words` if they are known, and theirs
    /// begins.
    fn another(&mut self, at_us: u64, words: Option<String>) {
        let Some(another) = self.turn.another(at_us) else {
            return;
        };
        self.plain.over();
        (self.voices, self.gone) = (None, None);
        let spoke = another.spoke;
        self.give(Sound::Another { spoke, words });
        if let Some(turn) = self.lines.ended(another.spoke_us, monotonic_us()) {
            self.say_turn(&turn);
        }
        (self.began_us, self.whose_asked, self.asked) = (another.at_us, false, None);
        self.began(another.at_us, another.sound);
        if let Some(since_us) = another.pauses_since_us {
            self.paused(since_us);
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
                    body: serde_json::json!({}),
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
                body: serde_json::json!({}),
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
            if let Some((sound, ahead)) = reading::read(live, &whole, sounds, tell).await {
                let _ = tells.send((line, Heard::Sound(sound, ahead)));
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
                    if self.gone.is_none()
                        && self.lines.open() == Some(line.as_str())
                        && let Some(line) = self.lines.grew(&words)
                    {
                        self.say_line(&line);
                    }
                }
                Heard::First(Told::Paused(until_us, words)) => {
                    if self.gone.is_none() && self.lines.open() == Some(line.as_str()) {
                        self.asks(until_us, words.as_deref());
                    }
                }
                Heard::First(Told::Broke(why)) => log(&format!("line {line}: {why}")),
                Heard::First(Told::Read(read)) => self.first(&line, read),
                Heard::First(Told::Whole(read)) => {
                    self.lines.read_by(&line, HeardBy::Nova);
                    self.first(&line, read);
                }
                Heard::Sound(sound, ahead) => {
                    self.readings.retain(|reading| reading.line != line);
                    if let Some(at) = self.over.iter().position(|over| over.line == line) {
                        let line = self.over.swap_remove(at);
                        let coming = self.again.over(line, sound);
                        if coming.sound.is_empty() {
                            self.say_line(&coming.line);
                        } else {
                            self.read_again(coming, ahead);
                        }
                    }
                }
                Heard::Sure(since_us, sure) => self.lines.sure(&line, since_us, sure),
                Heard::Voice(voice) => self.lines.voice(&line, voice),
                Heard::GoesOn(voice) => self.goes_on(&line, voice),
                Heard::Asker(until_us, read, why) => {
                    if let Some(why) = why {
                        log(&format!("line {line}: the asker alone wasn't read: {why}"));
                    }
                    if let Read::Words(words) = read
                        && self.lines.open() == Some(line.as_str())
                    {
                        self.asker_said(until_us, words);
                    }
                }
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
            None => self.finished(until_us, Finished::NotKnown),
        }
    }

    /// Whoever was asked is gone, and what began since wasn't: nobody can say.
    fn asked_is_gone(&mut self) {
        let Some((until_us, asked)) = &self.asked else {
            return;
        };
        if !self.judges().iter().any(|judge| asked.contains(judge)) {
            let until_us = *until_us;
            self.asked = None;
            self.finished(until_us, Finished::NotKnown);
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
            self.read_again(coming, Ahead::new());
        }
    }

    /// Says that a line is being read again, and has it read whole, unless that began `ahead`, at its last pause.
    fn read_again(&mut self, Coming { line, sound }: Coming, mut ahead: Ahead) {
        self.counts.again += 1;
        self.say_line(&line);
        let (id, whole, tells) = (line.line.clone(), self.whole.clone(), self.tells.clone());
        let task = self.runtime.spawn(async move {
            let (read, why) = match ahead.join_next().await {
                Some(Ok((read, why))) if read != Read::Failed => (read, why),
                _ => reading::whole_read(&whole, &sound).await,
            };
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
        self.somebody.forget();
        self.whose.forget();
        self.goes_on.forget();
        (self.voices, self.gone) = (None, None);
        if let Some(next) = self.next.take() {
            next.abort();
        }
        for reading in self.readings.drain(..) {
            reading.task.abort();
        }
        self.turn.forget();
        self.beside.forget();
        self.plain.shut();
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
            self.sound = None;
            (self.voices, self.gone) = (None, None);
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
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, NAME, NameHeard::TYPE)?;
    let mut sound = bus.subscribe_typed(topics.microphone, NAME, Audio::TYPE)?;
    let mut plain = bus.subscribe_typed(PLAIN, NAME, Audio::TYPE)?;
    let writers = SpeakerPlayed::WRITERS;
    let mut played = from(bus, SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE, writers)?;
    // Kept, and said by programs that end once they have: nobody there to check.
    let mut language = bus.subscribe_typed(SetupLanguage::TOPIC, NAME, SetupLanguage::TYPE)?;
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
    let goes_on = {
        let tells = tells.clone();
        Asker::of_goes_on(bus, LAST_WORDS, move |line, voice| {
            let _ = tells.send((line, Heard::GoesOn(voice)));
        })?
    };
    let mut ear = Ear {
        runtime: runtime.clone(),
        language: services.live.language.clone(),
        services,
        whole,
        turn,
        beside: Beside::default(),
        plain: Plain::default(),
        lines: Lines::new(run),
        began_us: 0,
        next: None,
        sound: None,
        readings: Vec::new(),
        over: Vec::new(),
        again: Again::default(),
        care: Care::default(),
        asked: None,
        somebody,
        whose,
        whose_asked: false,
        goes_on,
        voices: None,
        gone: None,
        bus: bus.clone(),
        topics,
        tells,
        told,
        turns,
        says,
        turn_said: Instant::now(),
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
    // Its sound has been heard so far, and the lamp's name in sound that hasn't come: when it was told, and when it began.
    let mut through_us = 0;
    let mut named: Vec<(u64, u64)> = Vec::new();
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
            named.clear();
            if open {
                ear.ready();
            } else {
                ear.shut();
            }
        }
        ear.services.door.look(open);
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
            through_us = message.header.at_us;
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
                }
                // Not sound of the kind this listens to.
                _ => ear.counts.lost += 1,
            }
        }
        while let Some(message) = names.recv(Duration::ZERO)? {
            if let Ok(name) = message.parse::<NameHeard>()
                && open
                && name.check().is_ok()
                && name.score >= NameHeard::LEAST_SCORE
            {
                let ago_us = u64::from(name.ago_ms) * 1_000;
                let at_us = message.header.at_us;
                named.push((at_us, at_us.saturating_sub(ago_us)));
            }
        }
        // Not before the sound it was heard in.
        for (_, began_us) in named.extract_if(.., |(at_us, _)| *at_us <= through_us) {
            ear.named(began_us);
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
                ear.finished(answer.until_us, answer.finished);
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
        if reported.is_none_or(|at| at.elapsed() >= REPORT) {
            reported = Some(Instant::now());
            let sound = heard_at.is_some_and(|at| at.elapsed() < GateSenses::LASTS);
            let how = Diagnostic::new(Level::Ok, NAME, "")
                .with("sound", if sound { "comes" } else { "none" })
                .with("senses", if open { "open" } else { "shut" })
                .with("lines", ear.counts.lines)
                .with("from_mic1", ear.counts.plain)
                .with("unread", ear.counts.unread)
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
