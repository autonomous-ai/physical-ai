//! The mind on the bus: what it reads (`world/state`, `memory/recall`), and where its decisions go
//! (`mind/decision`). No topic carries a word of the person's, or of the answer.
use crate::remembered::{Asked, Found, Remembered};
use crate::{DECISION_TOPIC, Decision, Decisions};
use crate::{Senses, WORLD_TOPIC};
use pai_bus::service::{Client, Writer};
use pai_bus::{Bus, Publisher};
use pai_local_time::LocalTime;
use pai_msgs::memory_record::Withheld;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The name the mind publishes and asks under.
pub const SOURCE: &str = "mind";
/// The voice, the one caller of `mind/hear` on a lamp.
pub const VOICE: Writer = Writer::new("pai-voice.service", "root");
/// Memory, the one server whose recall is taken.
pub const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");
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
/// How long it has when the model itself thinks back, which it says as a person would: only a memory
/// that is stuck is let go by it.
pub const THINK_WITHIN: Duration = Duration::from_secs(2);
/// The most entries asked for, and their bytes of text: 200 lines are about 27 KB, and with their
/// names and times they fit one message of the bus (contract 0.239).
pub const RECALL_ENTRIES: u64 = 200;
pub const RECALL_BYTES: u64 = 32 * 1024;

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
    /// `memory/page`'s client, for all that memory tells before the talk.
    told: Mutex<Option<Client>>,
    /// The same as memory says each change of it since.
    pages: Arc<Mutex<crate::pages::Pages>>,
    /// `search/ask`'s client, made at the first search.
    search: Mutex<Option<Client>>,
    /// `tasks/targets`' client, made at the first question about the computer.
    computers: Mutex<Option<Client>>,
    /// `services/linked`'s client, made at the first question about the accounts.
    accounts: Mutex<Option<Client>>,
    /// `services/read`'s client, made at the first read.
    account_reads: Mutex<Option<Client>>,
    /// `services/prepare`'s client, made at the first change.
    account_changes: Mutex<Option<Client>>,
    /// `camera/glimpse`'s client, made at the first picture asked for.
    eyes: Mutex<Option<Client>>,
    /// What people let it look at (`consent/state`).
    consents: Arc<Consents>,
    /// What can be asked of the accounts linked now; nothing until `pai-services` says it.
    of_accounts: Arc<Mutex<pai_msgs::ServicesOffered>>,
    calls: AtomicU64,
    /// `skills/brief`'s client, and each skill's brief as it answered, kept until
    /// `skills/changed` says another count.
    briefs: Mutex<(Option<Client>, Briefs)>,
    /// The skills the agent does by their page, and the mark they were listed at.
    paged: Mutex<(SkillsMark, Vec<crate::tasks::Paged>)>,
    skills_mark: Arc<Mutex<SkillsMark>>,
    /// `act/library`, the newest.
    library: crate::library::Library,
    verdicts: Arc<Mutex<Verdicts>>,
    steps: Arc<Mutex<Steps>>,
    /// `call/verdict`'s last pause or stop, read by a thread of its own as they come: there is
    /// one for every line heard, far more than reach the mind.
    judged: Arc<crate::held::Calls>,
    said: Arc<Mutex<SaidLately>>,
    care: Arc<Mutex<Care>>,
    sounds: Arc<Mutex<crate::sounding::Sounding>>,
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
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_skills(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::SkillsChanged;
    let (topic, kind) = (SkillsChanged::TOPIC, SkillsChanged::TYPE);
    bus.subscribe_from(topic, "mind", kind, SkillsChanged::WRITERS)
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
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

/// The lines the voice offers to an app (`apps/trigger`) and those one took (`apps/took`), each from
/// its one writer, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_apps(bus: &Bus) -> io::Result<(pai_bus::Subscriber, pai_bus::Subscriber)> {
    use pai_msgs::{AppTook, AppTrigger};
    Ok((
        bus.subscribe_from(AppTrigger::TOPIC, "mind", AppTrigger::TYPE, &[VOICE])?,
        bus.subscribe_from(AppTook::TOPIC, "mind", AppTook::TYPE, AppTook::WRITERS)?,
    ))
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_apps(bus: &Bus) -> io::Result<(pai_bus::Subscriber, pai_bus::Subscriber)> {
    use pai_msgs::{AppTook, AppTrigger};
    Ok((
        bus.subscribe_typed(AppTrigger::TOPIC, "mind", AppTrigger::TYPE)?,
        bus.subscribe_typed(AppTook::TOPIC, "mind", AppTook::TYPE)?,
    ))
}

/// Reads `offers` and `took` into `calls`, as [`keep_calls`].
fn keep_apps(
    offers: pai_bus::Subscriber,
    took: pai_bus::Subscriber,
    calls: &Arc<crate::held::Calls>,
) {
    keep(
        offers,
        "mind-offers",
        Arc::clone(calls),
        |calls, message| {
            if let Ok(trigger) = message.parse::<pai_msgs::AppTrigger>()
                && trigger.check().is_ok()
            {
                calls.keep_offer(trigger, message.header.at_us);
            }
        },
    );
    keep(took, "mind-took", Arc::clone(calls), |calls, message| {
        if let Ok(took) = message.parse::<pai_msgs::AppTook>()
            && took.check().is_ok()
        {
            calls.keep_taken(took, message.header.at_us);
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

/// `services/offered`, from its one writer, checked by the kernel on a lamp: its words go to the model as a function's.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_accounts(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ServicesOffered;
    let (topic, kind) = (ServicesOffered::TOPIC, ServicesOffered::TYPE);
    bus.subscribe_from(topic, "mind", kind, ServicesOffered::WRITERS)
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-services.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_accounts(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ServicesOffered;
    bus.subscribe_typed(ServicesOffered::TOPIC, "mind", ServicesOffered::TYPE)
}

/// Reads `said` into `accounts`, as [`keep_calls`].
fn keep_accounts(said: pai_bus::Subscriber, accounts: Arc<Mutex<pai_msgs::ServicesOffered>>) {
    keep(said, "mind-accounts", accounts, |accounts, message| {
        if let Ok(now) = message.parse::<pai_msgs::ServicesOffered>()
            && now.check().is_ok()
            && let Ok(mut accounts) = accounts.lock()
        {
            *accounts = now;
        }
    });
}

/// How often a thread that keeps a topic read looks at it, or whether anyone still needs it.
const READ_EVERY: Duration = Duration::from_millis(500);

/// Hands `take` each message of `topic` as it comes, on a thread of its own, for as long as anyone
/// holds `held`.
fn keep<T: Send + Sync + 'static>(
    mut topic: pai_bus::Subscriber,
    name: &str,
    held: Arc<T>,
    take: fn(&T, &pai_bus::Message),
) {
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
/// its own ([`keep_reading`]), and the lamp's lines of the last [`crate::OWN_KEEPS`]: when each was
/// told, its words, and whether it was cut.
struct SaidLately {
    lines: Option<pai_bus::Subscriber>,
    /// How each talk ended (`robot/outcome`), and of the newest [`crate::LINES_KEPT`] cut short, the
    /// ask and how much of it was heard: told before the talk's line or after it.
    ends: Option<pai_bus::Subscriber>,
    cut: VecDeque<(String, u32)>,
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
    /// When it began to hear of forgets: it holds nothing from before.
    began_us: u64,
}

/// A line of the lamp's, as `voice/line` told it.
struct Kept {
    at_us: u64,
    /// When the line it answers was heard, or `at_us`: the answer to "forget the party" is told
    /// after the forget, and it may name the party.
    of_us: u64,
    /// All that was written for it.
    text: String,
    cut: bool,
    /// Of one cut short, how many of its characters were heard, once the voice has told.
    heard: Option<u32>,
    /// The line it answers and the ask it was said for.
    of: Vec<String>,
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
            ends: crate::outcomes::subscribe(bus)
                .map_err(|error| eprintln!("pai-mind: how much was heard is not known: {error}"))
                .ok(),
            cut: VecDeque::new(),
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
            began_us: crate::clock::now_us(),
        }
    }

    /// Takes in what waits on the topics.
    fn take_in(&mut self) {
        let Self {
            lines,
            ends,
            cut,
            heard,
            heard_kept,
            wordless,
            heard_at,
            forgets_one,
            forgets,
            kept,
            forgot_us,
            began_us: _,
        } = self;
        while let Some(Ok(Some(message))) = ends.as_mut().map(|on| on.recv(Duration::ZERO)) {
            let end = message.parse::<pai_msgs::RobotOutcome>().ok();
            if let Some(end) = end.filter(|end| end.check().is_ok())
                && let Some(heard) = end.heard_when_cut()
            {
                cut.push_back((end.ask, heard));
            }
        }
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
                    if line.r#final && line.words.is_some() {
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
                        heard: None,
                        of: line.answers.iter().chain(&line.ask).cloned().collect(),
                    });
                }
            }
        }
        while cut.len() > crate::LINES_KEPT {
            cut.pop_front();
        }
        for line in kept.iter_mut() {
            if let Some((_, heard)) = cut.iter().find(|(ask, _)| line.of.contains(ask)) {
                line.heard = Some(*heard);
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

/// What reads its topics when asked, and as they come ([`keep_reading`]).
trait Reads: Send + 'static {
    /// Takes in what waits on the topics.
    fn read(&mut self);
}

impl Reads for SaidLately {
    fn read(&mut self) {
        self.take_in();
    }
}

/// Reads `kept`'s topics as they come, for as long as anyone else holds it, by a thread of its own.
/// Read only as a line is answered, their messages fill the queue while nobody speaks to the lamp
/// or while people talk to each other, and the bus then drops the newest: the very line a late
/// answer is for, or what the lamp thought last (248 of 413 steps in ten quiet minutes on the test
/// lamp, 26 Dec).
fn keep_reading<T: Reads>(kept: &Arc<Mutex<T>>, name: &str) {
    let kept = Arc::downgrade(kept);
    let reading = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            while let Some(kept) = kept.upgrade() {
                if let Ok(mut kept) = kept.lock() {
                    kept.read();
                }
                drop(kept);
                std::thread::sleep(READ_EVERY);
            }
        });
    if let Err(error) = reading {
        eprintln!("pai-mind: {name}: read only as a line is answered: {error}");
    }
}

