//! The step's record, read from the model's text: the ten answers and the actions.
//!
//! The seam piece 9 builds on (#11876 c7959509266): [`parse`] alone is called by the stream.
//! This first body takes the plain form the default opening asks for: ten `name: text` lines,
//! then `actions:` and one `- kind: what {args}` line for each action. Small slips are taken:
//! any case, a leading `-`, `*` or number, `action selection`, `action_selection` or `selection`,
//! and an answer left out (empty). A kind not on the contract's list, or an action the contract
//! refuses, refuses the whole record, so no act the contract doesn't know reaches an actor.
//!
//! The record is the contract's own types (`pai_msgs::StepAnswers`, `StepAction`, `ActionKind`,
//! contract 0.33), so what [`parse`] gives is what `thought/step` carries.
pub use pai_msgs::{ActionKind as Kind, StepAction as Action, StepAnswers as Answers};
use pai_msgs::{AttendsTo, BodyMoveRequest, MindTalk, RobotTool, ThoughtStep, ToolCaller};
use serde_json::{Map, Value};

/// A step's record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub answers: Answers,
    pub actions: Vec<Action>,
    /// Actions left out, each as the model wrote it and why: no move of the body's, or a light
    /// or a time that is none. The rest of the record stands, and the model is told of these.
    pub dropped: Vec<(String, &'static str)>,
    /// The places in `actions` of those the model marked as asked for by a person ([`ASKED`]).
    /// Which line asked is the stream's to say, as it knows what the step was told.
    pub asked: Vec<usize>,
    /// The line of the model's text each of `actions` was read from, so one can be taken out of it
    /// ([`without`]).
    pub lines: Vec<usize>,
    /// What the step attends to, when its `attending` line says ([`attending`]).
    pub attending: Option<Attending>,
    /// What it waits for, when its `waits for` line says ([`crate::waits`]).
    pub waits: Option<crate::waits::Said>,
}

/// What a step's `attending` line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attending {
    /// The same as before.
    Still,
    /// This, and which one: always named for a thing, never for nothing.
    On(AttendsTo, Option<String>),
}

/// The `attending` line: its first word is `person`, `thing`, `nothing` or `still`, and the rest says
/// which one. `None` for any other word and for a thing without its name: that changes nothing, as a
/// mood that names no feeling does.
fn attending(text: &str) -> Option<Attending> {
    let text = cut(text);
    let word = (text.find(|c: char| !c.is_ascii_alphabetic())).unwrap_or(text.len());
    let (word, which) = text.split_at(word);
    let which = which
        .trim_start_matches([' ', ',', ':', '-'])
        .trim_end_matches(['.', ' ']);
    if which.chars().any(char::is_control) {
        return None;
    }
    let which = (!which.is_empty()).then(|| which.to_owned());
    match word.to_ascii_lowercase().as_str() {
        "still" => Some(Attending::Still),
        "person" => Some(Attending::On(AttendsTo::Person, which)),
        "thing" if which.is_some() => Some(Attending::On(AttendsTo::Thing, which)),
        "nothing" => Some(Attending::On(AttendsTo::Nothing, None)),
        _ => None,
    }
}

/// Why a record was refused: a short reason for the journal, never the model's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// The most actions one step carries, as the contract has it.
pub const MOST_ACTIONS: usize = ThoughtStep::ACTIONS_MOST;

/// The kinds by the names the model writes: a tool by its own (contract 0.188's list), the rest by
/// the contract's. A look is a move of the body's ([`look`]).
pub fn kind(name: &str) -> Option<Kind> {
    match name {
        "move" => Some(Kind::Act),
        "look" => Some(Kind::Body),
        "web search" => Some(Kind::Search),
        name if WHEN_THEY_TURN.contains(&name) => Some(Kind::Talk),
        _ => serde_json::from_value(Value::String(name.to_owned())).ok(),
    }
}

/// How the opening asks for a talk that waits until somebody turns to the lamp
/// (`- when they turn to me: say hello`), and the short of it.
const WHEN_THEY_TURN: [&str; 2] = ["when they turn to me", "when they turn"];

/// A kind by the name the model writes.
pub fn name(kind: Kind) -> String {
    match kind {
        Kind::Body => return "act".to_owned(),
        Kind::Search => return "web_search".to_owned(),
        _ => {}
    }
    serde_json::to_value(kind)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// `text` trimmed and cut to the contract's bytes for one answer, on a character's edge.
fn cut(text: &str) -> String {
    let text = text.trim();
    let mut end = text.len().min(ThoughtStep::TEXT_MOST);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].trim_end().to_owned()
}

