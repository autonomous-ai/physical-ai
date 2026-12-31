//! The program's loop: sound off the bus into [`Turn`], each line to its own reading ([`crate::reading`]), and what is
//! known of it back onto the bus ([`Lines`]).
//!
//! While `pai-voice` still hears for the lamp this says the same on topics of its own, which only the comparison
//! reads.
use crate::{
    address::Address,
    again::{Again, Coming},
    asleep::{Asleep, Slept},
    care::Care,
    line::{Lines, Read},
    opened::Door,
    reading::{self, Ahead, LAST_WORDS, Live, Sound, Told},
    somebody::{Asked, Asker, Of},
    stream::{Service, Stream},
    talk::Talk,
    turn::{AUDIBLE_US, BLOCK, BLOCK_US, LEAD, PAUSE_US, Sounding, Step, Turn},
    whole::{OfTwo, Whole},
    word::OverVoice,
};
use pai_bus::{Bus, Message, Publisher, Subscriber, Writer, monotonic_us};
use pai_ipc::world_parts::Me;
use pai_msgs::{
    Audio, CallKind, CallPause, CallVerdict, Diagnostic, Finished, GateSenses, HeardBy,
    HearingHeard, HearingLine, HearingTurn, HearingWord, Level, MicrophoneSound, Missed, NameHeard,
    OpenLine, OpenedBy, RoomSound, SetupLanguage, SpeakerPlayed, StopHeard, Untaken, VoiceNow,
    VoiceOf, WhoseVoice, WorldHappened, WorldState,
};
use std::{
    collections::VecDeque,
    io,
    pin::pin,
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

/// What Parakeet, the reader of the room's lines, was counted to read in a room. By its card it also has French, Danish and Spanish, and
/// neither Vietnamese, Japanese, Chinese nor Korean: told that it hears Vietnamese it writes English nonsense (30 Dec 2026). One it isn't
/// counted in goes to the better reader, as all did before the split.
const PARAKEET_READS: [&str; 1] = ["en"];

/// Where sound becomes words, and where a computer opens the next line.
pub struct Services {
    pub door: Door,
    /// What a sleeping lamp heard before something like its name opened its ears.
    pub asleep: Asleep,
    /// Live, by the reader the room's lines go to.
    pub live: Service,
    pub by: HeardBy,
    /// Live, by the better one, for the lines of a talk and for what follows the lamp's name while somebody else talks; none
    /// when the room's are heard by it too.
    pub talk: Option<Service>,
    pub whole: Service,
    /// A second language in which what is said to the lamp is read too.
    pub also: Option<String>,
}

pub(crate) fn log(line: &str) {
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

/// What the journal says came of a piece that calls the lamp.
const WITH_THE_NAME: &str = "read, with the name";

fn came_of(read: &Read) -> &'static str {
    use pai_msgs::address::{has_name, needs_judge};
    match read {
        Read::Words(words) if !has_name(words) => "read, without the name",
        Read::Words(words) if needs_judge(words) => "read, the lamp but no call",
        Read::Words(_) => WITH_THE_NAME,
        Read::Nothing => "read, no word in it",
        Read::Early(_) | Read::Failed => "not read, the reading failed",
    }
}

/// A piece on its way to a reader: for the journal, how much sound and how long the reading took.
#[derive(Clone, Copy)]
struct Piece {
    samples: usize,
    asked: Instant,
}

impl Piece {
    fn took(self) -> String {
        format!(
            "{:.1} s read in {} ms",
            self.samples as f64 / 16_000.0,
            self.asked.elapsed().as_millis()
        )
    }
}

/// What the journal says of a piece read only because of the mends on trial.
struct Silent {
    only: &'static str,
    talk: bool,
    before_ms: u64,
    over_voice: bool,
}

/// What a reading tells the loop.
enum Heard {
    First(Told),
    /// What was read of the piece up to the lamp's name, of which hearing, and whether it is a call there.
    ItsName(u64, Read, bool),
    /// The piece up to something like the lamp's name was read by itself: the line that it calls the lamp in, if it does.
    Named(String, Read, Piece),
    /// The same as the two mends on trial would have read it, where that differs: the journal alone is told.
    Silently(String, Read, Piece, Silent),
    /// The line's sound, after its first words.
    Sound(Vec<i16>, Ahead),
    Again(Read, Option<OfTwo>, Option<String>),
    /// How sure the ears are that a person speaks in it, up to its pause since then.
    Sure(u64, u8),
    /// Whose voice it is.
    Voice(Of, u64, WhoseVoice),
    /// What stands in the sound a stop word was heard in, and why it couldn't be read.
    Word(HearingWord, Option<String>),
}

/// Whose voice a line is said in, and who else may be in it, as far as that is known.
struct SaidBy {
    line: String,
    voice: u64,
    beside: Option<Vec<u64>>,
}

impl SaidBy {
    /// Whether it is another's than the voice of `other`, and that one isn't in it.
    fn is_without(&self, other: &Self) -> bool {
        let beside = self.beside.as_ref();
        self.voice != other.voice && beside.is_some_and(|voices| !voices.contains(&other.voice))
    }
}

/// A line being read.
struct Reading {
    line: String,
    task: AbortHandle,
}

/// Asleep, the lamp hears its name and nothing else. So a sentence that goes on as it wakes is no line: nobody reads the
/// rest of it, and nobody answers half of it ("Hey Lamp, don't turn the light off", without what it is that they don't want).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Woke {
    /// Awake, and a sentence has begun since that is one.
    No,
    /// Its first sound is still to come.
    Now,
    /// Hears since, and there was no pause yet.
    Since(u64),
    /// Hears since, somebody was in the middle of a sentence then, and is still.
    MidSentence(u64),
}

impl Woke {
    /// The next step, at `at_us`; whether it is of a sentence that began in its sleep. Half a sentence is what goes on behind its
    /// name: a hand woke it `by_name` false, and nobody was speaking to it before.
    fn hears(&mut self, at_us: u64, step: &Step, by_name: bool) -> bool {
        if *self == Self::Now {
            *self = Self::Since(at_us);
        }
        match (*self, step) {
            (Self::Since(since_us), Step::Began { spoke_us, .. }) => {
                let on = by_name && *spoke_us < since_us + PAUSE_US;
                *self = if on {
                    Self::MidSentence(since_us)
                } else {
                    Self::No
                };
                on
            }
            (Self::MidSentence(_), Step::Ended { .. }) => {
                *self = Self::No;
                true
            }
            (woke, _) => matches!(woke, Self::MidSentence(_)),
        }
    }
}

