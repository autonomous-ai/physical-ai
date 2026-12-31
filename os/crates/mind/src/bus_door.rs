//! The mind on the bus: what it reads (`world/state`, `memory/recall`), and where its decisions go
//! (`mind/decision`). No topic carries a word of the person's, or of the answer.
use crate::acts::Listed;
use crate::from_world::{Spoken, Taken, Told, WhatHappened, WhatStands};
use crate::remembered::{Asked, Found, Remembered};
use crate::{DECISION_TOPIC, Decision, Decisions};
use crate::{Senses, WORLD_TOPIC};
use pai_bus::service::{Client, Writer};
use pai_bus::{Bus, Publisher};
use pai_ipc::world_parts::Me;
use pai_local_time::LocalTime;
use pai_msgs::WorldMe;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The name the mind publishes and asks under.
pub const SOURCE: &str = "mind";
/// The app's way to the lamp, whose welcome page has lines to be worded.
pub const CLOUD: Writer = Writer::new("pai-cloud.service", "pai");
/// Memory, the one server whose recall is taken.
pub const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");
/// Memory's word that what it knows of the line's speaker is kept, recalled
/// when the line opened (`docs/memory.md`, "Recall ahead of the turn").
pub const AHEAD_TOPIC: &str = "memory/ahead";

/// `line` with who the eyes saw saying it, as `world/state` has it now: the hearing can't know.
pub(crate) fn as_seen(bus: &Bus, line: pai_msgs::HearingLine) -> pai_msgs::HearingLine {
    let world = bus.latest(WORLD_TOPIC).ok().flatten();
    match world
        .filter(|message| !message.expired)
        .map(|message| message.json())
    {
        Some(Ok(world)) => line.as_seen_in(&world),
        _ => line,
    }
}
/// The count `pai-skills` last said (`skills/changed`, contract 0.115), with its run.
type SkillsMark = Option<(String, u64)>;
/// `pai-skills`, the one server whose list is taken.
pub const SKILLS: Writer = Writer::new("pai-skills.service", "pai");
/// How long `pai-skills` has to list its skills: off the answer's path only by being kept.
pub const BRIEF_LIMIT: Duration = Duration::from_millis(300);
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
    /// The topics read (the world view), on the mind's clock.
    bus: Bus,
    /// Memory's ask and the skills' list, on the host's clock, as their servers judge a request's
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
    /// `thought/found`'s client, made at the first find of the thinking's to tell.
    found: Mutex<Option<Client>>,
    /// `tasks/targets`' client, made at the first question about the computer.
    computers: Mutex<Option<Client>>,
    /// `services/linked`'s client, made at the first question about the accounts.
    accounts: Mutex<Option<Client>>,
    /// `camera/glimpse`'s client, made at the first picture asked for.
    eyes: Mutex<Option<Client>>,
    /// What people let it look at (`consent/state`).
    consents: Arc<Consents>,
    calls: AtomicU64,
    /// `skills/brief`'s client.
    skills: Mutex<Option<Client>>,
    /// The skills the agent does by their page and those a person can turn off, and the mark they were listed at.
    listed: Mutex<(SkillsMark, Listed)>,
    skills_mark: Arc<Mutex<SkillsMark>>,
    /// `act/library`, the newest.
    library: crate::library::Library,
    /// `call/verdict`'s last pause or stop, read by a thread of its own as they come: there is
    /// one for every line heard, far more than reach the mind.
    judged: Arc<crate::held::Calls>,
    said: Arc<Mutex<SaidLately>>,
    care: Arc<Mutex<Care>>,
    /// Who the lamp is, by the world (contract 0.593).
    me: Option<Me>,
    /// Memory's pages and the skills by the world, held against their own word for one build.
    beside: Option<crate::pages_beside::Beside>,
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
        eprintln!(
            "pai-mind: skills/changed is not read, and the skills are listed anew each time: {error}"
        );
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

/// `gate/may_say`, from its one writer (`pai-gate.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_may_say(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateMaySay;
    bus.subscribe_from(
        GateMaySay::TOPIC,
        "mind",
        GateMaySay::TYPE,
        GateMaySay::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-gate.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_may_say(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateMaySay;
    bus.subscribe_typed(GateMaySay::TOPIC, "mind", GateMaySay::TYPE)
}

/// Reads `stops` into `calls` for as long as anyone else holds it.
fn keep_stops(stops: pai_bus::Subscriber, calls: Arc<crate::held::Calls>) {
    keep(stops, "mind-stops", calls, |calls, message| {
        if let Some(stop) = pai_msgs::GateStop::read(message) {
            calls.keep_stop(&stop);
        }
    });
}

/// Reads `may_say` into `calls`, as [`keep_stops`].
fn keep_may_say(may_say: pai_bus::Subscriber, calls: Arc<crate::held::Calls>) {
    keep(may_say, "mind-may-say", calls, |calls, message| {
        if let Ok(may) = message.parse::<pai_msgs::GateMaySay>()
            && may.check().is_ok()
        {
            calls.keep_may_say(&may);
        }
    });
}

/// The person's yeses as `pai-setup-settings` last said them, and when that came.
type Consents = Mutex<Option<(Instant, pai_msgs::ConsentState)>>;

/// `consent/state`, from its one writer (`pai-setup-settings.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_consents(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ConsentState;
    let (topic, kind) = (ConsentState::TOPIC, ConsentState::TYPE);
    bus.subscribe_from(topic, "mind", kind, ConsentState::WRITERS)
}

/// Off Linux no kernel names a writer, and Linux test senders have no service identity: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_consents(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::ConsentState;
    bus.subscribe_typed(ConsentState::TOPIC, "mind", ConsentState::TYPE)
}

