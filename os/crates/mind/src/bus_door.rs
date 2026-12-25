//! The mind on the bus: what it reads (`world/state`, `memory/recall`), where its decisions go
//! (`mind/decision`), and its own asks, `mind/hear` and `mind/words`.
//!
//! Both are private: the first carries the person's words, the second the lamp's. `mind/hear`
//! takes a line and is answered at once; the voice then asks `mind/words` for the answer's words,
//! again after each reply, and has them as the model writes them, as the chat door
//! ([`crate::http`]) gives them. No topic carries a word of either.
use crate::{DECISION_TOPIC, Decision, Decisions, HEAR_SERVICE, HEAR_TYPE, Line};
use crate::{Mind, Senses, WORLD_TOPIC};
use pai_bus::service::{Client, Request, Server, Writer};
use pai_bus::{Bus, Publisher};
use pai_local_time::LocalTime;
use pai_msgs::memory_record::Withheld;
use pai_msgs::{
    AnswerEnd, MindHearReply, MindHearRequest, MindWordsReply, MindWordsRequest, WordMark,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// The name the mind publishes and asks under.
pub const SOURCE: &str = "mind";
/// The voice, the one caller of `mind/hear` on a lamp.
pub const VOICE: Writer = Writer::new("pai-voice.service", "root");
/// Memory, the one server whose recall is taken.
pub const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");
/// Who may ask `mind/hear`: the voice; off Linux (the simulator on a developer's machine) also
/// the developer's own processes, as no kernel names a caller there.
#[cfg(target_os = "linux")]
pub const CALLERS: &[Writer] = &[VOICE];
#[cfg(not(target_os = "linux"))]
pub const CALLERS: &[Writer] = &[VOICE, Writer::same_user()];
/// Memory's word that what it knows of the line's speaker is kept, recalled
/// when the line opened (`docs/memory.md`, "Recall ahead of the turn").
pub const AHEAD_TOPIC: &str = "memory/ahead";
/// The count `pai-skills` last said (`skills/changed`, contract 0.115), with its run.
type SkillsMark = Option<(String, u64)>;
/// Each skill's brief as `pai-skills` answered it, kept until the skills change. With no count
/// heard nothing would say so, and none is kept.
#[derive(Default)]
struct Briefs {
    at: SkillsMark,
    kept: std::collections::HashMap<String, Option<String>>,
}

impl Briefs {
    /// `skill`'s brief as kept, with the skills now at `mark`.
    fn kept(&mut self, mark: &SkillsMark, skill: &str) -> Option<Option<String>> {
        if mark.is_none() || self.at != *mark {
            self.kept.clear();
            self.at.clone_from(mark);
        }
        self.kept.get(skill).cloned()
    }

    /// `skill`'s `brief`, asked when the skills were at `mark`.
    fn keep(&mut self, mark: &SkillsMark, skill: &str, brief: &Option<String>) {
        if mark.is_some() && self.at == *mark {
            self.kept.insert(skill.to_owned(), brief.clone());
        }
    }
}

/// `pai-skills`, the one server whose briefs are taken.
pub const SKILLS: Writer = Writer::new("pai-skills.service", "pai");
/// How long `pai-skills` has to give a brief: off the answer's path only by being kept.
pub const BRIEF_LIMIT: Duration = Duration::from_millis(300);
/// The most bytes of a brief (contract 0.7).
pub const BRIEF_MOST: usize = 300;

/// A brief as `skills/brief` answered it: one line of at most [`BRIEF_MOST`] bytes, else none.
pub fn brief_of(reply: &Value) -> Option<String> {
    reply["brief"]
        .as_str()
        .map(str::trim)
        .filter(|brief| {
            !brief.is_empty() && brief.len() <= BRIEF_MOST && !brief.contains(['\n', '\r'])
        })
        .map(str::to_owned)
}

/// How long memory has to answer a recall, inside [`crate::RECALL_WITHIN`].
pub const RECALL_LIMIT: Duration = Duration::from_millis(350);
/// The most recalled entries the model is told, and their bytes of text.
pub const RECALL_ENTRIES: u64 = 6;
pub const RECALL_BYTES: u64 = 1_500;

/// The world view and memory, read on the bus.
pub struct BusSenses {
    /// The topics read (the world view, the impulses), on the mind's clock.
    bus: Bus,
    /// Memory's ask and the skills' brief, on the host's clock, as their servers judge a request's
    /// time on their own.
    asks: Bus,
    recall: Mutex<Option<Client>>,
    /// `memory/page`'s client, for the learned list, apart from the recall's: they are asked at
    /// once.
    page: Mutex<Option<Client>>,
    /// `search/ask`'s client, made at the first search.
    search: Mutex<Option<Client>>,
    /// `tasks/targets`' client, made at the first question about the computer.
    computers: Mutex<Option<Client>>,
    /// What people let it look at (`consent/state`).
    consents: Arc<Consents>,
    calls: AtomicU64,
    /// `skills/brief`'s client, and each skill's brief as it answered, kept until
    /// `skills/changed` says another count.
    briefs: Mutex<(Option<Client>, Briefs)>,
    skills_mark: Arc<Mutex<SkillsMark>>,
    /// `voice/turn`, read as an answer's acts wait on a newer line, and the newest verdicts.
    verdicts: Mutex<(Option<pai_bus::Subscriber>, Verdicts)>,
    /// `thought/step`, read as a line is answered, and the newest step's awareness with when its
    /// step began.
    steps: Mutex<(Option<pai_bus::Subscriber>, Option<Aware>)>,
    /// The newest step the stream marked `withheld` (contract 0.124): when, and why.
    step_withheld: Mutex<Option<(u64, Withheld)>>,
    /// `call/verdict`'s last pause or stop, read by a thread of its own as they come: there is
    /// one for every line heard, far more than reach the mind.
    judged: Arc<crate::held::Calls>,
    said: Arc<Mutex<SaidLately>>,
    care: Arc<Mutex<Care>>,
}

/// `call/verdict`, from its one writer (this program's judge, `crate::call`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn subscribe_calls(bus: &Bus, name: &str) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::CallVerdict;
    bus.subscribe_from(
        CallVerdict::TOPIC,
        name,
        CallVerdict::TYPE,
        CallVerdict::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-mind.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
pub(crate) fn subscribe_calls(bus: &Bus, name: &str) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::CallVerdict;
    bus.subscribe_typed(CallVerdict::TOPIC, name, CallVerdict::TYPE)
}

/// `skills/changed`, from its one writer, checked by the kernel on a lamp.
#[cfg(target_os = "linux")]
fn subscribe_skills(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::SkillsChanged;
    let (topic, kind) = (SkillsChanged::TOPIC, SkillsChanged::TYPE);
    bus.subscribe_from(topic, "mind", kind, SkillsChanged::WRITERS)
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(target_os = "linux"))]
fn subscribe_skills(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::SkillsChanged;
    bus.subscribe_typed(SkillsChanged::TOPIC, "mind", SkillsChanged::TYPE)
}