/// `voice/care`, and the newest it said. Read as a line is answered, and as it comes
/// ([`keep_reading`]): it is said each second.
struct Care {
    told: Option<pai_bus::Subscriber>,
    newest: Option<pai_msgs::VoiceCare>,
    /// The line as it was said last, and when it was told that it had been.
    said: Option<(String, Instant)>,
}

impl Reads for Care {
    fn read(&mut self) {
        let Some(told) = &mut self.told else { return };
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            if let Ok(care) = message.parse::<pai_msgs::VoiceCare>()
                && care.check().is_ok()
            {
                let owed = (self.newest.as_ref()).is_some_and(|last| last.follows || !last.said);
                if owed && care.said && !care.follows {
                    self.said = Some((care.line.clone(), Instant::now()));
                }
                self.newest = Some(care);
            }
        }
        // Nobody else says the line then, so the mind does.
        if told.source_gone() {
            self.newest = None;
        }
    }
}

/// `thought/step`, and what the newest steps said.
struct Steps {
    told: Option<pai_bus::Subscriber>,
    /// The newest that said what it is aware of.
    newest: Option<pai_msgs::ThoughtStep>,
    /// The newest the stream marked `withheld` (contract 0.124): when, and why.
    withheld: Option<(u64, Withheld)>,
}