/// Reads `said` into `consents`, as [`keep_stops`].
fn keep_consents(said: pai_bus::Subscriber, consents: Arc<Consents>) {
    keep(said, "mind-consents", consents, |consents, message| {
        if let Ok(now) = message.parse::<pai_msgs::ConsentState>()
            && let Ok(mut consents) = consents.lock()
        {
            *consents = Some((Instant::now(), now));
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
    /// Every line a person said, handed to the mind or not, and every line of the lamp's: by `world/state`, each once.
    world: Option<pai_bus::Subscriber>,
    taken: Taken,
    /// How each talk ended (`act/progress`), and of the newest [`crate::LINES_KEPT`] cut short, the
    /// ask and how much of it was heard, none when the voice doesn't say (`pai-voice`, of a line in
    /// fixed words): told before the talk's line or after it.
    ends: Option<pai_bus::Subscriber>,
    cut: VecDeque<(String, Option<u32>)>,
    /// The newest [`crate::LINES_KEPT`] of those with words, and when each was told.
    heard_kept: VecDeque<(u64, pai_msgs::HearingLine)>,
    /// The newest [`crate::LINES_KEPT`] of those over with no words: what is known of the sound.
    wordless: VecDeque<(u64, pai_msgs::HearingLine)>,
    /// When each of the newest lines was first told, by its id, with words or without.
    heard_at: VecDeque<(String, u64)>,
    /// The newest lines told to their end, by their ids: also those a forget has let go of since.
    over: VecDeque<String>,
    /// When the newest line that was over was told.
    newest_us: u64,
    /// The verdicts whose lines' words are still on the way.
    owed: Vec<Owed>,
    /// Memory's forgets of one thing (contract 0.108): what it was isn't said, so all that was said
    /// before it is let go, as when everything is forgotten.
    forgets_one: Option<pai_bus::Subscriber>,
    forgets: Option<pai_bus::Subscriber>,
    kept: VecDeque<Kept>,
    /// Those of them that answered nobody, until somebody else comes
    /// ([`Senses::own_remarks`]): what it brought up by itself.
    remarks: VecDeque<Kept>,
    /// What was heard right after each of those, till the next: when, its line and its words. An answer is there
    /// yet, however long they stay.
    next: VecDeque<(u64, String, String)>,
    /// When the newest forget came, of one thing or of everything: 0 before any.
    forgot_us: u64,
    forgot_all_us: u64,
    on_forget: Arc<tokio::sync::Notify>,
    /// When it began to hear of forgets: it holds nothing from before.
    began_us: u64,
}

/// A settled verdict that came before its line's words ([`Senses::when_heard`]).
struct Owed {
    line: String,
    /// When it was given: the words were told before that.
    at_us: u64,
    then: Box<dyn FnOnce() + Send>,
}

/// A line of the lamp's, as the world has it.
#[derive(Clone)]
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
    /// With no forgets to be had, no line is taken either: one that held what was forgotten would stay.
    fn new(bus: &Bus) -> Self {
        let forgets = subscribe_forgets(bus).ok();
        let forgets_one = subscribe_forgets_one(bus).ok();
        Self {
            world: (forgets.as_ref().zip(forgets_one.as_ref()))
                .and_then(|_| bus.subscribe(WORLD_TOPIC, "mind_said").ok()),
            taken: Taken::default(),
            ends: crate::outcomes::subscribe(bus)
                .map_err(|error| eprintln!("pai-mind: how much was heard is not known: {error}"))
                .ok(),
            cut: VecDeque::new(),
            heard_kept: VecDeque::new(),
            wordless: VecDeque::new(),
            heard_at: VecDeque::new(),
            over: VecDeque::new(),
            newest_us: 0,
            owed: Vec::new(),
            forgets_one,
            forgets,
            kept: VecDeque::new(),
            remarks: VecDeque::new(),
            next: VecDeque::new(),
            forgot_us: 0,
            forgot_all_us: 0,
            on_forget: Arc::default(),
            began_us: crate::clock::now_us(),
        }
    }

    /// What is new in the world's list since this began: the lines heard are kept, and those of the lamp's given back.
    fn news(&mut self) -> Vec<(u64, Spoken)> {
        // Only the newest picture is read: it has all that the ones before it had, and more.
        let mut newest = None;
        while let Some(Ok(Some(message))) = self.world.as_mut().map(|on| on.recv(Duration::ZERO)) {
            newest = Some(message);
        }
        let part = newest.and_then(|message| message.parse::<WhatHappened>().ok());
        let news = (part.and_then(|part| part.happened)).map(|list| self.taken.news(&list));
        let mut said = Vec::new();
        for one in news.into_iter().flatten() {
            match one {
                Told::Heard(at_us, line) => self.heard(at_us, line),
                // The voice's own line of care has its words at the voice alone.
                Told::Said(_, line) if line.text.is_empty() => {}
                // The list goes further back than this program does: that was another's to answer.
                Told::Said(at_us, _) if at_us < self.began_us => {}
                Told::Said(at_us, line) => said.push((at_us, line)),
            }
        }
        said
    }

    /// Keeps `line`, over and told at `at_us`: by the world, or beside it where that is silent or late
    /// ([`Senses::heard_beside_the_world`]), and then perhaps by both.
    fn heard(&mut self, at_us: u64, line: pai_msgs::HearingLine) {
        if at_us < self.began_us {
            return;
        }
        self.newest_us = at_us.max(self.newest_us);
        if !self.over.contains(&line.line) {
            self.over.push_back(line.line.clone());
        }
        if !self.heard_at.iter().any(|(id, _)| *id == line.line) {
            self.heard_at.push_back((line.line.clone(), line.start_us));
        }
        keep_line(&mut self.heard_kept, &mut self.wordless, at_us, line);
    }

    /// Takes in what waits on the topics.
    fn take_in(&mut self) {
        // The lines heard first, so an answer finds the one it is for.
        let said = self.news();
        let Self {
            world: _,
            taken: _,
            ends,
            cut,
            heard_kept,
            wordless,
            heard_at,
            over,
            newest_us,
            owed,
            forgets_one,
            forgets,
            kept,
            remarks,
            next,
            forgot_us,
            forgot_all_us,
            on_forget,
            began_us: _,
        } = self;
        while let Some(Ok(Some(message))) = ends.as_mut().map(|on| on.recv(Duration::ZERO)) {
            let act = message.parse::<pai_msgs::ActProgress>().ok();
            let end = act.and_then(|act| act.end());
            let of_words = |end: &pai_msgs::RobotOutcome| {
                end.who == pai_msgs::Actor::Voice && end.outcome == pai_msgs::Went::Cut
            };
            if let Some(end) = end.filter(|end| end.check().is_ok() && of_words(end)) {
                cut.push_back((end.ask, end.heard));
            }
        }
        for (at_us, line) in said {
            let answers = line.answers.as_ref();
            let of = answers.and_then(|id| heard_at.iter().find(|(line, _)| line == id));
            // In a skill's own fixed words nothing else tells whose it is.
            let skill = (line.app.as_deref())
                .filter(|app| line.by == pai_msgs::LineBy::Skill && *app != crate::acts::SAY_SKILL)
                .map(|app| format!("{}{app}", crate::held::A_SKILLS));
            let line_kept = Kept {
                at_us,
                of_us: of.map_or(at_us, |(_, heard_us)| *heard_us),
                text: line.text,
                cut: line.cut,
                heard: None,
                of: (line.answers.iter().chain(&line.ask).cloned())
                    .chain(skill)
                    .collect(),
            };
            // Not what a reminder or a skill has it say.
            let its_own = line
                .app
                .as_deref()
                .is_none_or(|app| app == crate::acts::SAY_SKILL);
            if line.answers.is_none() && line.own.is_none() && its_own {
                remarks.push_back(line_kept.clone());
            }
            kept.push_back(line_kept);
        }
        while cut.len() > crate::LINES_KEPT {
            cut.pop_front();
        }
        for line in kept.iter_mut().chain(remarks.iter_mut()) {
            if let Some((_, heard)) = cut.iter().find(|(ask, _)| line.of.contains(ask)) {
                // A line in fixed words is told as it begins: that it was cut stands here alone.
                line.cut = true;
                line.heard = *heard;
            }
        }
        // Read after the lines, so a line is never kept past a forget that came after it.
        let previous = *forgot_us;
        if let Some(forgets) = forgets {
            while let Ok(Some(message)) = forgets.recv(Duration::ZERO) {
                *forgot_all_us = message.header.at_us.max(*forgot_all_us);
                *forgot_us = message.header.at_us.max(*forgot_us);
            }
        }
        if let Some(forgets) = forgets_one {
            while let Ok(Some(message)) = forgets.recv(Duration::ZERO) {
                *forgot_us = message.header.at_us.max(*forgot_us);
            }
        }
        if *forgot_us != previous {
            on_forget.notify_waiters();
        }
        // Each time, as a line said before a forget may be read after it.
        kept.retain(|line| line.of_us > *forgot_us);
        remarks.retain(|line| line.of_us > *forgot_us);
        next.retain(|(at_us, ..)| *at_us > *forgot_us);
        heard_kept.retain(|(at_us, _)| *at_us > *forgot_us);
        wordless.retain(|(at_us, _)| *at_us > *forgot_us);
        keep_next(next, heard_kept, remarks);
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
        while over.len() > crate::LINES_KEPT {
            over.pop_front();
        }
        // One topic keeps its order: with a newer word there, theirs won't come any more.
        let come = |owed: &mut Owed| over.contains(&owed.line) || *newest_us > owed.at_us;
        for owed in owed.extract_if(.., come) {
            (owed.then)();
        }
    }
}

/// Keeps `line`, told at `at_us`, among those heard: with its words, or for its sound where it has none.
fn keep_line(
    heard_kept: &mut VecDeque<(u64, pai_msgs::HearingLine)>,
    wordless: &mut VecDeque<(u64, pai_msgs::HearingLine)>,
    at_us: u64,
    line: pai_msgs::HearingLine,
) {
    use pai_msgs::ReadAgain;
    let known = heard_kept.iter().chain(&*wordless);
    let known = known.rev().find(|(_, known)| known.line == line.line);
    let known_us = known.map(|(at_us, _)| *at_us);
    // Its second reading (contract 0.265) is the same line, as old as it was: only better
    // words are news of it, and a forget since then has let go of them too.
    let at_us = match line.again {
        Some(_) => known_us.unwrap_or(line.start_us),
        None => at_us,
    };
    if known_us.is_some() {
        // Told by both ways, the same line is there already.
        if line.again == Some(ReadAgain::Better) {
            heard_kept.retain(|(_, known)| known.line != line.line);
            wordless.retain(|(_, known)| known.line != line.line);
            heard_kept.push_back((at_us, line));
        } else if line.again == Some(ReadAgain::None) {
            // What nobody could read has been read now, and there was no word in it.
            for (_, known) in wordless.iter_mut() {
                known.words_unknown &= known.line != line.line;
            }
            // The first words stay for who judges whether it is a line all the same
            // (`aloud::read_better`): to everybody else nobody said them.
            let first = heard_kept.iter_mut().map(|(_, known)| known);
            // Called only once it was over, it was told first with no second reading in sight.
            for known in first
                .filter(|known| known.line == line.line && known.again != Some(ReadAgain::Better))
            {
                known.again = line.again;
            }
        }
    } else if line.words.is_some() {
        heard_kept.push_back((at_us, line));
    } else {
        wordless.push_back((at_us, line));
    }
}

/// Keeps in `next` what `heard` has from right after each of `remarks`, the first [`crate::LINES_KEPT`] of it: a
/// radio may talk on for an hour.
fn keep_next(
    next: &mut VecDeque<(u64, String, String)>,
    heard: &VecDeque<(u64, pai_msgs::HearingLine)>,
    remarks: &VecDeque<Kept>,
) {
    for (at_us, line) in heard {
        let words = line.words.clone().unwrap_or_default();
        match next.iter_mut().find(|(_, id, _)| *id == line.line) {
            Some((.., known)) => *known = words,
            None => next.push_back((*at_us, line.line.clone(), words)),
        }
    }
    let (mut after, mut n) = (None, 0);
    next.retain(|(at_us, ..)| {
        let remark = remarks.iter().rposition(|remark| remark.at_us < *at_us);
        if remark != after {
            (after, n) = (remark, 0);
        }
        n += 1;
        remark.is_some() && n <= crate::LINES_KEPT
    });
}

/// `kept` as the mind has the lamp's lines, by `now_us`.
fn as_own(kept: &VecDeque<Kept>, now_us: u64) -> Vec<crate::Own> {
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
            // Broken off as its last word ended, it was heard whole.
            cut: line.cut
                && (line.heard)
                    .is_none_or(|heard| !crate::held::split(&line.text, heard).1.is_empty()),
            as_is: false,
            of: line.of.clone(),
            unheard: unheard.to_owned(),
        }
    });
    // None of it heard, and said after all: that later line tells it.
    told.filter(|own| !own.text.is_empty() || !own.unheard.is_empty())
        .collect()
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