/// The skills' newest count, kept by a thread of its own for as long as anyone holds it.
fn keep_skills_mark(bus: &Bus) -> Arc<Mutex<SkillsMark>> {
    let mark = Arc::new(Mutex::new(None));
    let held = Arc::downgrade(&mark);
    let reading = subscribe_skills(bus).and_then(|mut said| {
        std::thread::Builder::new()
            .name("mind-skills".into())
            .spawn(move || {
                while let Some(mark) = held.upgrade() {
                    match said.recv(pai_msgs::SkillsChanged::EVERY) {
                        Ok(Some(message)) => {
                            if let Ok(now) = message.parse::<pai_msgs::SkillsChanged>()
                                && let Ok(mut mark) = mark.lock()
                            {
                                *mark = Some((now.run, now.n));
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(pai_msgs::SkillsChanged::EVERY),
                    }
                }
            })
    });
    if let Err(error) = reading {
        eprintln!("pai-mind: skills/changed is not read, and each brief is asked anew: {error}");
    }
    mark
}

/// A person's stops on `act/request`, from their one sender (`pai-gate.service`), checked by the
/// kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_stops(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::{ActRequest, GateStop};
    bus.subscribe_from(
        ActRequest::TOPIC,
        "mind",
        ActRequest::TYPE,
        GateStop::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-gate.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_stops(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ActRequest;
    bus.subscribe_typed(ActRequest::TOPIC, "mind", ActRequest::TYPE)
}

/// `gate/senses`, from its one writer (`pai-gate.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_senses(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateSenses;
    bus.subscribe_from(
        GateSenses::TOPIC,
        "mind",
        GateSenses::TYPE,
        GateSenses::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-gate.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_senses(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateSenses;
    bus.subscribe_typed(GateSenses::TOPIC, "mind", GateSenses::TYPE)
}

/// Reads `verdicts` into `calls` for as long as anyone else holds it.
fn keep_calls(verdicts: pai_bus::Subscriber, calls: Arc<crate::held::Calls>) {
    keep(verdicts, "mind-calls", calls, |calls, message| {
        if let Ok(verdict) = message.parse::<pai_msgs::CallVerdict>()
            && verdict.check().is_ok()
        {
            calls.keep(&verdict);
        }
    });
}

/// Reads `stops` into `calls`, as [`keep_calls`].
fn keep_stops(stops: pai_bus::Subscriber, calls: Arc<crate::held::Calls>) {
    keep(stops, "mind-stops", calls, |calls, message| {
        if let Some(stop) = pai_msgs::GateStop::read(message) {
            calls.keep_stop(&stop);
        }
    });
}

/// Reads `senses` into `calls`, as [`keep_calls`].
fn keep_senses(senses: pai_bus::Subscriber, calls: Arc<crate::held::Calls>) {
    keep(senses, "mind-senses", calls, |calls, message| {
        if let Ok(senses) = message.parse::<pai_msgs::GateSenses>()
            && senses.check().is_ok()
        {
            calls.keep_senses(&senses);
        }
    });
}

/// The person's yeses as `pai-voice` last said them, and when that came.
type Consents = Mutex<Option<(Instant, pai_msgs::ConsentState)>>;

/// `consent/state`, from its one writer (`pai-voice.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_consents(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ConsentState;
    let (topic, kind) = (ConsentState::TOPIC, ConsentState::TYPE);
    bus.subscribe_from(topic, "mind", kind, ConsentState::WRITERS)
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-voice.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_consents(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ConsentState;
    bus.subscribe_typed(ConsentState::TOPIC, "mind", ConsentState::TYPE)
}

/// Reads `said` into `consents`, as [`keep_calls`].
fn keep_consents(said: pai_bus::Subscriber, consents: Arc<Consents>) {
    keep(said, "mind-consents", consents, |consents, message| {
        if let Ok(now) = message.parse::<pai_msgs::ConsentState>()
            && let Ok(mut consents) = consents.lock()
        {
            *consents = Some((Instant::now(), now));
        }
    });
}

/// Hands `take` each message of `topic` as it comes, on a thread of its own, for as long as anyone
/// holds `held`.
fn keep<T: Send + Sync + 'static>(
    mut topic: pai_bus::Subscriber,
    name: &str,
    held: Arc<T>,
    take: fn(&T, &pai_bus::Message),
) {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let held = Arc::downgrade(&held);
    let named = topic.topic().to_owned();
    let reading = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            while held.strong_count() > 0 {
                match topic.recv(READ_EVERY) {
                    Ok(Some(message)) => {
                        if let Some(held) = held.upgrade() {
                            take(&held, &message);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-mind: {}: {error}", topic.topic());
                        std::thread::sleep(READ_EVERY);
                    }
                }
            }
        });
    if let Err(error) = reading {
        eprintln!("pai-mind: {named} is not read: {error}");
    }
}

/// `voice/line`, `hearing/line` and memory's forgets, read as a line is answered and by a thread of
/// its own ([`keep_said`]), and the lamp's lines of the last [`crate::OWN_KEEPS`]: when each was
/// told, its words, and whether it was cut.
struct SaidLately {
    lines: Option<pai_bus::Subscriber>,
    /// Every line a person said, handed to the mind or not.
    heard: Option<pai_bus::Subscriber>,
    /// The newest [`crate::LINES_KEPT`] of those with words, and when each was told.
    heard_kept: VecDeque<(u64, pai_msgs::HearingLine)>,
    /// The newest [`crate::LINES_KEPT`] of those over with no words: what is known of the sound.
    wordless: VecDeque<(u64, pai_msgs::HearingLine)>,
    /// When each of the newest lines was first told, by its id, with words or without.
    heard_at: VecDeque<(String, u64)>,
    /// Memory's forgets of one thing (contract 0.108): what it was isn't said, so all that was said
    /// before it is let go, as when everything is forgotten.
    forgets_one: Option<pai_bus::Subscriber>,
    forgets: Option<pai_bus::Subscriber>,
    kept: VecDeque<Kept>,
    /// When the newest forget came, of one thing or of everything: 0 before any.
    forgot_us: u64,
}

/// A line of the lamp's, as `voice/line` told it.
struct Kept {
    at_us: u64,
    /// When the line it answers was heard, or `at_us`: the answer to "forget the party" is told
    /// after the forget, and it may name the party.
    of_us: u64,
    text: String,
    cut: bool,
}

impl SaidLately {
    /// Subscribed from the start: both are events, which keep no value to read later. With no
    /// forgets to be had, no line is taken either: one that held what was forgotten would stay.
    fn new(bus: &Bus) -> Self {
        use pai_msgs::{HearingLine, SaidLine};
        let forgets = subscribe_forgets(bus).ok();
        let forgets_one = subscribe_forgets_one(bus).ok();
        Self {
            lines: forgets.as_ref().and_then(|_| {
                bus.subscribe_typed(SaidLine::TOPIC, "mind", SaidLine::TYPE)
                    .ok()
            }),
            heard: forgets.as_ref().zip(forgets_one.as_ref()).and_then(|_| {
                bus.subscribe_typed(HearingLine::TOPIC, "mind", HearingLine::TYPE)
                    .ok()
            }),
            heard_kept: VecDeque::new(),
            wordless: VecDeque::new(),
            heard_at: VecDeque::new(),
            forgets_one,
            forgets,
            kept: VecDeque::new(),
            forgot_us: 0,
        }
    }

    /// Takes in what waits on the topics.
    fn read(&mut self) {
        let Self {
            lines,
            heard,
            heard_kept,
            wordless,
            heard_at,
            forgets_one,
            forgets,
            kept,
            forgot_us,
        } = self;
        // The lines heard first, so an answer finds the one it is for.
        if let Some(heard) = heard {
            while let Ok(Some(message)) = heard.recv(Duration::ZERO) {
                if let Ok(line) = message.parse::<pai_msgs::HearingLine>()
                    && line.check().is_ok()
                {
                    let at_us = message.header.at_us;
                    if !heard_at.iter().any(|(id, _)| *id == line.line) {
                        heard_at.push_back((line.line.clone(), at_us));
                    }
                    if line.words.is_some() {
                        heard_kept.push_back((at_us, line));
                    } else if line.r#final {
                        wordless.push_back((at_us, line));
                    }
                }
            }
        }
        if let Some(lines) = lines {
            while let Ok(Some(message)) = lines.recv(Duration::ZERO) {
                if let Ok(line) = message.parse::<pai_msgs::SaidLine>()
                    && !line.text.trim().is_empty()
                {
                    let at_us = message.header.at_us;
                    let answers = line.answers.as_ref();
                    let of = answers.and_then(|id| heard_at.iter().find(|(line, _)| line == id));
                    kept.push_back(Kept {
                        at_us,
                        of_us: of.map_or(at_us, |(_, heard_us)| *heard_us),
                        text: line.text.trim().to_owned(),
                        cut: line.cut,
                    });
                }
            }
        }
        // Read after the lines, so a line is never kept past a forget that came after it.
        if let Some(forgets) = forgets {
            while let Ok(Some(message)) = forgets.recv(Duration::ZERO) {
                *forgot_us = message.header.at_us.max(*forgot_us);
            }
        }
        if let Some(forgets) = forgets_one {
            while let Ok(Some(message)) = forgets.recv(Duration::ZERO) {
                *forgot_us = message.header.at_us.max(*forgot_us);
            }
        }
        // Each time, as a line said before a forget may be read after it.
        kept.retain(|line| line.of_us > *forgot_us);
        heard_kept.retain(|(at_us, _)| *at_us > *forgot_us);
        wordless.retain(|(at_us, _)| *at_us > *forgot_us);
        while heard_at.len() > crate::LINES_KEPT {
            heard_at.pop_front();
        }
        while heard_kept.len() > crate::LINES_KEPT {
            heard_kept.pop_front();
        }
        while wordless.len() > crate::LINES_KEPT {
            wordless.pop_front();
        }
        while kept.len() > crate::OWN_MOST {
            kept.pop_front();
        }
    }
}

/// Reads `said`'s topics as they come, for as long as anyone else holds it: every line heard in the
/// room is one, and a talk between people, with nothing for the lamp to answer, would fill the queue.
/// The bus then drops the newest, the very line a late answer is for.
fn keep_said(said: &Arc<Mutex<SaidLately>>) {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let said = Arc::downgrade(said);
    let reading = std::thread::Builder::new()
        .name("mind-said".into())
        .spawn(move || {
            while let Some(said) = said.upgrade() {
                if let Ok(mut said) = said.lock() {
                    said.read();
                }
                drop(said);
                std::thread::sleep(READ_EVERY);
            }
        });
    if let Err(error) = reading {
        eprintln!("pai-mind: lines are read only as one is answered: {error}");
    }
}

/// `voice/care`, and the newest it said. Read as a line is answered, and by a thread of its own
/// ([`keep_care`]): it is said each second, and a full queue loses the newest.
struct Care {
    told: Option<pai_bus::Subscriber>,
    newest: Option<pai_msgs::VoiceCare>,
}

impl Care {
    fn read(&mut self) {
        let Some(told) = &mut self.told else { return };
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            if let Ok(care) = message.parse::<pai_msgs::VoiceCare>()
                && care.check().is_ok()
            {
                self.newest = Some(care);
            }
        }
    }
}

