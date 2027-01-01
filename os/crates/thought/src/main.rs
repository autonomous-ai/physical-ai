//! `pai-thought --bus-root DIR [--second-config FILE] [--models FILE] [--model NAME] [--model-base URL] [--opening FILE]...
//! [--seen-dir DIR] [--clock-file FILE --boot-id ID]`: the stream (`docs/thought.md`). It reads the world and the
//! lines heard from the bus, steps with the model the settings file reaches, and
//! publishes each step's record on `thought/step`. Without settings it runs and never steps.
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_ipc::day_record::DayRecord;
use pai_mind::model::{ChatModel, Model, Unset};
use pai_mind::{door, route};
use pai_msgs::memory_moment;
use pai_msgs::{
    ActProgress, ActRequest, ActSort, ActStatus, Actor, HearingLine, LookAt, LookFound,
    MemoryPages, MindDecision, Missed, ReadAgain, RobotOutcome, SkillsChanged, TaskSignIn,
    TasksRequest, ThoughtStep, Untaken, Went, WorldEvent, WorldEventKind, WorldState,
};
use pai_thought::describe::{Describer, Ended};
use pai_thought::face::Faces;
use pai_thought::moment::{self, Moments};
use pai_thought::now_by;
use pai_thought::seen::SeenDay;
use pai_thought::stream::{self, DEFAULT_OPENING, Fresh, Out, Stream, View, cause_name};
use pai_thought::thinking::{Known, Thinking};
use pai_thought::told::Told as FromList;
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const USAGE: &str = "usage: pai-thought --bus-root ABSOLUTE_DIR [--second-config FILE] [--models FILE] [--model NAME] [--model-base URL] [--opening FILE]... [--seen-dir DIR] [--clock-file FILE --boot-id ID] [--pictures N]\n\
  --second-config  the voice's second.json: the relay's address and the key's file\n\
  --models         the owner's door (default /etc/pai/models): PROGRAM MODEL [BASE] lines over the robot's own\n\
  --model          the stream's model, over its door line\n\
  --model-base     the model's OpenAI-compatible base, over its door line\n\
  --opening        a file of the conversation's opening, in order; none: the built-in one\n\
  --seen-dir       where the day's descriptions of what it saw are kept; none: none are written\n\
  --clock-file     with --boot-id: run on another clock, as the virtual lamp's scripted desk does";
/// Its name on the bus, as a publisher and a subscriber (the bus takes `[a-z][a-z0-9_]`).
pub const SOURCE: &str = "thought";
/// How often the stream looks.
const TICK: Duration = Duration::from_millis(50);
/// The most messages taken from one topic in one look.
const MOST_AT_ONCE: usize = 64;
/// How often the publisher says it is there when no step comes (offline).
const ALIVE_EVERY_US: u64 = 1_000_000;

#[derive(Debug)]
struct Args {
    bus_root: PathBuf,
    second_config: Option<PathBuf>,
    models: PathBuf,
    model: Option<String>,
    model_base: Option<String>,
    openings: Vec<PathBuf>,
    seen_dir: Option<PathBuf>,
    clock: Option<(PathBuf, String)>,
    /// How many pictures a moment shows when something moves or someone speaks.
    pictures: usize,
}

fn args(mut given: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut bus_root = None;
    let mut second_config = None;
    let mut models = PathBuf::from(door::OWNER);
    let mut model = None;
    let mut model_base = None;
    let mut openings = Vec::new();
    let mut seen_dir = None;
    let (mut clock_file, mut boot_id) = (None, None);
    let mut pictures = stream::PICTURES_SHOWN;
    while let Some(arg) = given.next() {
        let mut value = || given.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--bus-root" => bus_root = Some(PathBuf::from(value()?)),
            "--second-config" => second_config = Some(PathBuf::from(value()?)),
            "--models" => models = PathBuf::from(value()?),
            "--model" => model = Some(value()?),
            "--model-base" => model_base = Some(value()?),
            "--opening" => openings.push(PathBuf::from(value()?)),
            "--seen-dir" => seen_dir = Some(PathBuf::from(value()?)),
            "--clock-file" => clock_file = Some(PathBuf::from(value()?)),
            "--boot-id" => boot_id = Some(value()?),
            "--pictures" => {
                pictures = value()?
                    .parse()
                    .ok()
                    .filter(|n| (1..=stream::PICTURES_MOST).contains(n))
                    .ok_or_else(|| format!("--pictures is 1 to {}", stream::PICTURES_MOST))?;
            }
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    let bus_root: PathBuf = bus_root.ok_or("--bus-root is required")?;
    if !bus_root.is_absolute() {
        return Err("--bus-root must be absolute".into());
    }
    if model
        .as_deref()
        .is_some_and(|model| model.trim().is_empty())
    {
        return Err("--model needs a name".into());
    }
    let clock = match (clock_file, boot_id) {
        (None, None) => None,
        (Some(file), Some(boot)) if !boot.is_empty() => Some((file, boot)),
        _ => return Err("--clock-file and --boot-id go together".into()),
    };
    Ok(Args {
        bus_root,
        second_config,
        models,
        model,
        model_base,
        openings,
        seen_dir,
        clock,
        pictures,
    })
}

/// The opening: the files in order, or the built-in one, which begins with who this robot is ([`pai_mind::robot::who`]).
fn opening(files: &[PathBuf]) -> Result<String, String> {
    if files.is_empty() {
        return Ok(begun_by(pai_mind::robot::who()));
    }
    let mut parts = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("opening {}: {error}", file.display()))?;
        parts.push(text.trim().to_owned());
    }
    Ok(parts.join("\n\n"))
}

/// The built-in opening with `who` in place of who the lamp is.
fn begun_by(who: &str) -> String {
    match DEFAULT_OPENING.strip_prefix(pai_mind::CHARACTER) {
        Some(rest) => format!("{who}{rest}"),
        None => DEFAULT_OPENING.to_owned(),
    }
}

/// `opening` with the day's parts memory gives now (piece 13), said in the journal by which
/// parts it holds, never their words.
fn opening_with_day(bus: &Bus, opening: &str) -> (String, pai_thought::day::Day) {
    let within = pai_thought::day::WAIT;
    let day = pai_thought::day::ask(bus, SOURCE, within, &mut |line| {
        eprintln!("pai-thought: {line}");
    });
    told_day(&day);
    (
        pai_thought::day::with_day(opening, day.told().as_deref()),
        day,
    )
}