/// A line's label and the rest, with a leading bullet or number taken off.
pub(crate) fn labelled(line: &str) -> Option<(String, &str)> {
    let line = line
        .trim()
        .trim_start_matches(|c: char| c == '-' || c == '*' || c == '#' || c.is_ascii_digit())
        .trim_start_matches(['.', ')'])
        .trim();
    let (label, rest) = line.split_once(':')?;
    let label = label
        .trim()
        .trim_matches('*')
        .to_ascii_lowercase()
        .replace(['_', '-'], " ");
    // `**listening:** for me: ...` leaves the bold's end before the value, which then read as not for
    // the lamp, and `**actions:** none` as no action, the whole record refused (tests-9674 on #12464).
    // A whole line in bold leaves its end after the value, which the talker would be handed.
    Some((label, rest.trim().trim_matches('*').trim()))
}

/// What the model writes after an act a person asked for: `- skill: dance (asked)`.
pub const ASKED: &str = "(asked)";

/// `line` without [`ASKED`] at its end, in any case, and whether it was there.
fn marked(line: &str) -> (&str, bool) {
    let act = line.trim_end_matches(|c: char| c.is_whitespace() || c == '*' || c == '.');
    match act
        .len()
        .checked_sub(ASKED.len())
        .and_then(|at| act.split_at_checked(at))
    {
        Some((act, mark)) if mark.eq_ignore_ascii_case(ASKED) => (act, true),
        _ => (line, false),
    }
}

fn action(line: &str) -> Result<Option<Action>, Refused> {
    let Some((label, rest)) = labelled(line) else {
        return Ok(None);
    };
    let label = label.trim();
    let kind = kind(label).ok_or(Refused("an action of a kind not on the list"))?;
    // `act: none` asks for what `none` does. Taken by its name, it was an act that isn't there.
    if says_none(rest) {
        return Ok(None);
    }
    let (what, mut args): (&str, std::collections::BTreeMap<String, Value>) = match rest.find('{') {
        Some(open) => {
            let args = serde_json::from_str::<Map<String, Value>>(rest[open..].trim())
                .map_err(|_| Refused("an action's args are not an object"))?;
            (&rest[..open], args.into_iter().collect())
        }
        None => (rest, Default::default()),
    };
    let what = cut(what);
    if WHEN_THEY_TURN.contains(&label) {
        args.insert(Action::WHEN.to_owned(), Value::from(Action::TURNED));
    }
    // Only pai-learn makes profiles. Drop the retired spelling and the typed target alike,
    // leaving any other actions in the step intact.
    let what = if kind != Kind::Note {
        what
    } else if args.contains_key("about") || after(ABOUT_THEM, &what).is_some() {
        return Err(Refused(OLD_PROFILE));
    } else if let Some(moment) = after(TO_KEEP, &what) {
        // A moment kept for good goes out typed too: its picture goes to memory by the field.
        args.insert("keep".to_owned(), Value::from(true));
        cut(moment)
    } else if let Some(happened) = after(TODAY, &what) {
        // The day's page is where a note goes by itself, so there is nothing to type.
        cut(happened)
    } else {
        what
    };
    if what.is_empty() {
        return Err(Refused("an action with nothing to do"));
    }
    let what = match kind {
        Kind::Body if label == "look" => look(&what).ok_or(Refused(NOT_A_MOVE))?.to_owned(),
        Kind::Light => light(&what, &mut args)?,
        _ => what,
    };
    // How it stands and where it looks are the body's, and no file's (contract 0.197), and where it
    // aims goes in `at`. Anything else is an act by its name in the library, which `pai-act` knows.
    // Whichever of the two kinds it was written as.
    let (kind, what) = match kind {
        Kind::Act | Kind::Body => match body_move(&what) {
            Some((step, at)) => {
                if !at.is_empty() {
                    args.entry("at".to_owned())
                        .or_insert_with(|| Value::from(at));
                }
                (Kind::Body, step.to_owned())
            }
            None => {
                if kind == Kind::Body {
                    // Its file takes no aim and no level.
                    args.retain(|name, _| ["size", "speed"].contains(&name.as_str()));
                }
                let named = act_name(&what);
                // `act: look desk` is `look: desk`.
                match after("look", &named.replace('_', " ")).and_then(look) {
                    Some(step) => (Kind::Body, step.to_owned()),
                    None => (Kind::Act, named),
                }
            }
        },
        _ => (kind, what),
    };
    let action = Action {
        kind,
        what,
        args,
        answers: None,
    };
    // A timer goes nowhere from here: it is the talk's, whatever it says (`stream::its_own`).
    if kind != Kind::Timer {
        action
            .check()
            .map_err(|_| Refused("an action the contract refuses"))?;
    }
    Ok(Some(action))
}