struct Ear {
    runtime: Handle,
    services: Services,
    /// The language the settings file names, for a lamp whose owner chose none.
    language: String,
    whole: Whole,
    turn: Turn,
    /// Until when the lamp itself sounded last.
    lamp_us: u64,
    over_voice: OverVoice,
    /// What a line that begins now is read from: the last blocks of it, as many as [`Turn`] keeps from before one.
    before: VecDeque<[i16; BLOCK]>,
    /// The newest stop word told, and those whose sound is being read.
    word_us: u64,
    words: Vec<u64>,
    says_word: Publisher,
    lines: Lines,
    /// When the newest line's sound begins.
    began_us: u64,
    /// The connection the next line takes, opened before it begins; in a talk none of its own.
    next: Option<JoinHandle<Option<Stream>>>,
    /// Those that hear all lines of the talk.
    talk: Talk,
    /// A talk with the lamp is open.
    in_talk: bool,
    /// Better words that came while they paused in a line nobody had called yet: which, since when they paused, and the words.
    held: Option<(String, u64, String, Option<OfTwo>)>,
    /// Where the open line's sound goes.
    sound: Option<mpsc::UnboundedSender<Sound>>,
    readings: Vec<Reading>,
    /// Read, and waiting for its sound, which comes with it.
    over: Vec<HearingLine>,
    again: Again,
    /// Second readings begun for lines that are over and that nobody has judged yet.
    ahead: Vec<(String, Ahead)>,
    /// What was read of lines that wait for whom the one before them was for ([`Asleep::waits`]).
    behind: Vec<(String, Heard)>,
    /// The name in each person's recording while it can still be read.
    addresses: Vec<(String, Address)>,
    care: Care,
    /// The pause the mind is asked about, and which judges were there to read it.
    asked: Option<(u64, Vec<String>)>,
    /// Who asks the ears whether a person speaks.
    somebody: Asker,
    /// Who asks whose voice it is, and of which line that has been asked.
    whose: Asker,
    whose_asked: bool,
    /// By how much speech that was asked.
    asked_samples: usize,
    /// Of lines told already, whose voice they are as it is known since: goes with the next line that is said.
    known_since: Vec<VoiceOf>,
    /// The pause that was told last, of which line and since when.
    told_pause: Option<(String, u64)>,
    /// A pause told without how it sounded, and when: the journal says how much later that came, or that it never did.
    unsounded: Option<(u64, u64)>,
    /// The voice that a short word was guessed to be of, after its pause had been told without: whom the line is for is being judged by
    /// then. It goes with what comes after the line, and never changes who spoke in the middle of that.
    guessed: Option<VoiceOf>,
    /// The lines whose voice is known, newest last, as many as anybody is still told of.
    said_by: VecDeque<SaidBy>,
    /// The lines in which more was said than their voice is known by, and no call opened them: somebody else may have spoken
    /// first, and the number is theirs.
    more_said: VecDeque<String>,
    /// The line that somebody is owed an answer to, or is answered now (`voice/now`).
    owed: Option<String>,
    /// The voice has an answer in hand, sounding or standing still (`voice/now`, not `owed`).
    answering: bool,
    /// The open line goes on beside whoever is owed one, by its voice alone ([`Self::another_goes_on`]).
    another: bool,
    /// The calls in the open line whose words haven't been cut out, oldest first.
    calls: Vec<called_beside::Called>,
    /// The pause of the open line at which it was known that no word is in it, and the one of which the judge said last that
    /// they are in the middle of it.
    no_word_us: Option<u64>,
    middle_us: Option<u64>,
    /// The lamp was called in the open line while somebody else spoke, and whose words the mind is asked about.
    called: bool,
    /// That reading broke off, and the line is still open.
    broke_off: bool,
    /// The last pause at which the mind said that others have spoken on after whoever called.
    follow_us: Option<u64>,
    asked_whose: Option<called_beside::Asked>,
    /// How that reading went: said in the journal once the line is over.
    beside: Option<called_beside::Went>,
    /// By their sound, who called and who speaks since.
    voices: called_beside::Voices,
    bus: Bus,
    topics: Topics,
    tells: mpsc::UnboundedSender<(String, Heard)>,
    told: mpsc::UnboundedReceiver<(String, Heard)>,
    turns: Publisher,
    says: Publisher,
    /// Its lines that are over, each until the world has read it, and where the world is told those it can't have heard.
    untaken: Untaken,
    missed: Publisher,
    turn_said: Instant,
    /// Until when it has heard the microphone.
    heard_us: u64,
    /// Put to sleep since when, by the gate, and since when its name was surely heard last.
    slept_us: Option<u64>,
    named_us: Option<u64>,
    /// The lamp slept and has just woken: what is being said already began while it did.
    woke: Woke,
    /// Who says up to where it has listened; none beside the old voice, which hears for the lamp.
    listens: Option<Publisher>,
    listened_said: Instant,
    listened_line: Option<OpenLine>,
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    lines: u64,
    /// Lines a word heard over the lamp\'s voice began.
    words: u64,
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

/// Opens what the next line that `by` hears needs, before it begins: a connection of its own, or the talk's, which stay
/// there.
async fn open_line(
    by: HeardBy,
    service: Service,
    talk: Talk,
    also: Option<String>,
) -> Option<Stream> {
    match by {
        HeardBy::Nova => {
            talk.ready(&service, also.as_deref()).await;
            None
        }
        HeardBy::Parakeet => open(service).await,
    }
}

/// The one opened before the line began. Kept while nobody spoke, it may have gone meanwhile. One that failed while the
/// line waited for it leaves the line to be read whole, as it says: a second try would wait as long again ([`Reader::line`]).
///
/// [`Reader::line`]: crate::talk::Reader::line
async fn kept_or_open(
    next: Option<JoinHandle<Option<Stream>>>,
    service: Service,
) -> Option<Stream> {
    let waited = next.as_ref().is_some_and(|next| !next.is_finished());
    let kept = match next {
        Some(next) => next.await.ok().flatten(),
        None => None,
    };
    if waited && kept.is_none() {
        return None;
    }
    match kept.filter(Stream::there) {
        Some(live) => Some(live),
        None => open(service).await,
    }
}

impl Ear {
    /// No line is open any more.
    fn over(&mut self) {
        if let Some(went) = self.beside.take() {
            log(&went.told(self.asked_whose.is_some()));
        }
        (self.sound, self.called, self.asked_whose) = (None, false, None);
        self.calls.clear();
        (self.no_word_us, self.middle_us) = (None, None);
        self.another = false;
    }

    /// Times alone, never a word: for a count of how long after its words a pause's sound is judged.
    fn says_how_late(&mut self) {
        let Some((until_us, told_us)) = self.unsounded else {
            return;
        };
        let came = match self.turn.sounding(until_us) {
            Sounding::Due => return,
            Sounding::Ready => "ready".to_owned(),
            Sounding::Never(why) => format!("never ({why})"),
        };
        let ms = monotonic_us().saturating_sub(told_us) / 1_000;
        log(&format!("how it sounded: {came}, {ms} ms behind the words"));
        self.unsounded = None;
    }

    fn say_turn(&mut self, turn: &HearingTurn) {
        self.turn_said = Instant::now();
        if let Err(error) = self.turns.publish_json(monotonic_us(), turn) {
            log(&format!("{}: {error}", self.topics.turn));
        }
    }

    fn say_line(&mut self, line: &HearingLine) {
        let (at_us, line) = self.tell_line(line);
        if line.r#final
            && let Ok(line) = serde_json::to_value(line)
        {
            // Under another name it is a line being compared: the world never hears of it.
            let missed = self.untaken.said(self.topics.line, at_us, line);
            self.tell_missed(missed);
        }
    }

    /// Tells a line, once more for whoever hasn't said that they have it too. When, and as it went out.
    fn tell_line(&mut self, line: &HearingLine) -> (u64, HearingLine) {
        let mut line = line.clone();
        if !line.since_name
            && let Some(words) = &line.words
            && let Some((_, address)) = self.addresses.iter().find(|(id, _)| id == &line.line)
        {
            line.words_before_name = address.words_before_name_in(words);
        }
        // At a pause, in whatever words it is told.
        if let (Some(until_us), Some(sound), false) =
            (line.until_us, &mut line.sound, line.since_name)
        {
            sound.finished = self.turn.sounded_finished(until_us);
        }
        line.voices = std::mem::take(&mut self.known_since);
        self.care.mark(&mut line);
        let at_us = monotonic_us();
        if let Err(error) = self.says.publish_json(at_us, &line) {
            log(&format!("{}: {error}", self.topics.line));
        }
        let told = line.clone();
        if let Some(until_us) = line.until_us {
            let without = !line.since_name
                && line
                    .sound
                    .as_ref()
                    .is_some_and(|sound| sound.finished.is_none());
            let told = (self.told_pause.as_ref())
                .is_some_and(|(of, at)| *of == line.line && *at == until_us);
            if without && !told {
                self.unsounded = Some((until_us, monotonic_us()));
            }
            self.told_pause = Some((line.line, until_us));
        } else if line.r#final
            && let Some(known) = self.guessed.take_if(|known| known.of == line.line)
        {
            // It has been told: this goes with the next one, and what is known of it later still finds it.
            self.known_better(known);
        }
        (at_us, told)
    }

    /// `world/state` came. Has `pai-world` begun anew, it is told the lines it can't have heard (`world/missed`, contract 0.606).
    fn world_is_there(&mut self, world: &Message) {
        let forgot_us = || {
            let world = world.parse::<serde_json::Value>().ok()?;
            world["happened"]["forgot_us"].as_u64()
        };
        let header = &world.header;
        let missed = self.untaken.world(&header.boot, header.at_us, forgot_us);
        self.tell_missed(missed);
    }

    fn tell_missed(&mut self, missed: impl IntoIterator<Item = Missed>) {
        // What finds no room there is told again with the next `world/state`.
        let said = (self.untaken).say(&mut self.missed, monotonic_us(), missed);
        if let Err(error) = said {
            log(&format!("{}: {error}", Missed::TOPIC));
        }
    }