/// `voice/care`, from its one writer, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_care(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    use pai_msgs::VoiceCare;
    let (topic, kind) = (VoiceCare::TOPIC, VoiceCare::TYPE);
    bus.subscribe_from(topic, "mind", kind, VoiceCare::WRITERS)
}

/// Off Linux no kernel names a writer, and Linux test senders have no service identity: typed only.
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

impl BusSenses {
    /// Topics on `bus`, and asks on the same bus.
    pub fn new(bus: Bus) -> Self {
        Self::reading(bus.clone(), bus)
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

    /// These senses reading `voice/care` from `told`: the tests' seam, as a test names its sender
    /// through `Bus::subscribe_from_naming` (no kernel names a test's process).
    #[cfg(test)]
    pub(crate) fn with_care(self, told: pai_bus::Subscriber) -> Self {
        Self {
            care: Self::caring(Some(told)),
            ..self
        }
    }

    /// These senses as though they had begun before anything was said: a test tells of things that are minutes old.
    #[cfg(test)]
    pub(crate) fn having_heard_all(self) -> Self {
        if let Ok(mut said) = self.said.lock() {
            said.began_us = 0;
        }
        self
    }

    /// With who the lamp is as `me` reads it, for as long as these are there.
    #[must_use]
    pub fn with_me(mut self, me: Option<Me>) -> Self {
        self.me = me;
        self
    }

    /// With the skills by the world's parts, and memory's pages held against them, for as long as these are there.
    #[must_use]
    pub fn with_pages_beside(mut self, beside: Option<crate::pages_beside::Beside>) -> Self {
        self.beside = beside;
        self
    }

    /// Topics on `bus` (on a scene, the scene's clock), and asks on `asks` (the host's clock):
    /// a request stamped on another boot's clock is dropped by its server unseen.
    pub fn reading(bus: Bus, asks: Bus) -> Self {
        let judged = Arc::new(crate::held::Calls::default());
        match subscribe_stops(&bus) {
            Ok(stops) => keep_stops(stops, Arc::clone(&judged)),
            Err(error) => eprintln!("pai-mind: a press to stop is not known: {error}"),
        }
        match subscribe_may_say(&bus) {
            Ok(may_say) => keep_may_say(may_say, Arc::clone(&judged)),
            Err(error) => eprintln!("pai-mind: a mute is not known: {error}"),
        }
        let consents = Arc::default();
        match subscribe_consents(&bus) {
            Ok(said) => keep_consents(said, Arc::clone(&consents)),
            Err(error) => eprintln!("pai-mind: whether it may look is not known: {error}"),
        }
        let said = Arc::new(Mutex::new(SaidLately::new(&bus)));
        keep_reading(&said, "mind-said");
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
            bus,
            recall: Mutex::new(None),
            page: Mutex::new(None),
            told: Mutex::new(None),
            pages,
            search: Mutex::new(None),
            computers: Mutex::new(None),
            accounts: Mutex::new(None),
            eyes: Mutex::new(None),
            found: Mutex::new(None),
            consents,
            calls: AtomicU64::new(0),
            skills: Mutex::default(),
            listed: Mutex::default(),
            skills_mark: keep_skills_mark(&asks),
            library,
            judged,
            asks,
            me: None,
            beside: None,
        }
    }