/// The words a move of the body's own may begin with, whatever follows it: how the lamp stands
/// (contract 0.119) and sits (0.148), and where it looks.
pub const MOVES: [&str; 6] = [
    BodyMoveRequest::STAND,
    BodyMoveRequest::FOLD,
    BodyMoveRequest::SHIFT,
    "glance",
    "look",
    "turn away",
];

/// `opening` with the examples' acts that there are (`act/library`): an example that did one that was
/// taken out would teach it to ask for what isn't there. The rest of such an example stays.
pub fn taught(opening: &str, acts: &pai_msgs::ActLibrary) -> String {
    let is_there = |line: &&str| {
        let Some(name) = line.strip_prefix("- act: ") else {
            return true;
        };
        // The form's own line says what may stand there.
        name.contains([' ', '.']) || acts.acts.iter().any(|act| act.name == name)
    };
    let lines: Vec<&str> = opening.lines().filter(is_there).collect();
    lines.join("\n")
}

/// An act's name as its file has it: `Happy wiggle.` is `happy_wiggle`, and so is `act: happy wiggle`,
/// the label written twice.
fn act_name(what: &str) -> String {
    let bare = |text: &str| {
        text.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace())
            .to_owned()
    };
    let named = bare(&what.to_ascii_lowercase());
    let once = named
        .strip_prefix("act")
        .filter(|rest| rest.starts_with([' ', '_', '-', '.', ':']))
        .map(bare);
    once.unwrap_or(named).replace([' ', '-'], "_")
}

/// The looks that name their own side, as the model writes them and as the body plays them.
const SIDES: [(&str, &str); 4] = [
    ("look left", "look_left"),
    ("look right", "look_right"),
    ("look up", "look_up"),
    ("look down", "look_down"),
];

/// Why a look is left out: the body turns to no such place. Only that action goes; the record stands,
/// so a step's talk or light isn't lost for one loose look.
const NOT_A_MOVE: &str = "a look at no place of the tool's";

/// Why a light is left out: none of the `light` tool's words, or a time that is no whole seconds.
const NOT_A_LIGHT: &str = "a light the tool doesn't take";

/// Why a light is left out: only a light with its time goes back by itself, and one that stays is a
/// person's.
const NO_TIME: &str = "a light without its seconds";

/// The move that looks at `at`, one of the `look` tool's places: the body's whole-arm look there.
fn look(at: &str) -> Option<&'static str> {
    let at = at
        .trim_matches(|c: char| c.is_ascii_punctuation() || c == ' ')
        .to_ascii_lowercase();
    pai_mind::acts::looks(&at)
}

/// What a light action asks for. With `seconds` it is the `light` tool's call, checked as its door
/// does. Without, it is a light of the stream's own as before, which `pai-act` ends: a colour,
/// `dim`, `lift`, `settle` or `off`; the tool's other words need their time.
fn light(
    what: &str,
    args: &mut std::collections::BTreeMap<String, Value>,
) -> Result<String, Refused> {
    let word = what
        .trim_matches(|c: char| c.is_ascii_punctuation() || c == ' ')
        .to_ascii_lowercase();
    if !args.contains_key(SECONDS) {
        return match word.as_str() {
            "brighter" => Ok("lift".to_owned()),
            "dimmer" => Ok("dim".to_owned()),
            "on" | "warmer" | "cooler" | "1" | "2" | "3" | "4" | "5" => Err(Refused(NO_TIME)),
            _ => Ok(what.to_owned()),
        };
    }
    let to = match word.as_str() {
        "lift" => "brighter".to_owned(),
        "dim" => "dimmer".to_owned(),
        _ => word,
    };
    // Its time is all the tool takes beside the word: anything else the model put there goes.
    args.retain(|name, _| [SECONDS, "pattern", UNTIL].contains(&name.as_str()));
    RobotTool::check("light", &light_call(&to, args), ToolCaller::Thinking)
        .map_err(|_| Refused(NOT_A_LIGHT))?;
    Ok(to)
}