/// Reads `care` for as long as anyone else holds it.
fn keep_care(care: &Arc<Mutex<Care>>) {
    let care = Arc::downgrade(care);
    let reading = std::thread::Builder::new()
        .name("mind-care".into())
        .spawn(move || {
            while let Some(care) = care.upgrade() {
                if let Ok(mut care) = care.lock() {
                    care.read();
                }
                drop(care);
                std::thread::sleep(pai_msgs::VoiceCare::EVERY);
            }
        });
    if let Err(error) = reading {
        eprintln!("pai-mind: the care line is read only as a line is answered: {error}");
    }
}

/// `voice/care`, from its one writer, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_care(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::VoiceCare;
    let (topic, kind) = (VoiceCare::TOPIC, VoiceCare::TYPE);
    bus.subscribe_from(topic, "mind", kind, VoiceCare::WRITERS)
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-voice.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_care(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::VoiceCare;
    bus.subscribe_typed(VoiceCare::TOPIC, "mind", VoiceCare::TYPE)
}

/// `memory/forgot`, from memory alone, checked by the kernel on a lamp.
#[cfg(target_os = "linux")]
fn subscribe_forgets(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_from(MemoryForgot::TOPIC, "mind", MemoryForgot::TYPE, &[MEMORY])
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(target_os = "linux"))]
fn subscribe_forgets(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_typed(MemoryForgot::TOPIC, "mind", MemoryForgot::TYPE)
}

/// `memory/forgot_one`, from memory alone, as [`subscribe_forgets`].
#[cfg(target_os = "linux")]
fn subscribe_forgets_one(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgotOne;
    let (topic, kind) = (MemoryForgotOne::TOPIC, MemoryForgotOne::TYPE);
    bus.subscribe_from(topic, "mind", kind, &[MEMORY])
}

#[cfg(not(target_os = "linux"))]
fn subscribe_forgets_one(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgotOne;
    bus.subscribe_typed(MemoryForgotOne::TOPIC, "mind", MemoryForgotOne::TYPE)
}

/// The newest of the stream's steps that said what it is aware of.
type Aware = pai_msgs::ThoughtStep;

/// Whether a step that began at `at_us` is still current at `now_us`, both on the mind's own
/// clock ([`crate::clock`]): younger than [`AWARE_FRESH`]. One stamped ahead of now counts as current.
pub fn fresh(at_us: u64, now_us: u64) -> bool {
    u128::from(now_us.saturating_sub(at_us)) < AWARE_FRESH.as_micros()
}

/// `thought/step`, from its one writer (`pai-thought.service`), checked by the kernel on a lamp.
#[cfg(target_os = "linux")]
fn subscribe_steps(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ThoughtStep;
    bus.subscribe_from(
        ThoughtStep::TOPIC,
        "mind",
        ThoughtStep::TYPE,
        ThoughtStep::WRITERS,
    )
}

/// Off Linux no kernel names a writer: typed only, as the mind's other topics there.
#[cfg(not(target_os = "linux"))]
fn subscribe_steps(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ThoughtStep;
    bus.subscribe_typed(ThoughtStep::TOPIC, "mind", ThoughtStep::TYPE)
}

/// How long the stream's newest awareness stays current: steps come every 5 to 15 s while the
/// lamp is awake, and none while it sleeps, so an older one is no longer the moment.
pub const AWARE_FRESH: Duration = Duration::from_secs(60);

/// The voice's verdicts kept, newest last.
const VERDICTS_KEPT: usize = 16;

/// The voice's verdicts read, by request, newest last.
type Verdicts = VecDeque<(u64, pai_msgs::TurnVerdict)>;

impl BusSenses {
    /// Topics on `bus`, and asks on the same bus.
    pub fn new(bus: Bus) -> Self {
        Self::reading(bus.clone(), bus)
    }

    /// These senses reading the stream's steps from `steps`: the tests' seam, as a test names a
    /// step's sender through `Bus::subscribe_from_naming` (no kernel names a test's process).
    #[cfg(test)]
    pub(crate) fn with_steps(self, steps: pai_bus::Subscriber) -> Self {
        Self {
            steps: Mutex::new((Some(steps), None)),
            ..self
        }
    }