impl Reads for Steps {
    fn read(&mut self) {
        let Some(told) = &mut self.told else { return };
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            // Held to the contract's checks, as every step a reader takes.
            let step = message.parse::<pai_msgs::ThoughtStep>().ok();
            let Some(step) = step.filter(|step| step.check().is_ok()) else {
                continue;
            };
            // Also a step with nothing to be aware of: the talk it asks comes after it.
            if let Some(why) = step.withheld {
                self.withheld = Some((step.at_us, why));
            }
            if crate::awareness(&step, step.at_us).is_some() {
                self.newest = Some(step);
            }
        }
    }
}

/// `voice/turn`, and its newest verdicts by request, newest last.
struct Verdicts {
    told: Option<pai_bus::Subscriber>,
    kept: VecDeque<(u64, pai_msgs::TurnVerdict)>,
}

impl Reads for Verdicts {
    fn read(&mut self) {
        let Some(told) = &mut self.told else { return };
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            if let Ok(turn) = message.parse::<pai_msgs::VoiceTurn>() {
                self.kept.push_back((turn.request, turn.verdict));
                while self.kept.len() > VERDICTS_KEPT {
                    self.kept.pop_front();
                }
            }
        }
    }
}

/// Where the sentence that sounds now ends, by `voice/playout` and `voice/sentence`. Each is taken as
/// it comes: a piece of sound is told as it plays and is good for a fifth of a second.
fn keep_sounding(bus: &Bus) -> Arc<Mutex<crate::sounding::Sounding>> {
    use pai_msgs::{VoicePlayout, VoiceSentence};
    let sounds: Arc<Mutex<crate::sounding::Sounding>> = Arc::default();
    let on = |topic: &str, kind: &str| {
        let read = bus.subscribe_typed(topic, "mind", kind);
        read.map_err(|error| eprintln!("pai-mind: {topic}: a talk makes no room: {error}"))
            .ok()
    };
    if let Some(plays) = on(VoicePlayout::TOPIC, VoicePlayout::TYPE) {
        keep(
            plays,
            "mind-playout",
            Arc::clone(&sounds),
            |sounds, told| {
                let piece = told.parse::<VoicePlayout>().ok();
                if let Some(piece) = piece.filter(|piece| piece.check().is_ok())
                    && let Ok(mut sounds) = sounds.lock()
                {
                    sounds.plays(&piece, told.gap);
                }
            },
        );
    }
    if let Some(sentences) = on(VoiceSentence::TOPIC, VoiceSentence::TYPE) {
        keep(
            sentences,
            "mind-sentences",
            Arc::clone(&sounds),
            |sounds, told| {
                let one = told.parse::<VoiceSentence>().ok();
                if let Some(one) = one.filter(|one| one.check().is_ok())
                    && let Ok(mut sounds) = sounds.lock()
                {
                    sounds.sentence(one);
                }
            },
        );
    }
    sounds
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
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_forgets(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_from(MemoryForgot::TOPIC, "mind", MemoryForgot::TYPE, &[MEMORY])
}

/// Off Linux no kernel names a writer: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_forgets(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgot;
    bus.subscribe_typed(MemoryForgot::TOPIC, "mind", MemoryForgot::TYPE)
}

/// `memory/forgot_one`, from memory alone, as [`subscribe_forgets`].
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_forgets_one(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgotOne;
    let (topic, kind) = (MemoryForgotOne::TOPIC, MemoryForgotOne::TYPE);
    bus.subscribe_from(topic, "mind", kind, &[MEMORY])
}

#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_forgets_one(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::MemoryForgotOne;
    bus.subscribe_typed(MemoryForgotOne::TOPIC, "mind", MemoryForgotOne::TYPE)
}

/// Whether a step that began at `at_us` is still current at `now_us`, both on the mind's own
/// clock ([`crate::clock`]): younger than [`AWARE_FRESH`]. One stamped ahead of now counts as current.
pub fn fresh(at_us: u64, now_us: u64) -> bool {
    u128::from(now_us.saturating_sub(at_us)) < AWARE_FRESH.as_micros()
}

/// `thought/step`, from its one writer (`pai-thought.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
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
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_steps(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ThoughtStep;
    bus.subscribe_typed(ThoughtStep::TOPIC, "mind", ThoughtStep::TYPE)
}

/// How long the stream's newest awareness stays current: steps come every 5 to 15 s while the
/// lamp is awake, and none while it sleeps, so an older one is no longer the moment.
pub const AWARE_FRESH: Duration = Duration::from_secs(60);