/// For how long, in the `light` tool's inputs and a light action's `args`.
pub const SECONDS: &str = "seconds";

/// Who has to come, or go, for it to end sooner, in the same place.
const UNTIL: &str = "until";

/// A light action with its time as the `light` tool's inputs.
pub fn light_call(to: &str, args: &std::collections::BTreeMap<String, Value>) -> Value {
    let mut call: Map<String, Value> = args.clone().into_iter().collect();
    call.insert("to".to_owned(), Value::from(to));
    Value::Object(call)
}

/// The body's own move `text` names, and where it aims. One of the body's own names exactly
/// (`pai_msgs::BodyMoveRequest::NAMED`, "look down" written for `look_down`) is taken as it is.
/// Otherwise one of [`MOVES`] at the start, in any case, and the rest after it: `glance at the
/// door` gives `("glance", "at the door")`. A look that names its side keeps it, and the rest after
/// it: `look left at the plant` gives `("look_left", "at the plant")` ([`SIDES`]). `look` alone
/// turns the head to the face in view, so it takes no aim but "at …": "look away" would turn the
/// head the opposite way, and is no move (#12524).
/// `None` when it names none, as an act of the library does, or runs one into a word (`looking`).
/// `turn_away` and `turn-away` are taken as `turn away`.
fn body_move(text: &str) -> Option<(&'static str, &str)> {
    let trimmed = text
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_punctuation());
    let named = trimmed.to_ascii_lowercase().replace(' ', "_");
    if let Some(name) = pai_msgs::BodyMoveRequest::NAMED
        .iter()
        .find(|name| **name == named)
    {
        return Some((*name, ""));
    }
    let lower = text.to_ascii_lowercase();
    let lower = lower
        .replacen("turn_away", "turn away", 1)
        .replacen("turn-away", "turn away", 1);
    let sided = lower.replacen("look_", "look ", 1);
    if let Some((name, at)) = SIDES.iter().find_map(|(words, name)| {
        let rest = sided.strip_prefix(words)?;
        if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return None;
        }
        // From the original text: the side's words keep every byte where it was.
        let at = text.get(words.len()..)?;
        Some((
            *name,
            at.trim_start_matches([' ', ',', '.', ':', ';']).trim(),
        ))
    }) {
        return Some((name, at));
    }
    MOVES.iter().find_map(|&step| {
        let rest = lower.strip_prefix(step)?;
        let next = rest.chars().next();
        if next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return None;
        }
        // The rest from the original text: the same length after the move (the lowering and the
        // `turn away` spellings keep every byte where it was).
        let at = text
            .get(step.len()..)?
            .trim_start_matches([' ', ',', '.', ':', ';'])
            .trim();
        let aimed_at = at
            .get(..2)
            .is_some_and(|head| head.eq_ignore_ascii_case("at"))
            && at.get(2..).is_some_and(|rest| {
                rest.chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_alphanumeric())
            });
        if step == "look" && !at.is_empty() && !aimed_at {
            return None;
        }
        Some((step, at))
    })
}

const OLD_PROFILE: &str = "a retired personal note";
/// The old record's personal target, still possible from an earlier opening.
pub const ABOUT_THEM: &str = "about them:";

/// How the opening asks for a moment to be kept for good with its picture (`moment.rs`):
/// `- note: to keep: <what happened>`.
pub const TO_KEEP: &str = "to keep:";

/// How the opening asks for what happened today, for the day's page: `- note: today: <what happened>`.
pub const TODAY: &str = "today:";

/// What follows `head` at the start of `text`, in any case.
fn after<'a>(head: &str, text: &'a str) -> Option<&'a str> {
    let (start, rest) = text.split_at_checked(head.len())?;
    start.eq_ignore_ascii_case(head).then_some(rest.trim())
}

fn push(record: &mut Record, action: Action, asked: bool, line: usize) -> Result<(), Refused> {
    if record.actions.len() == MOST_ACTIONS {
        return Err(Refused("more actions than a step may carry"));
    }
    if asked {
        record.asked.push(record.actions.len());
    }
    record.actions.push(action);
    record.lines.push(line);
    Ok(())
}

/// Whether only the action goes for `why`, and the record stands.
fn left_out(why: &str) -> bool {
    [NOT_A_MOVE, NOT_A_LIGHT, NO_TIME, OLD_PROFILE].contains(&why)
}