    /// The skills by the world (`can` and `signals.now.skills`). While it is silent, `pai-skills`' own list, asked again only once
    /// `skills/changed` says another count.
    fn listed(&self) -> Listed {
        if let Some(listed) = (self.beside.as_ref()).and_then(crate::pages_beside::Beside::skills) {
            return listed;
        }
        let mark = self.skills_mark.lock().ok().and_then(|mark| mark.clone());
        let Ok(mut kept) = self.listed.lock() else {
            return Listed::default();
        };
        if mark.is_some() && kept.0 == mark {
            return kept.1.clone();
        }
        let Ok(mut client) = self.skills.lock() else {
            return Listed::default();
        };
        if client.is_none() {
            *client = self.brief_client().ok();
        }
        let ask = json!({"skill": "", "all": true});
        let asked = client.as_mut().and_then(|client| {
            client
                .call(&crate::new_id("listed"), &ask, BRIEF_LIMIT)
                .ok()
        });
        let Some(reply) = asked else {
            return Listed::default();
        };
        let listed = Listed::of(&reply);
        *kept = (mark, listed);
        kept.1.clone()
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

    /// `thought/found`'s client: replies taken only from `pai-thought`'s unit.
    fn found_client(&self) -> io::Result<Client> {
        use pai_msgs::thought_found::{SERVER, SERVICE, TYPE};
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

    /// What `pai-tasks` says of the computers within `within`, as `read` takes it.
    fn with_computers<R>(
        &self,
        within: Duration,
        read: impl FnOnce(io::Result<Value>) -> R,
    ) -> Option<R> {
        lent(
            &self.computers,
            || self.computers_client(),
            |client| read(client.call(&crate::new_id("status"), &json!({}), within)),
        )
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

    /// One of the settings in `me` (contract 0.593). Where the world hasn't said it, as in the first moments after a start of either, its own
    /// topic is read: else those words would be in another language.
    fn set<T: serde::de::DeserializeOwned>(
        &self,
        of: fn(WorldMe) -> Option<T>,
        topic: &str,
    ) -> Option<T> {
        let me = self.me.as_ref().and_then(Me::now);
        me.and_then(of).or_else(|| self.kept(topic))
    }

    /// A fact of now, by the world (`signals.now`); its own topic where the world hasn't said it, as a setting.
    fn fact<T: serde::de::DeserializeOwned>(&self, name: &str, topic: &str) -> Option<T> {
        let by_world = || {
            let mut world = self.world()?;
            serde_json::from_value(world["signals"]["now"][name].take()).ok()
        };
        by_world().or_else(|| self.kept(topic))
    }

    /// How loud the lamp is set.
    fn volume(&self) -> Option<pai_msgs::SpeakerVolume> {
        self.fact("volume", pai_msgs::SpeakerVolume::TOPIC)
    }

    /// The value `topic` keeps, while it is in date.
    fn kept<T: serde::de::DeserializeOwned>(&self, topic: &str) -> Option<T> {
        let message = self.bus.latest(topic).ok()??;
        (!message.expired).then(|| message.parse().ok())?
    }

    /// What keeps the volume low now, the night or a skill, and until when (`output/caps`). Nothing once somebody asked for more.
    fn held_quiet(&self) -> Option<String> {
        let caps: pai_msgs::OutputCaps = self.kept(pai_msgs::OutputCaps::TOPIC)?;
        let now_ms = crate::clock::wall_ms()?;
        let holds = caps.entries.iter().filter(|cap| cap.active_at(now_ms));
        let tightest = holds
            .filter(|cap| cap.volume_raw_max.is_some())
            .min_by_key(|cap| cap.volume_raw_max)?;
        let why = match tightest.source.as_str() {
            pai_msgs::OutputCap::NIGHT => "it is your quiet night, and stays".to_owned(),
            source => format!("your skill {} keeps it", source.strip_prefix("skill-")?),
        };
        let until = crate::time::zone_now().map_or_else(String::new, |(zone, _)| {
            let at = crate::time::local_of(&zone, tightest.valid_until_unix_ms);
            format!(" until {}", &at[at.len() - 5..])
        });
        Some(format!(
            " Your voice is quiet now because {why} so{until}, unless somebody asks for louder."
        ))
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

/// The lamp's quiet night as its owner `set` it, or what it does before they set any.
fn quiet_at_night(set: Option<Option<pai_local_time::QuietWindow>>) -> Value {
    match set {
        Some(Some(night)) => json!(night.setting()),
        Some(None) => json!("off"),
        None => json!(format!(
            "not set. Your light and voice are low from {} unless somebody turned that off before, and you may still speak first",
            pai_local_time::UNSET_NIGHT
        )),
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

/// Why something is recalled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recalling {
    /// By itself, beside a line: what people told the lamp, and what it looked up for
    /// them. Not what it answered: with
    /// that in every question, 29 of 36 everyday answers were word for word an old one, and of 30
    /// look-ups 4 were promised and not made, as an old answer had promised it (the PM, 26 Dec).
    ForTheLine,
    /// The same beside a moment, whose words are written with no [`crate::remembered::RECALL`].
    ForAMoment,
    /// The lamp thinks back ([`crate::remembered::RECALL`]): what it answered too.
    ThinkingBack,
}

/// How many of a recall's lines say that memory found them closest to the words, by its `rank`: told
/// only by time, the told line among the 52 a line's recall gave wasn't answered from (Nova, 29 Dec,
/// "what do I need to sleep well?" against "I only sleep with the window wide open": store id 13,
/// journal 1798551508.89).
/// ponytail: a fixed count, as the fused rank has no score to cut at; a score from memory if it gets one.
pub const CLOSEST: u64 = 3;
/// What such a line says, as [`crate::prompt_now`] tells it.
pub const CLOSEST_MARK: &str = " (closest)";

/// A recall's entries for the model, oldest first: each day once, with the day before it and the
/// day after it ([`crate::time::said_day`]) when the lamp's zone and clock are known (`now`), and
/// under it what was said and kept that day. Told with each entry, the days were a third of all
/// the model was given (Bench M2, 25 Dec). Each says whose it is or that the speaker was unidentified.
/// What the lamp itself answered then is told as that, and only where it thinks back (`why`).
/// What was kept that day and isn't here is told as so many: what fits a line can be a part of a day,
/// and "what did you keep that day?" was answered with that part (core-loop-m2, 26 Dec).
pub fn recalled_lines(
    reply: &Value,
    now: Option<(&LocalTime, u64)>,
    why: Recalling,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut under = None;
    // Of the day at hand: how many kept things aren't told, and how many are.
    let (mut left_out, mut told_of_it) = (0, 0);
    let says_so = |last: Option<&mut String>, left_out: u64| {
        if let Some(last) = last.filter(|_| left_out > 0) {
            last.push_str(&format!(
                "\n  - {left_out} more that you kept that day, not told here"
            ));
        }
    };
    for entry in reply["entries"].as_array().into_iter().flatten() {
        let Some(line) = recalled_line(entry, why) else {
            continue;
        };
        let stamp = now.zip(entry["at_unix_ms"].as_u64());
        let day = stamp.map(|((zone, now_ms), at)| crate::time::said_day(zone, now_ms, at));
        // Several exchanges can share a day. Only the explicit lookup needs
        // the time beside each one. A kept fact's write time isn't an event.
        let line = if why == Recalling::ThinkingBack
            && entry["kind"] == "exchange"
            && let Some(((zone, now_ms), at)) = stamp
            && at <= now_ms
        {
            let minute = zone.minute_of_day(at);
            format!("{:02}:{:02} {line}", minute / 60, minute % 60)
        } else {
            line
        };
        if day != under {
            says_so(lines.last_mut(), left_out);
            (left_out, told_of_it) = (0, 0);
        }
        if let Some(many) = entry["kept_that_day"].as_u64().filter(|_| day.is_some()) {
            told_of_it += 1;
            left_out = many.saturating_sub(told_of_it);
        }
        match (&day, lines.last_mut()) {
            (Some(_), Some(last)) if day == under => last.push_str(&format!("\n  - {line}")),
            (Some(day), _) => lines.push(format!("on {day}:\n  - {line}")),
            (None, _) if entry["kind"] == "kept" => lines.push(line),
            (None, _) => lines.push(format!("earlier, {line}")),
        }
        under = day;
    }
    says_so(lines.last_mut(), left_out);
    lines
}

/// One entry as the model is told it; [`CLOSEST_MARK`] right after its own words, before what is said of it.
fn recalled_line(entry: &Value, why: Recalling) -> Option<String> {
    let closest = match entry["rank"].as_u64().is_some_and(|rank| rank <= CLOSEST) {
        true => CLOSEST_MARK,
        false => "",
    };
    if entry["kind"] == "kept" {
        let whose = whose(entry);
        let text = entry["text"].as_str()?;
        let since = if entry["changed"] == true {
            ", changed since, now"
        } else {
            ""
        };
        return Some(format!(
            "kept{}, from {whose}{since}: {text}{closest}",
            number(entry)
        ));
    }
    if entry["kind"] != "exchange" {
        return None;
    }
    let side = |name: &str| entry[name].as_str().filter(|text| !text.is_empty());
    let back = why == Recalling::ThinkingBack;
    let line = match (side("heard"), side("said")) {
        (Some(heard), _) => format!("{} said{}: {heard}{closest}", whose(entry), number(entry)),
        (None, Some(said)) if back => return Some(format!("you said: {said}{closest}")),
        _ => return None,
    };
    let found = side("found");
    let answered = match side("said") {
        Some(said) if back => format!(" (you answered then: {said})"),
        // That it answered, and where its words are: without it the last ferry was thought back to
        // and not looked up, 5 times of 7. Beside a find it made the lamp look up less (hear-m2,
        // 26 Dec).
        Some(_) if why == Recalling::ForTheLine && found.is_none() => {
            " (recall has what you answered)".to_owned()
        }
        _ => String::new(),
    };
    let found = found.map(|found| format!(" (you looked it up then and told them: {found})"));
    Some(line + &answered + &found.unwrap_or_default())
}

/// A kept entry's number, or a said one's, which a correction names it by.
fn number(entry: &Value) -> String {
    let id = entry["id"].as_u64();
    id.map_or_else(String::new, |id| format!(" (number {id})"))
}

/// Memory's answer to a recall: its lines, and the kept and said ones among them by number. A told
/// line is most often only said: with no number a correction kept the right fact beside it, and
/// the told line stayed (M4, 29-30 Dec).
pub fn found(reply: &Value, now: Option<(&LocalTime, u64)>, why: Recalling) -> Found {
    let entries = || reply["entries"].as_array().into_iter().flatten();
    let said = entries()
        .filter(|entry| entry["kind"] == "exchange")
        .count() as u64;
    let those_days = reply["said_those_days"].as_u64().unwrap_or(0);
    Found {
        brought: entries().count(),
        not_told: those_days.saturating_sub(said),
        lines: recalled_lines(reply, now, why),
        kept: entries()
            .filter_map(|entry| {
                let words = match entry["kind"].as_str()? {
                    "kept" => entry["text"].as_str()?,
                    "exchange" => entry["heard"].as_str().filter(|heard| !heard.is_empty())?,
                    _ => return None,
                };
                Some((entry["id"].as_u64()?, words.to_owned()))
            })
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
/// when memory has it, and an unidentified speaker when it does not know who spoke.
fn whose(entry: &Value) -> &str {
    match entry["speaker"].as_str() {
        Some("this") => "the person here now",
        Some("other") => entry["name"].as_str().unwrap_or("somebody else"),
        _ => "an unidentified speaker",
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
        .chain(recalled_lines(reply, now, Recalling::ForTheLine))
        .chain(facts)
        .collect()
}

impl BusSenses {
    /// A line as the hearing told it.
    fn as_heard(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let mut said = self.said.lock().ok()?;
        said.read();
        let mut heard = said.heard_kept.iter().rev();
        let (_, heard) = heard.find(|(_, heard)| heard.line == line)?;
        Some(heard.clone())
    }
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
    /// What the voice says it is at (`signals.voice`); none once it is gone. While the world tells nothing of it, by its own
    /// word: an answer nobody is told the voice still has is taken for lost, and taken back in the middle.
    fn voice_now(&self) -> Option<pai_msgs::VoiceNow> {
        use pai_msgs::VoiceNow;
        let now_us = self.bus.now().monotonic_us;
        let in_date = |now: &VoiceNow| {
            Duration::from_micros(now_us.saturating_sub(now.at_us)) <= VoiceNow::GOOD_FOR
        };
        let by_world = || {
            let world = self.bus.latest(WORLD_TOPIC).ok()??;
            world.parse::<WhatStands>().ok()?.voice().cloned()
        };
        let itself = || self.bus.latest(VoiceNow::TOPIC).ok()??.parse().ok();
        (by_world().filter(in_date)).or_else(|| itself().filter(in_date))
    }

    /// What has the voice's turn, and what waits for it, by `now`.
    fn at_voice(now: Option<pai_msgs::ActNow>) -> impl Iterator<Item = pai_msgs::ActHeld> {
        let voice = now.filter(|now| now.check().is_ok()).map(|now| now.voice);
        let asks = voice.map(|voice| voice.now.into_iter().chain(voice.waiting));
        asks.into_iter().flatten()
    }
}

impl BusSenses {
    /// The gate's newest word on what may come in, while it is good.
    fn gate_senses(&self) -> Option<pai_msgs::GateSenses> {
        use pai_msgs::GateSenses;
        let gate = self.bus.latest(GateSenses::TOPIC).ok().flatten();
        (gate.filter(|said| !said.expired)).and_then(|said| said.parse::<GateSenses>().ok())
    }

    /// Whether the gate says that it is awake with its senses open, and not merely that a hand has opened its ears.
    fn awake(&self) -> bool {
        self.gate_senses().is_some_and(|gate| gate.may_see())
    }
}

impl Senses for BusSenses {
    fn acts(&self) -> Arc<pai_msgs::ActLibrary> {
        self.library.now()
    }

    fn may_say(&self) -> pai_msgs::GateMaySay {
        use pai_msgs::{GateMaySay, MaySay};
        let gate = self.bus.latest(GateMaySay::TOPIC).ok().flatten();
        gate.filter(|said| !said.expired)
            .and_then(|said| said.parse::<GateMaySay>().ok())
            .filter(|may| may.check().is_ok())
            // Somebody speaks to it after a touch in its sleep, and it may answer them (contract 0.470). An answer goes to
            // `pai-act` and asks nothing here. What it would say by itself, news, something it looked up, waits until the gate
            // says that it is awake: a gate that stops says no more than that it stops, and it may have been asleep.
            .map(|may| match self.awake() {
                false if may.may == MaySay::All => GateMaySay::of(MaySay::Set),
                _ => may,
            })
            .unwrap_or_else(|| GateMaySay::of(MaySay::Nothing))
    }

    fn open(&self) -> bool {
        self.gate_senses().is_some_and(|gate| gate.open)
    }
    fn time(&self) -> Option<String> {
        crate::time::told_now()
    }
    fn time_at(&self, unix_ms: u64) -> Option<String> {
        crate::time::told_at(unix_ms)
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
        self.voice_now()?.answers
    }
    fn answers_nobody(&self) -> bool {
        self.voice_now().is_some_and(|now| now.answers.is_none())
    }
    fn silent(&self) -> Option<(String, Option<u32>)> {
        let mut now = self.voice_now().into_iter();
        let now = now.find(|now| now.silent && now.check().is_ok())?;
        Some((now.answers?, now.heard))
    }
    fn voice_has(&self, line: &str) -> bool {
        let now = self.voice_now();
        now.is_some_and(|now| !now.owed && now.answers.as_deref() == Some(line))
    }
    fn voice_asks(&self) -> Vec<String> {
        // Whether its own asks are there is `pai-act`'s to answer: the world may not have one just sent.
        let now = self.kept(pai_msgs::ActNow::TOPIC);
        Self::at_voice(now).map(|ask| ask.id).collect()
    }
    fn asked_beside(&self, line: &str) -> bool {
        // The line the voice answers, or owes an answer, is shown there too, and is the mind's to answer.
        let answers = self.answering_now();
        let mine = |by: &String| by == line || answers.as_ref() == Some(by);
        let now = self.fact("acts", pai_msgs::ActNow::TOPIC);
        Self::at_voice(now).any(|ask| {
            ask.from == pai_msgs::ActFrom::Part || ask.asked_by.is_some_and(|by| !mine(&by))
        })
    }
    fn judges(&self, verdict: &pai_msgs::CallVerdict) {
        self.judged.keep(verdict);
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
    fn said_to(&self, line: &str) -> Option<crate::held::SaidTo> {
        self.judged.said_to(line)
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

    fn online(&self) -> Option<bool> {
        self.fact::<pai_msgs::Online>("online", pai_msgs::Online::TOPIC)?
            .online
    }

    fn care_said(&self) -> Option<(String, Instant)> {
        self.care.lock().ok()?.said.clone()
    }

    fn place(&self) -> (Option<String>, String) {
        let set = self.set(|me| me.language, pai_msgs::SetupLanguage::TOPIC);
        let language = (set.and_then(|set| set.language)).unwrap_or_else(|| "en".to_owned());
        let region = pai_care::region_here(&language);
        (region, language)
    }

    fn speech_settings(&self) -> String {
        use pai_msgs::SetupVoice;
        let mut text = String::new();
        if let Some(level) = self.volume()
            && level.check().is_ok()
        {
            let volume = level.volume;
            let limit = match (volume, level.at_floor) {
                (0, _) => ", muted",
                (100, true) => ", at both step limits",
                (100, false) => ", as loud as it goes",
                (_, true) => ", as quiet as the 'quieter' step goes",
                _ => "",
            };
            text = format!("Your speaking volume now: {volume} of 100{limit}.");
            if volume > 0 {
                text.push_str(&self.held_quiet().unwrap_or_default());
            }
        }
        if let Some(voice) = self.set(|me| me.voice, SetupVoice::TOPIC)
            && voice.check().is_ok()
            && let Some(speed) = voice.speed
        {
            let limit = match speed.as_str() {
                "slow" => ", as slow as it goes",
                "fast" => ", as fast as it goes",
                _ => "",
            };
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&format!("Your speaking pace now: {speed}{limit}."));
        }
        text
    }

    fn set_now(&self) -> Vec<(&'static str, bool)> {
        // The yes that its own pictures need (`pai-eyes`' `may_look`): the app's switch takes back that one alone.
        let looks = (self.consents()).map(|yes| yes.seen_activity.allowed);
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

    /// Asked anew once a list changed or something was forgotten, so a forget is gone from the very next line.
    fn learned(&self, person: &str) -> Vec<String> {
        use pai_msgs::memory_page::{Page, SERVICE, TYPE};
        // The newest forget there is by now, as for the other pages.
        let forgot_us = self.knows_us();
        let held = (self.pages.lock().ok()).map(|mut pages| pages.learned(person, forgot_us));
        let mark = match held {
            Some(Ok(list)) => return list,
            Some(Err(mark)) => mark,
            None => None,
        };
        let page = Page::LearnedOf(person.to_owned());
        let reply = lent(
            &self.page,
            || self.memory(SERVICE, TYPE),
            |client| client.call(&crate::new_id("learned"), &page.ask(), RECALL_LIMIT),
        );
        match reply {
            Some(Ok(reply)) => {
                let list = learned_lines(&reply);
                // A refusal is no empty list.
                if reply["text"].is_string()
                    && let (Some(mark), Ok(mut pages)) = (mark, self.pages.lock())
                {
                    pages.keep_learned(person, mark, &list);
                }
                list
            }
            _ => Vec::new(),
        }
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
        as_own(kept, now_us)
    }

    fn own_remarks(&self, company_us: u64) -> Vec<crate::Own> {
        let Ok(mut said) = self.said.lock() else {
            return Vec::new();
        };
        said.read();
        said.remarks.retain(|line| line.at_us >= company_us);
        said.next.retain(|(at_us, ..)| *at_us >= company_us);
        let now_us = crate::clock::now_us();
        let mut own = as_own(&said.remarks, now_us);
        own.extend(said.next.iter().map(|(at_us, line, words)| crate::Own {
            ago: Duration::from_micros(now_us.saturating_sub(*at_us)),
            theirs: true,
            by: crate::Sayer::default(),
            text: words.clone(),
            cut: false,
            as_is: false,
            of: vec![line.clone()],
            unheard: String::new(),
        }));
        own.sort_by_key(|own| std::cmp::Reverse(own.ago));
        own
    }

    fn heard_words(&self, line: &str) -> Option<String> {
        let heard = self.as_heard(line)?;
        // Read whole, there was no word in it: the first reader made them of a sound.
        let said = heard.again != Some(pai_msgs::ReadAgain::None);
        heard.words.filter(|_| said)
    }

    fn heard_line(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        self.as_heard(line).map(|heard| as_seen(&self.bus, heard))
    }

    fn heard_since(&self, since_us: u64) -> Vec<pai_msgs::HearingLine> {
        let Ok(mut said) = self.said.lock() else {
            return Vec::new();
        };
        said.read();
        // What the second reading found to be no words nobody said.
        let kept = said.heard_kept.iter().map(|(_, heard)| heard);
        let since: Vec<_> = kept
            .filter(|heard| {
                heard.start_us > since_us && heard.again != Some(pai_msgs::ReadAgain::None)
            })
            .cloned()
            .collect();
        drop(said);
        (since.into_iter())
            .map(|heard| as_seen(&self.bus, heard))
            .collect()
    }

    fn heard_beside_the_world(&self, at_us: u64, line: &pai_msgs::HearingLine) {
        if let Ok(mut said) = self.said.lock() {
            said.heard(at_us, line.clone());
            // Whoever waits for its words has them now.
            said.take_in();
        }
    }

    fn heard_sound(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let mut said = self.said.lock().ok()?;
        said.read();
        // Of one read again in vain too, whose first words were made of that sound.
        let in_vain = (said.heard_kept.iter())
            .filter(|(_, heard)| heard.again == Some(pai_msgs::ReadAgain::None));
        let mut wordless = said.wordless.iter().rev().chain(in_vain);
        let (_, heard) = wordless.find(|(_, heard)| heard.line == line)?;
        let heard = heard.clone();
        drop(said);
        Some(as_seen(&self.bus, heard))
    }

    fn when_heard(&self, verdict: &pai_msgs::CallVerdict, then: Box<dyn FnOnce() + Send>) -> bool {
        let Ok(mut said) = self.said.lock() else {
            return false;
        };
        said.read();
        let line = &verdict.line;
        let kept = said.heard_kept.iter().chain(&said.wordless);
        let here = kept.rev().any(|(_, heard)| heard.line == *line);
        if here {
            // They came as it was being asked.
            drop(said);
            then();
            return true;
        }
        let ended_us = verdict.ended_us.unwrap_or(verdict.at_us);
        let lost = said.over.contains(line) || said.newest_us > verdict.at_us;
        if lost || said.world.is_none() || ended_us < said.began_us {
            return false;
        }
        said.owed.push(Owed {
            line: line.clone(),
            at_us: verdict.at_us,
            then,
        });
        true
    }

    fn take_in(&self) {
        if let Ok(mut said) = self.said.lock() {
            said.read();
        }
    }

    fn forgot_all_us(&self) -> u64 {
        self.said.lock().map_or(u64::MAX, |said| said.forgot_all_us)
    }

    fn on_forget(&self) -> Option<Arc<tokio::sync::Notify>> {
        Some(self.said.lock().ok()?.on_forget.clone())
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

    fn thinking_found(&self, id: &str) -> Option<Value> {
        let found = lent(
            &self.found,
            || self.found_client(),
            |client| client.call(&crate::new_id("found"), &json!({"id": id}), RECALL_LIMIT),
        )?;
        found
            .inspect_err(|error| eprintln!("pai-mind: {id}: its pages can't be told: {error}"))
            .ok()
    }

    fn see(&self, since_us: u64, they_asked: bool) -> Result<crate::see::Seen, &'static str> {
        use crate::see::{FRAME, LONGEST, Seen, WITHIN, refused, why};
        use pai_msgs::camera_glimpse::{Glimpse, MOST_BYTES, NONE};
        let (id, asked) = (
            crate::new_id("see"),
            json!({"longest": LONGEST, "they_asked": they_asked}),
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
            Some(Err(error)) if error.to_string().contains(NONE) => Err(refused(
                self.world().as_ref(),
                self.consents().as_ref(),
                they_asked,
            )),
            _ => Err(why::AWAY),
        }?;
        // One from the way there. A camera that gives no newer one is told as none by the eyes, once
        // it is older than they give (`camera_glimpse::FRESH`).
        if seen.glimpse.at_us < since_us {
            std::thread::sleep(FRAME);
            return self.see(since_us, they_asked);
        }
        Ok(seen)
    }

    fn body_moves(&self) -> Option<bool> {
        let said = self.bus.latest(pai_msgs::BodyPosture::TOPIC).ok()??;
        let said = said
            .parse::<pai_msgs::BodyPosture>()
            .ok()
            .filter(|_| !said.expired)?;
        Some(said.moving)
    }

    fn area(&self) -> Option<String> {
        let set = self.set(|me| me.place, pai_msgs::SetupPlace::TOPIC);
        set.filter(|set| set.check().is_ok())?.name
    }

    fn character(&self) -> Option<String> {
        let set = self.set(|me| me.character, pai_msgs::SetupCharacter::TOPIC);
        set?.told()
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
            status::SETTINGS => {
                let mut told = status::settings(
                    self.volume().as_ref(),
                    self.set(|me| me.language, pai_msgs::SetupLanguage::TOPIC)
                        .as_ref(),
                    self.set(|me| me.voice, pai_msgs::SetupVoice::TOPIC)
                        .as_ref(),
                    self.open(),
                    self.consents().as_ref(),
                );
                told[pai_msgs::QUIET_AT_NIGHT] = quiet_at_night(pai_local_time::quiet_setting());
                told
            }
            status::COMPUTER => self
                .with_computers(status::WITHIN, |answer| match answer {
                    Ok(answer) => status::computer(&answer),
                    Err(error) => status::none(unread(&error)),
                })
                .unwrap_or_else(|| status::none(why::AWAY)),
            _ => status::none(why::UNKNOWN),
        }
    }

    fn places(&self) -> Vec<String> {
        self.places_taking().0
    }

    /// The places from one `tasks/targets` answer, and whether an agent can take work now: the lamp's
    /// own default engine ready (`tasks/engines`), or a computer of theirs online with an agent there.
    /// Work that names no place goes to a remote default first (`pai-tasks`' `goes_to`), so with one set
    /// the lamp's own engine doesn't count: that computer takes it, or another one they can name.
    fn places_taking(&self) -> (Vec<String>, bool) {
        let engines = self.kept::<pai_msgs::TaskEngines>(pai_msgs::TaskEngines::TOPIC);
        let own = engines
            .filter(|engines| engines.check().is_ok())
            .is_some_and(|engines| {
                (engines.engines.iter())
                    .any(|one| one.ready && engines.default.as_deref() == Some(one.engine.as_str()))
            });
        // As the skills' list: late is answered without it.
        self.with_computers(BRIEF_LIMIT, |answer| {
            answer.map_or_else(
                |_| (Vec::new(), own),
                |answer| {
                    let own = own && answer["remote_default"]["computer"].is_null();
                    let computers = pai_msgs::computers(&answer);
                    let on = |computer: &pai_msgs::Computer<'_>| {
                        computer.online == Some(true) && !computer.agents.is_empty()
                    };
                    (
                        pai_msgs::places(&computers),
                        own || computers.iter().any(on),
                    )
                },
            )
        })
        .unwrap_or((Vec::new(), own))
    }

    fn work_looks(&self) -> Option<pai_msgs::TaskStatus> {
        self.fact::<pai_msgs::TaskStatus>("agents", pai_msgs::TaskStatus::TOPIC)
            .filter(|status| status.check().is_ok())
    }

    fn agent(&self) -> Option<String> {
        let engines = self.kept::<pai_msgs::TaskEngines>(pai_msgs::TaskEngines::TOPIC);
        engines.filter(|engines| engines.check().is_ok())?.default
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

    /// Asked anew only once the skills have changed, so a line waits for it once.
    fn skills_listed(&self) -> Listed {
        self.listed()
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
        let why = match asked.of_a_line {
            true => Recalling::ForTheLine,
            false => Recalling::ForAMoment,
        };
        // Refused, away or late: answered without it.
        let mut found = self
            .found_for(asked, why, RECALL_LIMIT, so_far)
            .unwrap_or_default();
        found.lines.splice(0..0, ahead);
        found
    }

    fn think_back(&self, asked: &Asked) -> Result<Found, &'static str> {
        self.found_for(asked, Recalling::ThinkingBack, THINK_WITHIN, &|_| ())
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
        let had = pages.map_or_else(Remembered::default, |mut pages| {
            pages.told(person, forgot_us, ask)
        });
        if let Some(beside) = &self.beside {
            beside.took(person, &had);
        }
        had
    }
}

/// Only a duration from the second reply belongs in the journal. An older memory,
/// an untimed backend or a missing reply tells us nothing about the wait.
fn vector_wait_us(reply: Option<&Value>) -> String {
    reply
        .and_then(|value| value["vector_wait_us"].as_u64())
        .map_or_else(|| "unavailable".to_owned(), |us| us.to_string())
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
        recalling: Recalling,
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
            so_far(found(by_words, now, recalling));
        }
        let words_took = began.elapsed();
        let whole = told(&ask, within.saturating_sub(words_took));
        // Past its time the answer goes on with what the words find, and nothing said so: a third of
        // the questions of 26 December waited that long. Times only, never the words.
        if by_words.is_some() {
            let second = match &whole {
                Ok(reply) if reply["ok"] != false => "there",
                Ok(_) => "refused",
                Err(_) => "not there",
            };
            eprintln!(
                "pai-mind: memory for {}: by words {} ms, second answer {second} after {} ms, vector_wait_us={}",
                asked.line,
                words_took.as_millis(),
                began.elapsed().as_millis(),
                vector_wait_us(whole.as_ref().ok())
            );
        }
        let reply = match (whole, by_words) {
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
        Ok(found(&reply, now, recalling))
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
                // In the model's own words, for a move the lamp may not have. No code, it is left out
                // here, and the decision isn't lost with it: nobody would hear that it answered.
                setting: act.setting.clone().filter(|set| pai_msgs::is_code(set)),
                looked_back: act.looked_back,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(MindDecision {
        id: decision.id.clone(),
        cause,
        cause_id: decision.cause_id.clone(),
        also: decision.also.clone(),
        acts,
        // A name the contract has no letters for is left out, and the decision isn't lost with it.
        models: (decision.models.iter())
            .filter(|model| pai_msgs::own_model::fits_model(model))
            .cloned()
            .collect(),
        said: decision.said,
        says: decision.says.clone(),
        quiet: decision.quiet.clone(),
        withheld: decision.withheld,
        over: decision.over,
        about: decision.about.as_ref().map(|about| about.ask.clone()),
        taken_up: decision.about.as_ref().and_then(|about| about.taken_up),
    })
}

/// `mind/decision` and `talk/state` on the bus.
pub struct BusDecisions {
    publisher: Mutex<Publisher>,
    /// `talk/state`.
    talk: Mutex<Publisher>,
}

/// The last `talk/state` a mind before this one said, however old: the bus is empty when the lamp
/// starts. Read before [`BusDecisions::new`], whose mind says its own over it.
pub fn talk_before(bus: &Bus) -> Option<pai_msgs::TalkState> {
    let message = bus.latest(pai_msgs::TalkState::TOPIC).ok()??;
    let talk = message.parse::<pai_msgs::TalkState>().ok()?;
    talk.check().is_ok().then_some(talk)
}

impl BusDecisions {
    pub fn new(bus: &Bus) -> io::Result<Self> {
        let declaration = pai_msgs::MindDecision::declaration();
        let mut publisher = bus.publisher_declared(DECISION_TOPIC, &declaration, SOURCE)?;
        let said = pai_msgs::TalkState::declaration();
        let mut talk = bus.publisher_declared(pai_msgs::TalkState::TOPIC, &said, SOURCE)?;
        if crate::clock::other() {
            // Its stamps are that clock's, so a reader on it judges them by it.
            publisher.stamp_monotonic_clock();
            talk.stamp_monotonic_clock();
        }
        Ok(Self {
            publisher: Mutex::new(publisher),
            talk: Mutex::new(talk),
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
    fn talk(&self, talk: &pai_msgs::TalkState) {
        let said = talk.check().map_err(|error| error.to_string());
        let said = said.and_then(|()| {
            let mut out = self.talk.lock().map_err(|error| error.to_string())?;
            out.publish_json(talk.at_us, talk)
                .map_err(|error| error.to_string())
        });
        if let Err(why) = said {
            eprintln!("pai-mind: {} not said: {why}", pai_msgs::TalkState::TOPIC);
        }
    }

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

    /// Touched in its sleep and spoken to, it may answer (contract 0.470), and what it would say by itself waits for the morning:
    /// news told while two people talk beside a sleeping lamp would wake somebody (Reviewer 4, #13038).
    #[test]
    fn asleep_it_says_nothing_by_itself_though_it_may_answer() {
        use pai_msgs::{GateMaySay, GateSenses, MaySay};
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path().join("bus")).unwrap();
        let senses = BusSenses::reading(bus.clone(), bus.clone());
        assert_eq!(senses.may_say().may, MaySay::Nothing, "nobody has said");
        let mut says =
            (bus.publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate"))
                .unwrap();
        let mut gate =
            (bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate"))
                .unwrap();
        for (open, why, may, by_itself) in [
            (
                false,
                Some(GateSenses::PUT_TO_SLEEP),
                MaySay::Set,
                MaySay::Set,
            ),
            (true, Some(GateSenses::TOUCHED), MaySay::Set, MaySay::Set),
            (true, Some(GateSenses::TOUCHED), MaySay::All, MaySay::Set),
            (true, None, MaySay::All, MaySay::All),
            (false, Some("slide"), MaySay::Nothing, MaySay::Nothing),
            // The gate stops in the middle of somebody's line, and what it said last of the saying still holds (Bus, #13038).
            (false, Some("gate_stopping"), MaySay::All, MaySay::Set),
        ] {
            let now = pai_bus::monotonic_us();
            says.publish_json(now, &GateMaySay::of(may)).unwrap();
            let word = GateSenses {
                open,
                why: why.map(str::to_owned),
                name: false,
            };
            gate.publish_json(now, &word).unwrap();
            assert_eq!(senses.may_say().may, by_itself, "{word:?} {may:?}");
            assert_eq!(senses.open(), open);
        }
    }

    /// An answer longer than the world's last picture of it is good for would be broken off in the middle (played, 31 Dec).
    #[test]
    fn an_answer_the_voice_has_is_still_there_while_the_world_is_silent() {
        use pai_msgs::VoiceNow;
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path().join("bus")).unwrap();
        let senses = BusSenses::reading(bus.clone(), bus.clone());
        let mut voice =
            (bus.publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "voice")).unwrap();
        let kind = pai_bus::Declaration::new("pai_msgs/WorldState", 1, pai_bus::Kind::Latest);
        let mut world = (bus.publisher_declared(WORLD_TOPIC, &kind, "world")).unwrap();
        let now_us = pai_bus::monotonic_us().max(20_000_000);
        let old_us = now_us.saturating_sub(VoiceNow::GOOD_FOR.as_micros() as u64 * 2);
        let has = |line: &str, at_us: u64| json!({"answers": line, "at_us": at_us});
        // The world stopped a while ago, and the voice goes on.
        let told = json!({"signals": {"voice": has("l-1", old_us)}});
        world.publish_json(old_us, &told).unwrap();
        assert!(!senses.voice_has("l-1"), "the voice is gone as well");
        voice.publish_json(now_us, &has("l-1", now_us)).unwrap();
        assert!(senses.voice_has("l-1"));
        // Where the world tells, it is the world's word.
        let told = json!({"signals": {"voice": has("l-2", now_us)}});
        world.publish_json(now_us, &told).unwrap();
        assert!(senses.voice_has("l-2") && !senses.voice_has("l-1"));
    }

    #[test]
    fn vector_wait_is_a_duration_or_unavailable() {
        assert_eq!(vector_wait_us(None), "unavailable");
        assert_eq!(vector_wait_us(Some(&json!({"ok":true}))), "unavailable");
        assert_eq!(
            vector_wait_us(Some(&json!({"vector_wait_us":"words"}))),
            "unavailable"
        );
        assert_eq!(vector_wait_us(Some(&json!({"vector_wait_us":0}))), "0");
        let reply = json!({"ok":true, "entries":[], "vector_wait_us":2345});
        assert_eq!(vector_wait_us(Some(&reply)), "2345");
        assert_eq!(
            found(&reply, None, Recalling::ThinkingBack),
            Found::default()
        );
    }
}
