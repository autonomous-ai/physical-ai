//! The thinking half's own loop (`docs/thought.md`), beside the talking half in one program: it reads
//! the world and the lines heard from the bus, steps with the model the settings file reaches, and
//! publishes each step's record on `thought/step`. Without settings it runs and never steps.
//! Its journal lines begin `pai-thought:`, the name its topics and its line in the door have too.
use crate::model::{ChatModel, Model, Unset};
use crate::think::describe::{Describer, Ended};
use crate::think::moment::{self, Moments};
use crate::think::rest::Keeper;
use crate::think::seen::SeenDay;
use crate::think::stream::{self, DEFAULT_OPENING, Fresh, Out, Stream, View, cause_name};
use crate::think::thinking::{Known, Thinking};
use crate::think::{door, route};
use pai_bus::{Bus, Message, Subscriber};
use pai_ipc::day_record::DayRecord;
use pai_msgs::memory_moment;
use pai_msgs::{
    ActRequest, Actor, CallVerdict, HearingLine, LearnNote, MemoryPages, Online, RobotOutcome,
    SaidLine, SkillsChanged, ThoughtListening, ThoughtStep, Went, WorldEvent, WorldEventKind,
    WorldState,
};
use serde_json::Value;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Its name on the bus, as a publisher and a subscriber (the bus takes `[a-z][a-z0-9_]`).
pub const SOURCE: &str = "thought";
/// How often the stream looks.
const TICK: Duration = Duration::from_millis(50);
/// The most messages taken from one topic in one look.
const MOST_AT_ONCE: usize = 64;
/// How often the publisher says it is there when no step comes (asleep, offline).
const ALIVE_EVERY_US: u64 = 1_000_000;

/// What the thinking half is started with, from the program's own options.
#[derive(Clone, Debug)]
pub struct Options {
    pub bus_root: PathBuf,
    /// The voice's settings, with the model's address and the key's file.
    pub second_config: Option<PathBuf>,
    /// The key in place of the file the settings name (the unit's credential on a lamp).
    pub key_file: Option<PathBuf>,
    /// The owner's door.
    pub models: PathBuf,
    /// The files of the conversation's opening, in order; none: the built-in one.
    pub openings: Vec<PathBuf>,
    /// Where the day's descriptions of what it saw are kept; none: none are written.
    pub seen_dir: Option<PathBuf>,
    /// How many pictures a moment shows when something moves or someone speaks.
    pub pictures: usize,
}

/// The opening: the files in order, or the built-in one.
fn opening(files: &[PathBuf]) -> Result<String, String> {
    if files.is_empty() {
        return Ok(DEFAULT_OPENING.to_owned());
    }
    let mut parts = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("opening {}: {error}", file.display()))?;
        parts.push(text.trim().to_owned());
    }
    Ok(parts.join("\n\n"))
}

/// `opening` with the day's parts memory gives now (piece 13), said in the journal by which
/// parts it holds, never their words.
fn opening_with_day(bus: &Bus, opening: &str) -> (String, crate::think::day::Day) {
    let day = crate::think::day::ask(bus, SOURCE, &mut |line| eprintln!("pai-thought: {line}"));
    told_day(&day);
    (
        crate::think::day::with_day(opening, day.told().as_deref()),
        day,
    )
}

/// Which day's parts the opening holds, in the journal: never their words.
fn told_day(day: &crate::think::day::Day) {
    eprintln!(
        "pai-thought: the opening holds the person's page: {}; yesterday's page: {}",
        if day.person.trim().is_empty() {
            "no"
        } else {
            "yes"
        },
        day.yesterday.as_ref().map_or("no", |(day, _)| day.as_str()),
    );
}

/// Hands a kept moment to memory, and says in the journal whether it was taken: never its words.
fn hand_over(bus: &Bus, ready: &moment::Ready) -> Result<(), String> {
    let handed = pai_bus::service::Client::new_private_from(
        bus,
        memory_moment::SERVICE,
        memory_moment::TYPE,
        SOURCE,
        memory_moment::SERVER,
    )
    .map_err(|error| format!("memory can't be asked: {}", error.kind()))
    .and_then(|mut client| moment::hand(&mut client, ready));
    let id = &ready.id;
    match &handed {
        Ok(()) => eprintln!("pai-thought: step {id}: its moment and picture are kept"),
        Err(why) => eprintln!("pai-thought: step {id}: its moment not kept: {why}"),
    }
    handed
}

/// How long the stream waits at its start for `pai-skills` to give the skills' list.
const SKILLS_WAIT: Duration = Duration::from_secs(5);

/// The opening with the skills' list closing it, after the record: none adds nothing.
fn with_skills(opening: &str, skills: Option<&str>) -> String {
    match skills {
        Some(skills) => format!("{opening}\n\n{skills}"),
        None => opening.to_owned(),
    }
}