/// An action the record goes on without, with the code its ask ends with.
fn leave_out(record: &mut Record, line: &str, why: &str) {
    let why = match why {
        OLD_PROFILE => "retired_profile",
        NOT_A_MOVE => "unknown_move",
        NOT_A_LIGHT => "unknown_light",
        _ => "no_seconds",
    };
    let ask =
        labelled(line).map_or_else(|| line.to_owned(), |(kind, what)| format!("{kind} {what}"));
    record.dropped.push((cut(&ask), why));
}

/// No action: empty, `none` or `nothing`, the word the nine lines use for "nothing to say".
pub fn empty(text: &str) -> bool {
    let text = text.trim().trim_end_matches('.');
    text.is_empty() || text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("nothing")
}

/// Whether an action's words are the word for no action, and not missing.
fn says_none(what: &str) -> bool {
    !what.trim().is_empty() && empty(what)
}

/// Whether `act` is work the person is asked about first. A skill is started at once, by its name.
pub(crate) fn offered_work(act: &Action) -> bool {
    act.kind == Kind::Task && !act.args.contains_key(pai_msgs::ActRequest::SKILL)
}

/// The package a talk hands `pai-talk` (contract 0.97; the PM's 22:46 on #12464, point 2): when
/// a step speaks, its moves, its light and its feeling go in the talk's own `args` (`moves`,
/// `light`, `feeling`), and no longer as acts of their own, so nothing plays twice and `pai-talk`
/// has the last say. What the talker has no mark for, a light's `level` too, stays the step's own
/// act, so it still plays, and so does a move or a light a person asked for (`answers`): a mark in
/// the lamp's words is the lamp's own idea. A step with no talk keeps its acts, and so does one
/// whose package the contract would refuse: the talk always goes. `left` is the side a `glance`
/// takes.
///
/// Its task goes there too (`task`, contract 0.109): the talker asks before any work starts, and
/// the person's yes comes to the talker. A step with a task and no talk asks it with one.
pub fn packaged(record: Record, left: bool) -> Record {
    let place = |is: &dyn Fn(&Action) -> bool| record.actions.iter().position(is);
    let (talks, task) = (
        // One that waits says nothing now: what the step does now is no part of it.
        place(&|act| act.kind == Kind::Talk && !act.waits_for_a_turn()),
        place(&offered_work),
    );
    let Some(at) = talks.or(task) else {
        return record;
    };
    let mut packed = record.clone();
    let work = task.map(|task| packed.actions[task].what.clone());
    if talks.is_none() {
        packed.actions[at].kind = Kind::Talk;
        packed.actions[at].what = pai_msgs::MindTalk::OFFER_TASK.to_owned();
    }
    let mut talk = packed.actions.remove(at);
    let mut moves = Vec::new();
    let mut light = None;
    // One already made the talk above is not among the acts any more.
    let mut offered = talks.is_none();
    packed.actions.retain(|act| match act.kind {
        // Asked for by a person: an act of its own, that says so.
        Kind::Act | Kind::Body | Kind::Light if act.answers.is_some() => true,
        // The talker marks the acts the lamp has: a name it lacks is left out there.
        Kind::Act if moves.len() < MOVES_MOST => {
            moves.push(Value::from(act.what.clone()));
            false
        }
        Kind::Body if moves.len() < MOVES_MOST => match body_name(&act.what, left) {
            Some(name) => {
                moves.push(Value::from(name));
                false
            }
            None => true,
        },
        Kind::Task if !offered && offered_work(act) => {
            offered = true;
            false
        }
        Kind::Light
            if light.is_none()
                && LIGHTS_MARKED.contains(&act.what.as_str())
                && !act.args.contains_key("level")
                && !act.args.contains_key(SECONDS) =>
        {
            light = Some(act.what.clone());
            false
        }
        _ => true,
    });
    if crate::feeling::named(&packed.answers.mood).is_some() {
        // Its name alone: how strong it is, the body and the light show.
        let name = packed.answers.mood.split(',').next().unwrap_or_default();
        let feeling = name.trim().to_ascii_lowercase();
        talk.args
            .insert(MindTalk::FEELING.to_owned(), Value::from(feeling));
    }
    if !moves.is_empty() {
        talk.args
            .insert(MindTalk::MOVES.to_owned(), Value::from(moves));
    }
    if let Some(what) = light {
        talk.args
            .insert(MindTalk::LIGHT.to_owned(), Value::from(what));
    }
    if let Some(work) = work {
        talk.args
            .insert(MindTalk::TASK.to_owned(), Value::from(work));
    }
    if talk.check().is_err() {
        return record;
    }
    // Back where it stood among what is left, so the acts keep their order.
    let before = record.actions[..at]
        .iter()
        .filter(|act| packed.actions.contains(act))
        .count();
    packed.actions.insert(before, talk);
    packed
}