    /// Whose voice a line, or a piece of one, is by all that has been heard: told with it, or if it has been told, with the
    /// next one.
    fn known_better(&mut self, known: VoiceOf) {
        if let Some((line, since_us)) = known.of.rsplit_once('/') {
            if self.lines.open() == Some(line)
                && let Ok(since_us) = since_us.parse()
            {
                self.voices.known_better(since_us, known.voice);
            }
        } else {
            let before = self.said_by.iter().position(|said| said.line == known.of);
            match (before, known.voice) {
                (Some(at), Some(voice)) => self.said_by[at].voice = voice,
                (Some(at), None) => drop(self.said_by.remove(at)),
                (None, Some(voice)) => {
                    if self.said_by.len() == WorldHappened::ENTRIES_MOST {
                        self.said_by.pop_front();
                    }
                    self.said_by.push_back(SaidBy {
                        line: known.of.clone(),
                        voice,
                        beside: None,
                    });
                }
                (None, None) => {}
            }
            if !self.lines.voice(&known.of, known.voice, known.sure) {
                self.known_since.retain(|before| before.of != known.of);
                self.known_since.push(known);
            }
        }
    }

    /// Whoever called has finished and is owed an answer, and the open line is in another voice than theirs: it isn't them going on,
    /// and the answer waits for it no more than for a radio that was there before (contract 0.331). Known only where both lines have a
    /// number and neither may have the other's voice in it, too (contract 0.532): a caller who goes on beside a television has its
    /// number. A name in it makes it a call, and once nobody is owed an answer, or the numbers say otherwise, it is a line like any.
    fn another_goes_on(&mut self) {
        let said_by = |line: &str| self.said_by.iter().find(|said| said.line == line);
        let owed = self.owed.as_deref();
        let open = self.lines.open().filter(|open| owed != Some(*open));
        let two = owed.and_then(said_by).zip(open.and_then(said_by));
        let another = self.calls.is_empty()
            && two.is_some_and(|(owed, open)| {
                !self.more_said.contains(&owed.line)
                    && owed.is_without(open)
                    && open.is_without(owed)
            });
        if another == self.another || another && self.lines.is_beside() {
            return;
        }
        self.another = another;
        if another {
            // What was asked of a pause in it holds it open no longer.
            self.turn.asks_nobody();
        } else if !self.lines.is_beside() {
            return;
        }
        let now_us = monotonic_us();
        let turn = if another {
            self.lines.beside_after(now_us)
        } else {
            self.lines.beside(false, now_us)
        };
        if let Some(turn) = turn {
            self.say_turn(&turn);
        }
    }

    /// The owner chose the lamp's language: every line from the next on is heard in it.
    fn speaks(&mut self, set: &SetupLanguage) -> io::Result<()> {
        let chosen = set.language.as_ref().filter(|_| set.other_than_english());
        let language = chosen.unwrap_or(&self.language);
        if *language == self.services.live.language {
            return Ok(());
        }
        self.services.live.language.clone_from(language);
        if let Some(talk) = &mut self.services.talk {
            talk.language.clone_from(language);
        }
        self.services.whole.language.clone_from(language);
        let by = if self.rooms_reader_can() {
            ""
        } else {
            ", the room's by the better reader too"
        };
        log(&format!(
            "lines are heard in {}{by}",
            self.services.live.language
        ));
        self.whole = Whole::new(&self.services.whole)?.and_in(self.services.also.as_deref());
        // Those that are open already were told the language before.
        self.talk = Talk::default();
        if let Some(next) = self.next.take() {
            next.abort();
            self.ready();
        }
        Ok(())
    }

    /// Who hears a line that begins now: the better reader in a talk, from its first sound on. For a line already begun it
    /// would be slower than reading it whole (hear-m2 on #12964, 24 and 25 Dec). In a language that the room's reader can't, the better
    /// one hears every line. A sleeping lamp gives it none: there the room's looks for the lamp's name alone.
    fn reader(&self) -> (HeardBy, Service) {
        let better =
            (self.in_talk || !self.rooms_reader_can()) && !self.services.asleep.stays_here();
        match self.services.talk.as_ref().filter(|_| better) {
            Some(talk) => (HeardBy::Nova, talk.clone()),
            None => (self.services.by, self.services.live.clone()),
        }
    }

    /// Whether the room's own reader can read the language that is spoken here.
    fn rooms_reader_can(&self) -> bool {
        let language = self.services.live.language.as_str();
        self.services.by != HeardBy::Parakeet || PARAKEET_READS.contains(&language)
    }

    /// The room's own reader, where it is another than the better one and can be asked beside it.
    fn quick(&self) -> Option<&Service> {
        let can = self.rooms_reader_can() || self.services.asleep.stays_here();
        (self.services.by == HeardBy::Parakeet && can).then_some(&self.services.live)
    }

    /// A talk with the lamp is open (`world/state`), or is over: the connection for the next line is to its reader.
    fn talks(&mut self, open: bool) {
        if self.in_talk == open {
            return;
        }
        self.in_talk = open;
        if !self.rooms_reader_can() {
            // The same one hears the lines in a talk and beside it.
            return;
        }
        self.talk = Talk::default();
        if self.services.talk.is_some()
            && let Some(next) = self.next.take()
        {
            next.abort();
            self.ready();
        }
    }

    /// The open line is called, or something like the lamp's name was heard in it, however unsure `pai-name` is, which calls
    /// nothing by itself: the better reading begins, at once if they pause. One the better reader hears needs none.
    fn begins_better(&mut self) {
        // Asleep, nobody but whoever hears the room is given it.
        if self.services.asleep.stays_here() {
            return;
        }
        if self.lines.open_by() == Some(HeardBy::Parakeet) {
            self.give(Sound::Called);
        }
    }

    /// Whether the open line's words so far seem to be for the lamp (`seems_for_it`, contract 0.399): then the better reading begins as at a
    /// sound like the name, and is there without waiting once the line is called. Without it whoever left the name out waited 1.35 s for
    /// that reading alone (30 of the lamp's lines, the night of 30 Dec, #13331).
    fn seems_for_the_lamp(&mut self, so: bool) {
        // Asleep, nobody but whoever hears the room is given it.
        if so && self.services.asleep.stays_here() {
            return;
        }
        if self.lines.open_by() == Some(HeardBy::Parakeet) {
            self.give(Sound::Seems(so));
        }
    }

    /// Tells the better words at the pause they are in, if the line is called by now.
    fn tells_better(&mut self) {
        let called = |(line, ..): &mut (String, u64, String, Option<OfTwo>)| {
            self.lines.open() == Some(line.as_str()) && self.again.comes(line)
        };
        if let Some((_, until_us, words, of_two)) = self.held.take_if(called)
            && let Some(line) = self.lines.better(until_us, &words, of_two)
        {
            self.say_line(&line);
        }
    }

    /// The second language of this home, unless setup chose just that one.
    fn also(&self) -> Option<String> {
        self.whole.languages().1.map(str::to_owned)
    }

    /// A connection for the next line, unless there is one.
    fn ready(&mut self) {
        if self.next.is_none() {
            let (by, service) = self.reader();
            let opens = open_line(by, service, self.talk.clone(), self.also());
            self.next = Some(self.runtime.spawn(opens));
        }
    }

    fn give(&self, sound: Sound) {
        if let Some(to) = &self.sound {
            // Its reading ends only once the line is over.
            let _ = to.send(sound);
        }
    }

    /// What a line has of this block of microphone 2. Who speaks, and until when, is told from `mic2/audio`; there the
    /// person goes with the lamp's voice, in holes of up to 0.6 s. So what they say is read where they are kept.
    fn is_read(&mut self, at_us: u64, block: &[i16; BLOCK]) -> [i16; BLOCK] {
        let of_two = self.topics.microphone == SOUND;
        let kept = (self.over_voice.block(at_us)).filter(|_| of_two);
        let read = kept.unwrap_or(*block);
        if self.before.len() == LEAD {
            self.before.pop_front();
        }
        self.before.push_back(read);
        read
    }