    fn caring(told: Option<pai_bus::Subscriber>) -> Arc<Mutex<Care>> {
        let care = Arc::new(Mutex::new(Care { told, newest: None }));
        keep_care(&care);
        care
    }

    /// As [`Self::with_steps`], for `voice/care`.
    #[cfg(test)]
    pub(crate) fn with_care(self, told: pai_bus::Subscriber) -> Self {
        Self {
            care: Self::caring(Some(told)),
            ..self
        }
    }

    /// Topics on `bus` (on a scene, the scene's clock), and asks on `asks` (the host's clock):
    /// a request stamped on another boot's clock is dropped by its server unseen.
    pub fn reading(bus: Bus, asks: Bus) -> Self {
        // An event topic: subscribed from the start, so a verdict said before an answer's acts
        // wait is still read. None if the bus refuses it: the acts then wait by time alone.
        let verdicts = bus
            .subscribe_typed(
                pai_msgs::VoiceTurn::TOPIC,
                "mind",
                pai_msgs::VoiceTurn::TYPE,
            )
            .ok();
        // Subscribed from the start too: a step is an event, which keeps no value to read later.
        let steps = subscribe_steps(&bus).ok();
        let judged = Arc::new(crate::held::Calls::default());
        match subscribe_calls(&bus, "mind_pause") {
            Ok(verdicts) => keep_calls(verdicts, Arc::clone(&judged)),
            Err(error) => eprintln!("pai-mind: a pause is not heard: {error}"),
        }
        match subscribe_stops(&bus) {
            Ok(stops) => keep_stops(stops, Arc::clone(&judged)),
            Err(error) => eprintln!("pai-mind: a press to stop is not known: {error}"),
        }
        match subscribe_senses(&bus) {
            Ok(senses) => keep_senses(senses, Arc::clone(&judged)),
            Err(error) => eprintln!("pai-mind: a mute is not known: {error}"),
        }
        let consents = Arc::default();
        match subscribe_consents(&bus) {
            Ok(said) => keep_consents(said, Arc::clone(&consents)),
            Err(error) => eprintln!("pai-mind: whether it may look is not known: {error}"),
        }
        let said = Arc::new(Mutex::new(SaidLately::new(&bus)));
        keep_said(&said);
        let told = subscribe_care(&bus);
        if let Err(error) = &told {
            eprintln!("pai-mind: the voice's care line is not read: {error}");
        }
        let care = Self::caring(told.ok());
        Self {
            said,
            care,
            bus,
            recall: Mutex::new(None),
            page: Mutex::new(None),
            search: Mutex::new(None),
            computers: Mutex::new(None),
            consents,
            calls: AtomicU64::new(0),
            briefs: Mutex::new((None, Briefs::default())),
            skills_mark: keep_skills_mark(&asks),
            verdicts: Mutex::new((verdicts, VecDeque::new())),
            steps: Mutex::new((steps, None)),
            step_withheld: Mutex::default(),
            judged,
            asks,
        }
    }

    /// On the host's clock, as `recall`: `pai-skills` judges a request's time on its own.
    fn brief_client(&self) -> io::Result<Client> {
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(
            &self.asks,
            "skills/brief",
            "pai_msgs/SkillsBrief",
            SOURCE,
            &[SKILLS],
        );
        #[cfg(not(target_os = "linux"))]
        let client =
            Client::new_private(&self.asks, "skills/brief", "pai_msgs/SkillsBrief", SOURCE);
        client
    }

    /// `search/ask`'s client, on the host's clock as `recall`'s: replies taken only from
    /// `pai-search`'s unit.
    fn search_client(&self) -> io::Result<Client> {
        use crate::search::{SERVER, SERVICE, TYPE};
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(&self.asks, SERVICE, TYPE, SOURCE, &[SERVER]);
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = {
            let _ = SERVER;
            Client::new_private(&self.asks, SERVICE, TYPE, SOURCE)
        };
        client
    }

    /// [`crate::status::COMPUTERS`]' client: replies taken only from `pai-tasks`' unit.
    fn computers_client(&self) -> io::Result<Client> {
        use crate::status::{COMPUTERS, COMPUTERS_TYPE, TASKS};
        #[cfg(target_os = "linux")]
        let client =
            Client::new_private_from(&self.asks, COMPUTERS, COMPUTERS_TYPE, SOURCE, &[TASKS]);
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = {
            let _ = TASKS;
            Client::new_private(&self.asks, COMPUTERS, COMPUTERS_TYPE, SOURCE)
        };
        client
    }

    /// The value `topic` keeps, while it is in date.
    fn kept<T: serde::de::DeserializeOwned>(&self, topic: &str) -> Option<T> {
        let message = self.bus.latest(topic).ok()??;
        (!message.expired).then(|| message.parse().ok())?
    }

    fn consents(&self) -> Option<pai_msgs::ConsentState> {
        let held = self.consents.lock().ok()?;
        let (at, said) = held.as_ref()?;
        (at.elapsed() < pai_msgs::ConsentState::LASTS).then(|| said.clone())
    }

    fn client(&self) -> io::Result<Client> {
        self.memory("memory/recall", "pai_msgs/Recall")
    }

    fn memory(&self, service: &str, kind: &str) -> io::Result<Client> {
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(&self.asks, service, kind, SOURCE, &[MEMORY]);
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = Client::new_private(&self.asks, service, kind, SOURCE);
        client
    }
}

/// `work` done with the client kept in `slot`, taken out for it and put back after (one kept at
/// most), or with one `make` gives when none is kept or another call has it out: no call waits
/// behind another for the lock. None when no client can be made.
pub fn lent<C, R>(
    slot: &Mutex<Option<C>>,
    make: impl FnOnce() -> io::Result<C>,
    work: impl FnOnce(&mut C) -> R,
) -> Option<R> {
    let kept = slot.lock().ok().and_then(|mut held| held.take());
    let mut client = match kept {
        Some(client) => client,
        None => make().ok()?,
    };
    let done = work(&mut client);
    if let Ok(mut held) = slot.lock() {
        held.get_or_insert(client);
    }
    Some(done)
}