/// The most moves one talk's package names.
pub const MOVES_MOST: usize = 3;

/// The lights the talker can mark in its words (`pai-mind`'s `marks::LIGHTS`).
const LIGHTS_MARKED: [&str; 4] = ["warm", "dim", "lift", "settle"];

/// The body's own name for one of the opening's moves, as `pai-act` gives it to the body
/// (`move_of` in `os/crates/act/src/turns.rs`): the talker marks only those names. `None` for a
/// word the body has no name for.
fn body_name(what: &str, left: bool) -> Option<&'static str> {
    let name = match what {
        "look" => "look_at_face",
        "glance" if left => "look_left",
        "glance" => "look_right",
        "turn away" => "look_down",
        other => other,
    };
    pai_msgs::BodyMoveRequest::NAMED
        .into_iter()
        .find(|known| *known == name)
}

/// The model's answer without those of its `talk` actions whose words are among `left_out`.
pub fn without_talks(text: &str, left_out: &[&str]) -> String {
    let wished = |line: &str| {
        let (label, rest) = labelled(line)?;
        let words = rest.split('{').next().unwrap_or_default();
        (kind(label.trim()) == Some(Kind::Talk)).then(|| cut(words))
    };
    let lines = text.lines().enumerate();
    let lines = lines
        .filter(|(_, line)| wished(line).is_some_and(|words| left_out.contains(&words.as_str())));
    without(text, &lines.map(|(n, _)| n).collect::<Vec<_>>())
}

/// The model's answer without the actions on its lines `left_out`, as the stream's history keeps
/// it: the model writes again what it sees it wrote. An answer to a person left standing there came
/// back as a remark of the lamp's own in 6 of 9 runs, though it was never sent (core-loop-m2's
/// count on #12831, 24 Dec, c8030574041).
pub fn without(text: &str, left_out: &[usize]) -> String {
    if left_out.is_empty() {
        return text.to_owned();
    }
    let mut kept = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if !left_out.contains(&n) {
            kept.push(line);
        } else if let Some((label, _)) = labelled(line)
            && label == "actions"
        {
            // One action, on the label's own line.
            kept.push("actions: none");
        }
    }
    let label = kept.iter().rposition(|line| {
        labelled(line).is_some_and(|(label, rest)| label == "actions" && rest.trim().is_empty())
    });
    if let Some(at) = label
        && (kept[at + 1..].iter())
            .find(|line| !line.trim().is_empty())
            .is_none_or(|next| is_a_line(next))
    {
        kept[at] = "actions: none";
    }
    kept.join("\n")
}

/// A light that goes from the one there is: a step, by the names it has with its time and without.
const STEPS_OF_LIGHT: [&str; 6] = ["brighter", "dimmer", "warmer", "cooler", "lift", "dim"];

/// Takes out the steps of light, as another light shows by now than the moment told of: the wish was for that one. The lines of those taken out,
/// for [`without`].
pub fn without_steps_of_light(record: &mut Record) -> Vec<usize> {
    let mut lines = std::mem::take(&mut record.lines).into_iter();
    let mut out = Vec::new();
    record.actions.retain(|act| {
        let written = lines.next();
        let step = act.kind == Kind::Light && STEPS_OF_LIGHT.contains(&act.what.as_str());
        match step {
            true => out.extend(written),
            false => record.lines.extend(written),
        }
        !step
    });
    out
}

/// Of a step that wasn't asked what it wants to do: what only thinks stays, a note, a look-up and what it means to do later, and what it
/// has to say, which its voice weighs and which may be a danger that nothing else has told of. The rest is taken out, and its eyes stay on
/// what they were on, if it `looks` at anything yet. The lines of those taken out, for [`without`].
pub fn only_thinks(record: &mut Record, looks: bool) -> Vec<usize> {
    let thinks = [Kind::Note, Kind::Search, Kind::Intention, Kind::Talk];
    let mut lines = std::mem::take(&mut record.lines).into_iter();
    let mut out = Vec::new();
    record.actions.retain(|act| {
        let written = lines.next();
        let stays = thinks.contains(&act.kind);
        match stays {
            true => record.lines.extend(written),
            false => out.extend(written),
        }
        stays
    });
    record.asked.clear();
    record.dropped.clear();
    if looks {
        record.attending = record.attending.take().map(|_| Attending::Still);
    }
    out
}