/// The voice's verdicts kept, newest last.
const VERDICTS_KEPT: usize = 16;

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
            steps: Self::stepping(Some(steps)),
            ..self
        }
    }

    fn stepping(told: Option<pai_bus::Subscriber>) -> Arc<Mutex<Steps>> {
        let steps = Arc::new(Mutex::new(Steps {
            told,
            newest: None,
            withheld: None,
        }));
        keep_reading(&steps, "mind-steps");
        steps
    }

    fn caring(told: Option<pai_bus::Subscriber>) -> Arc<Mutex<Care>> {
        let care = Arc::new(Mutex::new(Care {
            told,
            newest: None,
            said: None,
        }));
        keep_reading(&care, "mind-care");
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
        match subscribe_apps(&bus) {
            Ok((offers, took)) => keep_apps(offers, took, &judged),
            Err(error) => eprintln!("pai-mind: the lines apps take are not known: {error}"),
        }
        let of_accounts = Arc::default();
        match subscribe_accounts(&bus) {
            Ok(said) => keep_accounts(said, Arc::clone(&of_accounts)),
            Err(error) => eprintln!("pai-mind: the linked accounts are not read: {error}"),
        }
        let consents = Arc::default();
        match subscribe_consents(&bus) {
            Ok(said) => keep_consents(said, Arc::clone(&consents)),
            Err(error) => eprintln!("pai-mind: whether it may look is not known: {error}"),
        }
        let said = Arc::new(Mutex::new(SaidLately::new(&bus)));
        keep_reading(&said, "mind-said");
        let verdicts = Arc::new(Mutex::new(Verdicts {
            told: verdicts,
            kept: VecDeque::new(),
        }));
        keep_reading(&verdicts, "mind-verdicts");
        let sounds = keep_sounding(&bus);
        let pages = Arc::new(Mutex::new(crate::pages::Pages::new(&bus)));
        crate::pages::keep(&pages);
        let told = subscribe_care(&bus);
        if let Err(error) = &told {
            eprintln!("pai-mind: the voice's care line is not read: {error}");
        }
        let care = Self::caring(told.ok());
        // A topic, so on the topics' clock: on the asks' it would be dropped on a scene without a word.
        let library = crate::library::Library::read(&bus, SOURCE);
        Self {
            said,
            care,
            sounds,
            bus,
            recall: Mutex::new(None),
            page: Mutex::new(None),
            told: Mutex::new(None),
            pages,
            search: Mutex::new(None),
            computers: Mutex::new(None),
            accounts: Mutex::new(None),
            account_reads: Mutex::new(None),
            account_changes: Mutex::new(None),
            eyes: Mutex::new(None),
            consents,
            of_accounts,
            calls: AtomicU64::new(0),
            briefs: Mutex::new((None, Briefs::default())),
            paged: Mutex::default(),
            skills_mark: keep_skills_mark(&asks),
            library,
            verdicts,
            steps: Self::stepping(steps),
            judged,
            asks,
        }
    }

    /// On the host's clock, as `recall`: `pai-skills` judges a request's time on its own.
    fn brief_client(&self) -> io::Result<Client> {
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(
            &self.asks,
            "skills/brief",
            "pai_msgs/SkillsBrief",
            SOURCE,
            &[SKILLS],
        );
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client =
            Client::new_private(&self.asks, "skills/brief", "pai_msgs/SkillsBrief", SOURCE);
        client
    }

    /// `search/ask`'s client, on the host's clock as `recall`'s: replies taken only from
    /// `pai-search`'s unit.
    fn search_client(&self) -> io::Result<Client> {
        use crate::search::{SERVER, SERVICE, TYPE};
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(&self.asks, SERVICE, TYPE, SOURCE, &[SERVER]);
        // Off Linux no reply's sender is named, and a test answers for itself: a named server's reply
        // would never be taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = {
            let _ = SERVER;
            Client::new_private(&self.asks, SERVICE, TYPE, SOURCE)
        };
        client
    }

    /// `camera/glimpse`'s client: replies taken only from `pai-eyes`' unit.
    fn eyes_client(&self) -> io::Result<Client> {
        use pai_msgs::camera_glimpse::{SERVER, SERVICE, TYPE};
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(&self.asks, SERVICE, TYPE, SOURCE, SERVER);
        // Off Linux no reply's sender is named, and a test answers for itself: a named server's reply
        // would never be taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = {
            let _ = SERVER;
            Client::new_private(&self.asks, SERVICE, TYPE, SOURCE)
        };
        client
    }

    /// [`crate::status::COMPUTERS`]' client: replies taken only from `pai-tasks`' unit.
    fn computers_client(&self) -> io::Result<Client> {
        use crate::status::{COMPUTERS, COMPUTERS_TYPE, TASKS};
        #[cfg(all(target_os = "linux", not(test)))]
        let client =
            Client::new_private_from(&self.asks, COMPUTERS, COMPUTERS_TYPE, SOURCE, &[TASKS]);
        // Off Linux no reply's sender is named, and a test answers for itself: a named server's reply
        // would never be taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = {
            let _ = TASKS;
            Client::new_private(&self.asks, COMPUTERS, COMPUTERS_TYPE, SOURCE)
        };
        client
    }

    /// `services/linked`'s client: replies taken only from `pai-services`' unit.
    fn accounts_client(&self) -> io::Result<Client> {
        use pai_msgs::{ServicesLinkedReply, ServicesLinkedRequest as Ask};
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(
            &self.asks,
            Ask::SERVICE,
            Ask::STEM,
            SOURCE,
            ServicesLinkedReply::WRITERS,
        );
        // Off Linux no reply's sender is named, and a test answers for itself: a named server's reply
        // would never be taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = {
            let _ = ServicesLinkedReply::WRITERS;
            Client::new_private(&self.asks, Ask::SERVICE, Ask::STEM, SOURCE)
        };
        client
    }

    /// One ask of `pai-services` on `service`: replies taken only from its unit.
    fn asked_of_the_accounts(
        &self,
        kept: &Mutex<Option<Client>>,
        (service, stem): (&str, &str),
        ask: &Value,
    ) -> Result<Value, &'static str> {
        use crate::{accounts::WITHIN, search::why};
        let writers = pai_msgs::ServicesReadReply::WRITERS;
        #[cfg(all(target_os = "linux", not(test)))]
        let made = || Client::new_private_from(&self.asks, service, stem, SOURCE, writers);
        // Off Linux no reply's sender is named, and a test answers for itself: a named server's reply
        // would never be taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let made = || {
            let _ = writers;
            Client::new_private(&self.asks, service, stem, SOURCE)
        };
        lent(kept, made, |client| {
            match client.call(&crate::new_id("account"), ask, WITHIN) {
                Ok(reply) => Ok(reply),
                Err(error) if error.kind() == io::ErrorKind::TimedOut => Err(why::LATE),
                Err(_) => Err(why::UNAVAILABLE),
            }
        })
        .unwrap_or(Err(why::UNAVAILABLE))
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
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(&self.asks, service, kind, SOURCE, &[MEMORY]);
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = Client::new_private(&self.asks, service, kind, SOURCE);
        client
    }
}