    fn hears(&mut self, at_us: u64, block: &[i16; BLOCK], own: Option<bool>) {
        // Somebody who began behind the call may say one sentence. Held open through the answer, it would take in whoever speaks into that
        // one, and the lamp would talk on over them.
        if self.lines.is_beside() && !self.another {
            self.turn.lamp_sounded(at_us, self.lamp_us);
        }
        let audible = self.answering || at_us < self.lamp_us.saturating_add(AUDIBLE_US);
        self.turn.lamp_audible(audible);
        let step = self.turn.hear(at_us, block, own);
        self.says_how_late();
        let read = self.is_read(at_us, block);
        // Said at once: the voice may be standing still for it, or playing on through it.
        if let Some(turn) = self.lines.faint(self.turn.faint()) {
            self.say_turn(&turn);
        }
        if self.woke.hears(at_us, &step, self.name_woke_it()) {
            return;
        }
        if self.sound.is_some() && step != Step::Resumed {
            self.give(Sound::Heard(read.to_vec()));
        }
        match step {
            Step::Quiet => {}
            // Its voice is known before it is over.
            Step::Goes => {
                self.asks_whose(WhoseVoice::ASKED_SAMPLES, 0);
                self.says_more();
            }
            Step::Began {
                at_us,
                spoke_us,
                sound,
            } => {
                (self.began_us, self.whose_asked, self.asked_samples) = (at_us, false, 0);
                let from = self.before.len().saturating_sub(sound.len() / BLOCK);
                let read = self.before.range(from..).flatten().copied().collect();
                self.began(spoke_us, read);
            }
            Step::Pauses { since_us } => self.paused(since_us),
            Step::Resumed => {
                self.asked = None;
                self.give(Sound::Speaks);
                self.give(Sound::Heard(read.to_vec()));
                self.pauses(false, at_us);
            }
            Step::Ended { spoke_us } => {
                let spoke = self.turn.spoke();
                self.give(Sound::Over { spoke });
                self.over();
                if let Some(turn) = self.lines.ended(spoke_us, monotonic_us()) {
                    self.say_turn(&turn);
                }
            }
        }
    }

    /// Whether its name woke it: surely heard, and begun since it was put to sleep. Else a hand did.
    fn name_woke_it(&self) -> bool {
        (self.named_us.zip(self.slept_us)).is_some_and(|(named_us, slept_us)| named_us >= slept_us)
    }