/// Which day's parts the opening holds, in the journal: never their words.
fn told_day(day: &pai_thought::day::Day) {
    eprintln!(
        "pai-thought: the day has routines: {}; most recent earlier page: {}",
        if day.routines.is_empty() { "no" } else { "yes" },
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

/// How a person would like the lamp to be, as the opening tells it.
fn wished(me: Option<&pai_msgs::WorldMe>) -> Option<String> {
    me?.character.as_ref()?.told()
}

/// `opening` with how a person would like the lamp to be ([`SetupCharacter::told`]) right after who it
/// is, as the talk has it.
fn with_character(opening: &str, told: Option<&str>) -> String {
    let Some(told) = told else {
        return opening.to_owned();
    };
    let who = pai_mind::robot::who();
    let (who, rest) = match opening.strip_prefix(who) {
        Some(rest) => (who, rest),
        None => ("", opening),
    };
    format!("{who}{told}\n{rest}")
}

/// How long memory has to tell the list without what was taken back, before it is asked again.
const TAKEN_BACK_WAIT: Duration = Duration::from_secs(1);

/// The opening with the skills' list closing it, after the record: none adds nothing.
fn with_skills(opening: &str, skills: Option<&str>) -> String {
    match skills {
        Some(skills) => format!("{opening}\n\n{skills}"),
        None => opening.to_owned(),
    }
}

/// The acts the lamp can do, closing the opening after the skills (contract 0.197): none adds
/// nothing. No example in it does one that isn't there.
fn with_acts(opening: &str, acts: &pai_msgs::ActLibrary) -> String {
    let opening = pai_thought::record::taught(opening, acts);
    match pai_mind::library::told(acts) {
        Some(acts) => {
            format!("{opening}\n\nYour acts, by name, and what each shows:\n{acts}")
        }
        None => opening,
    }
}

/// The skills on the lamp: what the opening tells of them, and those that may fit a moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Listed {
    told: Option<String>,
    pages: Option<Vec<String>>,
    on: Vec<pai_thought::fits::Skill>,
}

impl Listed {
    /// By the world: what the lamp can do (its part `can`) and how each of it stands now (`signals.now.skills`, contract 0.609). None while the world doesn't know
    /// one of the two.
    fn by_the_world(can: &Value, now: &Value) -> Option<Self> {
        let can: pai_msgs::WorldCan = serde_json::from_value(can.clone()).ok()?;
        let now = serde_json::from_value(now.clone()).ok()?;
        Some(Self::from_reply(
            &serde_json::json!({"skills": can.listed(&now)}),
        ))
    }

    /// Use the same pages for what the step sees and what it may start.
    /// A page does not need a "when" to be started by name, but one that reaches the owner's account
    /// (`account`, contract 0.578, [`pai_thought::fits::available`]) is the talk's, started with the person's line (record.md): started
    /// by the thinking it has no line, so `pai-control` refuses its read and its agent says it couldn't
    /// tell who asked (calendar and mail on the lamp, 31 Dec).
    fn from_reply(reply: &Value) -> Self {
        let on = pai_thought::fits::skills(reply);
        let Some(rows) = reply["skills"].as_array() else {
            return Self {
                on,
                ..Self::default()
            };
        };
        let (pages, lines): (Vec<_>, Vec<_>) = rows
            .iter()
            .filter(|row| row["page"] == true)
            .filter_map(|row| serde_json::from_value(row.clone()).ok())
            .filter(pai_thought::fits::available)
            .map(|row| {
                let line = format!("- {}: {}", row.skill, row.does);
                (row.skill, line)
            })
            .unzip();
        let told = if pages.is_empty() {
            "No skill is available for a named task.".to_owned()
        } else {
            format!(
                "The skills available for a named task. Use an exact name below in `- task: what to do {{\"skill\":\"NAME\"}}`.\n{}",
                lines.join("\n")
            )
        };
        Self {
            on,
            pages: Some(pages),
            told: Some(told),
        }
    }
}

/// Asks `act` of `pai-act`: what is told of it when it wasn't there to take it. What the lamp feels is told
/// no end, taken or not.
fn ask_act(acts: &mut Publisher, now: u64, act: &ActRequest) -> Option<stream::Did> {
    let checked = act.check().map_err(|why| why.to_string());
    let error = ask(acts, ActRequest::READER, now, checked, act).err()?;
    let did = lost(ActRequest::TOPIC, now, &act.id, &act.action.what, &error);
    (act.action.kind != pai_msgs::ActionKind::Feel).then_some(did)
}

/// Asks `start` of `pai-tasks`: the same.
fn ask_start(
    starts: &mut Publisher,
    now: u64,
    start: &TasksRequest,
    listed: &Listed,
) -> Option<stream::Did> {
    if let Some(name) = &start.skill {
        let reason = match &listed.pages {
            None => Some("skill list unavailable"),
            Some(pages) if !pages.contains(name) => Some("no_skill"),
            _ => None,
        };
        if let Some(why) = reason {
            return Some(lost(
                TasksRequest::TOPIC,
                now,
                &start.id,
                name,
                &format!("{why}: {name}"),
            ));
        }
    }
    let checked = start.check().map_err(|why| why.to_string());
    let error = ask(starts, TasksRequest::READER, now, checked, start).err()?;
    let (topic, what) = (
        TasksRequest::TOPIC,
        start.skill.as_ref().unwrap_or(&start.words),
    );
    Some(lost(topic, now, &start.id, what, &error))
}

/// Publishes `what` once it is `checked`; an error too when `reader`, the one that carries it out, took
/// none of it. Others may read the same topic: a person's stop comes on `act/request`, and whoever ends
/// something at a stop takes each ask there, this process too.
fn ask(
    to: &mut Publisher,
    reader: &str,
    now: u64,
    checked: Result<(), String>,
    what: &impl serde::Serialize,
) -> Result<(), String> {
    checked?;
    let before = to.subscribers();
    to.publish_json(now, what).map_err(|e| e.to_string())?;
    let took = to.subscribers().iter().any(|now| {
        let was = before.iter().find(|was| was.socket == now.socket);
        now.socket.split('.').next() == Some(reader)
            && now.delivered > was.map_or(0, |was| was.delivered)
    });
    match took {
        true => Ok(()),
        false => Err("nobody is there to take it".to_owned()),
    }
}

/// An ask that reached nobody, said in the journal: its end, as nobody else will tell one.
fn lost(topic: &str, now: u64, ask: &str, what: &str, error: &str) -> stream::Did {
    eprintln!("pai-thought: {topic} {ask} not sent: {error}");
    stream::Did {
        at_us: now,
        ask: ask.to_owned(),
        what: what.to_owned(),
        went: format!("dropped, {error}, your ask"),
    }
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

/// Beside a sudden sound, that somebody asked it not to start at one.
const NO_START: &str = "they asked you not to start at noises, and it holds";

/// `event` as the thinking is told it. `no_start`: a wish holds that the lamp isn't to start at a noise.
fn event_told(event: &WorldEvent, no_start: bool) -> String {
    let kind = named(&event.kind);
    if no_start {
        return format!("{kind} ({NO_START})");
    }
    // Told a minute and more after it (contract 0.115), and read as just now.
    if event.kind == WorldEventKind::Left
        && let Some(since_us) = event.since_us
    {
        let long = pai_mind::now::for_how_long(event.at_us.saturating_sub(since_us));
        return format!("{kind}: the last sign of anybody was {long} before that");
    }
    match &event.r#ref {
        Some(code) if event.kind == WorldEventKind::Health => pai_thought::fits::health_told(code),
        Some(reference) => format!("{kind} ({reference})"),
        None => kind,
    }
}
/// What a step started by `event` alone is about: its `ref` when that is an id, else still `before`. The air's
/// new feel (`stuffy`) is no id for a step's `cause_id`.
fn stirred_id(event: &WorldEvent, before: Option<String>) -> Option<String> {
    (event.r#ref.clone())
        .filter(|_| event.kind.ref_is_an_id())
        .or(before)
}

/// What an event of the world is to the stream: whether it starts a step or is told in the next one, and whether it is something new.
fn happened(event: &WorldEvent, no_start: bool, fresh: &mut Fresh) {
    // That somebody is speaking and for how long is a state the moment tells, and the lines are told with their words. Three in four events were these: with a thought a minute
    // they pushed out of its text who had come and who had left meanwhile (Reviewer 1 on #13196, 30 December).
    if matches!(
        event.kind,
        WorldEventKind::Talking | WorldEventKind::TalkingOver | WorldEventKind::Paused
    ) {
        return;
    }
    fresh.turned |= event.kind == WorldEventKind::Facing;
    fresh.new |= pai_thought::weigh::is_new(event.kind);
    if event.kind == WorldEventKind::FacedLine {
        fresh.faced_lines.extend(event.r#ref.clone());
    }
    if event.kind == WorldEventKind::Muted {
        fresh.is_hushed(event.at_us, "they muted you");
    }
    // Whether anything was said in it the stream knows.
    fresh.talk_over |= event.kind == WorldEventKind::ConversationOver;
    fresh.arrived |= event.kind == WorldEventKind::Arrived;
    fresh.slide_opens |= event.kind == WorldEventKind::SlideOpen;
    if event.kind.is_of_a_line() {
        fresh.once.push(event_told(event, no_start));
    }
    let begins = pai_thought::weigh::always(event.kind);
    // What the pads say. A hand that the arm feels is its own move as often as not, and goes along with the next thought.
    if event.kind == WorldEventKind::Touch {
        fresh.touched = fresh.touched.max(Some(event.at_us));
    }
    fresh.came.extend(pai_thought::waits::On::of(event.kind));
    fresh.begins |= begins;
    if begins && let Ok(Value::String(kind)) = serde_json::to_value(event.kind) {
        fresh.begun_by.push(kind);
    }
    if event.kind.starts_a_step_alone() && begins {
        fresh.stirred = true;
        fresh.stirred_id = stirred_id(event, fresh.stirred_id.take());
    }
    if event.kind.is_of_a_face()
        && let Some(track) = &event.r#ref
    {
        (fresh.of_faces).push((event_told(event, no_start), track.clone()));
    }
    if !pai_thought::weigh::is_new(event.kind) {
        fresh.slight.push(event_told(event, no_start));
    }
    // What happened is looked at with the thought that is told of it, whatever begins that (Reviewer 5, 30 December).
    fresh.to_look_at |= event.kind.starts_a_step()
        && !matches!(
            event.kind,
            WorldEventKind::Called | WorldEventKind::FacedLine | WorldEventKind::Facing
        );
    // One that begins no thought is told with the next, though a step once began by it.
    if !event.kind.starts_a_step() || !begins {
        fresh.own.push(event_told(event, no_start));
    } else {
        if let Some(reference) = &event.r#ref {
            fresh.cause_id = Some(reference.clone());
        }
        fresh.events.push(event_told(event, no_start));
    }
}

/// What is new in `now` beside `was`, the sign-in told before: each step of each one once.
fn sign_in_told(was: &TaskSignIn, now: &TaskSignIn) -> Option<String> {
    let same = (was.id, was.stands) == (now.id, now.stands);
    (!same).then(|| pai_mind::sign_in::news(now)).flatten()
}

/// Why the voice left a talk of the thinking's unsaid, by its code ([`pai_mind::moment::quiet`]), where that
/// is no failure.
fn why_not_said(code: &str) -> Option<&'static str> {
    use pai_mind::moment::quiet;
    match code {
        quiet::ALREADY_SAID => Some("not said: they had heard it from you already"),
        quiet::UNSAID => Some(
            "not said: they had heard it from you already, or it no longer fitted what was going on",
        ),
        quiet::THE_TALKS => Some("not said, your voice answered them"),
        // Before its voice had the words, or while they waited there for their turn.
        why if spoke_first(why) => {
            Some("they spoke first, so it wasn't said, and they haven't heard it")
        }
        quiet::ON_A_CALL => Some("not said: they are on the phone"),
        // The guest's question at the wording (core-loop-m2): nothing is said into others' talk.
        quiet::NOT_NOW => {
            Some("not said: it was taken back meanwhile, or somebody else had come in")
        }
        "others_are_talking" => Some("not said: they are talking with each other"),
        // As a bare code it read as a voice that had failed, and was said again. Why it was held stays with who held it.
        quiet::HELD => Some("not said: it had to wait just now"),
        quiet::NOBODY => Some("not said: nobody is here it is for"),
        "their_turn" => {
            Some("not said: you had asked them something, and it was still theirs to answer")
        }
        quiet::ASKED_BEFORE => {
            Some("not said: you have brought this up before, and they left it open")
        }
        _ => None,
    }
}

/// Whether `outcome` is of words that weren't said as others were talking or on the phone, for something the thinking itself had asked for: the end of that ask says so, with why.
fn is_said_by_its_own(outcome: &RobotOutcome, own: &str) -> bool {
    let of_its_own = (outcome.cause.as_deref()).is_some_and(|cause| cause.starts_with(own));
    of_its_own
        && outcome.outcome == Went::Dropped
        && (outcome.why.as_deref()).is_some_and(|why| {
            use pai_mind::moment::quiet::{ON_A_CALL, OTHERS_TALK};
            [OTHERS_TALK, ON_A_CALL].contains(&why)
        })
}

/// Whether it was left unsaid as somebody spoke first.
fn spoke_first(why: &str) -> bool {
    [pai_mind::moment::quiet::SUPERSEDED, "user_interrupted"].contains(&why)
}

/// Whether another act took its place, or it lay down to sleep: nothing it has to understand. By the reason its part gives and not by which ask it was (`by_ask`): a light that took
/// another's place names none, and what a person stopped names their stop.
fn is_outdone(outcome: &RobotOutcome) -> bool {
    matches!(outcome.outcome, Went::Cut | Went::Failed)
        && matches!(
            outcome.why.as_deref(),
            Some("replaced" | "instead" | "outranked" | "asleep")
        )
}

/// How an act ended, whichever part's, and one that never began too: told in every moment, once,
/// with what came of it.
/// `run` marks this start's own steps, so an ask that was the model's own is told as that. Of any
/// other nothing is said: a talk of its own that was said ends under the voice's id.
fn outcome_told(outcome: &RobotOutcome, run: &str, now_us: u64, fresh: &mut Fresh) {
    let told = pai_mind::looked::was_told(outcome);
    fresh.ended.push((outcome.ask.clone(), told));
    // What was said is told by its words (`voice/line`), cut short or not.
    if outcome.who == Actor::Voice && matches!(outcome.outcome, Went::Did | Went::Cut) {
        return;
    }
    // An end can be told twice (contract 0.336), and it is one act.
    if fresh.did.iter().any(|did| did.ask == outcome.ask) {
        return;
    }
    if is_outdone(outcome) {
        fresh.outdone.push(outcome.ask.clone());
    }
    let mut went = named(&outcome.outcome);
    if let Some(effect) = outcome.effect.and_then(pai_msgs::Effect::in_words) {
        went.push_str(&format!(", {effect}"));
    }
    if let Some(changes) = pai_msgs::Change::in_words(&outcome.changes) {
        went.push_str(&format!(" ({changes})"));
    }
    if let Some(why) = &outcome.why {
        went.push_str(&format!(", {why}"));
    }
    if let Some(by) = &outcome.by {
        went.push_str(&format!(", by {by}"));
    }
    if RobotOutcome::is_not_known(outcome.outcome, outcome.why.as_deref()) {
        went = "nobody can tell whether it was done".to_owned();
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
    } else if let Some(cause) = &outcome.cause {
        (fresh.of_line).push((outcome.ask.clone(), cause.clone()));
    }
    // Of a talk of its own its voice says why it isn't said: as a code it read as a voice that had failed,
    // and what they had just heard was said again (the test lamp, 26 Dec).
    let of_its_voice = own && outcome.who == Actor::Voice && what == "talk";
    if let Some(why) = (outcome.why.as_deref().filter(|_| of_its_voice)).and_then(why_not_said) {
        went = why.to_owned();
        use pai_mind::moment::quiet::{ON_A_CALL, OTHERS_TALK};
        if (outcome.why.as_deref()).is_some_and(|why| [OTHERS_TALK, ON_A_CALL].contains(&why)) {
            fresh.no_room.push(outcome.ask.clone());
        }
        if (outcome.why.as_deref()).is_some_and(spoke_first) {
            fresh.gave_way.push(outcome.ask.clone());
        }
    }
    // A skill's run of which nothing was begun, for the same reason: it is kept too ([`Stream::skill_for_room`]).
    let its_run = own && (outcome.who, outcome.outcome) == (Actor::Skills, Went::Dropped);
    if let Some(why) = (outcome.why.as_deref().filter(|_| its_run))
        .filter(|why| {
            use pai_mind::moment::quiet::{ON_A_CALL, OTHERS_TALK};
            [OTHERS_TALK, ON_A_CALL].contains(why)
        })
        .and_then(why_not_said)
    {
        went = why.to_owned();
        fresh.no_room.push(outcome.ask.clone());
    }
    // What a skill keeps for them alone. Its code read as over and done: with them alone again, none of 24
    // picked it once more, 10 of 16 told so, and none of 8 with the other one still there (Qwen, 27 Dec).
    let for_them_alone = own
        && (outcome.who, outcome.outcome) == (Actor::Skills, Went::Dropped)
        && outcome.why.as_deref() == Some("not_alone");
    if for_them_alone {
        went = "not done: somebody else was with them. Nobody noticed anything of it, so it is still to come".to_owned();
    }
    fresh.did.push(stream::Did {
        at_us: now_us,
        ask: outcome.ask.clone(),
        what,
        went,
    });
}

/// A refused skill may have no work on tasks/progress. Its end is written on
/// act/holds/tasks before it is sent on act/progress. Read that same end if
/// the message was missed, and remember it in case the message is only late.
#[derive(Default)]
struct SkillEnds {
    recovered: std::collections::VecDeque<String>,
}

impl SkillEnds {
    fn recover(&mut self, bus: &Bus, stream: &Stream, run: &str, now: u64, fresh: &mut Fresh) {
        fresh.did.retain(|did| !self.recovered.contains(&did.ask));
        let missing: Vec<_> = stream
            .awaiting_skills()
            .filter(|id| !fresh.did.iter().any(|did| did.ask == *id))
            .collect();
        if missing.is_empty() {
            return;
        }
        let Ok(Some(list)) = pai_ipc::act_ends::held(bus, "tasks") else {
            return;
        };
        for id in missing {
            if let Some(act) = list.end_of(id)
                && act.check().is_ok()
                && let Some(end) = act.end()
                && end.who == Actor::Tasks
            {
                outcome_told(&end, run, now, fresh);
                self.recovered.push_back(id.to_owned());
                if self.recovered.len() > pai_msgs::ActHolds::ENDS_KEPT {
                    self.recovered.pop_front();
                }
            }
        }
    }
}

/// A heard line as the stream takes it ([`line_told`]).
struct Told {
    id: String,
    told: String,
    /// Its words, as the moments after it tell them, if it had any.
    heard: Option<stream::Heard>,
    /// Its words are of self-harm (contract 0.121).
    care: bool,
    /// Of a line that is read a second time, how that goes (contract 0.265).
    again: Option<pai_msgs::ReadAgain>,
    /// What its first reader had, where the better one found no word (contract 0.577).
    first: Option<String>,
}

/// What of a heard line the model is told, by name: a field that the line or the world's list gets anew is told to nobody until it stands here (Reviewer 5 on #13331,
/// 31 December: from the list came whether the eyes saw who said it, and the numbers of those who didn't). `faced` and `first_words` are told under other names. Not here:
/// `face`, an id for programs, as the times are; `again`, a word between programs; `person_sure`, the position of the name and what the less sure reader of two languages
/// had, which are for the mind.
const TOLD_OF_A_LINE: &[&str] = &[
    "line",
    "called",
    "who",
    "words",
    "sound",
    "voices",
    "opened",
    "care",
    "harm",
    "cut_answer",
    "words_unknown",
    "faced",
    "first_words",
];

/// A heard line as the moment tells it: every field `hearing/line` carries (its id, who, and the
/// words and how they sounded once piece 4 adds them), its times left out. Whether it called the
/// lamp is `pai-call`'s word, which the stream puts in as it tells the line. The voice's own "not
/// called" says only that it heard no name and felt no touch, and is left out: the model, told it
/// of a line it is itself to judge, would read a no that nobody has said. Whether someone was turned to the lamp as it was said is told
/// in words of its own.
fn line_told(line: HearingLine, world: Option<&Value>, now_us: u64) -> Option<Told> {
    if line.check().is_err() || !line.r#final {
        return None;
    }
    let mut told = serde_json::to_value(&line).ok()?;
    // Who said it may be known better by now.
    let line = match world {
        Some(world) => line.as_seen_in(world),
        None => line,
    };
    let fields = told.as_object_mut()?;
    if let Some(who) = line.who {
        fields.insert("who".to_owned(), who.into());
    }
    fields.retain(|field, _| TOLD_OF_A_LINE.contains(&field.as_str()));
    if !line.called.open {
        fields.remove("called");
    }
    if fields.remove("faced").is_some() && line.faced {
        fields.insert(stream::TURNED_TO_YOU.to_owned(), true.into());
    }
    // Under a name that says what it is.
    if let Some(first) = fields.remove("first_words") {
        fields.insert(stream::ONE_READER_ALONE.to_owned(), first);
    }
    let (again, first) = (line.again, line.first_words);
    let heard = line.words.map(|text| stream::Heard {
        at_us: now_us,
        line: line.line.clone(),
        read: text.clone(),
        text,
        // Its own `called` says only a name, a touch or typed: the rest is `pai-call`'s to say.
        to_lamp: line.called.open.then_some(true),
    });
    Some(Told {
        id: line.line,
        told: told.to_string(),
        heard,
        care: line.care,
        again,
        first,
    })
}

/// A line goes among what is new, as `takes` has it: told, or put right by its second reading, or neither.
fn line_taken(line: Told, takes: &Takes, fresh: &mut Fresh) {
    let Told {
        id,
        told,
        heard,
        care,
        again: _,
        first,
    } = line;
    match takes {
        Takes::Nothing => return,
        Takes::Again => fresh.again.push(stream::Again {
            line: id,
            told,
            words: heard.map(|heard| heard.text),
            first,
        }),
        Takes::Line => {
            fresh.worded |= heard.is_some();
            fresh.heard.extend(heard);
            fresh.lines.push(told);
            fresh.line_ids.push(id);
        }
    }
    fresh.care |= care;
}

/// The most line ids kept to know one said again.
const LINES_KNOWN: usize = 32;

/// Whether the line `id` is told now for the first time, by `known`, the ids
/// told, newest last. A line is said again when it is read a second time (contract 0.265): the person
/// said it once.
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

/// The lines heard so far, by their ids: which are told, and which are not to be told any more.
#[derive(Default)]
struct Lines {
    known: std::collections::VecDeque<String>,
    /// Those of before the newest forget, told or not.
    forgotten: Vec<String>,
    /// The first reader made nothing of them, and the second is at it.
    unread: std::collections::VecDeque<String>,
}

/// What a message on `hearing/line` is to the stream.
#[derive(Debug, PartialEq, Eq)]
enum Takes {
    Line,
    /// A line it was given, read a second time.
    Again,
    Nothing,
}

impl Lines {
    /// `again` is how its second reading goes, `worded` whether it has words.
    fn takes(&mut self, id: &str, again: Option<ReadAgain>, worded: bool) -> Takes {
        // What was forgotten isn't told anew by its second reading, however late that comes.
        if self.forgotten.iter().any(|line| line == id) {
            return Takes::Nothing;
        }
        // There is no line yet: the other word on it follows (contract 0.265).
        if again == Some(ReadAgain::Coming) && !worded {
            first_told(&mut self.unread, id);
            return Takes::Nothing;
        }
        self.unread.retain(|line| line != id);
        if first_told(&mut self.known, id) {
            return Takes::Line;
        }
        match again {
            Some(ReadAgain::Better | ReadAgain::None) => Takes::Again,
            _ => Takes::Nothing,
        }
    }

    /// Everything said until now is forgotten.
    fn forget(&mut self) {
        // Both whole: put among the known ones, those that waited pushed the newest line out (Rooms A).
        let now: Vec<String> = (self.known.iter().cloned())
            .chain(self.unread.drain(..))
            .collect();
        // And beside those of the forget before: one of them may still wait for its second reading.
        self.forgotten.retain(|line| !now.contains(line));
        self.forgotten.extend(now);
        let over = (self.forgotten.len()).saturating_sub(2 * LINES_KNOWN);
        self.forgotten.drain(..over);
    }
}

type ReadingPages = (
    Option<pai_thought::day::PagesMark>,
    tokio::task::JoinHandle<pai_thought::day::Day>,
);

/// Asks memory for the day's pages beside the loop, each for as long as `within`.
fn read_pages(bus: &Bus, within: Duration) -> tokio::task::JoinHandle<pai_thought::day::Day> {
    let on = bus.clone();
    tokio::task::spawn_blocking(move || {
        pai_thought::day::ask(&on, SOURCE, within, &mut |line| {
            eprintln!("pai-thought: {line}");
        })
    })
}