/// Where a line of the record goes by its label: ten of the twelve. What it attends to and what it waits for are states the stream holds.
fn answer<'a>(answers: &'a mut Answers, label: &str) -> Option<&'a mut String> {
    Some(match label {
        "seeing" => &mut answers.seeing,
        "listening" => &mut answers.listening,
        "people" | "the people" => &mut answers.people,
        "mood" | "the mood" => &mut answers.mood,
        "awareness" => &mut answers.awareness,
        "thought" => &mut answers.thought,
        "habits" => &mut answers.habits,
        "action selection" | "selection" => &mut answers.selection,
        "learning" => &mut answers.learning,
        "my notes" | "notes" => &mut answers.notes,
        _ => return None,
    })
}

/// Whether `line` is one of the twelve, and no action: those stand behind a dash.
fn is_a_line(line: &str) -> bool {
    !line.trim_start().starts_with('-')
        && labelled(line).is_some_and(|(label, _)| {
            matches!(label.as_str(), "attending" | "waits for")
                || answer(&mut Answers::default(), &label).is_some()
        })
}

/// Of an answer still being written, its actions once they are whole: it was asked for them first, and the twelve lines have begun
/// behind them ([`crate::stream`]'s `ACTS_FIRST`). None in the usual order, where they are the end.
pub fn acts_written(text: &str) -> Option<&str> {
    let (mut acts, mut at) = (false, 0);
    for line in text.split_inclusive('\n') {
        if acts && is_a_line(line) {
            return Some(&text[..at]);
        }
        acts |= labelled(line).is_some_and(|(label, _)| label == "actions");
        at += line.len();
    }
    None
}

/// Reads a step's record from the model's whole answer, its actions last or first.
pub fn parse(text: &str) -> Result<Record, Refused> {
    let mut record = Record::default();
    let mut any = false;
    let mut in_actions = false;
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with("```") {
            continue;
        }
        in_actions &= !is_a_line(line);
        if in_actions {
            let (act, asked) = marked(line);
            match action(act) {
                Err(Refused(why)) if left_out(why) => leave_out(&mut record, act, why),
                Err(why) => return Err(why),
                Ok(Some(action)) => push(&mut record, action, asked, n)?,
                Ok(None)
                    // A bare "- none" below "actions:" says the same: 24 of 28 thoughts in eight recordings that were thrown away whole were just that (tests-9674 on #13392, 1 January).
                    if empty(line.trim_start_matches([' ', '\t', '-', '*']))
                        || labelled(act).is_some_and(|(_, what)| says_none(what)) => {}
                Ok(None) => return Err(Refused("a line under actions that is no action")),
            }
            continue;
        }
        let Some((label, rest)) = labelled(line) else {
            continue;
        };
        match label.as_str() {
            // No answer of the ten: a state the stream holds.
            "attending" => {
                record.attending = attending(rest);
                continue;
            }
            "waits for" => {
                record.waits = Some(crate::waits::read(rest));
                continue;
            }
            "actions" => {
                in_actions = true;
                any = true;
                // `actions: none` (or `nothing`), or one action, on the same line.
                if !empty(rest) {
                    let (act, asked) = marked(rest);
                    match action(act) {
                        Err(Refused(why)) if left_out(why) => {
                            leave_out(&mut record, act, why);
                        }
                        Err(why) => return Err(why),
                        Ok(Some(action)) => push(&mut record, action, asked, n)?,
                        Ok(None) if labelled(act).is_some_and(|(_, what)| says_none(what)) => {}
                        Ok(None) => return Err(Refused("a line under actions that is no action")),
                    }
                }
                continue;
            }
            _ => {}
        }
        let Some(answer) = answer(&mut record.answers, &label) else {
            continue;
        };
        *answer = cut(rest);
        any = true;
    }
    if !any {
        return Err(Refused("no record in the answer"));
    }
    if record.answers.check().is_err() {
        return Err(Refused("an answer the contract refuses"));
    }
    Ok(record)
}