/// The skills on the lamp, for the opening: asked of `pai-skills` (`skills/brief` with `all`,
/// contract 0.33) on the host's clock, until it answers or `wait` passes (one ask for none).
/// `Ok(None)`: it answered with no skill. `Err`: it gave no answer, and the opening goes without
/// for now, saying nothing it doesn't know.
fn skills_listed(bus: &Bus, wait: Duration) -> Result<Option<String>, String> {
    let body = serde_json::json!({"skill": "", "all": true});
    let until = std::time::Instant::now() + wait;
    let reply = loop {
        let asked = pai_bus::service::Client::new_private(
            bus,
            pai_msgs::SkillsBriefRequest::SERVICE,
            pai_msgs::SkillsBriefRequest::STEM,
            SOURCE,
        )
        .and_then(|mut client| {
            client.call(
                // Its own each time: a server answers an id it knows with what it answered then.
                &format!("skills-list-{}", pai_bus::monotonic_us()),
                &body,
                Duration::from_secs(1),
            )
        });
        match asked {
            Ok(reply) => break reply,
            Err(why) if std::time::Instant::now() >= until => return Err(why.to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    let told = skills_told(&reply);
    if told.is_none() {
        eprintln!("pai-thought: the skills' list is empty");
    }
    Ok(told)
}

/// The skills' list as the opening tells it, one line a skill, from `skills/brief`'s reply
/// (`{skills: [{skill, does, on, takes}]}`). None for none.
fn skills_told(reply: &Value) -> Option<String> {
    let mut lines = Vec::new();
    for listed in reply["skills"].as_array()? {
        let (Some(skill), Some(does)) = (listed["skill"].as_str(), listed["does"].as_str()) else {
            continue;
        };
        let steps: Vec<&str> = listed["on"]
            .as_array()
            .map(|on| on.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut line = format!("- {skill}: {does}");
        if !steps.is_empty() {
            line.push_str(&format!(" Steps: {}.", steps.join(", ")));
        }
        for takes in listed["takes"].as_array().into_iter().flatten() {
            let (Some(name), Some(about)) = (takes["name"].as_str(), takes["about"].as_str())
            else {
                continue;
            };
            let values: Vec<&str> = takes["one_of"]
                .as_array()
                .map(|one_of| one_of.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let values = if values.is_empty() {
                "true or false".to_owned()
            } else {
                values.join(", ")
            };
            line.push_str(&format!(" Takes `{name}` ({values}): {about}"));
        }
        lines.push(line);
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "The skills on this lamp. A skill runs only when a step asks for it: an action of kind \
         skill names it in `what`, for one with steps `args.on` names the step, and what a skill \
         takes goes in `args` by its name.\n{}",
        lines.join("\n")
    ))
}

/// What is waiting on `subscriber`, without waiting.
fn take(subscriber: &mut Subscriber) -> Vec<Message> {
    let mut taken = Vec::new();
    while taken.len() < MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => taken.push(message),
            _ => break,
        }
    }
    taken
}

/// A value's name as its JSON writes it (`arrived`, `to_me`), or nothing.
fn named(value: &impl serde::Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        Ok(Value::Null) | Err(_) => String::new(),
        Ok(other) => other.to_string(),
    }
}

fn event_told(event: &WorldEvent) -> String {
    let kind = named(&event.kind);
    match &event.r#ref {
        Some(reference) => format!("{kind} ({reference})"),
        None => kind,
    }
}

/// How an act ended, whichever part's, and one that never began too: told in every moment, once,
/// with what came of it.
/// `run` marks this start's own steps, so an ask that was the model's own is told as that. Of any
/// other nothing is said: a talk of its own that was said ends under the voice's id.
fn outcome_told(outcome: &RobotOutcome, run: &str, now_us: u64, fresh: &mut Fresh) {
    // What was said is told by its words (`voice/line`), cut short or not.
    if outcome.who == Actor::Voice && matches!(outcome.outcome, Went::Did | Went::Cut) {
        return;
    }
    let mut went = named(&outcome.outcome);
    if let Some(why) = &outcome.why {
        went.push_str(&format!(", {why}"));
    }
    if let Some(by) = &outcome.by {
        went.push_str(&format!(", by {by}"));
    }
    // Of a skill's run: what of it wasn't done, so "danced, without its light" isn't told as danced.
    for step in &outcome.undone {
        went.push_str(&format!(
            "; its {} {}, {}",
            step.what,
            named(&step.outcome),
            step.why
        ));
    }
    let what = outcome.what.clone();
    let own = outcome.ask.starts_with(&format!("{run}-"));
    if own {
        went.push_str(", your ask");
    }
    fresh.did.push(stream::Did {
        at_us: now_us,
        ask: outcome.ask.clone(),
        what,
        went,
    });
}

/// A heard line as the stream takes it ([`line_told`]).
struct Told {
    id: String,
    told: String,
    /// Its words, as the moments after it tell them, if it had any.
    heard: Option<stream::Heard>,
    /// Its words are of self-harm (contract 0.121).
    care: bool,
}

/// A heard line as the moment tells it: every field `hearing/line` carries (its id, who, and the
/// words and how they sounded once piece 4 adds them), its times left out. Whether it called the
/// lamp is `pai-call`'s word, which the stream puts in as it tells the line. The voice's own "not
/// called" says only that it heard no name and felt no touch, and is left out: the model, told it
/// of a line it is itself to judge, would read a no that nobody has said. Whether someone was turned to the lamp as it was said is told
/// in words of its own.
fn line_told(message: &Message, now_us: u64) -> Option<Told> {
    let line: HearingLine = message.parse().ok()?;
    if line.check().is_err() || !line.r#final {
        return None;
    }
    let mut told = message.json().ok()?;
    let fields = told.as_object_mut()?;
    // Its `face` is an id for programs, as the times are.
    for not_told in ["start_us", "end_us", "at_us", "final", "face"] {
        fields.remove(not_told);
    }
    if !line.called.open {
        fields.remove("called");
    }
    if fields.remove("faced").is_some() && line.faced {
        fields.insert(stream::TURNED_TO_YOU.to_owned(), true.into());
    }
    let heard = line.words.map(|text| stream::Heard {
        at_us: now_us,
        line: line.line.clone(),
        text,
        // Its own `called` says only a name, a touch or typed: the rest is `pai-call`'s to say.
        to_lamp: line.called.open.then_some(true),
    });
    Some(Told {
        id: line.line,
        told: told.to_string(),
        heard,
        care: line.care,
    })
}

/// The most line ids kept to know one said again.
const LINES_KNOWN: usize = 32;

/// Whether the line `id` is told now for the first time, by `known`, the ids
/// told, newest last. The voice says a line again when `pai-call` comes back
/// and never settled it (contract 0.114): the person said it once.
fn first_told(known: &mut std::collections::VecDeque<String>, id: &str) -> bool {
    if known.iter().any(|told| told == id) {
        return false;
    }
    known.push_back(id.to_owned());
    while known.len() > LINES_KNOWN {
        known.pop_front();
    }
    true
}

/// The newest kept value on `topic`, while it hasn't run out.
fn fresh_latest(bus: &Bus, topic: &str) -> Option<Value> {
    bus.latest(topic)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| message.json().ok())
}

/// The view from the newest world state, the online word and the one sleep rule ([`Keeper`]).
fn view(bus: &Bus, asleep: bool, known: &mut Known) -> View {
    let world = fresh_latest(bus, WorldState::TOPIC);
    let online = bus
        .latest(Online::TOPIC)
        .ok()
        .flatten()
        .and_then(|message| message.parse::<Online>().ok())
        .and_then(|online| online.online);
    (known.asleep, known.online, known.world) = (asleep, online, world.is_some());
    let mut view = stream::view(world.as_ref(), online, Some(asleep));
    let act = fresh_latest(bus, pai_msgs::ActNow::TOPIC)
        .and_then(|act| serde_json::from_value::<pai_msgs::ActNow>(act).ok());
    if let Some(act) = act.filter(|act| act.check().is_ok()) {
        view.now.chosen(&act);
        view.now.waits(&act);
    }
    view.now.sits = fresh_latest(bus, pai_msgs::BodyNow::TOPIC)
        .and_then(|body| serde_json::from_value::<pai_msgs::BodyNow>(body).ok())
        .filter(|body| body.check().is_ok())
        .and_then(|body| body.sits_since_us);
    view
}