/// The periodic mark can be the only evidence of a forget. It applies even
/// without a picture journal. Drop the handle before collecting any result,
/// since an already running blocking read may finish despite an abort.
fn room_after_mark(
    last: &mut Option<String>,
    mark: &str,
    ready: &mut bool,
    asking: &mut Option<ReadingPages>,
) -> bool {
    if last.as_deref() == Some(mark) {
        return false;
    }
    let changed = last.replace(mark.to_owned()).is_some();
    if changed {
        *ready = false;
        if let Some((_, old)) = asking.take() {
            old.abort();
        }
    }
    changed
}

/// A missed page remains outstanding even with an unchanged count.
fn needs_pages(
    had: &pai_thought::day::Follow<pai_thought::day::PagesMark>,
    pages: &MemoryPages,
    ready: bool,
    expired: bool,
) -> bool {
    !ready || expired || had.moved(&pai_thought::day::pages_mark(pages))
}

/// Whether everybody here may hear every reminder's words, as `pai-mind` has it.
fn private_room() -> bool {
    pai_env::var("PAI_PRIVATE_ROOM").as_deref() == Ok("on")
}

/// Whether the eyes see them on the phone, read sure enough: as `pai-mind` goes by it to hold its own words (`moment::on_a_call`).
fn on_a_call(bus: &Bus) -> bool {
    let doing = (bus.latest(pai_msgs::WorldDoing::TOPIC).ok().flatten())
        .filter(|message| !message.expired)
        .and_then(|message| message.parse::<pai_msgs::WorldDoing>().ok());
    doing.is_some_and(|doing| {
        doing.check().is_ok()
            && doing.sure >= pai_mind::moment::SURE_ENOUGH
            && doing.kind == pai_mind::moment::ON_A_CALL
    })
}

/// The view from the newest world state. `made` is which `pai-world` said that state, and when.
fn view(bus: &Bus, known: &mut Known, made: &mut Option<(String, u64)>) -> View {
    let world = (bus.latest(WorldState::TOPIC).ok().flatten()).filter(|world| !world.expired);
    *made = (world.as_ref()).map(|world| (world.header.boot.clone(), world.header.at_us));
    let world = world.and_then(|world| world.json().ok());
    let now = world.as_ref().unwrap_or(&Value::Null);
    let online = now_by::online(now);
    (known.online, known.world) = (online, world.is_some());
    let mut view = stream::view(world.as_ref(), online);
    if let Some((at_us, mut act)) = now_by::acts(now) {
        let voice = act.voice.now.iter().chain(&act.voice.waiting);
        view.voice = Some((at_us, voice.map(|held| held.id.clone()).collect()));
        let head = act.head.now.iter().chain(&act.head.waiting);
        view.head = Some((at_us, head.map(|held| held.id.clone()).collect()));
        // Its own are told by their words (`Stream::not_said_yet`).
        let own = pai_msgs::ActFrom::Thought;
        act.voice.waiting.retain(|held| held.from != own);
        view.now.chosen(&act);
        view.now.waits(&act);
    }
    view.stands = now_by::stands(&view.world);
    view.works = pai_thought::told::works(&view.world);
    view
}

/// What the thinking before this one last said of itself: what it had been told of the world's list, and what it still wished to say.
fn state_before(bus: &Bus) -> Option<pai_msgs::MindState> {
    let last = bus.latest(pai_msgs::MindState::TOPIC).ok().flatten()?;
    last.parse().ok()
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

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let args = match args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(why) => {
            eprintln!("pai-thought: {why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("pai-thought: {why}");
            ExitCode::from(1)
        }
    }
}