/// Why a program asked for a part of `status` gave no answer.
fn unread(error: &io::Error) -> &'static str {
    use crate::status::why;
    match error.kind() {
        io::ErrorKind::NotConnected => why::AWAY,
        io::ErrorKind::TimedOut => why::LATE,
        _ => why::FAILED,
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

/// A recall's entries for the model, oldest first: each day once, with the day before it and the
/// day after it ([`crate::time::said_day`]) when the lamp's zone and clock are known (`now`), and
/// under it what was said and kept that day. Told with each entry, the days were a third of all
/// the model was given (Bench M2, 25 Dec). Each says whose it is when memory does (`speaker`).
/// The lamp's own side is told as what it answered then: told as a plain "said", an old "I don't
/// know that yet" was said again with the answer in the line beside it (24 Dec).
pub fn recalled_lines(reply: &Value, now: Option<(&LocalTime, u64)>) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut under = None;
    for entry in reply["entries"].as_array().into_iter().flatten() {
        let Some(line) = recalled_line(entry) else {
            continue;
        };
        let day = now
            .zip(entry["at_unix_ms"].as_u64())
            .map(|((zone, now_ms), at)| crate::time::said_day(zone, now_ms, at));
        match (&day, lines.last_mut()) {
            (Some(_), Some(last)) if day == under => last.push_str(&format!("\n  - {line}")),
            (Some(day), _) => lines.push(format!("on {day}:\n  - {line}")),
            (None, _) if entry["kind"] == "kept" => lines.push(line),
            (None, _) => lines.push(format!("earlier, {line}")),
        }
        under = day;
    }
    lines
}

fn recalled_line(entry: &Value) -> Option<String> {
    if entry["kind"] == "kept" {
        let whose = match whose(entry) {
            "they" => String::new(),
            whose => format!(", from {whose}"),
        };
        let text = entry["text"].as_str()?;
        return Some(format!("kept{}{whose}: {text}", number(entry)));
    }
    if entry["kind"] != "exchange" {
        return None;
    }
    let side = |name: &str| entry[name].as_str().filter(|text| !text.is_empty());
    match (side("heard"), side("said")) {
        (None, None) => None,
        (Some(heard), None) => Some(format!("{} said: {heard}", whose(entry))),
        (None, Some(said)) => Some(format!("you said: {said}")),
        (Some(heard), Some(said)) => Some(format!(
            "{} said: {heard} (you answered then: {said})",
            whose(entry)
        )),
    }
}

/// A kept entry's number, which a correction names it by.
fn number(entry: &Value) -> String {
    let id = entry["id"].as_u64();
    id.map_or_else(String::new, |id| format!(" (number {id})"))
}

/// Memory's answer to a recall: its lines, and the kept ones among them by number.
pub fn found(reply: &Value, now: Option<(&LocalTime, u64)>) -> Found {
    let entries = reply["entries"].as_array().into_iter().flatten();
    Found {
        lines: recalled_lines(reply, now),
        kept: entries
            .filter(|entry| entry["kind"] == "kept")
            .filter_map(|entry| Some((entry["id"].as_u64()?, entry["text"].as_str()?.to_owned())))
            .collect(),
    }
}