/// This start's mark in every step's id: the boot's id, short, and the wall clock in
/// milliseconds, so ids don't repeat across restarts even before the clock is set.
fn run_mark(boot: &str, wall_ms: u64) -> String {
    let boot: String = boot
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect();
    if boot.is_empty() {
        wall_ms.to_string()
    } else {
        format!("{boot}-{wall_ms}")
    }
}

/// The start's one-line chat: its whole answer, or why there was none.
async fn first_chat(chat: &ChatModel) -> Result<(), String> {
    let mut pieces = chat.ask(route::first_ask());
    let ask = async {
        while let Some(piece) = pieces.recv().await {
            match piece {
                crate::model::Piece::Done => return Ok(()),
                crate::model::Piece::Failed(why) => return Err(why),
                crate::model::Piece::UsageLimit(_) => {
                    return Err(crate::model::USAGE_LIMIT_WHY.to_owned());
                }
                _ => {}
            }
        }
        Err("cut".to_owned())
    };
    tokio::time::timeout(stream::STEP_WITHIN, ask)
        .await
        .unwrap_or_else(|_| Err("no whole answer in time".to_owned()))
}

/// The stream's line in the door, with where it came from. With no line there is no model to ask,
/// and the start says so.
fn door_line(models: &Path) -> Result<(door::Line, String), String> {
    door::line(door::PROGRAM, models)?.ok_or_else(|| {
        format!(
            "no line for {} in the door (the robot's, or {}): no model to ask",
            door::PROGRAM,
            models.display()
        )
    })
}

/// How long after the thinking ended it begins again: what systemd waits before it starts a program
/// again (`RestartSec`), as it did for this one.
pub const AGAIN: Duration = Duration::from_secs(5);

/// Keeps the thinking going beside the talking: `begin` makes a thinker and `think` runs it until
/// it ends, by an error or a panic, and then it begins again. The talking half never hears of it.
/// `log` is told why each time it ended, and once why it can't begin while that stays the same.
pub fn keep<T>(
    mut begin: impl FnMut() -> Result<T, String>,
    mut think: impl FnMut(T) -> Result<Infallible, String>,
    again: Duration,
    log: impl Fn(&str),
) -> ! {
    let mut cannot = None;
    loop {
        match caught(&mut begin) {
            Ok(thinker) => {
                cannot = None;
                let Err(why) = caught(|| think(thinker));
                log(&format!(
                    "its thinking ended, it still answers, and thinks again in {} s: {why}",
                    again.as_secs()
                ));
            }
            Err(why) => {
                if cannot.as_ref() != Some(&why) {
                    log(&format!("it answers and doesn't think: {why}"));
                    cannot = Some(why);
                }
            }
        }
        std::thread::sleep(again);
    }
}

/// `work`, with a panic as an error. What it held is dropped as it unwinds, and nothing of it is
/// used again.
fn caught<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("it panicked".to_owned()))
}

/// The thinking half, its opening read and its model known, not begun.
pub struct Thinker {
    opening: String,
    chat: Option<ChatModel>,
    options: Options,
}

impl Thinker {
    /// From the program's options. An error is one of its settings, before anything runs.
    pub fn new(options: Options) -> Result<Self, String> {
        let opening = opening(&options.openings)?;
        let chat = match &options.second_config {
            Some(path) => {
                let (line, from) = door_line(&options.models)?;
                let (made, path) = route::chat(path, options.key_file.as_deref(), &line)
                    .map_err(|error| error.to_string())?;
                eprintln!(
                    "pai-thought: the stream's model is {} on {path} ({from})",
                    made.told()
                );
                Some(made)
            }
            None => {
                eprintln!("pai-thought: no --second-config: it never steps");
                None
            }
        };
        Ok(Self {
            opening,
            chat,
            options,
        })
    }

    /// Thinks for as long as the program runs. `bus` carries the topics, on the scene's clock when
    /// the program runs on one; `asks` is the same bus on the host's clock, where every ask stays.
    /// Returns only with why it can't go on.
    pub fn run(self, bus: Bus, asks: Bus) -> Result<Infallible, String> {
        think(self, bus, asks)
    }
}