/// The start's one-line chat: its whole answer, or why there was none.
async fn first_chat(chat: &ChatModel) -> Result<(), String> {
    let mut pieces = chat.ask(route::first_ask());
    let ask = async {
        while let Some(piece) = pieces.recv().await {
            match piece {
                pai_mind::model::Piece::Done => return Ok(()),
                pai_mind::model::Piece::Failed(why) => return Err(why),
                pai_mind::model::Piece::UsageLimit(_) => {
                    return Err(pai_mind::model::USAGE_LIMIT_WHY.to_owned());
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

/// The stream's line in the door, with where it came from: `--model` and `--model-base` over its
/// fields when given (a test's, the virtual lamp's). With no line and no `--model`, there is no
/// model to ask, and the start says so.
fn door_line(args: &Args) -> Result<(door::Line, String), String> {
    let found = door::line(door::PROGRAM, &args.models)?;
    let (mut line, mut from) = match (found, &args.model) {
        (Some(found), _) => found,
        (None, Some(model)) => (
            door::Line {
                model: model.clone(),
                ..Default::default()
            },
            "--model".to_owned(),
        ),
        (None, None) => {
            return Err(format!(
                "no line for {} in the door (the robot's, or {}): no model to ask",
                door::PROGRAM,
                args.models.display()
            ));
        }
    };
    if let Some(model) = &args.model {
        line.model = model.clone();
        from = format!("{from}, --model");
    }
    if let Some(base) = &args.model_base {
        line.base = Some(base.clone());
        from = format!("{from}, --model-base");
    }
    Ok((line, from))
}

fn run(args: Args) -> Result<(), String> {
    pai_mind::robot::installed("pai-thought");
    let opening = opening(&args.openings)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("runtime: {error}"))?;
    let mut chat: Option<ChatModel> = None;
    let mut asked_model = String::new();
    // The one asked whether a skill fits the moment: it thinks first, as nobody waits for it.
    let mut picks: Option<Arc<dyn Model>> = None;
    let model: Arc<dyn Model> = match &args.second_config {
        Some(path) => {
            let (line, from) = door_line(&args)?;
            let first = route::thinking_first(path, None, &line);
            picks = Some(Arc::new(first.map_err(|error| error.to_string())?));
            let (made, path) = route::chat(path, None, &line).map_err(|error| error.to_string())?;
            eprintln!(
                "pai-thought: the stream's model is {} on {path} ({from})",
                made.told()
            );
            asked_model = made.told();
            chat = Some(made.clone());
            Arc::new(made)
        }
        None => {
            eprintln!("pai-thought: no --second-config: it never steps");
            Arc::new(Unset)
        }
    };
    let stepping = chat.is_some();
    let mut bus = Bus::new(&args.bus_root).map_err(|error| format!("bus: {error}"))?;
    // Asks stay on the host's clock, on a scene's clock too (the contract's "On a scene's clock"):
    // `memory/page` is asked on this bus, never on `bus`, which may follow the scene.
    let asks = bus.clone();
    if let Some((file, boot)) = &args.clock {
        let reading =
            pai_mind::clock::Reading::attach(file).map_err(|error| format!("clock: {error}"))?;
        let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
        bus = bus
            .clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(boot));
        pai_mind::clock::run_on(reading, boot).map_err(|error| format!("clock: {error}"))?;
        eprintln!(
            "pai-thought: on the clock in {} (boot {boot})",
            file.display()
        );
    }
    let stop = Arc::new(AtomicBool::new(false));
    // Who the lamp is: how a person would like it to be, from the app, and its owner's language (the world's part `me`, contract 0.593).
    let me = {
        use pai_ipc::world_parts::Me;
        let log = |line: &str| eprintln!("pai-thought: {line}");
        Me::beside(&bus, "thought_me", SOURCE, &[], log)
            .map_err(|error| format!("who it is, by the world: {error}"))?
    };
    // Whom it knows and its last earlier day by the world's parts, held for one train against what memory itself says (`parts_beside.rs`).
    let world_parts =
        pai_thought::parts_beside::Parts::read(&bus, "thought_parts", SOURCE, |line| {
            eprintln!("pai-thought: {line}")
        })
        .map_err(|error| format!("the world's parts: {error}"))?;
    // The day's parts (piece 13): the person's page and the latest earlier page, from memory, between the
    // manners and the record. None is an opening without them.
    // The skills' list (piece 12) closes the opening, after the record, and a forget keeps it. None until the world has said it: the opening takes it then.
    let mut skills_told = Listed::default();
    let (mut can, mut skills_now, mut skills_owed) = (None, Value::Null, false);
    // On the topics' clock, as every topic: on the asks' a scene's list would be dropped without a word.
    let library = pai_mind::library::Library::read(&bus, SOURCE);
    let mut acts_told = library.now();
    let mut acts_words = pai_mind::library::told(&acts_told);
    // None until the world has said it: the opening takes it then, as it takes what a person changes.
    let mut character = wished(me.now().as_ref());
    let opening_alone = opening;
    let mut base_opening = with_acts(
        &with_skills(
            &with_character(&opening_alone, character.as_deref()),
            skills_told.told.as_deref(),
        ),
        &acts_told,
    );
    let (opening, first_day) = opening_with_day(&asks, &base_opening);
    // What the opening holds of the day now, for a skills' list that comes late.
    let mut day_told = first_day.told();
    // The routines on the person's page (the night's tidy's `## Routines`), so each moment can say
    // which is due now; they follow the page as memory gives it again.
    let mut routines = first_day.routines.clone();
    // The newest that memory answered with: what was asked for a time, and what is told alone.
    let mut newest_day = first_day.clone();
    let mut linked = pai_thought::linked::Linked::default();
    // The camera's newest picture, asked on a thread of its own while awake (the product owner:
    // stream images to Qwen 4 every few seconds; #12667's `camera/glimpse`).
    let mut glimpses = pai_thought::glimpse::Glimpses::start(args.bus_root.clone(), SOURCE);
    // What a step asks to know, on the host's clock as every ask is.
    let mut lookups = pai_thought::lookup::Lookups::start(asks.clone(), SOURCE);
    // Not served, the voice words a find by the step's own words, as it words any other talk.
    if let Err(error) = lookups.shelf.clone().serve(&asks, SOURCE) {
        let service = pai_msgs::thought_found::SERVICE;
        eprintln!("pai-thought: {service} can't be served: {error}");
    }
    // Pictures go only while the camera may be open, as the gate says it to the eyes.
    let mut permits = pai_thought::glimpse::permits(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::GateSenses::TOPIC))?;
    let mut permit = pai_thought::glimpse::Permit::default();
    let mut eyes_were_open = false;
    let mut seen_said = std::time::Instant::now();
    // Memory and the skills are asked again in the background when they say that what they gave
    // changed (`memory/pages`, `skills/changed`, contract 0.115), which each says from its start,
    // so an opening made before they were up gets its pages and its list too.
    let (mut pages_said, mut skills_said) = pai_thought::day::counts(&asks, SOURCE)
        .map_err(|error| format!("what changed: {error}"))?;
    let mut pages_had = pai_thought::day::Follow::<pai_thought::day::PagesMark>::new();
    let mut told_now = pai_thought::day::Told::new(&first_day);
    let mut people = pai_thought::people::People::new(&bus, &asks);
    let mut learned = pai_thought::people::Learned::new(&asks);
    let mut ready_for_jobs = false;
    let mut asking: Option<ReadingPages> = None;
    // A forget took the pages out, and the ask for the new ones is under way.
    let mut pages_out = false;
    let mut last_forget: Option<String> = None;
    // Already applied private revisions, never their subjects. A burst can
    // overtake its own page count or its notice on the other subscription.
    let mut earlier_marks = std::collections::VecDeque::<String>::new();
    let private_forgets = pai_thought::forget::listen(&asks, SOURCE, MOST_AT_ONCE)
        .inspect_err(|_| eprintln!("pai-thought: private forget unavailable, using full resets"))
        .ok();
    // A forget in memory, of everything or of one thing (`memory/forgot`, `memory/forgot_one`, from
    // `pai-memory` alone): the pages are asked again, which now finds none of what was forgotten, and
    // the conversation starts afresh.
    let mut forgets = pai_thought::day::forgets(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::MemoryForgot::TOPIC))?;
    let mut forgets_one = pai_thought::day::forgets_one(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::MemoryForgotOne::TOPIC))?;
    // The newest forget it has let go for, for the day's record: it holds nothing from before now.
    let mut knows_us = pai_mind::clock::now_us();
    // Starting the process is not a forget of the schedule's recent deeds.
    let mut memory_forgot_us = 0;
    let subscribe = |topic: &str, kind: &str| {
        bus.subscribe_typed(topic, SOURCE, kind)
            .map_err(|error| format!("{topic}: {error}"))
    };
    let mut events = subscribe(WorldEvent::TOPIC, WorldEvent::TYPE)?;
    // A line, whom it was for, what the talk made of it, the lamp's own words, how an act ended and how far a sign-in is: all of it from the world's list and from
    // nowhere else (contract 0.592).
    let mut lines_heard = Lines::default();
    // What became of its own wishes to speak: the mind's answer to it.
    let mut decisions = subscribe(MindDecision::TOPIC, MindDecision::TYPE)?;
    let mut remarks = pai_thought::curious::Remarks::default();
    let mut sign_in = TaskSignIn::default();
    // How its own asks began and ended: the answer to it. What anybody else did is in the world's list.
    let mut went = pai_ipc::act_ends::subscribe(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", ActProgress::TOPIC))?;
    // A person's stop: after the gate's three seconds only the stream's judgement keeps the lamp quiet.
    let mut stops = pai_thought::stops::listen(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", ActRequest::TOPIC))?;
    // Where the head is sent, so that the thought behind a look has seen what is there (contract 0.558).
    let mut sent = pai_thought::turning::sent(&bus, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::body_command::GAZE_TOPIC))?;
    let mut out = bus
        .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", ThoughtStep::TOPIC))?;
    // The step's acts, for `pai-act`, the one that carries them out (the design's row 19), also as soon as
    // it is up.
    let mut acts = bus
        .clone()
        .rescan_every(Duration::ZERO)
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", ActRequest::TOPIC))?;
    // The skills a step starts, for `pai-tasks`, also as soon as it is up.
    let mut starts = bus
        .clone()
        .rescan_every(Duration::ZERO)
        .publisher_declared(TasksRequest::TOPIC, &TasksRequest::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", TasksRequest::TOPIC))?;
    // What it says back to the world: whether it can think, and what it attends to when nothing asks
    // for the head (contract 0.152). No words.
    let mut back = bus
        .publisher_declared(
            pai_msgs::MindState::TOPIC,
            &pai_msgs::MindState::declaration(),
            SOURCE,
        )
        .map_err(|error| format!("{}: {error}", pai_msgs::MindState::TOPIC))?;
    // What its looks find, for the world's list (contract 0.584).
    let mut finds = bus
        .publisher_declared(LookFound::TOPIC, &LookFound::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", LookFound::TOPIC))?;
    // And once more to a `pai-world` that was gone as one was said (contract 0.606).
    let mut once_more = bus
        .publisher_declared(Missed::TOPIC, &Missed::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", Missed::TOPIC))?;
    let (mut untaken, mut made) = (Untaken::default(), None);
    // Where each of them looked, for the room (contract 0.601).
    let mut looks_at = bus
        .publisher_declared(LookAt::TOPIC, &LookAt::declaration(), SOURCE)
        .map_err(|error| format!("{}: {error}", LookAt::TOPIC))?;
    if args.clock.is_some() {
        finds.stamp_monotonic_clock();
        once_more.stamp_monotonic_clock();
        looks_at.stamp_monotonic_clock();
        out.stamp_monotonic_clock();
        back.stamp_monotonic_clock();
        acts.stamp_monotonic_clock();
    }
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop))
            .map_err(|error| format!("signal: {error}"))?;
    }
    let mut well = pai_ipc::well::Well::on(&asks, SOURCE)
        .map_err(|error| format!("{}: {error}", pai_msgs::Diagnostic::TOPIC))?;
    eprintln!("pai-thought: started, a step on thought/step as soon as the last ends while awake");
    runtime.block_on(async {
        let mut thinking = Thinking::default();
        let mut told_back = pai_thought::back::Back::default();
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
                    thinking.unreached_at_start();
                    eprintln!("pai-thought: its model can't be reached: {why}");
                }
            }
        }
        let run = run_mark(
            &pai_mind::clock::boot_id(),
            pai_mind::clock::wall_ms().unwrap_or_default(),
        );
        let before = state_before(&bus);
        let told_before = before.as_ref().and_then(|before| before.told);
        let mut stream = Stream::new(Arc::clone(&model), opening)
            .marked(&run)
            .showing(args.pictures)
            .fetching_larger()
            .only_for_what_it_waits_for()
            .goes_on_from(told_before)
            .has_said(before.as_ref().map(|before| before.said.clone()).unwrap_or_default())
            .goes_on_wishing(before.map(|before| before.waits).unwrap_or_default());
        if let Some(chat) = &chat {
            let warmer = chat.clone().at_temperature(stream::THOUGHT_TEMPERATURE);
            stream = stream.thinking_with(Arc::new(warmer));
        }
        if let Some(picks) = &picks {
            stream = stream.picking_with(Arc::clone(picks));
        }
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
        let mut seen = args.seen_dir.as_deref().and_then(|dir| {
            SeenDay::open(dir, pai_mind::clock::wall_ms()?)
                .inspect_err(|error| eprintln!("pai-thought: the day's descriptions: {error}"))
                .ok()
        });
        if let Some(wall_ms) = pai_mind::clock::wall_ms()
            && let Some(kept) = seen.as_ref().and_then(|seen| seen.waited_for(wall_ms))
        {
            stream.takes_up_waits(&kept, pai_mind::clock::now_us(), wall_ms);
        }
        // What each step was given and answered, handed to memory to keep for a day (contract 0.124).
        match DayRecord::open(&asks, SOURCE, |line| eprintln!("pai-thought: {line}")) {
            Ok(record) => stream = stream.recorded(record, &asked_model),
            Err(error) => eprintln!("pai-thought: the day's record: {error}"),
        }
        let mut describer = Describer::new(Arc::clone(&model));
        let mut faces = Faces::new(Arc::clone(&model));
        let mut beside = pai_thought::beside::Beside::default();
        // How many looks it has asked for, for their names in the day's record.
        let mut looks = 0;
        // By the look before ([`stream::Stream::sleeps`]): told as it changes.
        let mut asleep = false;
        // What the last step said it felt, for the day's descriptions.
        let mut mood = None;
        // A moment its model keeps for good, with its picture, handed to memory off this loop.
        let mut moments = Moments::new(Arc::clone(&model));
        let mut handing: Option<tokio::task::JoinHandle<()>> = None;
        // What was asked for once and somebody heard, taken back off this loop.
        let mut taking: Option<tokio::task::JoinHandle<()>> = None;
        let (came_in, came) = std::sync::mpsc::channel();
        // The rule's wakes: a fresh conversation on each.
        let mut alive_us: Option<u64> = None;
        let mut known = Known { model: stepping, ..Known::default() };
        // The skills a step asked for that reached nobody: told as any other ask that never began.
        let mut not_sent: Vec<stream::Did> = Vec::new();
        let mut skill_ends = SkillEnds::default();
        let mut arm_moves = pai_thought::turning::ArmMoves::default();
        let mut from_world = pai_thought::told::FromTheWorld::from(told_before);
        let own = format!("{run}-");
        let (mut parts_held, mut parts_at_us) = (pai_thought::now_by::NowBeside::default(), 0_u64);
        let (mut now_beside, mut sent_for) = (pai_thought::now_by::NowBeside::default(), None::<u32>);
        while !stop.load(Ordering::Relaxed) {
            tokio::time::sleep(TICK).await;
            well.turn();
            let now = pai_mind::clock::now_us();
            let mut fresh = Fresh::default();
            for message in take(&mut events) {
                // One was lost on the way: what it was nobody knows, so a thought looks. The clock made up for it once (Bus, 30 Dec).
                fresh.begins |= message.gap > 0 || message.publisher_restarted;
                if message.publisher_restarted {
                    fresh.begun_by.push("the world began anew".into());
                } else if message.gap > 0 {
                    fresh.begun_by.push("one was lost".into());
                }
                if let Ok(event) = message.parse::<WorldEvent>()
                    && event.check().is_ok()
                {
                    let no_start = event.kind == WorldEventKind::SuddenSound
                        && pai_msgs::Rules::no_start_on(&asks);
                    // Only eleven kinds start a step (contract 0.47, 0.101, 0.106, 0.245): the rest is told in the next
                    // one. Not the lamp's own doing (a step's nod ends in an outcome, which would
                    // otherwise start the next step at once), and not the `talking`, `paused`
                    // and `conversation` every line in a busy room brings.
                    if event.kind == WorldEventKind::Outcome {
                        // Told below from `act/progress` itself, which says what and why.
                        continue;
                    }
                    happened(&event, no_start, &mut fresh);
                }
            }
            // A line heard starts no step itself (#12464 c7972389981): whether it is worth a thought hangs on whom it was for (`Stream::a_line_counts`). One said by someone turned to the lamp has its own event above,
            // said after the line, so the step it starts has the line.
            for message in take(&mut decisions) {
                let Some(decision) = (message.parse::<MindDecision>().ok()).filter(|decision| decision.check().is_ok()) else {
                    continue;
                };
                for skill in &decision.tells {
                    stream.has_told_of(skill, now);
                }
                if let Some(again) = remarks.decided(&decision) {
                    eprintln!("pai-thought: {again}");
                }
            }
            let never_sent = not_sent.iter().map(|did| (did.ask.clone(), false));
            fresh.ended.extend(never_sent);
            fresh.did.append(&mut not_sent);
            if let Some(Out::Cut(id)) =
                pai_thought::stops::take(&mut stops, &mut stream, &mut fresh)
            {
                eprintln!("pai-thought: step {id}: let go, a person stopped the lamp");
            }
            for message in take(&mut sent) {
                if let Ok(aim) = message.json() {
                    let look = aim["thing"]["look"].as_u64();
                    let look = look.and_then(|look| u32::try_from(look).ok());
                    fresh.sent.push((message.header.at_us, look));
                    sent_for = look;
                }
            }
            for message in take(&mut went) {
                let Some(act) = (message.parse::<ActProgress>().ok()).filter(|a| a.check().is_ok())
                else {
                    continue;
                };
                if !act.id.starts_with(&own) {
                    continue;
                }
                if let Some(outcome) = act.end() {
                    let heard = outcome.heard_when_cut();
                    fresh.cut.extend(heard.map(|heard| (outcome.ask.clone(), heard)));
                    outcome_told(&outcome, &run, now, &mut fresh);
                } else if (act.status, act.kind) == (ActStatus::Started, ActSort::Speech) {
                    fresh.began.push(act.id);
                }
            }
            skill_ends.recover(&bus, &stream, &run, now, &mut fresh);
            for found in lookups.taken(now) {
                eprintln!("pai-thought: {}: it {}", found.ask.id, found.journal());
                fresh.found.push(found);
            }
            // Take public evidence first. Memory hands over the private
            // revision before announcing either the mark or the event.
            use pai_thought::forget::Forget;
            let heard = take(&mut pages_said)
                .into_iter()
                .rev()
                .find_map(|said| said.parse::<MemoryPages>().ok())
                .filter(|p| !earlier_marks.contains(&p.forgot));
            let (one, all) = (take(&mut forgets_one), take(&mut forgets));
            let notices = one
                .iter()
                .map(|msg| {
                    msg.parse::<pai_msgs::MemoryForgotOne>()
                        .ok()
                        .and_then(|m| m.forgot)
                })
                .filter(|m| !m.as_ref().is_some_and(|m| earlier_marks.contains(m)))
                .collect::<Vec<_>>();
            let changes = private_forgets
                .iter()
                .flat_map(|rx| rx.try_iter().take(MOST_AT_ONCE))
                .collect::<Vec<_>>();
            for change in &changes {
                if earlier_marks.len() == MOST_AT_ONCE {
                    earlier_marks.pop_front();
                }
                earlier_marks.push_back(change.before.clone());
            }
            let forget = pai_thought::forget::resolve(
                last_forget.as_deref(),
                heard.as_ref().map(|p| p.forgot.as_str()),
                &notices,
                !all.is_empty(),
                changes,
            );
            if matches!(forget, Forget::All) {
                earlier_marks.clear();
            }
            let scope = match &forget {
                Forget::About(c) => Some(c),
                _ => None,
            };
            let mark = scope
                .map(|c| c.after.as_str())
                .or_else(|| heard.as_ref().map(|p| p.forgot.as_str()));
            let memory_pages = heard
                .as_ref()
                .filter(|pages| Some(pages.forgot.as_str()) == mark);
            if let Some(mark) = mark {
                people.after_forget_mark(mark);
                room_after_mark(&mut last_forget, mark, &mut ready_for_jobs, &mut asking);
            }
            if let Some(told_us) = one.iter().chain(&all).map(|told| told.header.at_us).max() {
                knows_us = knows_us.max(told_us);
                memory_forgot_us = memory_forgot_us.max(told_us);
            }
            let reset = !matches!(forget, Forget::None);
            if reset {
                knows_us = knows_us.max(now);
                if scope.is_some() {
                    eprintln!("pai-thought: memory forgot: reading the opening again");
                } else {
                    eprintln!("pai-thought: memory forgot: the conversation starts afresh");
                }
                // Set aside the unverified queue. What comes after this came after the forget, and is
                // told (it was let go too, 4 in 25 runs on Mac 2: Hearing c7980080532, Reviewer 4's
                // P3 on #12525).
                while !take(&mut events).is_empty() {}
                lines_heard.forget();
                // The old pages go at once, and the new ones are read beside the loop. Memory is still
                // busy forgetting: asked here, it held this loop up to 1.6 s, and whatever somebody
                // said meanwhile (#13080, 15 of 30 forgets). Until they are there nothing begins.
                let opening = base_opening.clone();
                let day = pai_thought::day::Day {
                    today: newest_day.today,
                    ..Default::default()
                };
                told_now = pai_thought::day::Told::new(&day);
                pages_had = pai_thought::day::Follow::new();
                day_told = day.told();
                routines.clone_from(&day.routines);
                newest_day.clone_from(&day);
                // An ask under way began before the forget: its answer is never used.
                if let Some((_, old)) = asking.take() {
                    old.abort();
                }
                let mark = memory_pages.map(pai_thought::day::pages_mark);
                asking = Some((mark, read_pages(&asks, pai_thought::day::WAIT_FORGETTING)));
                pages_out = true;
                let cut = if let Some(change) = scope {
                    let gone = lookups.forget_about(change);
                    stream.forget_about(opening, change, &mut fresh, now, &gone)
                } else {
                    lookups.forget();
                    let cut = stream.afresh(opening);
                    stream.forget_said();
                    cut
                };
                fresh = Fresh::default();
                if let Some(Out::Cut(id)) = cut {
                    eprintln!("pai-thought: step {id}: cut by a forget");
                }
                mood = None;
            }
            let missed = mark.filter(|mark| seen.as_ref().is_some_and(|seen| seen.missed(mark)));
            // The waits were taken up from the disk before memory's mark was known: what was forgotten while this program was down goes here (Reviewer 1 on #13196, 30 December).
            if missed.is_some()
                && !reset
                && let Some(Out::Cut(id)) = stream.forget_waits()
            {
                eprintln!("pai-thought: step {id}: cut by a forget");
            }
            if reset || missed.is_some() {
                people.forget();
                ready_for_jobs = false;
                learned.forget();
                glimpses.forget();
                describer.let_go();
                beside.let_go();
                faces.let_go();
                if let Some(change) = scope {
                    moments.forget_about(change);
                } else {
                    moments.forget();
                }
                if let Some(day) = seen.as_mut() {
                    let wiped = if let Some(change) = scope {
                        day.forget_about(change)
                    } else {
                        day.forget()
                            .and_then(|()| missed.map_or(Ok(()), |mark| day.forgotten(mark)))
                    };
                    if let Err(error) = wiped {
                        eprintln!("pai-thought: the day's descriptions not updated: {error}");
                    }
                }
            }
            // The newest count heard: one that isn't had is asked for now, and so is a list of which
            // something was asked for a time that is over by now.
            let asked_ends = newest_day.one_ended(pai_mind::clock::wall_ms());
            if let Some(pages) = memory_pages
                && asking.is_none()
                && needs_pages(&pages_had, pages, ready_for_jobs, asked_ends)
            {
                ready_for_jobs = false;
                let mark = pai_thought::day::pages_mark(pages);
                asking = Some((Some(mark), read_pages(&asks, pai_thought::day::WAIT)));
            }
            if asking.as_ref().is_some_and(|(_, ask)| ask.is_finished()) {
                let (mark, finished) = asking.take().expect("an ask was under way");
                pages_out = false;
                if let Ok(mut day) = finished.await {
                    day.today = newest_day.today;
                    if day.answered {
                        // Asked before memory said how many pages it has, they are asked for once more then.
                        if let Some(mark) = mark {
                            ready_for_jobs = true;
                            pages_had.has(mark);
                        }
                        newest_day.clone_from(&day);
                        routines.clone_from(&day.routines);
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
                        stream.set_opening(pai_thought::day::with_day(
                            &base_opening,
                            told.as_deref(),
                        ));
                        day_told = told;
                        eprintln!("pai-thought: the opening takes memory's newer pages");
                    }
                }
            }
            // That `pai-skills` began anew, and nothing else of it: what it had under way gets no end then, and the world doesn't say so.
            let heard = take(&mut skills_said).into_iter().rev();
            let heard = heard.filter_map(|said| said.parse::<SkillsChanged>().ok()).next();
            if let Some(said) = &heard {
                stream.skills_run(&said.run);
            }
            if let now = library.now()
                && now != acts_told
            {
                eprintln!(
                    "pai-thought: the opening takes the newer list of acts: {} acts",
                    now.acts.len()
                );
                acts_told = now;
                acts_words = pai_mind::library::told(&acts_told);
            }
            let me_now = me.now();
            let wish = wished(me_now.as_ref());
            if wish != character {
                eprintln!("pai-thought: the opening takes how a person would like the lamp to be");
                character = wish;
            }
            let was_made = made.clone();
            let mut view = view(&bus, &mut known, &mut made);
            // What it can do, and how that stands. While nobody says the one or the other, what was known goes on.
            let stand = &view.world["signals"]["now"]["skills"];
            skills_owed |= world_parts.newer(pai_msgs::WorldCan::PART, &mut can);
            skills_owed |= !stand.is_null() && *stand != skills_now;
            if skills_owed
                && let Some(skills) = can.as_ref().and_then(|can| Listed::by_the_world(can, stand))
            {
                skills_owed = false;
                skills_now.clone_from(stand);
                if skills != skills_told {
                    eprintln!("pai-thought: the opening takes the skills' newer list: {} skills", skills.on.len());
                    skills_told = skills;
                }
            }
            // Behind all it is made of, so that the first thought after a start has its skills (Reviewer 5 on #13392).
            let with = with_acts(
                &with_skills(
                    &with_character(&opening_alone, character.as_deref()),
                    skills_told.told.as_deref(),
                ),
                &acts_told,
            );
            if with != base_opening {
                base_opening = with;
                stream.set_opening(pai_thought::day::with_day(
                    &base_opening,
                    day_told.as_deref(),
                ));
            }
            // A `pai-world` that has begun anew is told what it can't have heard of its looks' finds (contract 0.606).
            if let Some((boot, made_us)) = made.as_ref().filter(|_| made != was_made) {
                let forgot_us = || view.world["happened"]["forgot_us"].as_u64();
                let finds = untaken.world(boot, *made_us, forgot_us);
                if let Err(error) = untaken.say(&mut once_more, bus.now().monotonic_us, finds) {
                    eprintln!("pai-thought: {} not said: {error}", Missed::TOPIC);
                }
            }
            for (at_us, told) in from_world.takes(&view.world, now, memory_forgot_us) {
                match told {
                    FromList::Line(line) => {
                        let Some(line) = line_told(*line, Some(&view.world), at_us) else { continue };
                        let takes = lines_heard.takes(&line.id, line.again, line.heard.is_some());
                        line_taken(line, &takes, &mut fresh);
                    }
                    FromList::Judged(verdict) => fresh.judged(*verdict),
                    FromList::Became(line, became) => {
                        fresh.model_answered |= became.by_model;
                        // What was said to them, not by whom: told "your voice said nothing to it" behind a "sorry", it would know something untrue.
                        let answered = match became.answered {
                            true => stream::Became::Answered,
                            false => stream::Became::Nothing,
                        };
                        fresh.answered.push((line, answered));
                        if !became.together.is_empty() && !fresh.together.contains(&became.together) {
                            fresh.together.push(became.together);
                        }
                    }
                    FromList::Said(mut line, withheld) => {
                        let forgotten = (line.answers.as_ref()).is_some_and(|of| lines_heard.forgotten.contains(of));
                        if line.text.trim().is_empty() || forgotten {
                            continue;
                        }
                        if withheld == Some(pai_msgs::memory_record::Withheld::SignIn) {
                            line.text = pai_mind::sign_in::UNTOLD.to_owned();
                            // None of these words is what was heard.
                            line.ask = None;
                        }
                        fresh.said.push(stream::Said::told(&line, at_us));
                    }
                    // How its own ended it was told as the answer to it. So was that the words of a skill it had asked for found no room: that skill's own end says it.
                    FromList::Ended(outcome) if !outcome.ask.starts_with(&own) && !is_said_by_its_own(&outcome, &own) => {
                        let heard = outcome.heard_when_cut();
                        fresh.cut.extend(heard.map(|heard| (outcome.ask.clone(), heard)));
                        outcome_told(&outcome, &run, now, &mut fresh);
                    }
                    FromList::Ended(_) => {}
                    FromList::SignIn(now) => {
                        let told = sign_in_told(&sign_in, &now);
                        fresh.stirred |= told.is_some();
                        fresh.own.extend(told);
                        sign_in = now;
                    }
                }
            }
            if let Some((boot, made_us)) = &made {
                let arm = now_by::arm(&view.world);
                for (at_us, moved) in arm_moves.told(boot, *made_us, arm) {
                    fresh.body_says(at_us, moved);
                }
            }
            // Where the head was sent, by the world, held against its own topic for one train more (`now_by.rs`).
            if !view.world.is_null() {
                let by_world = now_by::sent(&view.world).and_then(|sent| sent.look);
                if let Some(other) = now_beside.holds(now, "head sent for", &sent_for.into(), &by_world.into()) {
                    eprintln!("pai-thought: {other}");
                }
                if let Some(count) = now_beside.count(now) {
                    eprintln!("pai-thought: {count}");
                }
            }
            view.knows_us = knows_us;
            view.awake &= stepping;
            for message in take(&mut permits) {
                permit.said(&message, &bus.now(), std::time::Instant::now());
            }
            let gate_open = permit.open(std::time::Instant::now());
            // A desk opt-out ends the stream of pictures too, including one already
            // under way. The ears and the skill question still have the gate's word.
            let look = permit.look(std::time::Instant::now(), view.now.eyes_shut.is_some());
            let (eyes_open, shut) = (look.open, look.lets_go);
            if eyes_were_open && shut {
                glimpses.forget();
            }
            if eyes_were_open
                && shut
                && let Some(Out::Cut(id)) = stream.eyes_closed()
            {
                eprintln!("pai-thought: step {id}: let go, the camera closed with a picture in it");
            }
            if shut {
                describer.let_go();
                beside.let_go();
                faces.let_go();
                moments.let_go();
            }
            eyes_were_open = eyes_open;
            let wall_ms = pai_mind::clock::wall_ms();
            (view.closed, view.wall_ms) = (!gate_open, wall_ms);
            view.sent_to_sleep = permit.sent_to_sleep(std::time::Instant::now());
            view.on_a_call = on_a_call(&bus);
            // At every look and not with a picture alone: that nobody was here is known too while the camera gives none or the line is down.
            if !view.world.is_null() {
                describer.in_view(&view);
                let turned = describer.turns(&view, now);
                faces.in_view(&view, turned, now);
            } else {
                describer.knows_nobody();
            }
            match glimpses.taken() {
                Some(pai_thought::glimpse::Given::Picture(frame)) if view.awake && eyes_open => {
                    // The wall clock when it was taken, not when it came.
                    let wall_ms = wall_ms.map(|wall_ms| wall_ms.saturating_sub(now.saturating_sub(frame.at_us) / 1_000));
                    if let (Some(_), Some(at_ms)) = (&seen, wall_ms) {
                        beside.sees(frame.at_us, &frame.jpeg, frame.pose, &view.world);
                        describer.people_are_at(pai_thought::beside::boxes(&view.world, frame.at_us), frame.pose);
                        if describer.show(&frame, now, at_ms) {
                            beside.is_asked(describer.asks_of().unwrap_or(frame.at_us));
                        }
                        if let Some((at_us, pose)) = describer.meets_a_place() {
                            fresh.meets(at_us, pose);
                        }
                        if let Some((ask, pictures)) = describer.newly_asked() {
                            looks += 1;
                            let differed = describer.differed();
                            describer.is_recorded(stream.look_asked(looks, &ask, pictures, &differed, &view, now));
                        }
                    }
                    // Its answer is kept nowhere but in the day's record, so it needs no day of its own.
                    if faces.show(&frame, now)
                        && let Some((ask, at_us, turned)) = faces.newly_asked()
                    {
                        looks += 1;
                        faces.is_recorded(stream.face_asked(looks, &ask, (at_us, turned), &view, now));
                    }
                    if let Some(at_ms) = wall_ms {
                        moments.saw(frame.clone(), at_ms);
                    }
                    fresh.frames.push(frame);
                }
                Some(pai_thought::glimpse::Given::Larger(of_us, jpeg)) if view.awake && eyes_open => {
                    stream.larger(of_us, jpeg);
                }
                Some(pai_thought::glimpse::Given::NoPicture) => stream.no_picture(),
                Some(pai_thought::glimpse::Given::Failed) if view.awake && eyes_open => stream.look_failed(now),
                _ => {}
            }
            if let Some(new) = faces.taken() {
                fresh.noticed(&new);
            }
            fresh.look_answered |= faces.model_answered();
            // What a thinking before this one found and told no thought of. Its own finds are taken as they are made.
            for told in stream.takes_from_the_list(&view.world) {
                if let Some(new) = pai_thought::describe::New::listed(&told) {
                    fresh.saw(&new);
                }
            }
            if let (Some(seen), Some(wall_ms)) = (&mut seen, wall_ms) {
                let ended = describer.taken();
                // Today's look beside what the room's memory would have said, for the journal.
                for line in ended.iter().flat_map(|ended| beside.compares(ended, now)) {
                    eprintln!("pai-thought: {line}");
                }
                if let Some(look) = describer.looked_at()
                    && let Err(error) = looks_at.publish_json(now, &look)
                {
                    eprintln!("pai-thought: {} not said: {error}", LookAt::TOPIC);
                }
                let kept = match ended {
                    Some(Ended::Written { at_ms, text, new }) => {
                        // Told in the next step, and never a change that starts one: the lamp's own look brought it.
                        if let Some(new) = new {
                            // Taken at once, as today: whatever becomes of the way round, the world's or this one's, no thought misses it.
                            fresh.saw(&new);
                            if let Some(found) = new.found() {
                                stream.has_found(new.at_us);
                                if let Err(error) = finds.publish_json(now, &found) {
                                    eprintln!("pai-thought: {} not said: {error}", LookFound::TOPIC);
                                }
                                // By its picture's time, by which the world has it. It is held until the world has read it, and that is counted from now.
                                let find = serde_json::to_value(&found).unwrap_or_default();
                                let find = untaken.said(LookFound::TOPIC, now, find);
                                if let Err(error) = untaken.say(&mut once_more, now, find) {
                                    eprintln!("pai-thought: {} not said: {error}", Missed::TOPIC);
                                }
                            }
                        }
                        if let Some((at_us, pose)) = describer.met_a_place() {
                            fresh.met(at_us, pose, &describer.saw_there(at_us, &text));
                        }
                        seen.add(at_ms, mood, &text).map(drop)
                    }
                    Some(Ended::Same { of_ms, at_ms }) => seen.still(of_ms, at_ms),
                    Some(Ended::Failed(why)) => {
                        eprintln!("pai-thought: a description failed: {why}");
                        Ok(())
                    }
                    None => Ok(()),
                };
                if let Some(at_us) = describer.sits_down() {
                    fresh.sits_down(at_us);
                }
                fresh.saw_it_too |= beside.saw_it_too();
                if let Err(error) = kept.and_then(|()| seen.tick(wall_ms)) {
                    eprintln!("pai-thought: the day's descriptions: {error}");
                }
                fresh.look_answered |= describer.model_answered();
            }
            while let Ok((id, came)) = came.try_recv() {
                let id: String = id;
                moments.came(&id, came);
            }
            let wall = view.wall_ms;
            let asked = newest_day.asked_beside(&view.world);
            // Let go of without an answer, there is nothing to wait for.
            view.pages_out = pages_out && asking.is_some();
            view.asked = pai_thought::day::holds(&asked, zone.as_ref(), wall);
            let once = newest_day.once();
            view.once = pai_thought::once::waiting(once, &view.world, zone.as_ref(), wall);
            describer.waits_for_something(!view.once.is_empty());
            if taking.as_ref().is_none_or(|task| task.is_finished())
                && let Some(back) = stream.heard_once(&view)
            {
                let on = asks.clone();
                taking = Some(tokio::task::spawn_blocking(move || {
                    if let Err(why) = pai_thought::once::take_back(&on, &back) {
                        eprintln!("pai-thought: what was asked for once isn't taken back yet: {why}");
                    }
                    // Memory tells the new list meanwhile. While it is on it, it is asked again.
                    std::thread::sleep(TAKEN_BACK_WAIT);
                }));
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
            let mut clock = None;
            let mut today = None;
            if let (Some(zone), Some(wall)) = (&zone, wall) {
                view.time = pai_thought::stream::time_told(wall, zone);
                view.scheduled_call(zone);
                view.timers = pai_thought::stream::timers_told_since(&view.world, private_room(), wall, now, memory_forgot_us);
                clock = Some((wall, zone));
                if let Some((minute, weekday, day)) = pai_thought::stream::clock(wall, zone) {
                    today = Some(day);
                    view.clock = Some((minute, weekday));
                    view.due = pai_thought::day::due(&routines, minute, weekday);
                }
            }
            // Behind the clock's own: a wake-up call that rang and that nobody has answered keeps it awake.
            // An answer names its page: without one, memory hasn't said yet what they asked.
            let of_all = Some(&newest_day.of_all).filter(|all| !all.page.is_empty() && !view.pages_out);
            let sleeps = stream.sleeps(now, &view, of_all.map(|all| all.text.as_str()));
            if sleeps != asleep {
                eprintln!("pai-thought: {}", if sleeps { "falls asleep, as nobody is around" } else { "awake again" });
            }
            asleep = sleeps;
            // Asleep the small look goes on, which costs nothing where nothing changes: whoever sits down with an arm in view and no face is seen by it alone.
            let looks_on = view.awake;
            known.asleep = asleep;
            view.asleep = asleep;
            view.awake &= !asleep || stream.takes_in_asleep();
            // A page may remain the newest through several midnights, even while
            // memory is unavailable. Use the moment's local date before any step.
            if newest_day.today != today {
                newest_day.today = today;
                if newest_day.yesterday.is_some() {
                    day_told = newest_day.told();
                    told_now = pai_thought::day::Told::new(&newest_day);
                    stream.set_opening(pai_thought::day::with_day(&base_opening, day_told.as_deref()));
                }
            }
            let in_view = pai_thought::people::in_view(&view.world);
            learned.follow(&view.world, memory_pages);
            people.follow(&in_view, memory_pages.is_some()).await;
            // While memory's pages are being asked for anew neither side has the newest: nothing is held then.
            if !pages_out && !view.world.is_null() && now.saturating_sub(parts_at_us) >= 1_000_000 {
                let parts = &world_parts;
                // Once a second: the lists are long, and the journal waits longer than that anyway.
                parts_at_us = now;
                use pai_thought::parts_beside::{earlier_day, people as each_of};
                parts.of(&in_view);
                let all = pai_thought::parts_beside::all_known(&view.world);
                parts.of(&all);
                let all: Vec<_> = all.into_iter().filter_map(|id| Some((parts.told(&pai_msgs::WorldKnown::part(&id))?, id))).map(|(part, id)| (id, part)).collect();
                let today = parts.told(pai_msgs::WorldToday::PART);
                let (wishes, wishes_by_world) = pai_thought::parts_beside::wishes(&newest_day.each, &newest_day.of_all.each, today.as_ref(), &all);
                let known: Vec<_> = (in_view.iter())
                    .map(|id| (people.of(id), parts.told(&pai_msgs::WorldKnown::part(id))))
                    .collect();
                let (page, by_world) = earlier_day(newest_day.yesterday.as_ref(), today.as_ref());
                for (fact, topic, by_world) in each_of(&known).into_iter().chain([("earlier day", page, by_world), ("wishes", wishes, wishes_by_world)]) {
                    if let Some(other) = parts_held.holds(now, fact, &topic, &by_world) {
                        eprintln!("pai-thought: parts: {other}");
                    }
                }
                if let Some(count) = parts_held.count(now) {
                    eprintln!("pai-thought: parts: {count}");
                }
            }
            if skills_told.pages.as_ref().is_some_and(|pages| !pages.is_empty()) {
                let language = me_now.and_then(|me| me.language?.language);
                let alone = match in_view.as_slice() {
                    [id] => Some(id.as_str()),
                    _ => None,
                };
                let current = if ready_for_jobs { asked.as_slice() } else { &[] };
                pai_thought::handover::Choices::install(&mut view, language, current, alone);
            }
            view.who = pai_thought::who::told(&view.world, clock, |person| people.of(person));
            if let Some((wall_ms, _)) = clock {
                stream.they_left(people.last_lines(), wall_ms, now);
            }
            if let Some(note) = learned.ready().await {
                view.who.push(note.to_owned());
            }
            // With nobody there, what each of them asked holds too: it names a skill and says nothing.
            let day_alone = view.nobody_here.then(|| newest_day.told_alone());
            let day_now = day_alone.as_ref().unwrap_or(&day_told);
            stream.may_pick(&skills_told.on, day_now.as_deref());
            stream.stands_there(&[
                ("setup/character", character.as_deref()),
                ("memory/page", day_told.as_deref()),
                ("skills/brief", skills_told.told.as_deref()),
                (pai_msgs::ActLibrary::TOPIC, acts_words.as_deref()),
            ]);
            if view.awake && !in_view.is_empty() {
                view.linked = linked.follow(&asks, std::time::Instant::now()).await;
            }
            let said = stream.poll(now, &view, fresh);
            macro_rules! say_back {
                () => {
                    let noticed = pai_thought::back::Noticed {
                        near: describer.near(),
                        ..stream.noticed()
                    };
                    if let Some(state) =
                        told_back.say(thinking.why(known), stream.attends(), noticed, now)
                        && let Err(error) = back.publish_json(now, &state)
                    {
                        eprintln!("pai-thought: {} not said: {error}", pai_msgs::MindState::TOPIC);
                    }
                };
            }
            for said in said {
                match &said {
                    Out::Step(..) | Out::Refused(..) => thinking.asked(true),
                    Out::Failed(..) => thinking.asked(false),
                    _ => {}
                }
                if thinking.answers_by_now() {
                    eprintln!("pai-thought: its model answers by now");
                }
                match said {
                    Out::Step(step, finished) => {
                        eprintln!(
                            "pai-thought: step {}: {}, {} actions, {} ms",
                            step.id,
                            cause_name(step.cause),
                            step.actions.len(),
                            finished.took.as_millis()
                        );
                        if let Err(error) = out.publish_json(now, &step) {
                            eprintln!("pai-thought: step {}: not published: {error}", step.id);
                        }
                        // The world has it before the talk that words its acts looks.
                        say_back!();
                        // After the record, in its order: a rest asks nothing.
                        let acts_of_it = stream::act_requests(&step, now).into_iter();
                        for act in acts_of_it.filter(|act| !finished.gone.contains(&act.id)) {
                            // Asleep it only takes in what has come: it keeps a note, and nothing stirs, lights up or sounds.
                            if asleep && !matches!(act.action.kind, pai_msgs::ActionKind::Note | pai_msgs::ActionKind::Intention) {
                                let (id, what) = (&act.id, &act.action.what);
                                let feels = act.action.kind == pai_msgs::ActionKind::Feel;
                                not_sent.extend((!feels).then(|| lost(ActRequest::TOPIC, now, id, what, "asleep")));
                                continue;
                            }
                            not_sent.extend(ask_act(&mut acts, now, &act));
                        }
                        for start in finished.jobs {
                            not_sent.extend(ask_start(&mut starts, now, &start, &skills_told));
                        }
                        for ask in pai_thought::lookup::asked(&step) {
                            lookups.ask(ask);
                        }
                        let felt = step.felt.map(|felt| felt.kind);
                        mood = Some(pai_thought::seen::Felt::of(felt, &step.answers.mood));
                        if let (Some(seen), Some(wall_ms)) = (&seen, pai_mind::clock::wall_ms())
                            && let Err(error) =
                                seen.waits_for(stream.waits_kept(now, wall_ms).as_ref())
                        {
                            eprintln!("pai-thought: what it waits for isn't kept: {error}");
                        }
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
                    Out::Once(act) => not_sent.extend(ask_act(&mut acts, now, &act)),
                    Out::Early(early) => {
                        for act in &early {
                            not_sent.extend(ask_act(&mut acts, now, act));
                        }
                    }
                    Out::Say(act) => {
                        if let Err(error) = act.check().map_err(|why| why.to_string()).and_then(|()| {
                            acts.publish_json(now, &*act).map_err(|e| e.to_string())
                        }) {
                            eprintln!(
                                "pai-thought: {} {} not sent: {error}",
                                ActRequest::TOPIC,
                                act.id
                            );
                        }
                    }
                    Out::Fits(fit) => {
                        eprintln!(
                            "pai-thought: {}: the skill {}{} fits this moment",
                            fit.id,
                            fit.skill.name,
                            (fit.step.iter()).map(|step| format!(", {step},")).collect::<String>()
                        );
                        if let Some(act) = fit.act_request() {
                            not_sent.extend(ask_act(&mut acts, now, &act));
                        }
                        if let Some(start) = fit.skill_request() {
                            not_sent.extend(ask_start(&mut starts, now, &start, &skills_told));
                        }
                    }
                    Out::FitUnknown(why) => {
                        eprintln!("pai-thought: whether a skill fits this moment isn't known: {why}");
                    }
                    Out::Refused(id, why) => eprintln!("pai-thought: step {id}: refused: {why}"),
                    Out::Failed(id, why) => eprintln!("pai-thought: step {id}: failed: {why}"),
                    Out::Cut(id) => eprintln!("pai-thought: step {id}: let go"),
                    Out::Dropped(id, n) => eprintln!(
                        "pai-thought: step {id}: {n} action(s) left out: no such move or light, or a time that is none"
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
            say_back!();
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
                if let Some(waits) = stream.take_waits().told() {
                    eprintln!(
                        "pai-thought: thoughts that waited until they had seen where its head turned to, in the last minute: {waits}"
                    );
                }
                let news: Vec<String> = (stream.take_news().iter())
                    .map(|(what, n)| format!("{what} {n}"))
                    .collect();
                eprintln!(
                    "pai-thought: new in the last minute: {}",
                    if news.is_empty() {
                        "nothing, so nothing was asked".to_owned()
                    } else {
                        news.join(", ")
                    }
                );
                let cost = faces.take_cost();
                if cost.asked + cost.new + cost.failed > 0 {
                    eprintln!(
                        "pai-thought: faces in the last minute: {} asked, {} as somebody turned to it, {} with something new, {} of them begin a thought, {} failed, \
                         the longest {} ms",
                        cost.asked, cost.turned, cost.new, cost.begun, cost.failed, cost.longest_ms
                    );
                }
                let cost = describer.take_cost();
                if cost.asked + cost.written + cost.same + cost.failed + cost.unasked > 0 {
                    eprintln!(
                        "pai-thought: descriptions in the last minute: {} asked, {} pictures that had waited went along with them, {} written, {} \
                         the same, {} failed, {} once more beside a still picture, {} of a place it kept no picture of, {} with no word of how it stood, the longest \
                         {} ms, {} not asked as nothing else was there",
                        cost.asked,
                        cost.along,
                        cost.written,
                        cost.same,
                        cost.failed,
                        cost.once_more,
                        cost.new_place,
                        cost.unplaced,
                        cost.longest_ms,
                        cost.unasked
                    );
                }
                seen_said = std::time::Instant::now();
            }
            match stream.wants_larger().filter(|_| eyes_open) {
                // Before any newer picture: the eyes keep one frame, that of the last.
                Some(of_us) => glimpses.ask_larger(of_us),
                None if looks_on && eyes_open && stream.wants_picture(now) => glimpses.ask(),
                None => {}
            }
            if alive_us.is_none_or(|at| now.saturating_sub(at) >= ALIVE_EVERY_US) {
                let _ = out.alive();
                let _ = acts.alive();
                alive_us = Some(now);
            }
        }
        Ok::<(), String>(())
    })?;
    well.stops();
    eprintln!("pai-thought: stopped on purpose");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the library's tests wait (`tests::let_pass` there): by turns of the clock, as one long sleep may be due together with the
    /// scripted model's own on a busy machine.
    async fn let_pass(ms: u64) {
        for _ in 0..ms.div_ceil(2) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    #[tokio::test]
    async fn a_late_room_read_cannot_restore_a_forgotten_wish() {
        let mut last = None;
        let mut ready_for_jobs = false;
        let mut asking = None;
        assert!(!room_after_mark(
            &mut last,
            "22",
            &mut ready_for_jobs,
            &mut asking
        ));
        ready_for_jobs = true;
        let read = tokio::spawn(async { pai_thought::day::Day::default() });
        tokio::task::yield_now().await;
        assert!(read.is_finished());
        asking = Some((Some(("same".into(), 1, 1, 1)), read));
        assert!(!room_after_mark(
            &mut last,
            "22",
            &mut ready_for_jobs,
            &mut asking
        ));
        assert!(ready_for_jobs && asking.is_some());
        // No forget event, journal or count change. The old result is ready
        // to collect in this very iteration.
        assert!(room_after_mark(
            &mut last,
            "23",
            &mut ready_for_jobs,
            &mut asking
        ));
        assert!(!ready_for_jobs && asking.is_none());
        assert_eq!(last.as_deref(), Some("23"));
    }

    /// Whoever decides what to do at a bang is told there that they don't want it to start, whoever of them it was.
    #[test]
    fn a_bang_says_that_they_asked_it_not_to_start() {
        let bang = |kind| WorldEvent {
            kind,
            at_us: 5,
            r#ref: None,
            since_us: None,
        };
        let sudden = bang(WorldEventKind::SuddenSound);
        assert_eq!(event_told(&sudden, false), "sudden_sound");
        assert_eq!(
            event_told(&sudden, true),
            "sudden_sound (they asked you not to start at noises, and it holds)"
        );
    }

    /// A change of the air says how it feels now: "air" alone, on Kai on 29 Dec, couldn't tell stuffy from fresh (#13110).
    #[test]
    fn the_air_is_told_with_how_it_feels_now() {
        let air = WorldEvent {
            kind: WorldEventKind::Air,
            at_us: 5,
            r#ref: Some("stuffy".into()),
            since_us: None,
        };
        assert_eq!(event_told(&air, false), "air (stuffy)");
        // The health's code is told in words (#13317).
        let health = WorldEvent {
            kind: WorldEventKind::Health,
            r#ref: Some("warn:seen".into()),
            ..air.clone()
        };
        assert_eq!(
            event_told(&health, false),
            "health: working in you, but not as it should: seen"
        );
        // Its feel is no id: a step it starts keeps the id before.
        let before = Some("line-3".to_owned());
        assert_eq!(stirred_id(&air, before.clone()), before);
        let face = WorldEvent {
            kind: WorldEventKind::FaceCame,
            r#ref: Some("track-1".into()),
            ..air
        };
        assert_eq!(stirred_id(&face, before).as_deref(), Some("track-1"));
    }

    /// That they left is told late, and says so: read as just now, the lamp looked after somebody long gone.
    #[test]
    fn a_leaving_says_how_long_before_it_was() {
        let event = |kind, since_us| WorldEvent {
            kind,
            at_us: 180_000_000,
            r#ref: None,
            since_us,
        };
        assert_eq!(
            event_told(&event(WorldEventKind::Left, Some(100_000_000)), false),
            "left: the last sign of anybody was 1 min before that"
        );
        assert_eq!(
            event_told(&event(WorldEventKind::Left, None), false),
            "left"
        );
        assert_eq!(
            event_told(&event(WorldEventKind::Arrived, Some(100_000_000)), false),
            "arrived"
        );
    }

    #[test]
    fn missing_wishes_are_asked_again_on_the_same_count() {
        let pages = MemoryPages {
            run: "1".into(),
            pages: Default::default(),
            forgot: "2".into(),
            at_us: 7,
        };
        let mut had = pai_thought::day::Follow::new();
        let mut ready = false;
        let mut reads = 0;
        for response in [false, true, false] {
            if needs_pages(&had, &pages, ready, false) {
                reads += 1;
                had.has(pai_thought::day::pages_mark(&pages));
                ready = response;
            }
        }
        assert_eq!(reads, 2);
        assert!(ready);
    }

    /// A sign-in that waits for the person's yes is told once, with how to ask them, and so is its
    /// end; the topic says the same again each time it is read.
    #[test]
    fn a_sign_ins_change_is_told_once() {
        let at = |stands: &str| -> TaskSignIn {
            serde_json::from_value(serde_json::json!({"stands": stands, "id": 7, "since_us": 9}))
                .unwrap()
        };
        let told = |was: &str, now: &str| sign_in_told(&at(was), &at(now));
        assert!(told("code", "asking").unwrap().contains("talk: sign_in"));
        assert_eq!(told("asking", "asking"), None);
        assert_eq!(told("starting", "code"), None);
        assert!(told("answered", "done").unwrap().contains("connected"));
    }

    /// A line out of the world's list reads letter for letter as the hearing's own, whatever the world knows of it besides. Told of a line is what stands here, in full.
    #[test]
    fn a_line_from_the_worlds_list_reads_as_the_hearings_own() {
        let full = serde_json::json!({"line": "l-1", "final": true, "called": {"open": true, "why": "name"}, "start_us": 1, "faced": true,
            "words": "Play some jazz.", "sound": {"for_ms": 900, "heard_by": "parakeet", "voice": 4, "sure": 90}, "opened": "computer",
            "voices": [{"of": "l-0", "voice": 4, "sure": 90}], "person_sure": 80, "words_before_name": true, "care": true, "harm": true,
            "again": "better", "language": "en", "other_reading": {"language": "vi", "words": "Bờ lây xăm chát"}});
        let sound = serde_json::json!({"line": "l-2", "final": true, "called": {"open": false}, "start_us": 1, "cut_answer": true});
        let vain = serde_json::json!({"line": "l-3", "final": true, "called": {"open": false}, "start_us": 1, "again": "none", "first_words": "Play some jazz."});
        let unread = serde_json::json!({"line": "l-4", "final": true, "called": {"open": false}, "start_us": 1, "words_unknown": true});
        let mut fields = std::collections::BTreeSet::new();
        for said in [full, sound, vain, unread] {
            let line: HearingLine = serde_json::from_value(said).unwrap();
            line.check().unwrap();
            let mut heard = pai_msgs::HappenedLine::of(&line);
            // What the world has besides.
            heard.seen_by = Some(pai_msgs::SpeakerSeen::NobodyInView);
            heard.not_by = vec![7];
            heard.called = Some(pai_msgs::Called {
                open: false,
                why: None,
            });
            let entry = serde_json::json!({"n": 1, "kind": "heard", "at_us": 9, "since_us": 1, "ref": line.line, "heard": heard});
            let entry: pai_msgs::Happened = serde_json::from_value(entry).unwrap();
            let own = line_told(line, None, 9).unwrap().told;
            assert_eq!(line_told(entry.line().unwrap(), None, 9).unwrap().told, own);
            let own: serde_json::Map<String, Value> = serde_json::from_str(&own).unwrap();
            fields.extend(own.into_iter().map(|(field, _)| field));
        }
        let told: Vec<&str> = fields.iter().map(String::as_str).collect();
        assert_eq!(
            told,
            [
                "called",
                "care",
                "cut_answer",
                "harm",
                "line",
                stream::ONE_READER_ALONE,
                "opened",
                stream::TURNED_TO_YOU,
                "sound",
                "voices",
                "words",
                "words_unknown"
            ]
        );
    }

    /// That a line is read a second time and in two languages, and how sure the ears are of a person in it, is between programs: the model is
    /// told what it would be told without them, and the call only once.
    #[test]
    fn nothing_is_told_of_a_second_reading() {
        let root =
            std::path::PathBuf::from(format!("/tmp/pai-thought-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut lines = bus.subscribe(HearingLine::TOPIC, "test").unwrap();
        let mut says =
            (bus.publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "test"))
                .unwrap();
        let mut line = serde_json::json!({"line": "l-1", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": 1, "words": "Play some jazz.",
            "sound": {"for_ms": 900, "heard_by": "parakeet"}});
        says.publish_json(1, &line).unwrap();
        line["again"] = "coming".into();
        line["person_sure"] = 5.into();
        line["words_before_name"] = true.into();
        line["language"] = "en".into();
        line["other_reading"] = serde_json::json!({"language": "vi", "words": "Bờ lây xăm chát"});
        says.publish_json(2, &line).unwrap();
        let mut told = || {
            let message = lines.recv(Duration::from_secs(5)).unwrap().unwrap();
            line_told(message.parse().unwrap(), None, 9).unwrap().told
        };
        assert_eq!(told(), told());

        // But for one thing: words that one of two readers alone had are told as just that (contract 0.577).
        let vain = serde_json::json!({"line": "l-1", "final": true, "called": {"open": false, "why": null},
            "who": null, "start_us": 1, "again": "none", "first_words": "Play some jazz."});
        says.publish_json(3, &vain).unwrap();
        let message = lines.recv(Duration::from_secs(5)).unwrap().unwrap();
        let vain = line_told(message.parse().unwrap(), None, 9).unwrap();
        assert_eq!(
            (vain.heard, vain.first.as_deref()),
            (None, Some("Play some jazz."))
        );
        assert!(
            vain.told
                .contains(r#""one_reader_wrote_and_a_better_one_found_no_word":"Play some jazz.""#)
        );
        assert!(!vain.told.contains("first_words"));

        let verdict = |again: Option<&str>| -> pai_msgs::CallVerdict {
            serde_json::from_value(
                serde_json::json!({"line": "l-1", "called": {"open": true, "why": "name"},
                "score": 0.9, "waited_ms": 40, "at_us": 6, "settled": true, "again": again}),
            )
            .unwrap()
        };
        let mut fresh = Fresh::default();
        fresh.judged(verdict(None));
        fresh.judged(verdict(Some("had")));
        assert_eq!(fresh.called.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A head that turned is told, begins no thought, and is nothing new, so it ends no question whether a skill fits; a pat is new.
    #[test]
    fn a_head_that_turned_is_told_as_nothing_new() {
        let told = |kind: &str| {
            let event = serde_json::json!({"kind": kind, "ref": "f", "at_us": 5});
            let mut fresh = Fresh::default();
            happened(&serde_json::from_value(event).unwrap(), false, &mut fresh);
            (fresh.events, fresh.own, fresh.slight, fresh.new)
        };
        let one = |what: &str| vec![format!("{what} (f)")];
        let facing = one("facing");
        assert_eq!(told("facing"), (vec![], facing.clone(), facing, false));
        assert_eq!(told("touch"), (vec![], one("touch"), vec![], true));
        assert_eq!(
            told("sudden_sound"),
            (one("sudden_sound"), vec![], vec![], true)
        );
    }

    /// That somebody talks is a state the moment tells: it is no event, nor does it push out of the short list what a line says itself.
    #[test]
    fn that_somebody_talks_is_no_event() {
        for (kind, told) in [
            ("talking", 0),
            ("talking_over", 0),
            ("paused", 0),
            ("conversation", 1),
            ("called", 1),
        ] {
            let event = serde_json::json!({"kind": kind, "ref": "f", "at_us": 5});
            let mut fresh = Fresh::default();
            happened(&serde_json::from_value(event).unwrap(), false, &mut fresh);
            let many = (fresh.events.len() + fresh.own.len(), fresh.once.len());
            assert_eq!(many, (told, told), "{kind}");
        }
    }

    /// Of what happens only what is always waited for begins a thought by itself, by whichever way it comes in; all of it is told, and what happened is looked at. A hand counts once it is off.
    #[test]
    fn only_what_is_always_waited_for_begins_a_thought() {
        for (kind, begins, looks) in [
            ("face_came", false, true),
            ("face_gone", false, false),
            ("facing", false, false),
            ("facing_away", false, false),
            ("faced_line", false, false),
            ("near", false, false),
            ("moved_back", false, false),
            ("laughed", true, true),
            ("called", false, false),
            ("touch", false, true),
            ("arrived", true, true),
            ("known", true, true),
            ("sudden_sound", true, true),
        ] {
            let event = serde_json::json!({"kind": kind, "ref": "f", "at_us": 5});
            let mut fresh = Fresh::default();
            happened(&serde_json::from_value(event).unwrap(), false, &mut fresh);
            let by = (fresh.begins, !fresh.events.is_empty(), fresh.stirred);
            assert_eq!(by, (begins, begins, begins), "{kind}");
            assert_eq!(fresh.events.len() + fresh.own.len(), 1, "{kind} is told");
            assert_eq!(
                (fresh.to_look_at, fresh.touched),
                (looks, (kind == "touch").then_some(5)),
                "{kind}"
            );
            assert_eq!(
                fresh.came.len(),
                usize::from(["face_came", "laughed"].contains(&kind)),
                "{kind}"
            );
        }
    }

    /// Each line is taken once, and its second reading as that. What the first reader made nothing of is
    /// no line until the second is had. After a forget no reading brings one of before it back.
    #[test]
    fn a_line_is_taken_once_and_its_second_reading_as_that() {
        use pai_msgs::ReadAgain::{Better, Coming, None as Sound, NotRead};
        let mut lines = Lines::default();
        assert_eq!(lines.takes("l-1", Some(Coming), true), Takes::Line);
        assert_eq!(lines.takes("l-1", Some(Coming), true), Takes::Nothing);
        assert_eq!(lines.takes("l-1", Some(Better), true), Takes::Again);
        assert_eq!(lines.takes("l-2", Some(Coming), true), Takes::Line);
        assert_eq!(lines.takes("l-2", Some(NotRead), true), Takes::Nothing);
        assert_eq!(lines.takes("l-3", Some(Coming), true), Takes::Line);
        assert_eq!(lines.takes("l-3", Some(Sound), false), Takes::Again);
        assert_eq!(lines.takes("l-4", Some(Coming), false), Takes::Nothing);
        assert_eq!(lines.takes("l-4", Some(Better), true), Takes::Line);
        assert_eq!(lines.takes("l-5", Some(Coming), false), Takes::Nothing);
        assert_eq!(lines.takes("l-6", Some(Coming), true), Takes::Line);
        lines.forget();
        for forgotten in ["l-1", "l-5", "l-6"] {
            assert_eq!(lines.takes(forgotten, Some(Better), true), Takes::Nothing);
        }
        assert_eq!(lines.takes("l-7", None, true), Takes::Line);

        // As many as are kept, each first read as nothing and then read; then one more, and a forget.
        let mut lines = Lines::default();
        let many = |from: &str| -> Vec<String> {
            (0..LINES_KNOWN).map(|n| format!("{from}-{n}")).collect()
        };
        for id in many("a") {
            assert_eq!(lines.takes(&id, Some(Coming), false), Takes::Nothing);
            assert_eq!(lines.takes(&id, Some(Better), true), Takes::Line);
        }
        assert!(lines.unread.is_empty());
        assert_eq!(lines.takes("last", Some(Coming), true), Takes::Line);
        assert_eq!(lines.takes("waits", Some(Coming), false), Takes::Nothing);
        lines.forget();
        // Its second reading comes late, after as many new lines; its answer goes by the same list.
        for id in many("b") {
            assert_eq!(lines.takes(&id, None, true), Takes::Line);
        }
        for forgotten in ["last", "waits"] {
            assert!(lines.forgotten.iter().any(|line| line == forgotten));
            assert_eq!(lines.takes(forgotten, Some(Better), true), Takes::Nothing);
        }

        // Forgotten twice, at once or after other lines, while its second reading is still to come.
        for between in [0, 3] {
            let mut lines = Lines::default();
            assert_eq!(lines.takes("waits", Some(Coming), false), Takes::Nothing);
            lines.forget();
            for id in many("c").iter().take(between) {
                assert_eq!(lines.takes(id, None, true), Takes::Line);
            }
            lines.forget();
            assert_eq!(lines.takes("waits", Some(Better), true), Takes::Nothing);
            assert!(lines.forgotten.iter().any(|line| line == "waits"));
        }
        // The list has an end.
        for round in 0..9 {
            for id in many(&format!("round-{round}")) {
                assert_eq!(lines.takes(&id, None, true), Takes::Line);
            }
            lines.forget();
            assert!(lines.forgotten.len() <= 2 * LINES_KNOWN);
        }
    }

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

    fn given(words: &[&str]) -> Result<Args, String> {
        args(words.iter().map(|word| (*word).to_owned()))
    }

    #[test]
    fn the_options_are_the_minds_with_the_streams_own() {
        let args = given(&["--bus-root", "/run/pai-bus"]).unwrap();
        assert_eq!(args.model, None);
        assert_eq!(args.models, PathBuf::from(door::OWNER));
        assert!(args.second_config.is_none() && args.openings.is_empty());
        let args = given(&[
            "--bus-root",
            "/b",
            "--second-config",
            "/etc/pai/voice/second.json",
            "--model",
            "other",
            "--opening",
            "/a",
            "--opening",
            "/b",
            "--clock-file",
            "/d/scene-clock",
            "--boot-id",
            "pai-sim-scene",
        ])
        .unwrap();
        assert_eq!(args.model.as_deref(), Some("other"));
        assert_eq!(args.openings, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(
            args.clock,
            Some((PathBuf::from("/d/scene-clock"), "pai-sim-scene".to_owned()))
        );
        assert!(given(&[]).unwrap_err().contains("--bus-root"));
        let pictures = |n: &str| given(&["--bus-root", "/b", "--pictures", n]).map(|a| a.pictures);
        assert_eq!(given(&["--bus-root", "/b"]).unwrap().pictures, 10);
        assert_eq!(pictures("3"), Ok(3));
        for bad in ["0", "11", "many"] {
            assert!(pictures(bad).unwrap_err().contains("1 to 10"), "{bad}");
        }
        assert!(
            given(&["--bus-root", "rel"])
                .unwrap_err()
                .contains("absolute")
        );
        assert!(
            given(&["--bus-root", "/b", "--boot-id", "x"])
                .unwrap_err()
                .contains("together")
        );
        assert!(
            given(&["--bus-root", "/b", "--what"])
                .unwrap_err()
                .contains("unknown")
        );
    }

    /// The stream's line comes from the door, the robot's or the owner's over it, and `--model`
    /// and `--model-base` go over its fields.
    #[test]
    fn the_streams_line_is_the_doors_with_the_command_lines_over_it() {
        let none = PathBuf::from("/nonexistent/pai-models");
        let args = given(&["--bus-root", "/b", "--models", none.to_str().unwrap()]).unwrap();
        let (line, from) = door_line(&args).unwrap();
        assert_eq!(line.model, "qwen/qwen4-35b-a3b");
        assert_eq!(
            line.base.as_deref(),
            Some("https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1")
        );
        assert_eq!(from, "the robot's door");
        let args = given(&[
            "--bus-root",
            "/b",
            "--models",
            none.to_str().unwrap(),
            "--model",
            "other",
            "--model-base",
            "http://127.0.0.1:9/v1",
        ])
        .unwrap();
        let (line, from) = door_line(&args).unwrap();
        assert_eq!(line.model, "other");
        assert_eq!(line.base.as_deref(), Some("http://127.0.0.1:9/v1"));
        assert_eq!(from, "the robot's door, --model, --model-base");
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
        let id = pai_thought::stream::step_id(&run_mark("6b1d2c3a-0f9e", u64::MAX), u64::MAX);
        assert!(id.len() <= 64, "{id}");
    }

    #[test]
    fn the_opening_is_its_files_in_order_or_the_built_in_one() {
        assert_eq!(opening(&[]).unwrap(), DEFAULT_OPENING);
        // Another robot's begins with who that one is, and goes on as the lamp's.
        let another = begun_by("You are Reachy Mini.\n");
        assert!(another.starts_with("You are Reachy Mini.\n") && !another.contains("You are Lamp"));
        assert!(DEFAULT_OPENING.ends_with(&another["You are Reachy Mini.\n".len()..]));
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.md"), dir.path().join("b.md"));
        std::fs::write(&a, "character\n").unwrap();
        std::fs::write(&b, "  person  ").unwrap();
        assert_eq!(opening(&[a, b]).unwrap(), "character\n\nperson");
        assert!(opening(&[dir.path().join("none")]).is_err());
    }

    /// How a person would like the lamp to be stands right after who it is, and is gone once cleared.
    #[test]
    fn a_wished_character_stands_after_who_the_lamp_is() {
        use pai_msgs::SetupCharacter;
        let wish = SetupCharacter {
            words: Some("calm, a bit cheeky".into()),
        };
        let told = wish.told();
        let with = with_character(DEFAULT_OPENING, told.as_deref());
        let after = with.strip_prefix(pai_mind::CHARACTER).unwrap();
        let rest = after.strip_prefix(told.as_deref().unwrap()).unwrap();
        assert_eq!(
            format!(
                "{}{}",
                pai_mind::CHARACTER,
                rest.strip_prefix('\n').unwrap()
            ),
            DEFAULT_OPENING
        );
        assert_eq!(with_character(DEFAULT_OPENING, None), DEFAULT_OPENING);
        // The world's part has it as the app set it; with nothing said or nothing set there is none.
        let by_world = |me| wished(pai_msgs::WorldMe::of(&me).as_ref());
        assert_eq!(by_world(serde_json::json!({"character": wish})), told);
        assert_eq!(by_world(serde_json::json!({})), None);
        assert_eq!(wished(None), None);
        assert_eq!(with_character("own", Some("told")), "told\nown");
    }

    /// A list given late makes the same opening as one given at start, the day's parts kept.
    #[test]
    fn a_skills_list_given_late_closes_the_opening_as_one_given_at_start() {
        let opening = format!(
            "character\nmanners\n{}\nseeing: ...",
            pai_thought::day::record_starts()
        );
        let skills = "- find: Find a thing.";
        let day = Some("the person's page");
        let at_start = pai_thought::day::with_day(&with_skills(&opening, Some(skills)), day);
        // Without it first, then with it once given, the day's parts kept.
        let without = pai_thought::day::with_day(&with_skills(&opening, None), day);
        assert!(!without.contains(skills));
        let late = pai_thought::day::with_day(&with_skills(&opening, Some(skills)), day);
        assert_eq!(late, at_start);
        assert!(late.ends_with(skills));
        assert_eq!(with_skills(&opening, None), opening);
    }

    /// The duplicate ask in thought-skill-twice was refused without a task row.
    /// Lose its act/progress message. Only the saved end for this exact ask
    /// lets the clock take the next step, with the same reason, just once.
    #[tokio::test]
    async fn a_skill_refused_without_a_work_row_cannot_hold_the_clock() {
        use pai_mind::model::{Scripted, Turn};
        use pai_msgs::ActHolds;
        use serde_json::json;

        for sent in [false, true] {
            let dir = tempfile::tempdir_in("/tmp").unwrap();
            let bus = Bus::new(dir.path()).unwrap();
            let mut out = bus
                .publisher_declared(&ActHolds::topic("tasks"), &ActHolds::declaration(), "tasks")
                .unwrap();
            let ask = "seeing: a desk\nlistening: nothing\nactions:\n- task: be a cat waking up {\"skill\": \"act-it-out\"}";
            let rest = "seeing: a desk\nlistening: nothing\nactions: none";
            let model = Scripted::new(vec![Turn::says(&[ask]), Turn::says(&[rest])]);
            let mut stream = Stream::new(model.clone(), "opening".into()).marked("run");
            let view = View {
                awake: true,
                people: 1,
                works: serde_json::from_value(
                    json!({"store_id": "5".repeat(32), "since_us": 1, "tasks": []}),
                )
                .unwrap(),
                ..View::default()
            };
            let mut ends = SkillEnds::default();
            let mut fresh = Fresh::default();
            stream.poll(1_000_000, &view, Fresh::default());
            let_pass(20).await;
            stream.poll(2_000_000, &view, Fresh::default());
            assert_eq!(stream.awaiting_skills().collect::<Vec<_>>(), ["run-1-0"]);
            let refusal = |id: &str| -> ActProgress {
                serde_json::from_value(
                    json!({"id": id, "status": "stopped", "kind": "work", "what": "run",
                    "why": "already_under_way", "began": false, "at_us": 2_100_000, "took_ms": 0}),
                )
                .unwrap()
            };
            let mut list = ActHolds::default();
            list.ends(refusal("other-1-0"));
            out.publish_json(2_100_000, &list).unwrap();
            ends.recover(&bus, &stream, "run", 3_000_000, &mut fresh);
            assert!(fresh.did.is_empty());
            stream.poll(3_000_000, &view, fresh);
            assert_eq!(model.asked().len(), 1);

            let act = refusal("run-1-0");
            list.ends(act.clone());
            if sent {
                list.told(&act.id);
            }
            out.publish_json(3_100_000, &list).unwrap();
            let mut fresh = Fresh::default();
            ends.recover(&bus, &stream, "run", 4_000_000, &mut fresh);
            assert_eq!(fresh.did.len(), 1);
            stream.poll(4_000_000, &view, fresh);
            let_pass(20).await;
            let asked = model.asked();
            assert_eq!(asked.len(), 2);
            let words = &asked[1].words;
            assert!(
                words.contains("dropped, already under way, your ask"),
                "{words}"
            );
            assert!(!words.contains("not begun yet"), "{words}");
            let mut late = Fresh::default();
            outcome_told(&act.end().unwrap(), "run", 5_000_000, &mut late);
            ends.recover(&bus, &stream, "run", 5_000_000, &mut late);
            assert!(late.did.is_empty());
        }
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
            RobotOutcome {
                effect: Some(pai_msgs::Effect::Already),
                ..ended("run-6-9", "light", "light.dimmer", "did", None)
            },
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
            ended(
                "run-7-0",
                "actions",
                "light.set",
                "failed",
                Some("not_known"),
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
                (
                    "light.dimmer",
                    "did, and nothing changed: it was so already, your ask",
                ),
                ("dance", "cut, stop, your ask"),
                ("say", "dropped, not_said, your ask"),
                ("set_timer", "failed, no_answer"),
                ("light.set", "nobody can tell whether it was done, your ask"),
            ]
        );
        // A talk of its own that was left unsaid is told with why, and one the voice couldn't say as before.
        for (why, told) in [
            (
                "already_said",
                "not said: they had heard it from you already",
            ),
            (
                "superseded",
                "they spoke first, so it wasn't said, and they haven't heard it",
            ),
            (
                "user_interrupted",
                "they spoke first, so it wasn't said, and they haven't heard it",
            ),
            (
                "not_now",
                "not said: it was taken back meanwhile, or somebody else had come in",
            ),
            (
                "others_are_talking",
                "not said: they are talking with each other",
            ),
            (
                "their_turn",
                "not said: you had asked them something, and it was still theirs to answer",
            ),
            (
                "asked_before",
                "not said: you have brought this up before, and they left it open",
            ),
            ("on_a_call", "not said: they are on the phone"),
            ("nobody_it_is_for", "not said: nobody is here it is for"),
            // Bare: told as a sentence it wished the same again no less often (Quiet's count, 30 Dec, #13165).
            ("no_verdict", "dropped, no_verdict, your ask"),
            ("late", "dropped, late, your ask"),
        ] {
            let talk = ended("run-5-3", "voice", "talk", "dropped", Some(why));
            outcome_told(&talk, "run", 9, &mut fresh);
            assert_eq!(fresh.did.pop().unwrap().went, told);
            let kept = ["others_are_talking", "on_a_call"].contains(&why);
            assert_eq!(
                std::mem::take(&mut fresh.no_room).len(),
                usize::from(kept),
                "{why}"
            );
            let first = ["superseded", "user_interrupted"].contains(&why);
            assert_eq!(
                std::mem::take(&mut fresh.gave_way).len(),
                usize::from(first),
                "{why}"
            );
            // Whatever it is told as, nobody heard it: what was asked for once waits on. Said to them already, it is done.
            let over = why == "already_said";
            assert_eq!(fresh.ended.pop().unwrap(), ("run-5-3".into(), over));
        }
        // A skill's run of which nothing was begun, for the talk of others, is kept as well. One that was cut had been noticed.
        for (went, why, kept) in [
            ("dropped", "others_are_talking", true),
            ("dropped", "on_a_call", true),
            ("dropped", "their_turn", false),
            ("cut", "others_are_talking", false),
        ] {
            let mut run = ended("run-5-fits-0", "skills", went, went, Some(why));
            run.what = "stuffy-air".into();
            outcome_told(&run, "run", 9, &mut fresh);
            assert_eq!(
                std::mem::take(&mut fresh.no_room).len(),
                usize::from(kept),
                "{went} {why}"
            );
            let told = fresh.did.pop().unwrap().went;
            assert_eq!(told.starts_with("not said: "), kept, "{told}");
            fresh.ended.pop();
        }
        // Nor is one cut before its end, unless a person stopped it. Words are told by themselves, so it is no act.
        for (why, heard, over) in [
            ("user_interrupted", 0, false),
            ("user_interrupted", 12, false),
            ("spoken_stop", 12, true),
        ] {
            let mut talk = ended("run-5-3", "voice", "talk", "cut", Some(why));
            talk.heard = Some(heard);
            let acts = fresh.did.len();
            outcome_told(&talk, "run", 9, &mut fresh);
            assert_eq!(fresh.did.len(), acts);
            assert_eq!(fresh.ended.pop().unwrap(), ("run-5-3".into(), over));
        }
        // "…" comes to its end without a sound.
        for (heard, over) in [(Some(0), false), (Some(12), true), (None, true)] {
            let mut talk = ended("run-5-3", "voice", "talk", "did", None);
            talk.heard = heard;
            outcome_told(&talk, "run", 9, &mut fresh);
            assert_eq!(fresh.ended.pop().unwrap(), ("run-5-3".into(), over));
        }
        // Held back while somebody is in need: told in words, and not why.
        let mut held = Fresh::default();
        let talk = ended("run-5-7", "voice", "talk", "dropped", Some("held"));
        outcome_told(&talk, "run", 9, &mut held);
        let told = held.did.pop().unwrap().went;
        assert_eq!(told, "not said: it had to wait just now");
        // A skill dropped as they weren't alone is still to come; one cut there had begun, and any other's code stays.
        for (ask, how, why, told) in [
            (
                "run-5-4",
                "dropped",
                "not_alone",
                "not done: somebody else was with them. Nobody noticed anything of it, so it is still to come",
            ),
            ("run-5-5", "cut", "not_alone", "cut, not_alone, your ask"),
            ("run-5-6", "dropped", "busy", "dropped, busy, your ask"),
            ("other-5", "dropped", "not_alone", "dropped, not_alone"),
        ] {
            let skill = ended(ask, "skills", "run.morning-agenda", how, Some(why));
            outcome_told(&skill, "run", 9, &mut fresh);
            assert_eq!(fresh.did.pop().unwrap().went, told);
        }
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
        // Told twice, it was done once.
        for _ in 0..2 {
            outcome_told(&danced, "run", 9, &mut fresh);
        }
        assert_eq!(fresh.did.len(), 10);
        assert_eq!(
            fresh.did.last().unwrap().went,
            "did; its light failed, not_reached, your ask"
        );
    }

    /// An act that `pai-act` wasn't there to take is told as ended, so a skill picked for the moment isn't
    /// "under way" for good, whoever else reads the topic for a person's stop: this process does. One it
    /// took has its end from there. A feeling is told no end either way.
    #[test]
    fn an_act_its_doer_did_not_take_is_told_as_ended() {
        let dir = tempfile::Builder::new()
            .prefix("th")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut acts = (bus.clone().rescan_every(Duration::ZERO))
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), SOURCE)
            .unwrap();
        let _stops = pai_thought::stops::listen(&bus, SOURCE).unwrap();
        let act = |kind: &str, what: &str| -> ActRequest {
            let told = serde_json::json!({"id": "run-1-fits", "at_us": 5, "from": "thought",
                "cause": "run-1-fits", "action": {"kind": kind, "what": what}});
            let act: ActRequest = serde_json::from_value(told).unwrap();
            act.check().unwrap();
            act
        };
        let water = act("skill", "sip-of-water");
        let did = ask_act(&mut acts, 9, &water).expect("an end");
        assert_eq!(did.ask, water.id);
        assert_eq!(did.went, "dropped, nobody is there to take it, your ask");
        assert!(ask_act(&mut acts, 9, &act("feel", "calm")).is_none());
        for _ in 0..2 {
            // It is up, and ends again.
            let mut doer = bus
                .subscribe(ActRequest::TOPIC, ActRequest::READER)
                .unwrap();
            assert!(ask_act(&mut acts, 10, &water).is_none());
            assert!(ask_act(&mut acts, 11, &water).is_none());
            let taken = doer.recv(Duration::from_secs(2)).unwrap().expect("the act");
            assert_eq!(taken.parse::<ActRequest>().unwrap().id, water.id);
            drop(doer);
            assert!(ask_act(&mut acts, 12, &water).is_some());
        }
    }

    /// An ordinary thought does not receive a second copy of the tools
    /// for spoken requests, even if the tool has choices or named steps.
    #[test]
    fn spoken_tools_stay_out_of_the_ordinary_opening() {
        let reply = serde_json::json!({"skills":[
            {"skill":"move","asked":true,"does":"Call whenever someone asks the lamp to move.", "on":["turn","nod"]},
            {"skill":"prepare-unplug","asked":true,"does":"Start a guarded fold."},
            {"skill":"pose","asked":true,"does":"Change height.", "takes":[{"name":"pose","about":"How tall to stand.","one_of":["normal","sit"]}]},
            {"skill":"posture","when":"When the person leans in.","does":"Ease the neck.", "on":["neck","trunk"]}
        ]});
        assert_eq!(
            Listed::from_reply(&reply).told.as_deref(),
            Some("No skill is available for a named task.")
        );
        let picks = pai_thought::fits::skills(&reply);
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0].name, "posture");
        assert_eq!(picks[0].steps, ["neck", "trunk"]);
    }

    #[test]
    fn the_ordinary_opening_lists_only_available_agent_pages() {
        let reply = serde_json::json!({"skills":[
            {"skill":"move","asked":true,"does":"Move on request."},
            {"skill":"hum","page":true,"does":"Hum.","turned":"off_until_tomorrow"},
            {"skill":"mail","page":true,"does":"Review mail.","turned":"off"},
            {"skill":"scan","page":true,"does":"Scan a page.","camera_waits":true},
            {"skill":"calendar","page":true,"does":"Read the calendar.","account":true},
            {"skill":"find","page":true,"does":"Find a thing."},
            {"skill":"sort","page":true,"does":"Sort notes.","turned":"on"}
        ]});
        let told = Listed::from_reply(&reply).told.unwrap();
        let (how, pages) = told.split_once('\n').unwrap();
        assert!(
            how.contains(r#"- task: what to do {"skill":"NAME"}"#),
            "{how}"
        );
        assert_eq!(pages, "- find: Find a thing.\n- sort: Sort notes.");
        assert_eq!(
            Listed::from_reply(&serde_json::json!({"brief": null})).pages,
            None
        );
        assert_eq!(
            Listed::from_reply(&serde_json::json!({"skills": []})).pages,
            Some(vec![])
        );
    }
    #[test]
    fn resting_skills_leave_both_choices_until_the_engine_lifts_the_pause() {
        for reason in [
            serde_json::json!("unnoticed"),
            serde_json::json!("snoozed"),
            serde_json::json!({"done": "just_drank"}),
        ] {
            let rest = serde_json::json!({"reason":reason,"until_us":100});
            let mut reply = serde_json::json!({"skills":[
                {"skill":"water","does":"Offer water.","turned":"on","when":"At the desk.","rest":rest},
                {"skill":"poem","does":"Read a poem.","turned":"on","page":true,"when":"At night.","rest":rest},
                {"skill":"notes","does":"Read notes.","turned":"on","page":true,"when":"At breakfast."}
            ]});
            let held = Listed::from_reply(&reply);
            assert_eq!(
                held.on.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
                ["notes"]
            );
            assert_eq!(held.pages.unwrap(), ["notes"]);
            assert!(!held.told.unwrap().contains("poem"));
            for row in reply["skills"].as_array_mut().unwrap() {
                row.as_object_mut().unwrap().remove("rest");
            }
            let ready = Listed::from_reply(&reply);
            assert_eq!(ready.on.len(), 3);
            assert_eq!(ready.pages.unwrap(), ["poem", "notes"]);
        }
    }

    /// By the world's two halves the opening, the pages and the choice for a moment are what the skills' own list makes of them: with one that is off, one that waits
    /// for the camera, one that rests, and one with a kind turned off by itself. With one half unknown nothing is said of them.
    #[test]
    fn its_skills_by_the_world_are_those_of_their_own_list() {
        use pai_msgs::{SkillListed, SkillNow, WorldCan};
        let rows = serde_json::json!([
            {"skill": "air", "does": "Tells of the air.", "when": "The air is bad.", "by_itself": "The air is bad.", "turned": "on",
             "steps": ["stuffy", "dusty"], "on": ["stuffy"], "did_ms": 5, "did_parts": [["spoke", "did"]],
             "kinds": [{"kind": "dusty", "skill": "dusty-air", "turned": "off", "seen": "signals.air.dust"}, {"kind": "stuffy", "skill": "stuffy-air", "turned": "on"}]},
            {"skill": "poem", "does": "Reads a poem.", "turned": "off_until_tomorrow", "page": true, "when": "At night."},
            {"skill": "looks", "does": "Looks about.", "turned": "on", "when": "At noon.", "camera_waits": true},
            {"skill": "water", "does": "Offers water.", "turned": "on", "when": "At the desk.", "rest": {"reason": "snoozed", "until_us": 9}},
            {"skill": "notes", "does": "Reads notes.", "turned": "on", "page": true, "when": "At breakfast."},
            {"skill": "warns", "does": "Warns.", "when": "It burns."},
        ]);
        let listed: Vec<SkillListed> = serde_json::from_value(rows.clone()).unwrap();
        let can = serde_json::to_value(WorldCan::of(&listed)).unwrap();
        let now = serde_json::to_value(SkillNow::of(&listed)).unwrap();
        let own = Listed::from_reply(&serde_json::json!({"skills": rows}));
        assert_eq!(own.on.len(), 3);
        assert_eq!(own.on[0].steps, ["stuffy"]);
        assert_eq!(Listed::by_the_world(&can, &now), Some(own));
        assert_eq!(Listed::by_the_world(&can, &Value::Null), None);
        assert_eq!(Listed::by_the_world(&Value::Null, &now), None);
    }

    #[test]
    fn the_step_can_start_only_the_pages_it_was_shown() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut reader = bus
            .subscribe_typed(
                TasksRequest::TOPIC,
                TasksRequest::READER,
                TasksRequest::TYPE,
            )
            .unwrap();
        let mut starts = bus
            .publisher_declared(TasksRequest::TOPIC, &TasksRequest::declaration(), SOURCE)
            .unwrap();
        let listed = Listed::from_reply(&serde_json::json!({"skills":[
            {"skill":"find","does":"Find the notes.","page":true},
            {"skill":"paused","does":"Read.","page":true,"turned":"on",
             "rest":{"reason":"unnoticed","until_us":100}},
            {"skill":"off","does":"Off.","page":true,"turned":"off"},
            {"skill":"scan","does":"Scan.","page":true,"camera_waits":true},
            {"skill":"mail","does":"Read mail.","page":true,"account":true},
            {"skill":"pose","does":"Move."}
        ]}));
        let mut send = |name: &str, list: &Listed| {
            let start: TasksRequest = serde_json::from_value(serde_json::json!({
                "id":"thought-1","at_us":9,"from":"thought","skill":name,"words":"find notes"
            }))
            .unwrap();
            ask_start(&mut starts, 9, &start, list)
        };
        for name in ["timer", "agent", "off", "scan", "mail", "pose", "paused"] {
            let end = send(name, &listed).unwrap();
            assert!(end.went.contains(&format!("no_skill: {name}")));
        }
        assert!(
            send("find", &Listed::default())
                .unwrap()
                .went
                .contains("unavailable")
        );
        assert!(reader.recv(Duration::ZERO).unwrap().is_none());
        assert!(send("find", &listed).is_none());
        let one = reader.recv(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(
            one.parse::<TasksRequest>().unwrap().skill.as_deref(),
            Some("find")
        );
        assert!(reader.recv(Duration::ZERO).unwrap().is_none());
    }

    /// Another act in its place begins no thought, whether or not its end names that ask. What a person stopped does, though it names their stop, and so does what failed.
    #[test]
    fn only_an_act_that_came_to_nothing_is_something_to_understand() {
        for (who, end, why, by, by_ask, outdone) in [
            ("light", "cut", "replaced", Some("light"), None, true),
            ("light", "cut", "outranked", Some("person"), None, true),
            ("body", "cut", "outranked", Some("voice"), None, true),
            ("body", "cut", "instead", Some("talk"), Some("d-1-m1"), true),
            ("body", "cut", "asleep", None, None, true),
            ("body", "failed", "asleep", None, None, true),
            ("body", "cut", "stop", Some("person"), Some("stop-1"), false),
            (
                "body",
                "cut",
                "stopped",
                Some("person"),
                Some("stop-1"),
                false,
            ),
            (
                "body",
                "cut",
                "hand",
                Some("person"),
                Some("touch-1"),
                false,
            ),
            ("body", "failed", "servo", None, None, false),
        ] {
            let end: RobotOutcome = serde_json::from_value(serde_json::json!({
                "ask": "run-3-1", "who": who, "what": "x", "outcome": end, "why": why, "by": by,
                "by_ask": by_ask, "at_us": 5, "took_ms": 1,
            }))
            .unwrap();
            let mut fresh = Fresh::default();
            outcome_told(&end, "run", 9, &mut fresh);
            assert_eq!(fresh.outdone.len(), usize::from(outdone), "{why} by {by:?}");
            assert_eq!(fresh.did.len(), 1, "{why}: told all the same");
        }
    }
}