    /// They pause since `since_us`.
    fn paused(&mut self, since_us: u64) {
        self.pauses(true, since_us);
        self.asks_the_ears(since_us);
        self.asks_whose(WhoseVoice::LIKE_SAMPLES, since_us);
        // Of another's line nobody waits for whether they have finished: how it sounded ends it.
        if !self.another && !self.judges().is_empty() {
            self.turn.ask(since_us);
        }
        let spoke = self.turn.spoke();
        self.give(Sound::Pause { since_us, spoke });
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
                first: false,
            };
            self.word_read("", &unknown, Some("it isn't there".into()));
            return;
        };
        self.counts.words += 1;
        self.words.push(word_us);
        let (whole, tells) = (self.whole.clone(), self.tells.clone());
        // The room's own reader has such a piece in 0.3 s and has the word in 8 where the better one has it in 10, which takes 2 s
        // (hear-m2 on #13038, 28 Dec): both are asked at once.
        let quick = self.quick().cloned();
        let line = format!("word-{word_us}");
        let of = line.clone();
        let task = self.runtime.spawn(async move {
            let mut better = pin!(reading::whole_read(&whole, &around.sound));
            let quick = async {
                match reading::read_at_once(&quick?, &around.sound).await {
                    Read::Words(words) => Some(words),
                    _ => None,
                }
            };
            let read = tokio::select! {
                read = &mut better => Some(read),
                first = quick => {
                    if let Some(words) = first.as_deref().and_then(crate::line::kept) {
                        let word = HearingWord {
                            word_us,
                            from_us: around.from_us,
                            until_us: around.until_us,
                            words: Some(words),
                            words_unknown: false,
                            first: true,
                        };
                        let _ = tells.send((of.clone(), Heard::Word(word, None)));
                    }
                    None
                }
            };
            let (read, _, why) = match read {
                Some(read) => read,
                None => better.await,
            };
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
                first: false,
            };
            let _ = tells.send((of, Heard::Word(word, why)));
        });
        self.readings.push(Reading {
            line,
            task: task.abort_handle(),
        });
    }

    fn word_read(&mut self, of: &str, word: &HearingWord, why: Option<String>) {
        if !word.first {
            self.readings.retain(|reading| reading.line != of);
            self.words.retain(|waits| *waits != word.word_us);
        }
        if let Some(why) = why {
            log(&format!("a stop word's sound: {why}"));
        }
        if let Err(error) = self.says_word.publish_json(monotonic_us(), word) {
            log(&format!("{}: {error}", HearingWord::TOPIC));
        }
    }

    /// Whose voice the open line is said in, asked once, when so much of it has been spoken. Not of one the lamp sounded in: what
    /// it left is in the sound, too. A shorter one is asked about at its pause as well, and anew once more of it has been said:
    /// "Eight." may be all there is.
    fn asks_whose(&mut self, least: usize, since_us: u64) {
        if self.whose_asked {
            return;
        }
        let sound = self.turn.spoken(WhoseVoice::ASKED_SAMPLES);
        if sound.len() < least || sound.len() <= self.asked_samples {
            return;
        }
        if let Some(line) = self.lines.open() {
            self.whose_asked = sound.len() >= WhoseVoice::LEAST_SAMPLES;
            self.asked_samples = sound.len();
            if self.lamp_us <= self.began_us {
                self.whose.ask(Asked {
                    line: line.to_owned(),
                    of: Of::Line,
                    since_us: if self.whose_asked { 0 } else { since_us },
                    sound,
                });
            }
        }
    }

    /// They speak on in the open line after its voice was asked about: the number is only of who spoke first.
    fn says_more(&mut self) {
        let Some(line) = self.lines.open() else {
            return;
        };
        let known = self.more_said.back().is_some_and(|last| last == line);
        if !self.whose_asked || known || self.opened_by_a_call() {
            return;
        }
        let most = WhoseVoice::ASKED_SAMPLES + BLOCK;
        if self.turn.spoken(most).len() > self.asked_samples {
            if self.more_said.len() == WorldHappened::ENTRIES_MOST {
                self.more_said.pop_front();
            }
            self.more_said.push_back(line.to_owned());
        }
    }

    /// Whether the first thing said in the open line is a call by name.
    fn opened_by_a_call(&self) -> bool {
        (self.calls.first()).is_some_and(|call| !self.turn.spoke_before(call.may_begin_us()))
    }

    /// Whether a person speaks in the open line, which pauses since `since_us`: mostly known as soon as its words are.
    fn asks_the_ears(&self, since_us: u64) {
        if let Some(line) = self.lines.open() {
            self.somebody.ask(Asked {
                line: line.to_owned(),
                of: Of::Line,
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
        let opened = if self.services.door.opens(&self.lines.next()) {
            OpenedBy::Computer
        } else {
            OpenedBy::Person
        };
        (self.called, self.broke_off, self.asked_whose) = (false, false, None);
        self.follow_us = None;
        // Of a line that was cut in time nothing is said: it stood open for nobody.
        self.beside = None;
        // Of a line that was cut, what others said since may hold a call too.
        self.calls.retain(|call| call.began_us > spoke_us);
        let (by, service) = self.reader();
        let (line, turn) = self.lines.began(spoke_us, by, opened, self.turn.faint());
        self.say_turn(&turn);
        self.say_line(&line);
        let (to, sounds) = mpsc::unbounded_channel();
        self.sound = Some(to);
        self.give(Sound::Heard(sound));
        let id = line.line;
        let (next, talk, also) = (self.next.take(), self.talk.clone(), self.also());
        let (mut whole, tells) = (self.whole.clone(), self.tells.clone());
        self.addresses
            .retain(|(id, _)| self.again.keeps(id) || self.readings.iter().any(|r| r.line == *id));
        if opened == OpenedBy::Person {
            whole.address = Address::default();
            self.addresses.push((id.clone(), whole.address.clone()));
        }
        let line = id.clone();
        let task = self.runtime.spawn(async move {
            let live = match by {
                HeardBy::Nova => talk.line(&service, also.as_deref()).await,
                HeardBy::Parakeet => Live {
                    at_pauses: kept_or_open(next, service).await,
                    in_one: None,
                    second: None,
                },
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

    /// Whether the name that opened the ears of a sleeping lamp was heard in `line`: the last one that had begun by then.
    fn its_name_is_in(&self, line: &str) -> bool {
        self.services.asleep.its_name_us().is_some_and(|name_us| {
            let begun = |one: &OpenLine| one.start_us <= name_us + NameHeard::SAID_BEFORE_US;
            (self.lines.untold().filter(begun).last()).is_some_and(|of| of.id == line)
        })
    }

    fn tells(&mut self) {
        // Before whatever has come since: a line's sound finds it only once its words are told.
        let mut waited = std::mem::take(&mut self.behind).into_iter();
        while let Some((line, told)) = waited.next().or_else(|| self.told.try_recv().ok()) {
            // What comes of a line behind its end keeps its place.
            if self.behind.iter().any(|(of, _)| *of == line) {
                self.behind.push((line, told));
                continue;
            }
            let told = match told {
                Heard::First(told) => {
                    match &told {
                        Told::Read(read, _) => self.lines.reader_ended(&line, read, false),
                        Told::Whole(read, _) => self.lines.reader_ended(&line, read, true),
                        _ => {}
                    }
                    let with_it = self.its_name_is_in(&line);
                    let start_us =
                        (self.lines.untold().find(|of| of.id == line)).map_or(0, |of| of.start_us);
                    if self.services.asleep.waits(&line, with_it, start_us, &told) {
                        self.behind.push((line, Heard::First(told)));
                        continue;
                    }
                    match self
                        .services
                        .asleep
                        .may_tell(&line, with_it, start_us, told)
                    {
                        Some(told) => Heard::First(told),
                        None => continue,
                    }
                }
                other => other,
            };
            match told {
                Heard::Named(of, read, piece) => {
                    self.readings.retain(|reading| reading.line != line);
                    // No word of it: what came of the piece, and whether that came in time for its line.
                    let (came, stands) = (came_of(&read), self.stands(&of));
                    log(&format!(
                        "the name's piece: {came}, its line {stands}, {}",
                        piece.took()
                    ));
                    if came == WITH_THE_NAME {
                        self.lines.named(&of);
                    }
                }
                // Nobody is called by it. Its line's id, by which the day's record says what came of that line without it.
                Heard::Silently(of, read, piece, silent) => {
                    self.readings.retain(|reading| reading.line != line);
                    let (came, stands) = (came_of(&read), self.stands(&of));
                    let Silent {
                        only,
                        talk,
                        before_ms,
                        over_voice,
                    } = silent;
                    let talk = if talk { "in a talk" } else { "no talk" };
                    let voice = if over_voice {
                        "over the lamp's voice"
                    } else {
                        "not over its voice"
                    };
                    log(&format!(
                        "the name's piece, silent: {of} {came}, only by {only}, {talk}, {before_ms} ms of speech before it, {voice}, its line {stands}, {}",
                        piece.took()
                    ));
                }
                Heard::ItsName(hearing, read, calls) => {
                    self.readings.retain(|reading| reading.line != line);
                    self.services.asleep.its_name_read(hearing, read);
                    let untold: Vec<String> = self.lines.untold().map(|line| line.id).collect();
                    let its = |line: &String| calls && self.its_name_is_in(line);
                    if let Some(line) = untold.into_iter().find(its) {
                        self.lines.named(&line);
                    }
                }
                Heard::First(Told::Grew(words)) => {
                    // Only the open line grows: one that is over has its words with its end.
                    if self.lines.open() == Some(line.as_str())
                        && let Some(line) = self.lines.grew(&words)
                    {
                        self.say_line(&line);
                    }
                }
                Heard::First(Told::SinceName(followed)) => {
                    if self.lines.open() == Some(line.as_str()) {
                        self.since_name(followed);
                    }
                }
                Heard::First(Told::NotFollowed) => {
                    log(&format!(
                        "line {line}: what followed the lamp's name isn't heard"
                    ));
                    // Asked for once more, it is read anew: at the next pause that isn't the line's end. That others speak in it was
                    // known already, by the sound before the name say, so nobody has to say so again.
                    if self.lines.open() == Some(line.as_str()) {
                        self.broke_off |= self.called;
                        (self.called, self.asked_whose) = (false, None);
                    }
                }
                Heard::First(Told::Word) => {
                    if self.lines.open() == Some(line.as_str())
                        && let Some(turn) = self.lines.worded()
                    {
                        self.say_turn(&turn);
                    }
                }
                Heard::First(Told::Paused(until_us, read, of_two)) => {
                    if self.lines.open() == Some(line.as_str()) {
                        let words = match &read {
                            Read::Words(words) => Some(words.as_str()),
                            _ => None,
                        };
                        if read == Read::Nothing
                            && let Some(turn) = self.lines.wordless(until_us)
                        {
                            self.say_turn(&turn);
                        }
                        self.asks(until_us, words, of_two);
                    }
                }
                Heard::First(Told::NoWord(until_us)) => {
                    if self.lines.open() == Some(line.as_str()) {
                        self.no_word_us = Some(until_us);
                        self.holds_by_its_words();
                        // A called line has the words of its whole reading, whatever the one piece has.
                        if !self.again.comes(&line)
                            && let Some(turn) = self.lines.no_word_after_all(until_us)
                        {
                            self.say_turn(&turn);
                        }
                    }
                }
                Heard::First(Told::InOne(until_us, words, of_two)) => {
                    if self.lines.open() == Some(line.as_str())
                        && let Some(line) = self.lines.better(until_us, &words, of_two)
                    {
                        self.say_line(&line);
                    }
                }
                Heard::First(Told::Better(until_us, words, of_two)) => {
                    // Begun for a sound like the name, it is told to nobody unless something calls the line.
                    self.held = Some((line, until_us, words, of_two));
                    self.tells_better();
                }
                // Written in the journal when the line is over for good.
                Heard::First(Told::Sure(_, sure, none)) => {
                    // Not of what a sleeping lamp heard: when somebody's words began there is nobody's to know.
                    let asleep = &self.services.asleep;
                    if !asleep.stays_here() && !asleep.had_others(&line) {
                        log(&format!("line {line}: nothing read so far: {none}"));
                    }
                    self.lines.how_sure(&line, sure);
                }
                Heard::First(Told::Broke(why)) => log(&format!("line {line}: {why}")),
                Heard::First(Told::Read(read, of_two)) => self.first(&line, read, of_two),
                Heard::First(Told::Whole(read, of_two)) => {
                    self.lines.read_by(&line, HeardBy::Nova);
                    self.first(&line, read, of_two);
                }
                Heard::Sound(sound, ahead) => {
                    self.readings.retain(|reading| reading.line != line);
                    if let Some(at) = self.over.iter().position(|over| over.line == line) {
                        // In their order: the first is told as the oldest that waits (`hearing/heard`).
                        let line = self.over.remove(at);
                        // Something like its name was heard in it, and the better reading is under way. That is said, called or not: whose
                        // line it is would else be judged by the very words that are in doubt ("Hey Lamp" read as "Taylor", the lamp, 28 Dec).
                        let begun = !ahead.is_empty() && !self.judges().is_empty();
                        let coming = self.again.over(line, sound, begun);
                        if coming.sound.is_empty() {
                            self.say_line(&coming.line);
                            if !ahead.is_empty() && self.again.keeps(&coming.line.line) {
                                self.ahead.push((coming.line.line, ahead));
                            }
                        } else {
                            self.read_again(coming, ahead);
                        }
                    }
                }
                Heard::Sure(since_us, sure) => self.lines.sure(&line, since_us, sure),
                Heard::Voice(of, since_us, whose) => {
                    for known in whose.changed {
                        self.known_better(known);
                    }
                    let voice = whose.voice;
                    if of == Of::Line {
                        // Like nobody's, it is told as before. By a short word it may have been taken for somebody: that was a guess.
                        // What was guessed of less of it is over.
                        self.guessed.take_if(|known| known.of == line);
                        let told = (self.told_pause.as_ref())
                            .is_some_and(|(of, at)| *of == line && since_us > 0 && *at >= since_us);
                        if voice.is_some() || self.said_by.iter().any(|said| said.line == line) {
                            let known = VoiceOf {
                                of: line.clone(),
                                voice,
                                sure: whose.sure,
                            };
                            if told && self.lines.waits(&line) {
                                self.guessed = Some(known);
                            } else {
                                self.known_better(known);
                            }
                        }
                    } else if self.lines.open() == Some(line.as_str()) {
                        self.voices.told(of, since_us, voice);
                    }
                    for known in whose.beside {
                        let mut said = self.said_by.iter_mut();
                        if let Some(said) = said.find(|said| said.line == known.of) {
                            said.beside = Some(known.voices);
                        }
                    }
                    self.another_goes_on();
                }
                Heard::Word(word, why) => self.word_read(&line, &word, why),
                Heard::Again(read, of_two, why) => {
                    self.readings.retain(|reading| reading.line != line);
                    if let Some(why) = why {
                        log(&format!("line {line}: not read again: {why}"));
                    }
                    if let Some(line) = self.again.read(&line, read, of_two) {
                        self.say_line(&line);
                    }
                }
            }
        }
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
    fn asks(&mut self, until_us: u64, words: Option<&str>, of_two: Option<OfTwo>) {
        let judges = self.judges();
        let line = (words.filter(|_| !judges.is_empty()))
            .and_then(|words| self.lines.paused(until_us, words));
        match line {
            Some(mut line) => {
                crate::line::read_in(&mut line, of_two);
                self.say_line(&line);
                self.asked = Some((until_us, judges));
            }
            None => self.turn.judged(until_us, Finished::NotKnown),
        }
    }

    /// The judge says that they are in the middle of it, by words that the line won't have: how it sounded decides, as where
    /// there are none ([`Told::NoWord`]). Asked again and again about two such words, it had said so thirteen times in seven
    /// seconds, and an answer stood still for it (the lamp, 27 Dec, 17:56:03). A called line has the words of its whole
    /// reading, whatever the one piece has: there the judge's word holds, also when the call is known only after it.
    fn holds_by_its_words(&mut self) {
        let Some(until_us) = self
            .no_word_us
            .filter(|_| self.no_word_us == self.middle_us)
        else {
            return;
        };
        let Some(line) = self.lines.open() else {
            return;
        };
        if self.again.comes(line) {
            self.turn.judged(until_us, Finished::No);
        } else {
            log(&format!(
                "line {line}: no word in one piece: it isn't held any longer for words that only its pieces have"
            ));
            self.turn.judged(until_us, Finished::NotKnown);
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
    fn first(&mut self, line: &str, read: Read, of_two: Option<OfTwo>) {
        self.counts.unread += u64::from(read == Read::Failed);
        let at_its_name = self.services.asleep.at_its_name(line);
        if self.services.asleep.had_others(line) || at_its_name.is_some() {
            self.lines.kept_asleep(line, at_its_name);
        }
        if let Some((mut line, mut turn)) = self.lines.read(line, read) {
            // It had words, and nobody is given them: that isn't a line without any, which would wake a sleeping lamp.
            if self.services.asleep.had_others(&line.line) {
                turn.words = Some(true);
            }
            crate::line::read_in(&mut line, of_two);
            self.over.push(line);
            self.say_turn(&turn);
        }
    }

    fn judged(&mut self, verdict: &CallVerdict) {
        // The gate ends the sleep by the same: a line that was for the lamp, for good or by its name read in it, and no "stop".
        let stops = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
        if (verdict.settled || verdict.name_read) && verdict.called.open && !stops {
            let slept = self.services.asleep.stays_here();
            self.services.asleep.spoken_to();
            self.whole.stays_here(self.services.asleep.stays_here());
            // Asleep nobody but the room's own reader could be asked whose words are whose. From here on the call is one like any other's, and
            // whoever speaks on beside it no longer holds the line open.
            if slept
                && self.lines.open() == Some(verdict.line.as_str())
                && let Some((name, sent_us)) = self.services.asleep.name
            {
                self.named(name, sent_us);
            }
        }
        if verdict.settled {
            self.services.asleep.judged(&verdict.line);
        }
        let waits = self.lines.waits(&verdict.line)
            || self.over.iter().any(|over| over.line == verdict.line);
        // Called, and not yet for good: a sleeping lamp keeps the line from the better reader until then, and a reading begun now would be
        // over with the lamp's own "no", for good.
        let kept_here = verdict.called.open && self.services.asleep.stays_here();
        let coming = (!kept_here).then(|| self.again.judged(verdict, waits));
        if let Some(coming) = coming.flatten() {
            let line = &coming.line.line;
            let begun = self.ahead.iter().position(|(of, _)| of == line);
            let begun = begun.map(|at| self.ahead.swap_remove(at).1);
            self.read_again(coming, begun.unwrap_or_default());
        }
        if verdict.called.open && self.lines.open() == Some(verdict.line.as_str()) {
            self.begins_better();
            self.tells_better();
            self.holds_by_its_words();
            if let Some(turn) = self.lines.called() {
                self.say_turn(&turn);
            }
        } else if self.lines.open() == Some(verdict.line.as_str()) {
            self.seems_for_the_lamp(verdict.seems_for_it);
        }
        let again = &self.again;
        self.ahead.retain(|(line, _)| again.keeps(line));
    }

    /// Says that a line is being read again, and has it read whole, unless that began `ahead`, at its last pause.
    fn read_again(&mut self, Coming { line, sound }: Coming, mut ahead: Ahead) {
        self.counts.again += 1;
        self.say_line(&line);
        let (id, mut whole, tells) = (line.line.clone(), self.whole.clone(), self.tells.clone());
        if let Some((_, address)) = self.addresses.iter().find(|(of, _)| of == &id) {
            whole.address = address.clone();
        }
        let task = self.runtime.spawn(async move {
            let (read, of_two, why) = match ahead.join_next().await {
                Some(Ok(read)) if read.0 != Read::Failed => read,
                _ => reading::whole_read(&whole, &sound).await,
            };
            let _ = tells.send((id, Heard::Again(read, of_two, why)));
        });
        self.readings.push(Reading {
            line: line.line,
            task: task.abort_handle(),
        });
    }

    /// The senses shut: no sound is kept, and none goes out any more.
    fn shut(&mut self) {
        self.said_by.clear();
        (self.told_pause, self.guessed) = (None, None);
        self.more_said.clear();
        self.woke = Woke::No;
        self.over();
        self.somebody.forget();
        self.whose.forget();
        if let Some(next) = self.next.take() {
            next.abort();
        }
        self.talk = Talk::default();
        for reading in self.readings.drain(..) {
            reading.task.abort();
        }
        self.turn.forget();
        self.over_voice.shut();
        self.before.clear();
        self.words.clear();
        self.behind.clear();
        self.ahead.clear();
        self.addresses.clear();
        self.held = None;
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

    /// Hears one message of the microphone's sound. `follows`: which boot's sound came last, and the block that comes next.
    fn sound_of(&mut self, message: &Message, follows: &mut Option<(String, u64)>) {
        match MicrophoneSound::split(&message.payload) {
            Ok((MicrophoneSound { audio: header, own }, samples)) if heard_as_wanted(&header) => {
                let boot = &message.header.boot;
                let on = (follows.as_ref())
                    .is_none_or(|(of, next)| of == boot && *next == header.sequence);
                if !on {
                    log(&format!(
                        "sound lost before block {} of {boot}, expected {follows:?}",
                        header.sequence
                    ));
                    self.broken();
                }
                *follows = Some((boot.clone(), header.sequence + 1));
                self.blocks(&samples_of(samples), message.header.at_us, own);
            }
            // Not sound of the kind this listens to.
            _ => self.counts.lost += 1,
        }
    }

    /// Hears `samples`, the last of them heard at `until_us`.
    fn blocks(&mut self, samples: &[i16], until_us: u64, own: Option<bool>) {
        let blocks = samples.as_chunks::<BLOCK>().0;
        let began_us = until_us.saturating_sub(blocks.len() as u64 * BLOCK_US);
        for (n, block) in blocks.iter().enumerate() {
            self.hears(began_us + n as u64 * BLOCK_US, block, own);
        }
        self.heard_us = until_us;
    }

    /// The piece up to the lamp's name is read by itself, beside the line that begins with it: the two readings lose different names.
    fn reads_its_name(&mut self, slept: &Slept) {
        let hearing = slept.hearing;
        let its = |(name, sent_us): &(NameHeard, u64)| name.first_us(*sent_us) == hearing;
        let surest_us = (self.services.asleep.name.filter(its))
            .map_or(hearing, |(name, sent_us)| name.began_us(sent_us));
        let piece = slept.up_to_the_name(surest_us).to_vec();
        let behind = (slept.sound.len() - piece.len()) as u64 * 1_000 / 16;
        (self.services.asleep).reads_its_name(hearing, piece.len(), slept.until_us - behind);
        let service = self.services.live.clone();
        self.reads_by_itself(format!("name-{hearing}"), service, piece, move |words| {
            use pai_msgs::address::{has_name, needs_judge};
            let calls =
                matches!(&words, Read::Words(words) if has_name(words) && !needs_judge(words));
            Heard::ItsName(hearing, words, calls)
        });
    }

    /// The same awake, in the open line, however sure the sound was: by itself that is no call. Asked of the room's own reader only: that one
    /// was counted, and hears the room anyhow. An ordinary "the lamp" in the piece is no call.
    fn reads_a_name(&mut self, heard: NameHeard, sent_us: u64) {
        // Once for each hearing, at its last word: every way out says so, for a count.
        if heard.rising {
            return;
        }
        let not_read = |why: &str| log(&format!("the name's piece: not read, {why}"));
        // It was no call after all.
        if heard.score == 0.0 {
            return not_read("no call after all");
        }
        if self.quick().is_none() {
            return not_read(
                "the room's reader isn't the one counted, or can't read the language spoken here",
            );
        }
        if self.services.asleep.stays_here() {
            return not_read("the ears opened by the name alone");
        }
        let Some(line) = self.lines.open().map(str::to_owned) else {
            return not_read("no line open");
        };
        let first_us = heard.first_us(sent_us);
        if first_us + NameHeard::SAID_BEFORE_US < self.began_us {
            return not_read("the name began before the line");
        }
        // Behind other words whom it was said to is asked, as ever. The mind can't tell: only a sure sound says what was before it.
        // The first sign comes when most of "Hey Lamp" is said. Where the listener took it for a greeting with the name, its beginning is
        // the caller's own, however long it was: only what was said before the piece is somebody else's.
        let before_us = match heard.greeted {
            Some(true) => NameHeard::BEFORE_US,
            _ => NameHeard::SAID_BEFORE_US,
        };
        let today = !(self.turn).spoke_before(first_us.saturating_sub(before_us));
        // On trial, journal only: the first sign comes when most of "Hey Lamp" is said, so only what was said before the piece is taken
        // for somebody else's; and the piece is read by the room's own reader in a talk too.
        let mended = !(self.turn).spoke_before(first_us.saturating_sub(NameHeard::BEFORE_US));
        let (by, reader) = self.reader();
        let talk = by != self.services.by;
        if !today {
            not_read("words before it");
        }
        let only = match (today, talk) {
            (true, false) => None,
            (true, true) => Some("the reader's mend"),
            (false, false) => Some("the Hey's mend"),
            (false, true) => Some("both mends"),
        };
        let only = only.filter(|_| mended);
        if !today && only.is_none() {
            return;
        }
        let at = |at_us: u64| {
            usize::try_from(at_us.saturating_sub(self.began_us) * 16 / 1_000).unwrap_or(usize::MAX)
        };
        let sound = self.turn.sound();
        let to = at(heard.began_us(sent_us) + Slept::NAME_ENDS_US).min(sound.len());
        let from = at(first_us.saturating_sub(NameHeard::BEFORE_US)).min(to);
        let piece = sound[from..to].to_vec();
        let took = Piece {
            samples: piece.len(),
            asked: Instant::now(),
        };
        if let Some(only) = only {
            let silent = Silent {
                only,
                talk,
                before_ms: self.turn.spoken_us(0, first_us) / 1_000,
                over_voice: self.lamp_us > self.began_us,
            };
            let (of, service) = (line.clone(), self.services.live.clone());
            self.reads_by_itself(
                format!("silent-{first_us}"),
                service,
                piece.clone(),
                move |words| Heard::Silently(of, words, took, silent),
            );
        }
        if today {
            self.reads_by_itself(format!("name-{first_us}"), reader, piece, move |words| {
                Heard::Named(line, words, took)
            });
        }
    }

    /// Whether what came of a line's piece still finds the line.
    fn stands(&self, of: &str) -> &'static str {
        match self.lines.open() == Some(of) {
            true => "open",
            // The name still goes with it.
            false if self.lines.waits(of) => "over, its words to come",
            false => "told already",
        }
    }

    /// The piece of sound up to a name is read alone, by `service`, and told as `tell` has it.
    fn reads_by_itself(
        &mut self,
        line: String,
        service: Service,
        sound: Vec<i16>,
        tell: impl FnOnce(Read) -> Heard + Send + 'static,
    ) {
        let tells = self.tells.clone();
        let of = line.clone();
        let task = self.runtime.spawn(async move {
            let words = reading::read_at_once(&service, &sound).await;
            let _ = tells.send((of, tell(words)));
        });
        // A mute ends it as every other reading.
        self.readings.push(Reading {
            line,
            task: task.abort_handle(),
        });
    }

    /// Hears what was said before the ears of a sleeping lamp opened. Asleep it says nothing, so none of it is its own. Its name was told
    /// before this ear had the sound of it, and so before there was a line to call in.
    fn slept_through(&mut self, slept: &Slept) {
        self.reads_its_name(slept);
        self.blocks(&slept.sound, slept.until_us, Some(false));
        if let Some((name, sent_us)) = self.services.asleep.name
            && name.score >= NameHeard::ITS_NAME
        {
            self.named_us = Some(name.first_us(sent_us));
            self.named(name, sent_us);
        }
    }

    /// Sound was lost, so what comes isn't what followed: the open line is over with what it has.
    fn broken(&mut self) {
        self.counts.lost += 1;
        if let Some(spoke_us) = self.turn.forget() {
            let spoke = self.turn.spoke();
            self.give(Sound::Over { spoke });
            self.over();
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
    let mut over_voice = bus.subscribe_typed(Audio::OVER_VOICE_TOPIC, NAME, Audio::TYPE)?;
    let mut words = from(bus, StopHeard::TOPIC, StopHeard::TYPE, StopHeard::WRITERS)?;
    let writers = SpeakerPlayed::WRITERS;
    let mut played = from(bus, SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE, writers)?;
    let mut levels = bus.subscribe_typed(RoomSound::TOPIC, NAME, RoomSound::TYPE)?;
    let mut answers = bus.subscribe_typed(VoiceNow::TOPIC, NAME, VoiceNow::TYPE)?;
    let mut owed_until: Option<Instant> = None;
    let mut world = bus.subscribe_typed(WorldState::TOPIC, NAME, WorldState::TYPE)?;
    let mut talk_until: Option<Instant> = None;
    // Kept, and said by programs that end once they have: nobody there to check.
    let mut language = bus.subscribe_typed(SetupLanguage::TOPIC, NAME, SetupLanguage::TYPE)?;
    let mut its_topic: Option<SetupLanguage> = None;
    // Who the lamp is, by the world (contract 0.593): its owner's language.
    let me = (topics.line == HearingLine::TOPIC)
        .then(|| Me::beside(bus, "hear_me", NAME, &[], log))
        .transpose()?;
    let whole = Whole::new(&services.whole)?.and_in(services.also.as_deref());
    let (tells, told) = mpsc::unbounded_channel();
    let somebody = {
        let tells = tells.clone();
        Asker::of_somebody(bus, LAST_WORDS, move |line, since_us, sure| {
            let _ = tells.send((line, Heard::Sure(since_us, sure)));
        })?
    };
    let whose = {
        let tells = tells.clone();
        Asker::of_whose(bus, LAST_WORDS, move |line, of, since_us, whose| {
            let _ = tells.send((line, Heard::Voice(of, since_us, whose)));
        })?
    };
    let says_word =
        bus.publisher_declared(HearingWord::TOPIC, &HearingWord::declaration(), NAME)?;
    let listens = (topics.line == HearingLine::TOPIC)
        .then(|| bus.publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), NAME))
        .transpose()?;
    let mut ear = Ear {
        slept_us: None,
        named_us: None,
        woke: Woke::No,
        runtime: runtime.clone(),
        language: services.live.language.clone(),
        services,
        whole,
        turn,
        lamp_us: 0,
        over_voice: OverVoice::default(),
        before: VecDeque::with_capacity(LEAD),
        word_us: 0,
        words: Vec::new(),
        says_word,
        lines: Lines::new(run),
        began_us: 0,
        next: None,
        talk: Talk::default(),
        in_talk: false,
        held: None,
        sound: None,
        readings: Vec::new(),
        over: Vec::new(),
        again: Again::default(),
        ahead: Vec::new(),
        behind: Vec::new(),
        addresses: Vec::new(),
        care: Care::default(),
        asked: None,
        somebody,
        whose,
        whose_asked: false,
        asked_samples: 0,
        known_since: Vec::new(),
        told_pause: None,
        unsounded: None,
        guessed: None,
        said_by: VecDeque::new(),
        more_said: VecDeque::new(),
        owed: None,
        answering: false,
        another: false,
        calls: Vec::new(),
        no_word_us: None,
        middle_us: None,
        called: false,
        broke_off: false,
        follow_us: None,
        asked_whose: None,
        beside: None,
        voices: called_beside::Voices::default(),
        bus: bus.clone(),
        topics,
        tells,
        told,
        turns,
        // What is missed goes on as this one's: whoever judges a line goes by who said it.
        untaken: Untaken::of(says.boot()),
        says,
        missed: bus.publisher_declared(Missed::TOPIC, &Missed::declaration(), NAME)?,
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
    // Put to sleep, by the gate's last word before it opened.
    let mut slept = false;
    let mut open = false;
    let mut follows: Option<(String, u64)> = None;
    let mut reported: Option<Instant> = None;
    let mut like_its_name = false;
    let mut again_said = Instant::now();
    let mut heard_at: Option<Instant> = None;
    let mut gone = true;
    while !stop.load(Ordering::Relaxed) {
        let message = sound.recv(LOOK)?;
        while let Some(message) = senses.recv(Duration::ZERO)? {
            if let Ok(says) = message.parse::<GateSenses>() {
                let until = Instant::now() + GateSenses::LASTS;
                open_until = (says.open && !message.expired).then_some(until);
                like_its_name = says.why.as_deref() == Some(GateSenses::LIKE_ITS_NAME);
                if !says.open {
                    if says.name && !slept {
                        ear.slept_us = Some(message.header.at_us);
                    }
                    // Muted while asleep: the senses were shut already, so nothing below runs again.
                    if slept && !says.name {
                        ear.untaken.shut();
                    }
                    slept = says.name;
                }
            }
        }
        while let Some(message) = language.recv(Duration::ZERO)? {
            if let Ok(set) = message.parse::<SetupLanguage>() {
                its_topic = Some(set);
            }
        }
        // The world decides, also that none is set; the setting's own topic for as long as the world knows no language: a part `me` can come
        // without it, as the world has just begun. What neither knows changes nothing: read as none, a home that speaks Vietnamese would
        // get the English reader.
        let by_the_world = me.as_ref().and_then(Me::now).and_then(|me| me.language);
        let known = by_the_world.or_else(|| its_topic.clone());
        if let Some(known) = known.filter(|known| known.check().is_ok()) {
            ear.speaks(&known)?;
        }
        while let Some(message) = world.recv(Duration::ZERO)? {
            ear.world_is_there(&message);
            if let Ok(state) = message.parse::<WorldState>() {
                let until = Instant::now() + WorldState::LASTS;
                talk_until = (state.conversation_open && !message.expired).then_some(until);
            }
        }
        while let Some(message) = answers.recv(Duration::ZERO)? {
            if let Ok(now) = message.parse::<VoiceNow>()
                && now.check().is_ok()
            {
                ear.owed = now.answers.filter(|_| !message.expired);
                ear.answering = ear.owed.is_some() && !now.owed;
                owed_until = Some(Instant::now() + VoiceNow::GOOD_FOR);
            }
        }
        if owed_until.is_none_or(|until| until <= Instant::now()) {
            ear.owed = None;
            ear.answering = false;
        }
        ear.another_goes_on();
        let now = Instant::now();
        ear.talks(talk_until.is_some_and(|until| now < until));
        let opens = open_until.is_some_and(|until| now < until);
        // Somebody may just have called a sleeping lamp: what was being said is a line, with the sound from before.
        let like_its_name = ear.services.asleep.opened(opens && like_its_name);
        ear.whole.stays_here(ear.services.asleep.stays_here());
        if opens != open {
            open = opens;
            log(if open { "senses open" } else { "senses shut" });
            follows = None;
            if open {
                if std::mem::take(&mut slept) && !like_its_name {
                    ear.woke = Woke::Now;
                }
                ear.ready();
            } else {
                ear.shut();
                // Behind a mute or the slide no word waits here for a world that is gone. Put to sleep it is by words the world has to know of.
                if !slept {
                    ear.untaken.shut();
                }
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
            // The end of an ask that never sounded holds no sound: whose voice a line is said in is still to be asked.
            if let Ok(played) = message.parse::<SpeakerPlayed>()
                && played.check().is_ok()
                && played.to > played.from
            {
                ear.lamp_us = ear.lamp_us.max(played.end_us);
            }
        }
        // It is told before the block of `mic2/audio` it goes with.
        while let Some(message) = over_voice.recv(Duration::ZERO)? {
            if let Ok((header, samples)) = Audio::split(&message.payload)
                && open
                && heard_as_wanted(&header)
            {
                (ear.over_voice).heard(message.header.at_us, samples_of(samples));
            }
        }
        let message = message.filter(|_| open);
        if let Some(message) = message.and_then(|message| ear.services.asleep.after_it(message)) {
            heard_at = Some(Instant::now());
            ear.sound_of(&message, &mut follows);
        }
        if let Some((before, since)) = ear.services.asleep.look() {
            match before {
                Some(before) => ear.slept_through(&before),
                None => ear.services.asleep.its_name_never_came(),
            }
            for message in &since {
                heard_at = Some(Instant::now());
                ear.sound_of(message, &mut follows);
            }
        }
        while let Some(message) = levels.recv(Duration::ZERO)? {
            if let Ok(room) = message.parse::<RoomSound>()
                && room.check().is_ok()
                && open
                // With the lamp's own voice in it, it says nothing of a person's.
                && !room.own_voice
                && let Some(quiet_db) = room.floor_db
            {
                let over_db = (room.level_db - quiet_db).round().clamp(0.0, 120.0) as u8;
                ear.lines.level(message.header.at_us, over_db);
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
        while let Some(message) = names.recv(Duration::ZERO)? {
            if let Ok(heard) = message.parse::<NameHeard>()
                && heard.check().is_ok()
            {
                ear.services.asleep.heard(heard, message.header.at_us);
                ear.begins_better();
                ear.reads_a_name(heard, message.header.at_us);
                if heard.score >= NameHeard::ITS_NAME {
                    ear.named_us = Some(heard.first_us(message.header.at_us));
                    ear.named(heard, message.header.at_us);
                }
            }
        }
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
                ear.tell_line(&line);
            }
        }
        while let Some(message) = pauses.recv(Duration::ZERO)? {
            if let Ok(answer) = message.parse::<CallPause>()
                && answer.check().is_ok()
                && ear.lines.open() == Some(answer.line.as_str())
                && !ear.whose_words(&answer)
            {
                if answer.others_follow {
                    ear.follow_us = Some(answer.until_us);
                } else if answer.finished == Finished::Yes
                    && ear.ends_where_they_were_done(answer.until_us)
                {
                    continue;
                }
                // Also true once they have spoken on: it is what stands in the words.
                if answer.others_follow || (ear.broke_off && answer.finished == Finished::No) {
                    ear.others_follow();
                }
                // Nobody waits for one that only goes on, so nothing said of its pauses keeps it open.
                if ear.another {
                    continue;
                }
                ear.turn.judged(answer.until_us, answer.finished);
                if answer.finished != Finished::Asked {
                    let middle = answer.finished == Finished::No;
                    ear.middle_us = middle.then_some(answer.until_us);
                    ear.holds_by_its_words();
                }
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
                .with("by_a_word", ear.counts.words)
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

mod called_beside;
#[cfg(test)]
mod tests;