/// A recall's entries as lines for the model, oldest first: an exchange's two sides, with the day
/// they were said, the day before and the day after it ([`crate::time::said_day`]) when the
/// lamp's zone and clock are known (`now`), or a kept thing. Each says whose it is when memory does (`speaker`).
/// The lamp's own side is told as what it answered then: told as a plain "said", an old "I don't
/// know that yet" was said again with the answer in the line beside it (24 Dec).
pub fn recalled_lines(reply: &Value, now: Option<(&LocalTime, u64)>) -> Vec<String> {
    let Some(entries) = reply["entries"].as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match entry["kind"].as_str() {
            Some("kept") => entry["text"]
                .as_str()
                .map(|text| format!("kept{}: {text}", whose(entry))),
            Some("exchange") => {
                let side = |name: &str| entry[name].as_str().filter(|text| !text.is_empty());
                let sides = match (side("heard"), side("said")) {
                    (None, None) => return None,
                    (Some(heard), None) => format!("they said: {heard}"),
                    (None, Some(said)) => format!("you said: {said}"),
                    (Some(heard), Some(said)) => {
                        format!("they said: {heard} (you answered then: {said})")
                    }
                };
                Some(format!(
                    "earlier{}{}, {sides}",
                    whose(entry),
                    now.zip(entry["at_unix_ms"].as_u64())
                        .map(|((zone, now_ms), at)| format!(
                            ", on {}",
                            crate::time::said_day(zone, now_ms, at)
                        ))
                        .unwrap_or_default(),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The recall by a line's words. As the voice asks it: a question's common words ("what", "my")
/// find nothing on their own, and a word is found in its other forms ("chew" in "chewed"). What was
/// told comes before what was asked, so a question asked often doesn't find only itself.
pub fn recall_ask(words: &str) -> Value {
    json!({
        "op": "recall",
        "query": words,
        "limit": RECALL_ENTRIES,
        "max_bytes": RECALL_BYTES,
        "recall_v2": true,
        "stem": true,
        "told_first": true,
    })
}

/// The `learned` page's sentences, one a line.
pub fn learned_lines(reply: &Value) -> Vec<String> {
    reply["text"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.strip_prefix("- "))
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Whose a recalled entry is, against the person of this line: told only when memory knows.
fn whose(entry: &Value) -> &'static str {
    match entry["speaker"].as_str() {
        Some("this") => ", from the person here now",
        Some("other") => ", from somebody else",
        _ => "",
    }
}

/// Whether what memory recalled ahead of the line goes into the model's call. Off until memory
/// hands it over only for a line its person was seen saying, and asks the eyes again as it does:
/// until then the mind takes only the recall for the line's own words (`docs/mind.md`).
pub const AHEAD_IN_THE_CALL: bool = false;

/// The ask for what memory recalled ahead of this line: by the line's own id, never the newest
/// line's (`{"ahead": true}`), so a recall kept for another line is never this one's.
pub fn ahead_ask(line: &str) -> Value {
    json!({"op": "recall", "ahead": line})
}

/// What memory recalled ahead of the line (its `about_me` for the one
/// known at the lamp) as lines for the model: who they are, then each kept,
/// preference or profile line.
pub fn ahead_lines(reply: &Value, now: Option<(&LocalTime, u64)>) -> Vec<String> {
    let summary = reply["summary"]["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(|text| format!("about them: {text}"));
    let facts = reply["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "observation")
        .filter_map(|entry| entry["text"].as_str().map(|text| format!("known: {text}")));
    summary
        .into_iter()
        .chain(recalled_lines(reply, now))
        .chain(facts)
        .collect()
}

impl BusSenses {
    /// Whether memory says it holds a recall for the line now ending.
    pub(crate) fn ahead_ready(&self) -> bool {
        self.bus
            .latest(AHEAD_TOPIC)
            .ok()
            .flatten()
            .filter(|message| !message.expired)
            .and_then(|message| message.json().ok())
            .is_some_and(|ahead| ahead["state"] == "ready")
    }
}

impl Senses for BusSenses {
    fn open(&self) -> bool {
        use pai_msgs::GateSenses;
        let gate = self.bus.latest(GateSenses::TOPIC).ok().flatten();
        gate.filter(|said| !said.expired)
            .and_then(|said| said.parse::<GateSenses>().ok())
            .is_some_and(|gate| gate.open)
    }
    fn time(&self) -> Option<String> {
        crate::time::told_now()
    }
    fn private_room(&self) -> bool {
        pai_env::var("PAI_PRIVATE_ROOM").as_deref() == Ok("on")
    }
    fn voice_line(&self) -> Option<(pai_msgs::HearingTurn, bool)> {
        let message = self.bus.latest(pai_msgs::HearingTurn::TOPIC).ok()??;
        let turn = message.parse::<pai_msgs::HearingTurn>().ok()?;
        turn.check().is_ok().then_some((turn, message.expired))
    }
    fn judged(&self) -> Option<crate::held::Judged> {
        self.judged.last()
    }
    fn stopped_us(&self) -> u64 {
        self.judged.stopped_us()
    }
    fn shut_us(&self) -> u64 {
        self.judged.shut_us()
    }
    fn voice_verdict(&self, request: u64) -> Option<pai_msgs::TurnVerdict> {
        let mut held = self.verdicts.lock().ok()?;
        let (subscriber, kept) = &mut *held;
        if let Some(subscriber) = subscriber {
            while let Ok(Some(message)) = subscriber.recv(Duration::ZERO) {
                if let Ok(turn) = message.parse::<pai_msgs::VoiceTurn>() {
                    kept.push_back((turn.request, turn.verdict));
                    while kept.len() > VERDICTS_KEPT {
                        kept.pop_front();
                    }
                }
            }
        }
        kept.iter()
            .rev()
            .find(|(of, _)| *of == request)
            .map(|(_, verdict)| *verdict)
    }
    fn world(&self) -> Option<Value> {
        let message = self.bus.latest(WORLD_TOPIC).ok()??;
        if message.expired {
            return None;
        }
        message.json().ok()
    }

    fn care(&self) -> Option<pai_msgs::VoiceCare> {
        let mut care = self.care.lock().ok()?;
        care.read();
        care.newest.clone()
    }

    /// Asked anew at every line, so a forget is gone from the very next one.
    fn learned(&self) -> Vec<String> {
        use pai_msgs::memory_page::{Page, SERVICE, TYPE};
        let Ok(mut held) = self.page.lock() else {
            return Vec::new();
        };
        if held.is_none() {
            *held = self.memory(SERVICE, TYPE).ok();
        }
        let Some(client) = held.as_mut() else {
            return Vec::new();
        };
        let id = crate::new_id("learned");
        client
            .call(&id, &json!({"page": Page::Learned.name()}), RECALL_LIMIT)
            .map(|reply| learned_lines(&reply))
            .unwrap_or_default()
    }

    fn own_lines(&self) -> Vec<crate::Own> {
        let Ok(mut said) = self.said.lock() else {
            return Vec::new();
        };
        said.read();
        let kept = &mut said.kept;
        let now_us = crate::clock::now_us();
        let keeps = crate::OWN_KEEPS.as_micros() as u64;
        kept.retain(|line| now_us.saturating_sub(line.at_us) < keeps);
        kept.iter()
            .map(|line| crate::Own {
                ago: Duration::from_micros(now_us.saturating_sub(line.at_us)),
                theirs: false,
                face: None,
                text: line.text.clone(),
                cut: line.cut,
            })
            .collect()
    }

    fn heard_words(&self, line: &str) -> Option<String> {
        self.heard_line(line).and_then(|heard| heard.words)
    }

    fn heard_line(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let mut said = self.said.lock().ok()?;
        said.read();
        let mut heard = said.heard_kept.iter().rev();
        heard
            .find(|(_, heard)| heard.line == line)
            .map(|(_, heard)| heard.clone())
    }

    fn heard_sound(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let mut said = self.said.lock().ok()?;
        said.read();
        let mut wordless = said.wordless.iter().rev();
        wordless
            .find(|(_, heard)| heard.line == line)
            .map(|(_, heard)| heard.clone())
    }

    fn forgot_us(&self) -> u64 {
        self.said.lock().map_or(0, |said| said.forgot_us)
    }

    fn step_withheld(&self) -> Option<(u64, Withheld)> {
        self.step_withheld.lock().ok().and_then(|marked| *marked)
    }

    fn aware(&self) -> Option<String> {
        let mut held = self.steps.lock().ok()?;
        let (subscriber, newest) = &mut *held;
        if let Some(subscriber) = subscriber {
            while let Ok(Some(message)) = subscriber.recv(Duration::ZERO) {
                // Held to the contract's checks, as every step a reader takes.
                let step = message.parse::<pai_msgs::ThoughtStep>().ok();
                let Some(step) = step.filter(|step| step.check().is_ok()) else {
                    continue;
                };
                // Also a step with nothing to be aware of: the talk it asks comes after it.
                if let Some(why) = step.withheld
                    && let Ok(mut marked) = self.step_withheld.lock()
                {
                    *marked = Some((step.at_us, why));
                }
                if crate::awareness(&step, step.at_us).is_some() {
                    *newest = Some(step);
                }
            }
        }
        // Aged by the step's own time, not by when it was read: steps are read only as a line is
        // answered, so one from before a quiet spell is read late (Reviewer 4 on #12365). On this
        // process's clock, as the stream stamps it: the host's on a lamp, the scene's on the
        // virtual lamp, where the host's told every step as 25 s old (24 Dec).
        let now = crate::clock::now_us();
        // One from before a forget may have what was forgotten in mind.
        let forgot_us = self.said.lock().map_or(0, |mut said| {
            said.read();
            said.forgot_us
        });
        newest
            .as_ref()
            .filter(|step| step.at_us > forgot_us && fresh(step.at_us, now))
            .and_then(|step| crate::awareness(step, now))
    }

    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        // The skills' kept set, in date.
        let now = crate::clock::now_us();
        self.bus
            .latest(pai_msgs::Impulses::TOPIC)
            .ok()
            .flatten()
            .into_iter()
            .filter(|message| !message.expired)
            .filter_map(|message| message.parse::<pai_msgs::Impulses>().ok())
            // Held to the contract's checks: an unchecked fact's free text never reaches the model.
            .filter(|set| set.check().is_ok())
            .flat_map(|set| set.impulses)
            .filter(|impulse| impulse.until_us > now)
            .collect()
    }

    fn doing(&self) -> Option<(String, f32)> {
        let message = self.bus.latest(pai_msgs::WorldDoing::TOPIC).ok()??;
        if message.expired {
            return None;
        }
        let doing = message.parse::<pai_msgs::WorldDoing>().ok()?;
        (doing.check().is_ok() && doing.kind != pai_msgs::WorldDoing::NONE)
            .then_some((doing.kind, doing.sure))
    }

    fn web_search(&self, query: &str) -> Result<Value, &'static str> {
        use crate::search;
        // The client is taken out for the call and put back after, so a second search (another
        // line's, or the same answer's after a late one) never waits behind it: it makes its own
        // (core-loop-m2's and Reviewer 4's P3 on #12185).
        let id = crate::new_id("search");
        lent(
            &self.search,
            || self.search_client(),
            |client| match client.call(&id, &search::ask_of(query), search::WITHIN) {
                Ok(reply) => Ok(search::told(&reply)),
                Err(error) if error.kind() == io::ErrorKind::TimedOut => Err(search::why::LATE),
                Err(_) => Err(search::why::UNAVAILABLE),
            },
        )
        .unwrap_or(Err(search::why::UNAVAILABLE))
    }

    fn status(&self, of: &str) -> Value {
        use crate::status::{self, why};
        match of {
            status::REPORTS => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                status::reports(
                    self.kept(pai_msgs::ReportsState::TOPIC).as_ref(),
                    now.map_or(0, |since| since.as_secs()),
                )
            }
            status::SETTINGS => status::settings(
                self.kept(pai_msgs::SpeakerVolume::TOPIC).as_ref(),
                self.kept(pai_msgs::SetupLanguage::TOPIC).as_ref(),
                self.open(),
                self.consents().as_ref(),
            ),
            status::COMPUTER => lent(
                &self.computers,
                || self.computers_client(),
                |client| match client.call(&crate::new_id("status"), &json!({}), status::WITHIN) {
                    Ok(answer) => status::computer(&answer),
                    Err(error) => status::none(match error.kind() {
                        io::ErrorKind::NotConnected => why::AWAY,
                        io::ErrorKind::TimedOut => why::LATE,
                        _ => why::FAILED,
                    }),
                },
            )
            .unwrap_or_else(|| status::none(why::AWAY)),
            _ => status::none(why::UNKNOWN),
        }
    }

    fn brief(&self, skill: &str) -> Option<String> {
        let Ok(mut held) = self.briefs.lock() else {
            return None;
        };
        let (client, briefs) = &mut *held;
        let mark = self.skills_mark.lock().ok().and_then(|mark| mark.clone());
        if let Some(brief) = briefs.kept(&mark, skill) {
            return brief;
        }
        if client.is_none() {
            *client = self.brief_client().ok();
        }
        let asked = client.as_mut()?.call(
            &crate::new_id("brief"),
            &json!({"skill": skill}),
            BRIEF_LIMIT,
        );
        match asked {
            Ok(reply) => {
                let brief = brief_of(&reply);
                briefs.keep(&mark, skill, &brief);
                brief
            }
            // Not served, or late: none this time, and asked again next moment.
            Err(_) => None,
        }
    }

    fn recall(&self, line: &str, words: &str) -> Vec<String> {
        let Ok(mut held) = self.recall.lock() else {
            return Vec::new();
        };
        if held.is_none() {
            *held = self.client().ok();
        }
        let Some(client) = held.as_mut() else {
            return Vec::new();
        };
        let _ = self.calls.fetch_add(1, Ordering::SeqCst);
        // Each recalled line says the day it was said, in the lamp's zone.
        let zone_now = crate::time::zone_now();
        let now = zone_now.as_ref().map(|(zone, now_ms)| (zone, *now_ms));
        // What memory recalled when this line opened, taken at once: no search
        // on the answer's path, asked by the line's own id. Left out of the call
        // for now ([`AHEAD_IN_THE_CALL`]).
        let mut lines = Vec::new();
        if AHEAD_IN_THE_CALL
            && self.ahead_ready()
            && let Ok(reply) = client.call(&crate::new_id("ahead"), &ahead_ask(line), RECALL_LIMIT)
        {
            lines = ahead_lines(&reply, now);
        }
        let id = crate::new_id("recall");
        let ask = recall_ask(words);
        // Refused, away or late: answered without it.
        lines.extend(
            client
                .call(&id, &ask, RECALL_LIMIT)
                .map(|reply| recalled_lines(&reply, now))
                .unwrap_or_default(),
        );
        lines
    }
}

/// A decision as the contract's `pai_msgs::MindDecision`.
pub fn contract(decision: &Decision) -> Result<pai_msgs::MindDecision, String> {
    use pai_msgs::{Actor, MindAct, MindCause, MindDecision};
    let cause = match decision.cause.as_str() {
        "line" => MindCause::Line,
        "moment" => MindCause::Moment,
        "repair" => MindCause::Repair,
        other => return Err(format!("cause {other}")),
    };
    let acts = decision
        .acts
        .iter()
        .map(|act| {
            let actor = match act.actor.as_str() {
                "voice" => Actor::Voice,
                "body" => Actor::Body,
                "light" => Actor::Light,
                "actions" => Actor::Actions,
                "skills" => Actor::Skills,
                "tasks" => Actor::Tasks,
                other => return Err(format!("actor {other}")),
            };
            Ok(MindAct {
                actor,
                verb: act.verb.clone(),
                setting: act.setting.clone(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(MindDecision {
        id: decision.id.clone(),
        cause,
        cause_id: decision.cause_id.clone(),
        also: decision.also.clone(),
        acts,
        said: decision.said,
        says: decision.says.clone(),
        quiet: decision.quiet.clone(),
    })
}

/// `mind/decision` on the bus.
pub struct BusDecisions {
    publisher: Mutex<Publisher>,
}

impl BusDecisions {
    pub fn new(bus: &Bus) -> io::Result<Self> {
        let declaration = pai_msgs::MindDecision::declaration();
        let mut publisher = bus.publisher_declared(DECISION_TOPIC, &declaration, SOURCE)?;
        if crate::clock::other() {
            // Its stamps are that clock's, so a reader on it judges them by it.
            publisher.stamp_monotonic_clock();
        }
        Ok(Self {
            publisher: Mutex::new(publisher),
        })
    }

    /// Keeps the mind listed as `mind/decision`'s publisher between decisions, until `stop` is
    /// set: a decision comes only with a line or a moment, and a publisher silent past the bus's
    /// lease is taken for gone (`pai-bus info` shows none, and its readers are told the source
    /// left). `every` stays under a third of the lease. Blocking: run it on a thread of its own.
    pub fn keep_alive(&self, every: Duration, stop: &AtomicBool) {
        while !stop.load(Ordering::SeqCst) {
            if let Ok(mut publisher) = self.publisher.lock() {
                // A failed refresh is tried again at the next tick.
                let _ = publisher.alive();
            }
            std::thread::sleep(every);
        }
    }
}

impl Decisions for BusDecisions {
    fn publish(&self, decision: &Decision) {
        // Held to the contract's own type and checks before it goes out.
        let checked = contract(decision).and_then(|said| {
            said.check().map_err(|error| error.to_string())?;
            Ok(said)
        });
        match checked {
            Ok(said) => {
                if let Ok(mut publisher) = self.publisher.lock() {
                    let _ = publisher.publish_json(crate::clock::now_us(), &said);
                }
            }
            Err(why) => eprintln!("pai-mind: decision {} not published: {why}", decision.id),
        }
        eprintln!(
            "pai-mind: decision {} for {}: said {}, quiet {}",
            decision.id,
            decision.cause_id,
            decision.said,
            decision.quiet.as_deref().unwrap_or("-")
        );
    }
}

/// The wait for an ask with no answer open, and with one: its words go out within this of being
/// written.
const REST: Duration = Duration::from_millis(20);
const REST_ANSWERING: Duration = Duration::from_millis(5);
/// The most bytes of words in one reply, well inside a bus message once written as JSON. One
/// piece always goes, whatever its size.
const REPLY_WORDS: usize = 8_000;
/// How long an ended answer is kept for an ask made again (a reply lost on the way).
const KEPT: Duration = Duration::from_secs(10);

/// What an answer's task tells the door.
enum News {
    Piece(String),
    /// And, on the model's usage limit, when that ends if it said.
    Ended(AnswerEnd, Option<Option<i64>>),
}

/// `mind/words` held until there are words, or until `until`.
struct Held {
    request: Request,
    from: usize,
    until: Instant,
}

/// The answer to one line, kept until the voice has it. Dropping it stops the answer: its task
/// waits on `_stop`'s other end.
struct Open {
    /// Which answer, for its task's news: a line id may come again.
    serial: u64,
    line: String,
    pieces: Vec<String>,
    /// Where its marked phrases begin, each put here before the words it stands before.
    marks: crate::WordMarks,
    ended: Option<(AnswerEnd, Instant)>,
    /// It failed on the model's usage limit, which ends then, if that is known.
    limit: Option<Option<i64>>,
    held: Option<Held>,
    /// When the caller last had a reply about this line: its taking, then each `mind/words`.
    replied: Instant,
    _stop: oneshot::Sender<()>,
}

fn chars(pieces: &[String]) -> u32 {
    let all: usize = pieces.iter().map(|piece| piece.chars().count()).sum();
    u32::try_from(all).unwrap_or(u32::MAX)
}

impl Open {
    /// What an ask from `from` is told now; none while there is nothing to tell.
    fn told(&self, from: usize) -> Option<MindWordsReply> {
        let mut bytes = 0;
        let words: Vec<String> = self.pieces[from..]
            .iter()
            .enumerate()
            .take_while(|(nth, piece)| {
                bytes += piece.len();
                *nth == 0 || bytes <= REPLY_WORDS
            })
            .map(|(_, piece)| piece.clone())
            .collect();
        let last = from + words.len() == self.pieces.len();
        let ended = self.ended.filter(|_| last).map(|(end, _)| end);
        if words.is_empty() && ended.is_none() {
            return None;
        }
        // Those that begin in these words, so an ask made again gives the same ones; with the end,
        // those after the last word too.
        let begin = chars(&self.pieces[..from]);
        let end = begin.saturating_add(chars(&words));
        let here = |mark: &&WordMark| {
            mark.at >= begin && (mark.at < end || ended.is_some() && mark.at == end)
        };
        let marks = self
            .marks
            .lock()
            .map(|marks| marks.iter().filter(here).cloned().collect())
            .unwrap_or_default();
        let limit = self.limit.filter(|_| ended.is_some());
        Some(MindWordsReply {
            words,
            marks,
            ended,
            why: limit.map(|_| MindWordsReply::USAGE_LIMIT.to_owned()),
            back_at: limit.flatten(),
        })
    }

    /// The caller has gone: it asks for the words no more, or never did.
    fn left(&self, now: Instant) -> bool {
        let gone = Duration::from_millis(MindWordsRequest::GONE_MS.into());
        self.ended.is_none() && self.held.is_none() && now.duration_since(self.replied) >= gone
    }

    fn over(&self, now: Instant) -> bool {
        self.ended
            .is_some_and(|(_, at)| now.duration_since(at) >= KEPT)
    }
}

/// How an answer ended, as the voice is told it: a line with no words is a whole answer with none.
fn end_of(ended: &str) -> AnswerEnd {
    match ended {
        crate::ended::WHOLE | crate::quiet::NO_WORDS => AnswerEnd::Whole,
        crate::quiet::CUT | crate::quiet::SUPERSEDED => AnswerEnd::Cut,
        _ => AnswerEnd::Failed,
    }
}

/// One reply; a caller gone before it is its own loss: the door, and the chat door beside it, go
/// on. Nothing is kept for a call made again: each has an id of its own, and these are words.
fn reply(server: &mut Server, name: &str, request: Request, outcome: Result<Value, String>) {
    if let Err(error) = server.reply(request, outcome) {
        eprintln!("pai-mind: {name}: a reply not delivered: {}", error.kind());
    }
    server.forget_kept();
}

fn said(reply: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(reply).map_err(|_| "not_json".to_owned())
}

/// The next ask there is, within `wait`.
fn next(server: &mut Server, name: &str, wait: Duration) -> Option<Request> {
    server.recv(wait).unwrap_or_else(|error| {
        eprintln!("pai-mind: {name}: a request not read: {}", error.kind());
        std::thread::sleep(Duration::from_millis(100));
        None
    })
}

/// Serves `mind/hear` and `mind/words` until `stop` is set: each line is answered by the same
/// handler as the chat door, on `runtime`. Fails only when a service can't be bound. Blocking: run
/// it on a thread of its own.
pub fn serve_hear(
    bus: &Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let hear = Server::bind_private(bus, HEAR_SERVICE, HEAR_TYPE, SOURCE, CALLERS)?;
    let words = Server::bind_private(
        bus,
        MindWordsRequest::SERVICE,
        MindWordsRequest::STEM,
        SOURCE,
        CALLERS,
    )?;
    serve_on(hear, words, mind, runtime, stop);
    Ok(())
}

/// [`serve_hear`] on services already bound: the tests' seam, since the kernel names a test's
/// caller by the runner's own service.
pub fn serve_on(
    mut hear: Server,
    mut words: Server,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) {
    let (news_tx, news_rx) = std::sync::mpsc::channel::<(u64, News)>();
    let mut answers: Vec<Open> = Vec::new();
    let mut serial = 0;
    while !stop.load(Ordering::SeqCst) {
        while let Ok((of, news)) = news_rx.try_recv() {
            // An answer stopped meanwhile is told to nobody.
            if let Some(open) = answers.iter_mut().find(|open| open.serial == of) {
                match news {
                    News::Piece(piece) => open.pieces.push(piece),
                    News::Ended(end, limit) => {
                        open.ended = Some((end, Instant::now()));
                        open.limit = limit;
                    }
                }
            }
        }
        let now = Instant::now();
        for open in &mut answers {
            let Some(held) = &open.held else { continue };
            let told = open.told(held.from).or_else(|| {
                (now >= held.until).then(|| MindWordsReply {
                    words: Vec::new(),
                    marks: Vec::new(),
                    ended: None,
                    why: None,
                    back_at: None,
                })
            });
            if let Some(told) = told
                && let Some(held) = open.held.take()
            {
                let name = MindWordsRequest::SERVICE;
                reply(&mut words, name, held.request, said(&told));
                open.replied = now;
            }
        }
        answers.retain(|open| !open.left(now) && !open.over(now));

        let rest = if answers.iter().any(|open| open.ended.is_none()) {
            REST_ANSWERING
        } else {
            REST
        };
        let wait = if answers.is_empty() {
            Duration::ZERO
        } else {
            rest
        };
        let asked = next(&mut words, MindWordsRequest::SERVICE, wait);
        // Every line handed over before that ask is taken before it, so a stop close behind its
        // line finds it. With an answer open the wait was for its words.
        let mut wait = if answers.is_empty() && asked.is_none() {
            rest
        } else {
            Duration::ZERO
        };
        while let Some(request) = next(&mut hear, HEAR_SERVICE, wait) {
            wait = Duration::ZERO;
            let Some(line) = take_line(&mut hear, request) else {
                continue;
            };
            // The same line handed over again has more words, or other ones: its last answer stops.
            answers.retain(|open| open.line != line.line);
            serial += 1;
            let (stop_tx, stop_rx) = oneshot::channel();
            let marks = crate::WordMarks::default();
            answers.push(Open {
                serial,
                line: line.line.clone(),
                pieces: Vec::new(),
                marks: marks.clone(),
                ended: None,
                limit: None,
                held: None,
                replied: Instant::now(),
                _stop: stop_tx,
            });
            let news = news_tx.clone();
            runtime.spawn(answer(mind.clone(), line, marks, serial, news, stop_rx));
        }
        if let Some(request) = asked {
            take_words(&mut words, request, &mut answers);
        }
    }
}

/// One `mind/hear`: the line, its caller told at once that it is taken, or refused.
fn take_line(server: &mut Server, request: Request) -> Option<Line> {
    let asked = serde_json::from_value::<MindHearRequest>(request.body.clone()).ok();
    let Some(asked) = asked.filter(|asked| asked.check().is_ok()) else {
        reply(server, HEAR_SERVICE, request, Err("bad_request".into()));
        return None;
    };
    let taken = MindHearReply {
        accepted: true,
        why: None,
    };
    reply(server, HEAR_SERVICE, request, said(&taken));
    Some(Line::from(asked))
}

/// One line's answer, its pieces told as they come. Stopped (its [`Open`] dropped), it closes the
/// handler's way out, which ends the model's stream and asks no act after that.
async fn answer(
    mind: Arc<Mind>,
    line: Line,
    marks: crate::WordMarks,
    serial: u64,
    news: std::sync::mpsc::Sender<(u64, News)>,
    mut stop: oneshot::Receiver<()>,
) {
    let (tx, mut rx) = mpsc::channel::<String>(16);
    let handler = tokio::spawn(async move { mind.hear_marked(line, tx, Some(marks)).await });
    loop {
        let piece = tokio::select! {
            piece = rx.recv() => piece,
            _ = &mut stop => return,
        };
        let Some(piece) = piece else { break };
        let _ = news.send((serial, News::Piece(piece)));
    }
    let (end, limit) = match handler.await {
        Ok(heard) => (
            end_of(heard.ended),
            (heard.ended == crate::quiet::USAGE_LIMIT).then_some(heard.back_at),
        ),
        Err(_) => (AnswerEnd::Failed, None),
    };
    let _ = news.send((serial, News::Ended(end, limit)));
}

/// One `mind/words`: held for the words, a stop, or refused. Held even when there are words: the
/// next look, at once, tells them.
fn take_words(server: &mut Server, request: Request, answers: &mut Vec<Open>) {
    let name = MindWordsRequest::SERVICE;
    let asked = match serde_json::from_value::<MindWordsRequest>(request.body.clone()) {
        Ok(asked) if asked.check().is_ok() => asked,
        _ => return reply(server, name, request, Err("bad_request".into())),
    };
    let Some(at) = answers.iter().position(|open| open.line == asked.line) else {
        return reply(server, name, request, Err(MindWordsRequest::UNKNOWN.into()));
    };
    if asked.stop {
        let stopped = answers.swap_remove(at);
        let told = MindWordsReply {
            words: Vec::new(),
            marks: Vec::new(),
            ended: Some(stopped.ended.map_or(AnswerEnd::Cut, |(end, _)| end)),
            why: None,
            back_at: None,
        };
        return reply(server, name, request, said(&told));
    }
    let open = &mut answers[at];
    let from = asked.from as usize;
    if from > open.pieces.len() {
        return reply(server, name, request, Err("bad_request".into()));
    }
    // An ask still held is one its caller gave up on: dropped, unanswered.
    open.held = Some(Held {
        request,
        from,
        until: Instant::now() + Duration::from_millis(MindWordsRequest::HOLD_MS.into()),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract 0.115: a brief is kept while the skills stay at the count it was asked at, and
    /// never while no count is heard.
    #[test]
    fn a_brief_is_kept_until_the_skills_change() {
        let at = |n| Some(("a".to_owned(), n));
        let warm = Some("a warm hello".to_owned());
        let mut briefs = Briefs::default();
        assert_eq!(briefs.kept(&None, "hello"), None);
        briefs.keep(&None, "hello", &warm);
        assert_eq!(
            briefs.kept(&None, "hello"),
            None,
            "nothing would say it changed"
        );
        assert_eq!(briefs.kept(&at(1), "hello"), None);
        briefs.keep(&at(1), "hello", &warm);
        briefs.keep(&at(1), "dance", &None);
        assert_eq!(briefs.kept(&at(1), "hello"), Some(warm.clone()));
        assert_eq!(briefs.kept(&at(1), "dance"), Some(None), "it has none");
        assert_eq!(briefs.kept(&at(2), "hello"), None);
        assert_eq!(briefs.kept(&at(2), "dance"), None);
        // pai-skills started again: its count began again.
        briefs.keep(&at(2), "hello", &warm);
        assert_eq!(briefs.kept(&Some(("b".to_owned(), 2)), "hello"), None);
    }
}