fn think(thinker: Thinker, bus: Bus, asks: Bus) -> Result<Infallible, String> {
    let Thinker {
        opening,
        chat,
        options,
    } = thinker;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))?;
    let asked_model = chat.as_ref().map(ChatModel::told).unwrap_or_default();
    let model: Arc<dyn Model> = match &chat {
        Some(chat) => Arc::new(chat.clone()),
        None => Arc::new(Unset),
    };
    let stepping = chat.is_some();
    // The skills' list (piece 12), asked on the host's clock as every ask is: it closes the opening, after the record, and a forget keeps it.
    let skills = skills_listed(&asks, SKILLS_WAIT);
    if let Err(why) = &skills {
        eprintln!(
            "pai-thought: the skills' list not given yet: {why}; asked once pai-skills is up"
        );
    }
    let skills = skills.ok().flatten();
    let on_a_scene = crate::clock::other();
    // The one sleep rule and the feeling held, before anything that may wait: they need no model.
    let rest = Keeper::start(&bus, SOURCE, on_a_scene, crate::clock::now_us)?;
    // The day's parts (piece 13): the person's page and yesterday's, from memory, between the
    // manners and the record. None is an opening without them.
    let mut base_opening = with_skills(&opening, skills.as_deref());
    let opening_alone = opening;
    let (opening, first_day) = opening_with_day(&asks, &base_opening);
    // What the opening holds of the day now, for a skills' list that comes late.
    let mut day_told = first_day.told();
    // The routines on the person's page (the night's tidy's `## Routines`), so each moment can say
    // which is due now; they follow the page as memory gives it again.
    let mut routines = crate::think::day::routines(&first_day.person);
    let mut skills_had = crate::think::day::Follow::<(String, u64)>::new();
    type Skills = Result<Option<String>, String>;
    let mut skills_asking: Option<((String, u64), tokio::task::JoinHandle<Skills>)> = None;
    // The camera's newest picture, asked on a thread of its own while awake (the product owner:
    // stream images to Qwen 4 every few seconds; #12667's `camera/glimpse`).
    let mut glimpses = crate::think::glimpse::Glimpses::start(options.bus_root.clone(), SOURCE);
    // Pictures go only while the camera may be open, as the voice says it to the eyes.
    let mut permits = crate::think::glimpse::permits(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::CameraPermit::TOPIC))?;
    let mut permit = crate::think::glimpse::Permit::default();
    let mut eyes_were_open = false;
    let mut seen_said = std::time::Instant::now();
    // Memory and the skills are asked again in the background when they say that what they gave
    // changed (`memory/pages`, `skills/changed`, contract 0.115), which each says from its start,
    // so an opening made before they were up gets its pages and its list too.
    let (mut pages_said, mut skills_said) = crate::think::day::counts(&asks, SOURCE)
        .map_err(|error| format!("what changed: {error}"))?;
    let mut pages_had = crate::think::day::Follow::<crate::think::day::PagesMark>::new();
    let mut told_now = crate::think::day::Told::new(&first_day);
    type Asking = tokio::task::JoinHandle<crate::think::day::Day>;
    let mut asking: Option<(crate::think::day::PagesMark, Asking)> = None;
    // A forget in memory, of everything or of one thing (`memory/forgot`, `memory/forgot_one`, from
    // `pai-memory` alone): the pages are asked again, which now finds none of what was forgotten, and
    // the conversation starts afresh.
    let mut forgets = crate::think::day::forgets(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::MemoryForgot::TOPIC))?;
    let mut forgets_one = crate::think::day::forgets_one(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::MemoryForgotOne::TOPIC))?;
    let subscribe = |topic: &str, kind: &str| {
        bus.subscribe_typed(topic, SOURCE, kind)
            .map_err(|error| format!("{topic}: {error}"))
    };
    let mut events = subscribe(WorldEvent::TOPIC, WorldEvent::TYPE)?;
    let mut lines = subscribe(HearingLine::TOPIC, HearingLine::TYPE)?;
    let mut lines_known = std::collections::VecDeque::new();
    // The lines heard before the last forget: a reply to one may name what was forgotten, so it goes
    // with its line (contract 0.108).
    let mut lines_forgotten = std::collections::VecDeque::<String>::new();
    // Whether each line called the lamp, as `pai-call` judged it: the line itself goes out before
    // (contract 0.114).
    let mut verdicts = subscribe(CallVerdict::TOPIC, CallVerdict::TYPE)?;
    // What the lamp itself said, as the voice plays it: told in each moment for ten minutes, so
    // the stream doesn't say it again (the PM's 11:53 on #12464).
    let mut said = subscribe(SaidLine::TOPIC, SaidLine::TYPE)?;
    // What the body and the light did, for each moment's last minute (the PM's 12:25 on #12464).
    let mut outcomes = subscribe(RobotOutcome::TOPIC, RobotOutcome::TYPE)?;
    // What people did just after the lamp's acts (the PM's 13:35 on #12464, item 4).
    let mut notes = subscribe(LearnNote::TOPIC, LearnNote::TYPE)?;
    let mut out = bus
        .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", ThoughtStep::TOPIC))?;
    // The step's acts, for `pai-act`, the one that carries them out (the design's row 19).
    let mut acts = bus
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", ActRequest::TOPIC))?;
    // Whether a line was for the lamp, for `pai-call`: no words, beside the record.
    let mut listening = bus
        .publisher_declared(
            ThoughtListening::TOPIC,
            &ThoughtListening::declaration(),
            SOURCE,
        )
        .map_err(|error| format!("{}: {error}", ThoughtListening::TOPIC))?;
    // Whether it can think, for `pai-act`: a lamp nobody can think for folds once nobody is there.
    let mut thinks = bus
        .publisher_declared(
            pai_msgs::ThoughtNow::TOPIC,
            &pai_msgs::ThoughtNow::declaration(),
            SOURCE,
        )
        .map_err(|error| format!("{}: {error}", pai_msgs::ThoughtNow::TOPIC))?;
    // What it attends to when nothing asks for the head: no words, beside the record.
    let mut attends = bus
        .publisher_declared(
            pai_msgs::ThoughtAttends::TOPIC,
            &pai_msgs::ThoughtAttends::declaration(),
            SOURCE,
        )
        .map_err(|error| format!("{}: {error}", pai_msgs::ThoughtAttends::TOPIC))?;
    if on_a_scene {
        out.stamp_monotonic_clock();
        listening.stamp_monotonic_clock();
        thinks.stamp_monotonic_clock();
        attends.stamp_monotonic_clock();
        acts.stamp_monotonic_clock();
    }
    eprintln!("pai-thought: started, a step on thought/step as soon as the last ends while awake");
    runtime.block_on(async {
        let mut thinking = Thinking::default();
        let mut attending = crate::think::attends::Attending::default();
        if let Some(chat) = &chat {
            // A real chat on the stream's own route, not the service's model list: a route or
            // a field it refuses shows here, before any step (#11876 c7968944048).
            let began = std::time::Instant::now();
            match first_chat(chat).await {
                // The line the switch's check reads, as before, now said of a real chat.
                Ok(()) => eprintln!(
                    "pai-thought: its model answers (HTTP 200): a chat in {} ms",
                    began.elapsed().as_millis()
                ),
                Err(why) => {
                    thinking.asked(false);
                    eprintln!("pai-thought: its model can't be reached: {why}");
                }
            }
        }
        let run = run_mark(
            &crate::clock::boot_id(),
            crate::clock::wall_ms().unwrap_or_default(),
        );
        let mut stream = Stream::new(Arc::clone(&model), opening)
            .marked(&run)
            .showing(options.pictures);
        // The lamp's zone, followed as setup changes it (`/etc/localtime`), so each moment says
        // the time. No zone, no time told: the stream thinks on without it.
        let zone = match pai_local_time::LocalTime::zone("system") {
            Ok(zone) => Some(zone),
            Err(error) => {
                eprintln!("pai-thought: no local time for the moments: {error}");
                None
            }
        };
        // What it sees, written down fully beside the steps and kept for a day (the PM's 23:49 on
        // #12464, point 5). A store that can't be opened leaves the stream as it is without one.
        let mut seen = options.seen_dir.as_deref().and_then(|dir| {
            SeenDay::open(dir, crate::clock::wall_ms()?)
                .inspect_err(|error| eprintln!("pai-thought: the day's descriptions: {error}"))
                .ok()
        });
        // What each step was given and answered, handed to memory to keep for a day (contract 0.124).
        match DayRecord::open(&asks, SOURCE, |line| eprintln!("pai-thought: {line}")) {
            Ok(record) => stream = stream.recorded(record, &asked_model),
            Err(error) => eprintln!("pai-thought: the day's record: {error}"),
        }
        let mut describer = Describer::new(Arc::clone(&model));
        // What the last step said it felt, for the day's descriptions.
        let mut mood = None;
        // A moment its model keeps for good, with its picture, handed to memory off this loop.
        let mut moments = Moments::new(Arc::clone(&model));
        let mut handing: Option<tokio::task::JoinHandle<()>> = None;
        let (came_in, came) = std::sync::mpsc::channel();
        // The rule's wakes: a fresh conversation on each.
        let mut waking = stream::Waking::default();
        let mut alive_us: Option<u64> = None;
        let mut known = Known { model: stepping, ..Known::default() };
        loop {
            tokio::time::sleep(TICK).await;
            if rest.ended() {
                return Err("the sleep rule stopped".to_owned());
            }
            let now = crate::clock::now_us();
            let mut fresh = Fresh::default();
            for message in take(&mut events) {
                if let Ok(event) = message.parse::<WorldEvent>()
                    && event.check().is_ok()
                {
                    // Only ten kinds start a step (contract 0.47, 0.101, 0.106): the rest is told in the next
                    // one. Not the lamp's own doing (a step's nod ends in an outcome, which would
                    // otherwise start the next step at once), and not the `talking`, `paused`
                    // and `conversation` every line in a busy room brings.
                    if event.kind == WorldEventKind::Outcome {
                        // Told below from `robot/outcome` itself, which says what and why.
                        continue;
                    }
                    if event.kind.is_of_a_line() {
                        fresh.once.push(event_told(&event));
                    }
                    if !event.kind.starts_a_step() {
                        fresh.own.push(event_told(&event));
                    } else {
                        if let Some(reference) = &event.r#ref {
                            fresh.cause_id = Some(reference.clone());
                        }
                        fresh.events.push(event_told(&event));
                    }
                }
            }
            // A line heard is told in the next step and starts none itself (#12464
            // c7972389981). One said by someone turned to the lamp has its own event above,
            // said after the line, so the step it starts has the line.
            for Told {
                id,
                told,
                heard,
                care,
            } in take(&mut lines)
                .iter()
                .filter_map(|line| line_told(line, now))
            {
                if !first_told(&mut lines_known, &id) {
                    continue;
                }
                fresh.worded |= heard.is_some();
                fresh.heard.extend(heard);
                fresh.lines.push(told);
                fresh.care |= care;
                fresh.line_ids.push(id);
            }
            for message in take(&mut verdicts) {
                if let Ok(verdict) = message.parse::<CallVerdict>()
                    && verdict.check().is_ok()
                {
                    fresh.judged(verdict);
                }
            }
            for message in take(&mut outcomes) {
                if let Ok(outcome) = message.parse::<RobotOutcome>()
                    && outcome.check().is_ok()
                {
                    outcome_told(&outcome, &run, now, &mut fresh);
                }
            }
            for message in take(&mut notes) {
                if let Ok(note) = message.parse::<LearnNote>()
                    && note.check().is_ok()
                {
                    fresh.learned.push(stream::Learned {
                        at_us: now,
                        after: note.after.clone(),
                        what: serde_json::to_value(note.what)
                            .ok()
                            .and_then(|what| what.as_str().map(str::to_owned))
                            .unwrap_or_default(),
                        within_ms: note.within_ms,
                    });
                }
            }
            for message in take(&mut said) {
                if let Ok(line) = message.parse::<SaidLine>()
                    && !line.text.trim().is_empty()
                    && !(line.answers.as_ref()).is_some_and(|of| lines_forgotten.contains(of))
                {
                    fresh.said.push(stream::Said::told(&line, now));
                }
            }
            // One thing's forget is as everything's here: the conversation may hold it anywhere, so
            // it all goes (the PM's yes, #12831, 24 Dec 14:47).
            let one_forgotten = !take(&mut forgets_one).is_empty();
            let all_forgotten = !take(&mut forgets).is_empty();
            if one_forgotten || all_forgotten {
                eprintln!("pai-thought: memory forgot: the conversation starts afresh");
                // What was said before the forget goes: this look's, and what is queued now,
                // before memory is asked again (up to a second). What comes during that ask
                // came after the forget, and is told (it was let go too, 4 in 25 runs on Mac 2:
                // Hearing c7980080532, Reviewer 4's P3 on #12525).
                fresh = Fresh::default();
                while !take(&mut events).is_empty() {}
                loop {
                    let queued = take(&mut lines);
                    if queued.is_empty() {
                        break;
                    }
                    for line in queued.iter().filter_map(|line| line_told(line, now)) {
                        first_told(&mut lines_known, &line.id);
                    }
                }
                lines_forgotten.clone_from(&lines_known);
                while !take(&mut said).is_empty() {}
                let (opening, day) = opening_with_day(&asks, &base_opening);
                told_now = crate::think::day::Told::new(&day);
                pages_had = crate::think::day::Follow::new();
                day_told = day.told();
                routines = crate::think::day::routines(&day.person);
                // An ask under way began before the forget: its answer is never used.
                if let Some((_, old)) = asking.take() {
                    old.abort();
                }
                if let Some(Out::Cut(id)) = stream.afresh(opening) {
                    eprintln!("pai-thought: step {id}: cut by a forget");
                }
                stream.forget_said();
                mood = None;
            }
            let heard = take(&mut pages_said).into_iter().rev();
            let heard = heard.filter_map(|said| said.parse::<MemoryPages>().ok()).next();
            // What it saw goes with any forget, one thing's too (`memory/forgot_one`, 0.108): it
            // can't tell which description or picture shows what was forgotten. A forget this program
            // was down for shows in memory's mark (`memory/pages`' `forgot`); its conversation began
            // after that one.
            let missed = heard
                .as_ref()
                .map(|pages| &pages.forgot)
                .filter(|mark| seen.as_ref().is_some_and(|seen| seen.missed(mark)));
            if all_forgotten || one_forgotten || missed.is_some() {
                glimpses.forget();
                describer.let_go();
                moments.forget();
                // The mark after the wipe: with neither written it is all done again.
                let wiped = seen.as_mut().map(|seen| {
                    seen.forget()?;
                    missed.map_or(Ok(()), |mark| seen.forgotten(mark))
                });
                if let Some(Err(error)) = wiped {
                    eprintln!("pai-thought: the day's descriptions not wiped: {error}");
                } else if seen.is_some() {
                    eprintln!("pai-thought: memory forgot: the day's descriptions go");
                }
            }
            // The newest count heard: one that isn't had is asked for now.
            if let Some(mark) = heard.as_ref().map(crate::think::day::pages_mark)
                && asking.is_none()
                && pages_had.moved(&mark)
            {
                let on = asks.clone();
                let ask = tokio::task::spawn_blocking(move || {
                    crate::think::day::ask(&on, SOURCE, &mut |line| eprintln!("pai-thought: {line}"))
                });
                asking = Some((mark, ask));
            }
            if asking.as_ref().is_some_and(|(_, ask)| ask.is_finished()) {
                let (mark, finished) = asking.take().expect("an ask was under way");
                if let Ok(day) = finished.await {
                    if day.answered {
                        pages_had.has(mark);
                    }
                    // The first answer is said, pages or none, so a journal shows that memory
                    // answers once it has missed at the start (Pipeline, #12464).
                    let first = day.answered && !told_now.answered();
                    if first {
                        eprintln!("pai-thought: memory/page answers now");
                        told_day(&day);
                    }
                    if let Some(told) = told_now.took(&day) {
                        if !first {
                            told_day(&day);
                        }
                        stream.set_opening(crate::think::day::with_day(
                            &base_opening,
                            told.as_deref(),
                        ));
                        day_told = told;
                        routines = crate::think::day::routines(&day.person);
                        eprintln!("pai-thought: the opening takes memory's newer pages");
                    }
                }
            }
            let heard = take(&mut skills_said).into_iter().rev();
            let heard = heard.filter_map(|said| said.parse::<SkillsChanged>().ok()).next();
            if let Some(mark) = heard.map(|said| (said.run, said.n))
                && skills_asking.is_none()
                && skills_had.moved(&mark)
            {
                let on = asks.clone();
                let ask = tokio::task::spawn_blocking(move || skills_listed(&on, Duration::ZERO));
                skills_asking = Some((mark, ask));
            }
            if skills_asking.as_ref().is_some_and(|(_, ask)| ask.is_finished()) {
                let (mark, finished) = skills_asking.take().expect("an ask was under way");
                let given = finished.await;
                if matches!(given, Ok(Ok(_))) {
                    skills_had.has(mark);
                }
                if let Ok(Ok(skills)) = given
                    && let with = with_skills(&opening_alone, skills.as_deref())
                    && with != base_opening
                {
                    base_opening = with;
                    stream.set_opening(crate::think::day::with_day(
                        &base_opening,
                        day_told.as_deref(),
                    ));
                    eprintln!(
                        "pai-thought: the opening takes the skills' newer list: {} skills",
                        skills.as_deref().map_or(0, |list| list.lines().count())
                    );
                }
            }
            let asleep = rest.asleep();
            let mut view = view(&bus, asleep, &mut known);
            view.awake &= stepping;
            // Each wake starts a fresh conversation with what memory holds (the product owner's
            // one sleep rule, #12464 c7974470185): the pages asked again, as after a forget.
            if waking.saw(Some(asleep)) {
                eprintln!("pai-thought: awake: the conversation starts afresh");
                let (opening, day) = opening_with_day(&asks, &base_opening);
                told_now = crate::think::day::Told::new(&day);
                pages_had = crate::think::day::Follow::new();
                day_told = day.told();
                if let Some((_, old)) = asking.take() {
                    old.abort();
                }
                // Nothing runs while asleep, so there is no step to cut.
                if let Some(Out::Cut(id)) = stream.afresh(opening) {
                    eprintln!("pai-thought: step {id}: cut by a wake");
                }
            }
            for message in take(&mut permits) {
                if let Ok(said) = message.parse::<pai_msgs::CameraPermit>() {
                    permit.said(said.allowed, std::time::Instant::now());
                }
            }
            let eyes_open = permit.open(std::time::Instant::now());
            if eyes_were_open
                && !eyes_open
                && let Some(Out::Cut(id)) = stream.eyes_closed()
            {
                eprintln!("pai-thought: step {id}: let go, the camera closed with a picture in it");
            }
            if !eyes_open {
                describer.let_go();
                moments.let_go();
            }
            eyes_were_open = eyes_open;
            let wall_ms = crate::clock::wall_ms();
            match glimpses.taken() {
                Some(crate::think::glimpse::Given::Picture(jpeg, changed_pct, large)) if view.awake && eyes_open => {
                    let frame = stream::Frame { at_us: now, jpeg, changed_pct, large };
                    if let (Some(_), Some(at_ms)) = (&seen, wall_ms) {
                        describer.show(&frame, now, at_ms);
                    }
                    if let Some(at_ms) = wall_ms {
                        moments.saw(frame.clone(), at_ms);
                    }
                    fresh.frames.push(frame);
                }
                Some(crate::think::glimpse::Given::NoPicture) => stream.no_picture(),
                _ => {}
            }
            if let (Some(seen), Some(wall_ms)) = (&mut seen, wall_ms) {
                let kept = match describer.taken() {
                    Some(Ended::Written { at_ms, text }) => seen.add(at_ms, mood, &text).map(drop),
                    Some(Ended::Same { at_ms }) => seen.still(at_ms),
                    Some(Ended::Failed(why)) => {
                        eprintln!("pai-thought: a description failed: {why}");
                        Ok(())
                    }
                    None => Ok(()),
                };
                if let Err(error) = kept.and_then(|()| seen.tick(wall_ms)) {
                    eprintln!("pai-thought: the day's descriptions: {error}");
                }
            }
            while let Ok((id, came)) = came.try_recv() {
                let id: String = id;
                moments.came(&id, came);
            }
            view.kept = moments.told(now);
            view.kept_since_us = moments.since_us();
            if handing.as_ref().is_none_or(|task| task.is_finished())
                && let Some(ready) = moments.ready()
            {
                let on = asks.clone();
                let came_in = came_in.clone();
                handing = Some(tokio::task::spawn_blocking(move || {
                    let came = hand_over(&on, &ready);
                    let _ = came_in.send((ready.id, came));
                }));
            }
            let saw_now = view.awake;
            if let (Some(zone), Some(wall)) = (&zone, crate::clock::wall_ms()) {
                view.time = crate::think::stream::time_told(wall, zone);
                if let Some((minute, weekday)) = crate::think::stream::clock(wall, zone) {
                    view.due = crate::think::day::due(&routines, minute, weekday);
                }
            }
            let said = stream.poll(now, &view, fresh);
            // Before the record, so a line's answer is there when its talk is weighed.
            for heard in stream.lines_answered() {
                if let Err(error) = listening.publish_json(now, &heard) {
                    eprintln!(
                        "pai-thought: step {}: {} not published: {error}",
                        heard.step.as_deref().unwrap_or("none"),
                        ThoughtListening::TOPIC
                    );
                }
            }
            for said in said {
                match &said {
                    Out::Step(..) | Out::Refused(..) => thinking.asked(true),
                    Out::Failed(..) => thinking.asked(false),
                    _ => {}
                }
                match said {
                    Out::Step(step, took) => {
                        eprintln!(
                            "pai-thought: step {}: {}, {} actions, {} ms",
                            step.id,
                            cause_name(step.cause),
                            step.actions.len(),
                            took.as_millis()
                        );
                        if let Err(error) = out.publish_json(now, &step) {
                            eprintln!("pai-thought: step {}: not published: {error}", step.id);
                        }
                        // After the record, in its order: a rest asks nothing.
                        for act in stream::act_requests(&step, now) {
                            if let Err(error) =
                                act.check().map_err(|why| why.to_string()).and_then(|()| {
                                    acts.publish_json(now, &act).map_err(|e| e.to_string())
                                })
                            {
                                eprintln!(
                                    "pai-thought: step {}: {} {} not sent: {error}",
                                    step.id,
                                    ActRequest::TOPIC,
                                    act.id
                                );
                            }
                        }
                        rest.step(&step);
                        let felt = crate::think::rest::named(&step.answers.mood).flatten();
                        mood = Some(crate::think::seen::Felt::of(&step.answers.mood));
                        if let Some(note) = step
                            .actions
                            .iter()
                            .find(|action| {
                                action.args.contains_key("keep")
                                    && !stream::kept_nowhere(&step, action)
                            })
                            && !moments.keep(&step.id, step.at_us, &note.what, felt)
                        {
                            eprintln!(
                                "pai-thought: step {}: a moment to keep, with no picture of its own",
                                step.id
                            );
                        }
                        alive_us = Some(now);
                    }
                    Out::Refused(id, why) => eprintln!("pai-thought: step {id}: refused: {why}"),
                    Out::Failed(id, why) => eprintln!("pai-thought: step {id}: failed: {why}"),
                    Out::Cut(id) => eprintln!("pai-thought: step {id}: cut by falling asleep"),
                    Out::Dropped(id, n) => eprintln!(
                        "pai-thought: step {id}: {n} action(s) left out: no such move, or a timer without seconds"
                    ),
                    Out::TheTalkers(id, n) => eprintln!(
                        "pai-thought: step {id}: {n} action(s) left to the talker: they answer what was \
                         said to the lamp"
                    ),
                    Out::Summarised(older) => eprintln!(
                        "pai-thought: the day so far now holds the {older} older exchanges"
                    ),
                    Out::ImagesRefused(id, count) => eprintln!(
                        "pai-thought: step {id}: images refused ({count} so far): it goes on \
                         without, and pictures rest 10 min"
                    ),
                }
            }
            if let Some(now_said) = thinking.say(known, now)
                && let Err(error) = thinks.publish_json(now, &now_said)
            {
                eprintln!("pai-thought: {} not said: {error}", pai_msgs::ThoughtNow::TOPIC);
            }
            let held = stream.attends().filter(|_| thinking.thinks(known));
            if let Some(held) = attending.say(held, now)
                && let Err(error) = attends.publish_json(now, &held)
            {
                eprintln!(
                    "pai-thought: {} not said: {error}",
                    pai_msgs::ThoughtAttends::TOPIC
                );
            }
            if seen_said.elapsed() >= Duration::from_secs(60) {
                let (steps, seeing) = stream.take_seen_counts();
                eprintln!(
                    "pai-thought: {seeing} of {steps} steps carried a picture in the last minute{}",
                    if eyes_open {
                        ""
                    } else {
                        " (the camera is shut)"
                    }
                );
                let cost = describer.take_cost();
                if cost.asked + cost.written + cost.same + cost.failed > 0 {
                    eprintln!(
                        "pai-thought: descriptions in the last minute: {} asked, {} written, {} \
                         the same, {} failed, the longest {} ms",
                        cost.asked, cost.written, cost.same, cost.failed, cost.longest_ms
                    );
                }
                seen_said = std::time::Instant::now();
            }
            if saw_now && eyes_open && stream.wants_picture(now) {
                glimpses.ask();
            }
            if alive_us.is_none_or(|at| now.saturating_sub(at) >= ALIVE_EVERY_US) {
                let _ = out.alive();
                let _ = acts.alive();
                let _ = listening.alive();
                alive_us = Some(now);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voice says a line again to a `pai-call` that came back: the model is
    /// told once of what the person said once.
    #[test]
    fn a_line_said_again_is_told_once() {
        let mut known = std::collections::VecDeque::new();
        assert!(first_told(&mut known, "v-1"));
        assert!(first_told(&mut known, "v-2"));
        assert!(!first_told(&mut known, "v-1"));
        for line in 0..LINES_KNOWN {
            assert!(first_told(&mut known, &format!("w-{line}")));
        }
        assert_eq!(known.len(), LINES_KNOWN);
    }

    #[test]
    fn the_streams_line_is_the_doors() {
        let (line, from) = door_line(Path::new("/nonexistent/pai-models")).unwrap();
        assert_eq!(line.model, "qwen/qwen4-35b-a3b");
        assert_eq!(
            line.base.as_deref(),
            Some("https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1")
        );
        assert_eq!(from, "the robot's door");
    }

    #[test]
    fn the_run_mark_holds_the_boot_and_the_clock() {
        assert_eq!(
            run_mark("6b1d2c3a-0f9e-4e1b-9a7d-2c5b8e4f1a3d", 1_766_500_000_000),
            "6b1d2c3a-1766500000000"
        );
        // An unset clock still differs from one boot to the next.
        assert_ne!(run_mark("aaaa1111-x", 0), run_mark("bbbb2222-x", 0));
        assert_eq!(run_mark("", 5), "5");
        let id = crate::think::stream::step_id(&run_mark("6b1d2c3a-0f9e", u64::MAX), u64::MAX);
        assert!(id.len() <= 64, "{id}");
    }

    #[test]
    fn the_opening_is_its_files_in_order_or_the_built_in_one() {
        assert_eq!(opening(&[]).unwrap(), DEFAULT_OPENING);
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.md"), dir.path().join("b.md"));
        std::fs::write(&a, "character\n").unwrap();
        std::fs::write(&b, "  person  ").unwrap();
        assert_eq!(opening(&[a, b]).unwrap(), "character\n\nperson");
        assert!(opening(&[dir.path().join("none")]).is_err());
    }

    /// A list given late makes the same opening as one given at start, the day's parts kept.
    #[test]
    fn a_skills_list_given_late_closes_the_opening_as_one_given_at_start() {
        let opening = format!(
            "character\nmanners\n{}\nseeing: ...",
            crate::think::day::record_starts()
        );
        let skills = "- dance: Dances to the music.";
        let day = Some("the person's page");
        let at_start = crate::think::day::with_day(&with_skills(&opening, Some(skills)), day);
        // Without it first, then with it once given, the day's parts kept.
        let without = crate::think::day::with_day(&with_skills(&opening, None), day);
        assert!(!without.contains(skills));
        let late = crate::think::day::with_day(&with_skills(&opening, Some(skills)), day);
        assert_eq!(late, at_start);
        assert!(late.ends_with(skills));
        assert_eq!(with_skills(&opening, None), opening);
    }

    /// Every ask that ended is told with why: an act that never began apart from those that did,
    /// and whose ask it was.
    #[test]
    fn an_ask_that_never_began_is_told_with_why_and_apart_from_what_was_done() {
        let ended = |ask: &str, who: &str, what: &str, went: &str, why: Option<&str>| {
            let outcome: RobotOutcome = serde_json::from_value(serde_json::json!({
                "ask": ask, "who": who, "what": what, "outcome": went, "why": why,
                "at_us": 5, "took_ms": 1,
            }))
            .unwrap();
            outcome.check().unwrap();
            outcome
        };
        let mut fresh = Fresh::default();
        for outcome in [
            ended("run-4-0", "body", "move.nod", "did", None),
            ended("run-3", "light", "light.blue", "did", None),
            ended("dance-7", "light", "light.pink", "did", None),
            ended(
                "run-4-1",
                "body",
                "move.look_at_face",
                "dropped",
                Some("busy"),
            ),
            ended("run-5-0", "skills", "dance", "cut", Some("stop")),
            ended("run-5-1", "voice", "say", "dropped", Some("not_said")),
            ended("run-5-2", "voice", "say", "did", None),
            ended(
                "other-1",
                "actions",
                "set_timer",
                "failed",
                Some("no_answer"),
            ),
        ] {
            outcome_told(&outcome, "run", 9, &mut fresh);
        }
        let did: Vec<_> = (fresh.did.iter())
            .map(|did| (did.what.as_str(), did.went.as_str()))
            .collect();
        // A light a skill asked for isn't told as the model's own.
        assert_eq!(
            did,
            [
                ("move.nod", "did, your ask"),
                ("light.blue", "did, your ask"),
                ("light.pink", "did"),
                ("move.look_at_face", "dropped, busy, your ask"),
                ("dance", "cut, stop, your ask"),
                ("say", "dropped, not_said, your ask"),
                ("set_timer", "failed, no_answer"),
            ]
        );
        // None is among those that start a step.
        assert!(fresh.events.is_empty() && fresh.own.is_empty());
        // A skill's run says what of it wasn't done.
        let danced: RobotOutcome = serde_json::from_value(serde_json::json!({
            "ask": "run-6-0", "who": "skills", "what": "run", "outcome": "did", "at_us": 5,
            "took_ms": 1,
            "undone": [{"what": "light", "outcome": "failed", "why": "not_reached"}],
        }))
        .unwrap();
        danced.check().unwrap();
        outcome_told(&danced, "run", 9, &mut fresh);
        assert_eq!(
            fresh.did.last().unwrap().went,
            "did; its light failed, not_reached, your ask"
        );
    }

    /// The skills' list closes the opening: one line a skill, its steps named, nothing for none.
    #[test]
    fn the_skills_list_is_told_one_line_a_skill() {
        let reply = serde_json::json!({"brief": null, "skills": [
            {"skill": "posture", "does": "Says which part to ease.", "on": ["neck", "trunk"]},
            {"skill": "dance", "does": "Dances to the music."},
            {"skill": "pose", "does": "Changes the height.", "takes": [
                {"name": "pose", "about": "How tall to stand.", "one_of": ["normal", "sit"]},
                {"name": "slowly", "about": "Whether to take its time."}
            ]}
        ]});
        let told = skills_told(&reply).unwrap();
        let lines: Vec<&str> = told.lines().collect();
        assert!(lines[0].starts_with("The skills on this lamp."), "{told}");
        assert_eq!(
            lines[1..],
            [
                "- posture: Says which part to ease. Steps: neck, trunk.",
                "- dance: Dances to the music.",
                "- pose: Changes the height. Takes `pose` (normal, sit): How tall to stand. \
                 Takes `slowly` (true or false): Whether to take its time."
            ]
        );
        assert_eq!(skills_told(&serde_json::json!({"brief": null})), None);
        assert_eq!(skills_told(&serde_json::json!({"skills": []})), None);
    }

    /// A thinker that panics, or ends with an error, begins again, and why is said each time; one
    /// that can't begin for the same reason is said once.
    #[test]
    fn thinking_that_ends_begins_again_and_says_why() {
        let (tell, told) = std::sync::mpsc::channel::<String>();
        let log = tell.clone();
        std::thread::spawn(move || {
            let mut n = 0;
            keep(
                move || {
                    n += 1;
                    match n {
                        3 | 4 => Err("no line in the door".to_owned()),
                        n => Ok(n),
                    }
                },
                |n| match n {
                    1 => panic!("a fault in the thinking"),
                    2 => Err("the sleep rule stopped".to_owned()),
                    _ => {
                        tell.send("thinks".to_owned()).unwrap();
                        loop {
                            std::thread::park();
                        }
                    }
                },
                Duration::from_millis(1),
                |line| log.send(line.to_owned()).unwrap(),
            )
        });
        let next = || told.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(next().ends_with("it panicked"));
        assert!(next().ends_with("the sleep rule stopped"));
        assert_eq!(next(), "it answers and doesn't think: no line in the door");
        assert_eq!(next(), "thinks");
    }
}