/// The recall by a line's words, by meaning, words and names together, of the room's and of whoever
/// speaks when the lamp knows them (contract 0.239). As the voice asks it: a question's common words ("what", "my")
/// find nothing on their own, and a word is found in its other forms ("chew" in "chewed"). What was
/// told comes before what was asked, so a question asked often doesn't find only itself.
pub fn recall_ask(asked: &Asked) -> Value {
    let mut ask = json!({
        "op": "recall",
        "with_room": true,
        "fused": true,
        "limit": RECALL_ENTRIES,
        "max_bytes": RECALL_BYTES,
        "recall_v2": true,
        "stem": true,
        "told_first": true,
    });
    if !asked.words.is_empty() {
        ask["query"] = asked.words.clone().into();
    }
    if let Some(person) = &asked.person {
        ask["person"] = person.clone().into();
    }
    if let Some((from, to)) = &asked.days {
        ask["day_from"] = from.clone().into();
        ask["day_to"] = to.clone().into();
    }
    ask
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

/// Whose a recalled entry is, against the person of this line: another known person by their name
/// when memory has it, and "they" when it doesn't know.
fn whose(entry: &Value) -> &str {
    match entry["speaker"].as_str() {
        Some("this") => "the person here now",
        Some("other") => entry["name"].as_str().unwrap_or("somebody else"),
        _ => "they",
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

impl BusSenses {
    /// What has the voice's turn, and what waits for it (`act/now`).
    fn at_voice(&self) -> Vec<pai_msgs::ActHeld> {
        use pai_msgs::ActNow;
        let said = self.bus.latest(ActNow::TOPIC).ok().flatten();
        let now = said.filter(|message| !message.expired);
        let now = now.and_then(|message| message.parse::<ActNow>().ok());
        let voice = now.filter(|now| now.check().is_ok()).map(|now| now.voice);
        let asks = voice.map(|voice| voice.now.into_iter().chain(voice.waiting));
        asks.into_iter().flatten().collect()
    }
}

impl Senses for BusSenses {
    fn acts(&self) -> Arc<pai_msgs::ActLibrary> {
        self.library.now()
    }

    fn open(&self) -> bool {
        use pai_msgs::GateSenses;
        let gate = self.bus.latest(GateSenses::TOPIC).ok().flatten();
        gate.filter(|said| !said.expired)
            .and_then(|said| said.parse::<GateSenses>().ok())
            .is_some_and(|gate| gate.open)
    }
    fn voice_away(&self) -> bool {
        use pai_msgs::{Link, VoiceLink};
        let link = self.bus.latest(VoiceLink::TOPIC).ok().flatten();
        link.filter(|said| !said.expired)
            .and_then(|said| said.parse::<VoiceLink>().ok())
            .is_some_and(|link| link.state == Link::Unavailable)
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
    fn answering_now(&self) -> Option<String> {
        use pai_msgs::VoiceNow;
        let message = self.bus.latest(VoiceNow::TOPIC).ok()??;
        let now = message.parse::<VoiceNow>().ok()?;
        let age = self.bus.now().monotonic_us.saturating_sub(now.at_us);
        let good = Duration::from_micros(age) <= VoiceNow::GOOD_FOR;
        now.answers.filter(|_| good)
    }
    fn voice_asks(&self) -> Vec<String> {
        self.at_voice().into_iter().map(|ask| ask.id).collect()
    }
    fn asked_beside(&self, line: &str) -> bool {
        // The line the voice answers, or owes an answer, is shown there too, and is the mind's to answer.
        let answers = self.answering_now();
        let mine = |by: &String| by == line || answers.as_ref() == Some(by);
        let mut asks = self.at_voice().into_iter();
        asks.any(|ask| ask.asked_by.is_some_and(|by| !mine(&by)))
    }
    fn sentence_ends(&self) -> Option<(u32, Duration)> {
        let sounds = self.sounds.lock().ok()?;
        sounds.ends(self.bus.now().monotonic_us)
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
    fn taken(&self, line: &str) -> bool {
        self.judged.taken(line)
    }
    fn voice_verdict(&self, request: u64) -> Option<pai_msgs::TurnVerdict> {
        let mut verdicts = self.verdicts.lock().ok()?;
        verdicts.read();
        verdicts
            .kept
            .iter()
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

    fn care_said(&self) -> Option<(String, Instant)> {
        self.care.lock().ok()?.said.clone()
    }

    fn place(&self) -> (Option<String>, String) {
        let set: Option<pai_msgs::SetupLanguage> = self.kept(pai_msgs::SetupLanguage::TOPIC);
        let language = (set.and_then(|set| set.language)).unwrap_or_else(|| "en".to_owned());
        let zone = LocalTime::zone("system").ok().and_then(|zone| zone.name());
        let placement = (pai_env::var_os(pai_care::REGION_FILE_ENVIRONMENT))
            .and_then(|file| std::fs::read_to_string(file).ok());
        let region = pai_care::region_from(
            pai_env::var(pai_care::REGION_ENVIRONMENT).ok().as_deref(),
            placement.as_deref(),
            zone.as_deref(),
            &language,
        );
        (region, language)
    }

    fn set_now(&self) -> Vec<(&'static str, bool)> {
        let looks =
            (self.consents()).map(|yes| yes.seen_activity.allowed || yes.face_expressions.allowed);
        let reports = (self.kept::<pai_msgs::ReportsState>(pai_msgs::ReportsState::TOPIC))
            .map(|state| state.share);
        [
            (pai_msgs::WATCHING_DESK, looks),
            (pai_msgs::REPORTS, reports),
        ]
        .into_iter()
        .filter_map(|(name, on)| Some((name, on?)))
        .collect()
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
        let told = kept.iter().enumerate().map(|(n, line)| {
            let after = kept.iter().skip(n + 1).map(|later| later.text.as_str());
            let (heard, unheard) = match line.heard {
                Some(heard) => crate::held::parts(&line.text, heard, after),
                None => (line.text.as_str(), ""),
            };
            crate::Own {
                ago: Duration::from_micros(now_us.saturating_sub(line.at_us)),
                theirs: false,
                by: crate::Sayer::default(),
                text: heard.to_owned(),
                cut: line.cut,
                as_is: false,
                of: line.of.clone(),
                misnamed: false,
                unheard: unheard.to_owned(),
            }
        });
        // None of it heard, and said after all: that later line tells it.
        told.filter(|own| !own.text.is_empty() || !own.unheard.is_empty())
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

    fn knows_us(&self) -> u64 {
        self.said.lock().map_or(0, |mut said| {
            said.read();
            said.forgot_us.max(said.began_us)
        })
    }

    fn step_withheld(&self) -> Option<(u64, Withheld)> {
        self.steps.lock().ok().and_then(|steps| steps.withheld)
    }

    fn aware(&self) -> Option<String> {
        let newest = {
            let mut steps = self.steps.lock().ok()?;
            steps.read();
            steps.newest.clone()
        };
        // Aged by the step's own time, not by when it was read (Reviewer 4 on #12365). On this
        // process's clock, as the stream stamps it: the host's on a lamp, the scene's on the
        // virtual lamp, where the host's told every step as 25 s old (24 Dec).
        let now = crate::clock::now_us();
        // One told from what didn't know of the last forget may have what was forgotten in mind.
        let forgot_us = self.said.lock().map_or(0, |mut said| {
            said.read();
            said.forgot_us
        });
        newest
            .as_ref()
            .filter(|step| step.forgot_us.unwrap_or(0) >= forgot_us && fresh(step.at_us, now))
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

    fn see(&self, since_us: u64) -> Result<crate::see::Seen, &'static str> {
        use crate::see::{FRAME, LONGEST, Seen, WITHIN, refused, why};
        use pai_msgs::camera_glimpse::{Glimpse, MOST_BYTES, NONE};
        let (id, asked) = (
            crate::new_id("see"),
            serde_json::json!({"longest": LONGEST}),
        );
        let given = lent(
            &self.eyes,
            || self.eyes_client(),
            |client| client.call_attached(&id, &asked, None, MOST_BYTES, WITHIN),
        );
        let seen = match given {
            Some(Ok((said, Some(jpeg)))) => serde_json::from_value::<Glimpse>(said)
                .ok()
                .filter(Glimpse::check)
                .map(|glimpse| Seen { glimpse, jpeg })
                .ok_or(why::AWAY),
            Some(Err(error)) if error.to_string().contains(NONE) => {
                Err(refused(self.world().as_ref(), self.consents().as_ref()))
            }
            _ => Err(why::AWAY),
        }?;
        // One from the way there. A camera that gives no newer one is told as none by the eyes, once
        // it is older than they give (`camera_glimpse::FRESH`).
        if seen.glimpse.at_us < since_us {
            std::thread::sleep(FRAME);
            return self.see(since_us);
        }
        Ok(seen)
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
                self.kept(pai_msgs::SetupVoice::TOPIC).as_ref(),
                self.open(),
                self.consents().as_ref(),
            ),
            status::COMPUTER => lent(
                &self.computers,
                || self.computers_client(),
                |client| match client.call(&crate::new_id("status"), &json!({}), status::WITHIN) {
                    Ok(answer) => status::computer(&answer),
                    Err(error) => status::none(unread(&error)),
                },
            )
            .unwrap_or_else(|| status::none(why::AWAY)),
            _ => status::none(why::UNKNOWN),
        }
    }

    fn accounts(&self, line: &str) -> Value {
        use crate::status::{self, why};
        use pai_msgs::ServicesLinkedReply;
        let ask = json!({"line": line});
        lent(
            &self.accounts,
            || self.accounts_client(),
            |client| match client.call(&crate::new_id("status"), &ask, status::WITHIN) {
                Ok(answer) => status::accounts(answer),
                Err(error) if error.to_string() == ServicesLinkedReply::NOT_THE_OWNER => {
                    status::none(why::NOT_THEIRS)
                }
                Err(error) => status::none(unread(&error)),
            },
        )
        .unwrap_or_else(|| status::none(why::AWAY))
    }

    fn account_tools(&self) -> Vec<Value> {
        let offered = self.of_accounts.lock().map(|offered| offered.clone());
        offered.map(crate::accounts::tools).unwrap_or_default()
    }

    fn read_account(&self, line: &str, args: &Value) -> Result<Value, &'static str> {
        use pai_msgs::ServicesReadRequest;
        let ask = json!({"line": line, "args": args});
        self.asked_of_the_accounts(
            &self.account_reads,
            (ServicesReadRequest::SERVICE, ServicesReadRequest::STEM),
            &ask,
        )
        .map(crate::accounts::told)
    }

    fn prepare_change(&self, line: &str, args: &Value) -> Result<Value, &'static str> {
        use pai_msgs::ServicesPrepareRequest;
        let ask = json!({"line": line, "args": args});
        self.asked_of_the_accounts(
            &self.account_changes,
            (
                ServicesPrepareRequest::SERVICE,
                ServicesPrepareRequest::STEM,
            ),
            &ask,
        )
        .map(crate::accounts::prepared)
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

    /// Asked anew only once the skills have changed, so a line waits for it once.
    fn paged(&self) -> Vec<crate::tasks::Paged> {
        let mark = self.skills_mark.lock().ok().and_then(|mark| mark.clone());
        let Ok(mut kept) = self.paged.lock() else {
            return Vec::new();
        };
        if mark.is_some() && kept.0 == mark {
            return kept.1.clone();
        }
        let Ok(mut held) = self.briefs.lock() else {
            return Vec::new();
        };
        if held.0.is_none() {
            held.0 = self.brief_client().ok();
        }
        let ask = json!({"skill": "", "all": true});
        let asked = (held.0.as_mut())
            .and_then(|client| client.call(&crate::new_id("paged"), &ask, BRIEF_LIMIT).ok());
        let Some(reply) = asked else {
            return Vec::new();
        };
        *kept = (mark, crate::tasks::paged(&reply));
        kept.1.clone()
    }

    fn recall(&self, line: &str, words: &str) -> Vec<String> {
        let asked = Asked {
            line: line.to_owned(),
            words: words.to_owned(),
            ..Asked::default()
        };
        self.find(&asked, &|_| ()).lines
    }

    fn find(&self, asked: &Asked, so_far: &dyn Fn(Found)) -> Found {
        let _ = self.calls.fetch_add(1, Ordering::SeqCst);
        // What memory recalled when this line opened, taken at once: no search on the answer's
        // path, asked by the line's own id. Left out of the call for now ([`AHEAD_IN_THE_CALL`]).
        let mut ahead = Vec::new();
        if AHEAD_IN_THE_CALL && self.ahead_ready() {
            let ask = ahead_ask(&asked.line);
            let reply = self.memory_told(&crate::new_id("ahead"), &ask, RECALL_LIMIT);
            let zone_now = crate::time::zone_now();
            let now = zone_now.as_ref().map(|(zone, now_ms)| (zone, *now_ms));
            ahead = reply.map_or_else(|_| Vec::new(), |reply| ahead_lines(&reply, now));
        }
        // Refused, away or late: answered without it.
        let mut found = self
            .found_for(asked, RECALL_LIMIT, so_far)
            .unwrap_or_default();
        found.lines.splice(0..0, ahead);
        found
    }

    fn think_back(&self, asked: &Asked) -> Result<Found, &'static str> {
        self.found_for(asked, THINK_WITHIN, &|_| ())
    }

    /// As memory last said it ([`crate::pages`]): asked only for what isn't held.
    fn remembered(&self, person: Option<&str>) -> Remembered {
        use pai_msgs::memory_page::{SERVICE, TYPE};
        let ask = || {
            let told = lent(
                &self.told,
                || self.memory(SERVICE, TYPE),
                |client| {
                    let ask = pai_msgs::MemoryTold::ask(person);
                    client.call(&crate::new_id("told"), &ask, RECALL_LIMIT)
                },
            );
            serde_json::from_value(told?.ok()?).ok()
        };
        // The newest forget there is by now, not the one last read off the queue.
        let forgot_us = self.knows_us();
        let pages = self.pages.lock().ok();
        pages.map_or_else(Remembered::default, |mut pages| {
            pages.told(person, forgot_us, ask)
        })
    }
}

impl BusSenses {
    /// Memory's answer to `ask`, with a client no other call waits behind.
    fn memory_told(&self, id: &str, ask: &Value, within: Duration) -> Result<Value, &'static str> {
        use crate::remembered::why;
        let told = lent(
            &self.recall,
            || self.client(),
            |client| client.call(id, ask, within),
        );
        match told {
            Some(Ok(reply)) => Ok(reply),
            _ => Err(why::AWAY),
        }
    }

    /// What the words find is handed to `so_far`, before the line's meaning is asked for.
    fn found_for(
        &self,
        asked: &Asked,
        within: Duration,
        so_far: &dyn Fn(Found),
    ) -> Result<Found, &'static str> {
        use crate::remembered::why;
        let began = std::time::Instant::now();
        let mut ask = recall_ask(asked);
        let told = |ask: &Value, within| self.memory_told(&crate::new_id("recall"), ask, within);
        // What words find is there at once, and begins the question's meaning; the second ask
        // brings that. Late or refused, the words' answer stands.
        let by_words = if asked.words.is_empty() {
            None
        } else {
            ask["words_first"] = true.into();
            let reply = told(&ask, within)?;
            ask["words_first"] = false.into();
            Some(reply)
        };
        // Each recalled line says the day it was said, in the lamp's zone.
        let zone_now = crate::time::zone_now();
        let now = zone_now.as_ref().map(|(zone, now_ms)| (zone, *now_ms));
        if let Some(by_words) = &by_words {
            so_far(found(by_words, now));
        }
        let reply = match (told(&ask, within.saturating_sub(began.elapsed())), by_words) {
            (Ok(reply), Some(by_words)) if reply["ok"] == false => by_words,
            (Ok(reply), _) => reply,
            (Err(_), Some(by_words)) => by_words,
            (Err(why), None) => return Err(why),
        };
        if reply["ok"] == false {
            return Err(match reply["error"].as_str() {
                Some("bad_day") => why::DAYS,
                _ => why::AWAY,
            });
        }
        Ok(found(&reply, now))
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
                "schedule" => Actor::Schedule,
                "apps" => Actor::Apps,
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
        withheld: decision.withheld,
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
