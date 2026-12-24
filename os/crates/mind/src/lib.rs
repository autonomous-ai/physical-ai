//! Brain v3's mind, first version (`docs/brain-v3.md`, piece 6; `docs/brain-v3-contract.md`).
//!
//! One handler, [`Mind::hear`], serves two doors: the voice's existing hand-over, a loopback
//! chat-completions endpoint ([`http`], `docs/second-voice.md` "Local agent as the mind"), and the
//! bus asks `mind/hear` and `mind/words` ([`bus_door`]). For each line it reads the kept
//! `world/state`, asks `memory/recall`, reads what the stream is aware of (`thought/step`, the Dec 22
//! build), calls the fast model ([`model`]), sends the answer out clause by clause and publishes
//! `mind/decision`, which the stream reads back as a moment. A second call words what the acts came
//! to, only when the first call's words didn't already say it ([`acts::said_already`]). Long work for the lamp's agent goes to `pai-tasks` ([`tasks`]):
//! prepared on the model's call, started only on the same person's later yes (R12).
//!
//! The contract's mind types are not in `pai_msgs` yet, so [`Line`] and [`Decision`] are defined here,
//! with the contract's names and shapes, until they are.
pub mod acts;
pub mod aloud;
pub mod app_tools;
pub mod asked;
pub mod bus_door;
pub mod caller;
pub mod clauses;
pub mod clock;
pub mod for_me;
pub mod forget_me;
pub mod held;
pub mod http;
pub mod marks;
pub mod model;
pub mod moment;
pub mod outcomes;
pub mod own;
mod record;
pub mod repair;
pub mod reports;
pub mod rules;
pub mod search;
pub mod tasks;
pub mod time;

use acts::Actors;
use model::{Ask, Call, Model, Piece};
use pai_msgs::memory_record::Withheld;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tasks::{Offer, TaskAsk, Tasks};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The topic each line's decision goes on.
pub const DECISION_TOPIC: &str = "mind/decision";
/// Its message type, as the contract names it.
pub const DECISION_TYPE: &str = "pai_msgs/MindDecision";
/// The bus ask the voice will hand a line over by.
pub const HEAR_SERVICE: &str = "mind/hear";
/// Its type stem.
pub const HEAR_TYPE: &str = "pai_msgs/MindHear";
/// The kept world view.
pub const WORLD_TOPIC: &str = "world/state";
/// The model's name on the chat door, as the voice asks for it.
pub const MODEL_NAME: &str = "lamp-mind";

/// How long a line waits for memory before it is answered without it: memory is asked on the
/// answer's path, and the answer's first word is due at about two seconds (decision 7).
pub const RECALL_WITHIN: Duration = Duration::from_millis(400);
/// The most of the world view, in bytes of JSON, the model is told.
pub const MOST_WORLD_BYTES: usize = 3_000;
/// The stream's steps (`pai-thought`, the Dec 22 build): the newest one's awareness is what the
/// talker knows of the moment beyond the world view.
pub const THOUGHT_TOPIC: &str = pai_msgs::ThoughtStep::TOPIC;
/// The most of the stream's awareness, in characters, the model is told.
pub const MOST_AWARE_CHARS: usize = 650;

/// A line as the handler takes it, from either door: from `mind/hear`'s ask
/// (`pai_msgs::MindHearRequest`), or the chat door's one user message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The line's id, carried to its decision.
    pub line: String,
    /// The person's words: only on this ask, never on a topic or in a log.
    pub words: String,
    /// Why the line was taken as said to the lamp; none at the chat door.
    pub why: Option<pai_msgs::CalledWhy>,
    /// The person's slot in the world view, when the voice knows it.
    pub who: Option<pai_msgs::PersonSlot>,
    /// The eyes' own id of their face: whether two lines are one person's is told by it, as a slot
    /// is only a place.
    pub face: Option<String>,
    pub start_us: u64,
    /// The mind's answer the voice cut last, and how much of it was heard.
    pub cut: Option<pai_msgs::CutHeard>,
    /// The lines said to the lamp before this one and not answered, oldest first.
    pub earlier: Vec<pai_msgs::EarlierLine>,
    /// A care turn, as the voice says: not journalled.
    pub care: bool,
    /// What the lamp was at as it was said, and when it ended (contract 0.122).
    pub was: Option<pai_msgs::LineWas>,
    /// Its words are those speech to text had while it was being said.
    pub early: bool,
}

impl From<pai_msgs::MindHearRequest> for Line {
    fn from(asked: pai_msgs::MindHearRequest) -> Self {
        Self {
            line: asked.line,
            words: asked.words,
            why: asked.called.why,
            who: asked.who,
            face: asked.face,
            start_us: asked.start_us,
            cut: asked.cut,
            earlier: asked.earlier,
            care: asked.care,
            was: asked.was,
            early: asked.early,
        }
    }
}

impl Line {
    /// Whether nobody said it: a note the lamp or one of its programs wrote (an app's `voice/say`
    /// to be worded, a hello, a task's news), which the voice hands over as any line.
    pub fn is_note(&self) -> bool {
        self.why == Some(pai_msgs::CalledWhy::Computer)
    }

    /// Memory's id for who said it: the person of `world` whose face the eyes had at it. None when
    /// nobody can tell, never a guess.
    pub fn person(&self, world: Option<&Value>) -> Option<String> {
        whose_face(self.face.as_deref(), world)
    }

    /// Memory's id for who said all that is answered here, this line and those before it. None
    /// when nobody can tell, or when more than one person said them: kept together, they are
    /// nobody's own.
    pub fn person_of_all(&self, world: Option<&Value>) -> Option<String> {
        let person = self.person(world)?;
        self.earlier
            .iter()
            .all(|line| whose_face(line.face.as_deref(), world).as_ref() == Some(&person))
            .then_some(person)
    }

    /// Everybody known who said something that is answered here, each once, in the order they spoke.
    fn people(&self, world: Option<&Value>) -> Vec<String> {
        let earlier = self.earlier.iter().map(|line| line.face.as_deref());
        let mut people = Vec::new();
        for face in earlier.chain([self.face.as_deref()]) {
            if let Some(person) = whose_face(face, world).filter(|one| !people.contains(one)) {
                people.push(person);
            }
        }
        people
    }

    /// When it was asked: as it ended, or, where nobody said when that was, as it began.
    fn said_us(&self) -> u64 {
        let ended = self.was.as_ref().and_then(|was| was.ended_us);
        ended.unwrap_or(self.start_us)
    }

    /// The ids of the lines answered with this one.
    fn also(&self) -> Vec<String> {
        self.earlier.iter().map(|line| line.line.clone()).collect()
    }

    /// Every word said to the lamp and answered here, oldest first.
    fn all_words(&self) -> String {
        let earlier = self.earlier.iter().map(|line| line.words.as_str());
        earlier
            .chain([self.words.as_str()])
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Memory's id for the person of `world` with this face.
fn whose_face(face: Option<&str>, world: Option<&Value>) -> Option<String> {
    let face = face?;
    world?["people"]
        .as_array()?
        .iter()
        .find(|one| {
            let mut ids = one["ids"].as_array().into_iter().flatten();
            ids.any(|id| id == face)
        })
        .and_then(|one| one["person"].as_str())
        .map(str::to_owned)
}

/// What the lamp was at as `line` was said, as the model is told it: the facts a stop is judged
/// with, beside the words. Nothing for a line said to a still and silent lamp.
fn over_note(line: &Line) -> String {
    let Some(was) = &line.was else {
        return String::new();
    };
    let over = |what| was.over.contains(&what);
    let at = match (
        over(pai_msgs::OverWhat::Words),
        over(pai_msgs::OverWhat::Move),
    ) {
        (true, true) => "You were speaking and moving when they said this.",
        (true, false) => "You were speaking when they said this.",
        (false, true) => "You were moving, or doing a skill, when they said this.",
        (false, false) => return String::new(),
    };
    let sound = if was.stop_sound {
        " It sounded as if it might be a stop, so you went still: the words tell whether it was."
    } else {
        ""
    };
    format!("\n\n{at}{sound}")
}

/// The lines said to the lamp before `line` and not answered yet, as the model is told them: who
/// said each, beside who said `line`, and how long ago. Nothing when there is none.
fn earlier_note(line: &Line, world: Option<&Value>, now_us: u64) -> String {
    if line.earlier.is_empty() {
        return String::new();
    }
    let mut text = String::from(
        "\n\nAlso said to you just before this line, and not answered yet, as this line began over \
         them. Your answer is to these too. Oldest first:",
    );
    for earlier in &line.earlier {
        let who = match one_person(earlier.face.as_deref(), line.face.as_deref(), world) {
            Some(true) => "the same person",
            Some(false) => "another person, not the one speaking to you now",
            None => "someone",
        };
        let ago = Duration::from_micros(now_us.saturating_sub(earlier.start_us)).as_secs();
        text.push_str(&format!(
            "\n- {ago} s ago, {who}: \"{}\"{}",
            earlier.words.replace('"', "'").replace(['\n', '\r'], " "),
            if earlier.early {
                " (as first heard: some words may be wrong or missing)"
            } else {
                ""
            }
        ));
    }
    text
}

/// Whether two faces' ids are one person's; none when nobody can tell. The eyes give a face they
/// lost for a while a new id, so two ids are two people's only when the world has each under a
/// person of its own, both in view (`people[].ids`, contract 0.139).
fn one_person(theirs: Option<&str>, now: Option<&str>, world: Option<&Value>) -> Option<bool> {
    let (theirs, now) = (theirs?, now?);
    if theirs == now {
        return Some(true);
    }
    let people = world?["people"].as_array()?;
    let of = |face: &str| {
        people.iter().position(|person| {
            person["ids"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id == face))
        })
    };
    Some(of(theirs)? == of(now)?)
}

/// What the model is told of a line whose words are early ones (contract 0.133); nothing for any
/// other.
fn early_note(line: &Line) -> &'static str {
    if line.early {
        "\n\nThe words of this line are as you first heard them, while it was being said: some may \
         be wrong or missing."
    } else {
        ""
    }
}

/// This process's start, as a tag every id it makes carries (contract 0.2): a bus server answers
/// a repeated call id from what it kept, so an id made again after a restart would be answered
/// with the old act's reply and never done. The wall clock's milliseconds and the pid, in hex.
pub fn start_tag() -> &'static str {
    static TAG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TAG.get_or_init(|| {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        format!("{ms:x}.{:x}", std::process::id())
    })
}

/// A new id: `<kind>-<start tag>-<n>`, never made twice in this process or after a restart.
pub fn new_id(kind: &str) -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    format!(
        "{kind}-{}-{}",
        start_tag(),
        MADE.fetch_add(1, Ordering::SeqCst) + 1
    )
}

/// One act the mind asked of an actor: the actor, the verb, and a closed setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub actor: String,
    pub verb: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
}

impl Act {
    pub fn new(actor: &str, verb: &str, setting: Option<String>) -> Self {
        Self {
            actor: actor.to_owned(),
            verb: verb.to_owned(),
            setting,
        }
    }
}

/// `mind/decision`: names and closed settings, never words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub id: String,
    /// `line`, `moment` or `repair`; this version decides lines only.
    pub cause: String,
    pub cause_id: String,
    /// The earlier lines it answers too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Every act asked, in order.
    pub acts: Vec<Act>,
    /// At least one clause went out.
    pub said: bool,
    /// The voice's asks that carry a moment's words, in order (contract 0.115).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// Why it said nothing: one of [`quiet`]'s codes, never with `said` (the contract).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<String>,
}

/// What one line came to: its decision, and how the answer ended ([`ended`]), which the doors
/// read to end a whole answer as whole and a cut one as cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub decision: Decision,
    pub ended: &'static str,
    /// When the model answers again (seconds since 1970 UTC), after [`quiet::USAGE_LIMIT`], if its
    /// service said.
    pub back_at: Option<i64>,
}

/// How an answer ended: whole, or one of [`quiet`]'s codes.
pub mod ended {
    pub const WHOLE: &str = "whole";
}

/// Short codes for [`Decision::quiet`].
pub mod quiet {
    /// The line had no words.
    pub const NO_WORDS: &str = "no_words";
    /// The model failed, timed out or its stream was cut.
    pub const MODEL_FAILED: &str = "model_failed";
    /// The model's service has given all it gives for now ([`Heard::back_at`]).
    pub const USAGE_LIMIT: &str = pai_msgs::MindWordsReply::USAGE_LIMIT;
    /// The model answered with nothing to say.
    pub const MODEL_EMPTY: &str = "model_empty";
    /// The caller stopped reading the answer.
    pub const CUT: &str = "cut";
    /// A newer line came before this answer ended.
    pub const SUPERSEDED: &str = "superseded";
    /// It acted, and had nothing to say about it.
    pub const ACTED: &str = "acted";
}

/// One line said lately, by the lamp or to it, as the talker is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    pub ago: Duration,
    /// The person's, said to the lamp; else the lamp's own.
    pub theirs: bool,
    pub text: String,
    /// Cut short: `text` is what was written, not all of what was said.
    pub cut: bool,
}

/// How long the lamp's own lines are told to the talker, how many, and how many characters of
/// each. The stream tells itself as many as there is room for (`pai-thought`'s `SAID_ROOM`,
/// contract 0.116): the talker's two limits here go next.
pub const OWN_KEEPS: Duration = Duration::from_secs(600);
pub const OWN_MOST: usize = 12;
pub const OWN_CHARS: usize = 300;

/// How long ago, in words, as both models are told it.
pub fn ago(since: Duration) -> String {
    match since.as_secs() {
        s @ 0..60 => format!("{s} s ago"),
        s @ 60..3_600 => format!("{} min ago", s / 60),
        s => format!("{} h ago", s / 3_600),
    }
}

/// The feeling the lamp holds, and since when, as the talker is told it. The stream isn't: told its
/// own word it names it again, and a small sadness no longer ends (contract 0.116).
pub fn feeling(felt: &pai_msgs::StepFelt, now_us: u64) -> String {
    let name = pai_msgs::FeltKind::NAMED
        .iter()
        .find(|(kind, _)| *kind == felt.kind)
        .map_or("something", |(_, name)| name);
    let since = ago(Duration::from_micros(now_us.saturating_sub(felt.since_us)));
    format!("You feel {name}, since {since}.")
}

/// The light that shows at rest, in `world/state`'s words for it (`self.light`). None when it
/// says none, or a colour or a level there isn't.
pub fn light_of(world: &Value) -> Option<pai_msgs::WorldLight> {
    let light: pai_msgs::WorldLight =
        serde_json::from_value(world["self"]["light"].clone()).ok()?;
    light.light.check().ok()?;
    Some(light)
}

/// What the light shows now, whose it is and since when, as both models are told it.
pub fn light_now(light: &pai_msgs::WorldLight, now_us: u64) -> String {
    use pai_msgs::LightOwner;
    let mut shows = if light.light.on {
        format!("{} at level {}", light.light.colour, light.light.level)
    } else {
        "off".to_owned()
    };
    if let Some(kind) = light.pattern
        && let Ok(Value::String(kind)) = serde_json::to_value(kind)
    {
        shows.push_str(&format!(", {kind}"));
    }
    let whose = match (light.whose, &light.skill) {
        (LightOwner::Person, _) => "the person's own light".to_owned(),
        (LightOwner::Lamp, _) => "the light you asked for".to_owned(),
        (LightOwner::Mood, _) => "your mood's glow".to_owned(),
        (LightOwner::Skill, Some(skill)) => format!("the light of the skill {skill}"),
        (LightOwner::Skill, None) => "a skill's light".to_owned(),
        (LightOwner::Computer, _) => "the light a paired computer asked for".to_owned(),
        (LightOwner::App, _) => "the light the app is showing".to_owned(),
        (LightOwner::Part, _) => "a light another part of you asked for".to_owned(),
    };
    let since = light.since_us.map_or_else(
        || "since before you started".to_owned(),
        |since| {
            let since = Duration::from_micros(now_us.saturating_sub(since));
            format!("since {}", ago(since))
        },
    );
    format!("Your light now: {shows}, {whose}, {since}.")
}

/// What was last said here, the lamp's lines and the ones said to it, each with how long ago, so
/// it goes on from what it said and asked (the product owner heard "what kind" four times, 23 Dec)
/// and from what it was answered. Nothing when nothing was said.
pub fn own_lines_note(lines: &[Own]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut text = String::from("\n\nWhat was said in the last 10 minutes, oldest first:");
    for line in lines {
        let ago = ago(line.ago);
        let words: String = line.text.chars().take(OWN_CHARS).collect();
        text.push_str(&format!(
            "\n- {ago}, {}: \"{}\"{}",
            if line.theirs { "they said" } else { "you said" },
            words.replace('"', "'").replace(['\n', '\r'], " "),
            if line.cut { " (cut short)" } else { "" }
        ));
    }
    text
}

/// The slowest the lamp speaks, in characters a second, and what it may wait before it begins: how
/// long an answer is taken as still being said when no [`Senses::own_lines`] tells it is over.
const SPOKEN_CHARS: u64 = 10;
const BEGINS_WITHIN: Duration = Duration::from_secs(10);

/// What the mind reads of the lamp. Blocking: the mind calls it off its answer's task.
pub trait Senses: Send + Sync + 'static {
    /// The kept world view, if one is there and in date.
    fn world(&self) -> Option<Value>;
    /// What memory recalls for these words, one line each for the model; empty when memory is
    /// away or refuses.
    fn recall(&self, line: &str, words: &str) -> Vec<String>;
    /// The same of what each of `people` told the lamp themselves, which is kept under them and
    /// is not in [`Self::recall`]'s: they are the one who said the line (`asker`), or, where
    /// nobody can tell who did or nobody said one, everybody in view. None by default.
    fn recall_of(&self, _people: &[String], _asker: bool, _words: &str) -> Vec<String> {
        Vec::new()
    }
    /// What `pai-learn` has learned about the people, one sentence each (`memory/page`'s
    /// `learned`, contract 0.100): none by default, before there is a list, or when memory is away.
    fn learned(&self) -> Vec<String> {
        Vec::new()
    }
    /// The same of each of `people`'s own list (contract 0.176), each sentence with whose it is:
    /// theirs who said the line (`asker`), or, as in [`Self::recall_of`], everybody's in view.
    /// None by default.
    fn learned_of(&self, _people: &[String], _asker: bool) -> Vec<String> {
        Vec::new()
    }
    /// What `person` asked of the lamp from then on ([`asked`]), or the room with nobody named: none
    /// by default, or while memory doesn't say it.
    fn asked(&self, _person: Option<&str>) -> asked::List {
        asked::List::default()
    }
    /// The impulses standing now (`skills/impulses`, kept): none by default.
    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        Vec::new()
    }
    /// What the person at the desk is doing (`world/doing`, kept, contract 0.5): its kind's code
    /// and how sure, when one is known. On the lamp only: it never goes into a prompt.
    fn doing(&self) -> Option<(String, f32)> {
        None
    }
    /// A skill's own line on how its impulses are to be worded (`skills/brief`, contract 0.7):
    /// none when it has none, or `pai-skills` doesn't answer.
    fn brief(&self, _skill: &str) -> Option<String> {
        None
    }
    /// What a web search finds for `query` (`web_search`, [`search`]), as the model is told it,
    /// or why it found nothing: pai-cloud's search on the lamp; none by default.
    fn web_search(&self, _query: &str) -> Result<Value, &'static str> {
        Err(search::why::UNAVAILABLE)
    }
    /// The lamp's local time and date as the model is told it ([`time`]), read as it is asked:
    /// none by default, or where it can't be read.
    fn time(&self) -> Option<String> {
        None
    }
    /// What the stream is aware of now: the newest `thought/step`'s awareness answer, while that
    /// step is current. None by default, before the stream has stepped, or where it can't be read.
    fn aware(&self) -> Option<String> {
        None
    }
    /// The lines the lamp itself said lately (`voice/line`), oldest first ([`Own`]): none by
    /// default, or where they can't be read.
    fn own_lines(&self) -> Vec<Own> {
        Vec::new()
    }
    /// The words of the line `line`, one the mind was handed or not (`hearing/line`): none by
    /// default, or for one with no words, too old, or forgotten.
    fn heard_words(&self, _line: &str) -> Option<String> {
        None
    }
    /// The line `line` as it was heard, words and all (`hearing/line`), handed to the mind or not:
    /// none by default, or for one with no words, too old, or forgotten.
    fn heard_line(&self, _line: &str) -> Option<pai_msgs::HearingLine> {
        None
    }
    /// The line `line`, over with no words in it (`hearing/line`): none by default, or for one with
    /// words, too old, or forgotten.
    fn heard_sound(&self, _line: &str) -> Option<pai_msgs::HearingLine> {
        None
    }
    /// When memory last forgot, one thing or everything, on [`clock::now_us`]'s clock: what was said
    /// to the lamp before it is let go too. Read after [`Senses::own_lines`], which takes the
    /// forgets in.
    fn forgot_us(&self) -> u64 {
        0
    }
    /// The newest step, of those read by [`Senses::aware`], that was told of words the record may not
    /// have (`thought/step`'s `withheld`): when it began, and why.
    fn step_withheld(&self) -> Option<(u64, Withheld)> {
        None
    }
    /// The voice's newest line, as `hearing/turn` last said it, and whether that has lapsed
    /// (a line not renewed for 500 ms is over): none by default, or where it can't be read.
    fn voice_line(&self) -> Option<(pai_msgs::HearingTurn, bool)> {
        None
    }
    /// The voice's verdict on its line `request` (`voice/turn`), once it has said one: none by
    /// default, before it is said, or for a line with no words, which gets none.
    fn voice_verdict(&self, _request: u64) -> Option<pai_msgs::TurnVerdict> {
        None
    }
    /// The last pause or stop `pai-call` judged (`call/verdict`): none by default.
    fn judged(&self) -> Option<held::Judged> {
        None
    }
    /// When the person last pressed stop, or began to say stop or "wait" ([`held::Calls::stopped_us`]):
    /// 0 by default.
    fn stopped_us(&self) -> u64 {
        0
    }
}

/// After a newer line of the voice's ends with no verdict yet, how long an answer's acts still
/// wait for one: a line with words gets its verdict after the voice's final (about 300 ms) and
/// its wait for a name after the words (`OPEN_NAME_WITHIN`, 2.5 s, always on; up to 3 s where
/// `PAI_NAME_WORDS` decides), Reviewer 1 on #12151. A line with no words gets none: its acts go
/// once its ended turn says so (`HearingTurn::words`), and wait this long only if it never does.
pub const NEWER_LINE_WORDS_WITHIN: Duration = Duration::from_millis(4_000);
/// The longest an answer's acts wait on newer lines of the voice's; then they are asked, as a
/// line open this long is the room's sound (a television, a fan), not a person speaking over the
/// answer, whose words would have reached the mind or cut the answer long before (Brain Mind).
#[cfg(not(test))]
pub const NEWER_LINE_WAIT_MOST: Duration = Duration::from_secs(15);
#[cfg(test)]
pub const NEWER_LINE_WAIT_MOST: Duration = Duration::from_secs(6);
/// How often the wait reads the voice's line again.
const NEWER_LINE_LOOK_EVERY: Duration = Duration::from_millis(50);

/// Whether the voice has a line newer than `own`, handed over at `heard_us`, that may yet turn
/// out to have words for the lamp, at `now_us`, with the voice's `verdict` on it if it said one.
/// Ended with no words in it (contract 0.78), or judged held back: no. Judged answered: yes, until
/// it reaches the mind or the voice lets this answer go. Else one open now
/// (renewed, not ended), or one that ended after `heard_us` less than [`NEWER_LINE_WORDS_WITHIN`]
/// ago. The line handed over is never it: by its id when the voice
/// handed it over under the line's own (the bus door), and by its end otherwise, which came before
/// it was handed over.
pub fn newer_line_pending(
    line: Option<&(pai_msgs::HearingTurn, bool)>,
    verdict: Option<pai_msgs::TurnVerdict>,
    own: &str,
    heard_us: u64,
    now_us: u64,
) -> bool {
    let Some((turn, lapsed)) = line.filter(|(turn, _)| turn.line != own) else {
        return false;
    };
    let ended = turn.state == pai_msgs::TurnState::Ended;
    if ended && (turn.words == Some(false) || turn.since_us <= heard_us) {
        return false;
    }
    match verdict {
        Some(pai_msgs::TurnVerdict::HeldBack) => false,
        Some(pai_msgs::TurnVerdict::Answered) => true,
        None if ended => {
            now_us.saturating_sub(turn.since_us) < NEWER_LINE_WORDS_WITHIN.as_micros() as u64
        }
        None => !lapsed,
    }
}

/// Where decisions go: `mind/decision` on the bus, or a test's list.
pub trait Decisions: Send + Sync + 'static {
    fn publish(&self, decision: &Decision);
}

/// The mind: one handler for every door.
pub struct Mind {
    model: Arc<dyn Model>,
    senses: Arc<dyn Senses>,
    /// Decisions go out on a thread of their own, in order ([`Mind::publish_soon`],
    /// [`Mind::publish`]): a bus publish can touch the disk and the journal can wait on its
    /// reader, and neither may hold the first words or the model's stream (Brain Loop's score,
    /// 20 Dec: first words at 3.6 to 8.1 s once the decision went before them on this thread).
    publishing: std::sync::Mutex<std::sync::mpsc::Sender<Publish>>,
    actors: Arc<dyn Actors>,
    /// Where long work goes; none, and the model is offered no task function.
    tasks: Option<Arc<dyn Tasks>>,
    /// The tools each running app's last answer named: those alone are offered next.
    app_named: Arc<std::sync::Mutex<app_tools::Named>>,
    /// The work prepared last, until it is started, declined, lapses or another is prepared.
    offer: std::sync::Mutex<Option<Offer>>,
    /// What a person asked to have forgotten of them, until their next line ([`forget_me`]).
    forgetting: std::sync::Mutex<Option<forget_me::Offer>>,
    /// Bumped, under the offer's lock, by every task start and every plain no, whether or not an
    /// offer was in the slot: a confirm whose run proved nothing ran puts its offer back only if
    /// no line revoked it meanwhile, and `keep()` keeps a fresh offer only if no line revoked it
    /// since its start.
    revoked: AtomicU64,
    /// The newest line's turn: an older answer still running stops at its next piece.
    newest: AtomicU64,
    /// When the line begun last, of those taken, was begun: one judged late may be older.
    newest_start: AtomicU64,
    /// How many answers are being said by the mind's own asks ([`aloud`]).
    aloud: AtomicU64,
    /// One of those at a time.
    aloud_turn: tokio::sync::Mutex<()>,
    /// The stream's lines with no answer heard yet.
    waiting: std::sync::Mutex<Vec<aloud::Waiting>>,
    /// How many lines are being answered, whoever says the words.
    answering: AtomicU64,
    /// The words the mind's own asks last gave the voice.
    last_say: std::sync::Mutex<Option<aloud::Said>>,
    /// The newest moment: an older one still running says nothing more.
    moments: AtomicU64,
    /// The newest line's turn whose words took back the answer before it ([`repair::takes_back`]:
    /// a no, a stop, "not", "wait", "actually"): an older answer it superseded asks none of the
    /// acts its words promised.
    said_no: AtomicU64,
    /// The decisions whose words went out lately: the next line is told of one the person cut
    /// in on (`repair`).
    spoken: repair::Spoken,
    /// The last answer's words, for the line after a pause.
    held: held::Held,
    /// The impulses a moment said, newest last ([`moment::SAID_KEPT`]): one impulse is said once.
    said_impulses: std::sync::Mutex<std::collections::VecDeque<String>>,
    /// The lines heard lately, by id with their words, newest last ([`LINES_KEPT`]): a stream's
    /// `talk` that answers one names it by id only, and its words are read here.
    lines: std::sync::Mutex<std::collections::VecDeque<(String, String, u64)>>,
    /// How each of those lines came out ([`moment::LineEnd`]), and told of on each change.
    line_ends: std::sync::Mutex<std::collections::VecDeque<(String, moment::LineEnd)>>,
    /// The words of the last answer to a line, and when it began: the voice tells a line of the
    /// lamp's only once it is over ([`Self::saying_note`]).
    saying: std::sync::Mutex<Option<(u64, String)>>,
    line_ended: tokio::sync::Notify,
    /// The day's record (`record`), once it is kept.
    record: std::sync::OnceLock<pai_ipc::day_record::DayRecord>,
    /// When words the record may not have were last said here, or words told from them, on the
    /// mind's clock, and why it may not ([`Self::withheld`]).
    withheld_us: std::sync::Mutex<Option<(u64, Withheld)>>,
}

/// How many lines heard are kept for a `talk` that answers one: far more than a step names.
pub const LINES_KEPT: usize = 16;

/// Who the lamp is: the robot's own file, the one the stream's opening begins with
/// (`pai-thought`), so what it thinks and what it says come from one character. It is built in, as
/// the stream's is: with no such file the build fails, and a lamp never runs without it.
pub const CHARACTER: &str = include_str!("../../../deploy/robots/lamp/thought/character.md");

/// Who the lamp is ([`CHARACTER`]), then how it is asked to speak. Short and plain: the voice
/// says every word of it.
pub const PERSONA: &str = concat!(
    include_str!("../../../deploy/robots/lamp/thought/character.md"),
    "\n",
    "You answer what was just said to you, out loud, in plain spoken words, the way you would say \
them across a desk. You talk like a curious kid: short, warm, everyday words, one thought at a \
time. What you ask about is what is in front of you or what you remember, and once you have \
asked, you listen. What goes on out in the world, like the weather or a price, you look up, and \
when that brings nothing you wonder about it with them. You use the moment below to answer about \
yourself and the room truthfully. What you see is only what the moment below says you see. \
Anything else you haven't seen yet: you ask to see it, or you guess and say it's a guess. \
When someone asks you to do something one of your \
functions does, you call it, and a few words go with it.\n",
    "How you sound, in a few moments:\n\
- They put a mug down by you. You: \"Is that coffee?\"\n\
- They come back in from outside. You: \"Was it cold out there?\"\n\
- They told you this morning about the dentist, and now they're back. You: \"How was the dentist?\"\n\
- They answer the question you asked. You: \"Oh, nice.\"\n\
- They ask what time it is. You: \"Ten past twelve.\"\n\
- They ask what it's like outside, and your look on the web brought nothing. You: \"Can't tell from \
my desk. Is it raining?\"\n\
- They ask for a happy wiggle. You call move with happy_wiggle, and: \"Like this!\"\n\
- They ask you to stand up straight. You call set_pose with normal, and: \"Okay, up I go!\"\n\
- You asked your body for something and it came back as not done. You: \"Hm, that didn't work.\"\n\
- They ask how you look when you're curious. You call move with curious, and: \"Hm, what's that?\""
);

/// What the world view says of the moment that a model can't read from its numbers, in plain words:
/// how long someone has been here (`here.since_us` is a clock's count), with no face in view
/// how long ago a face was last seen and someone last heard, and how the lamp stands now
/// (`self.posture`, which a long view cut to [`MOST_WORLD_BYTES`] may lose), and what its light
/// shows and whose it is ([`light_now`]). Facts only; nothing for what the view doesn't know.
pub fn now_note(world: &Value) -> String {
    let mut text = String::new();
    let here = &world["here"];
    if here["someone"] == true
        && let Some((since_us, at_ms)) = here["since_us"].as_u64().zip(world["at_ms"].as_u64())
    {
        let minutes = at_ms.saturating_mul(1_000).saturating_sub(since_us) / 60_000_000;
        text.push_str(&match minutes {
            0 => "\nSomeone has been here with you for less than a minute.".to_owned(),
            1..60 => format!("\nSomeone has been here with you for {minutes} min."),
            _ => format!(
                "\nSomeone has been here with you for {} h {} min.",
                minutes / 60,
                minutes % 60
            ),
        });
    }
    if let Some(unseen) = unseen(world) {
        text.push_str(&format!("\n{unseen}"));
    }
    if let Some(share) = world["self"]["posture"]["share"].as_u64() {
        text.push_str(&if share >= FULL_SHARE {
            "\nYou are standing at your full height.".to_owned()
        } else {
            format!("\nYou are standing at {share}% of your full height.")
        });
    }
    if let Some(at_ms) = world["at_ms"].as_u64()
        && let Some(light) = light_of(world)
    {
        text.push('\n');
        text.push_str(&light_now(&light, at_ms.saturating_mul(1_000)));
    }
    text
}

/// With no face in view: the last one, and the last words and touch, each with how long ago
/// (contract 0.123). Someone's voice alone makes `here.someone` true, so who asks "who is at the
/// desk?" from out of its sight is here and still not seen: both are told. Never that nobody is
/// here: a camera that is closed, or a person out of its sight, looks the same. The stream
/// is told this by the same words, only with nobody here; `None` with a face in view, or with nothing known.
pub fn unseen(world: &Value) -> Option<String> {
    let in_view = match world["people_in_view"].as_u64() {
        Some(faces) => faces > 0,
        None => world["here"]["someone"] != false,
    };
    if in_view {
        return None;
    }
    let past = |ms: &Value| ms.as_u64().map(|ms| ago(Duration::from_millis(ms)));
    let mut text = match (
        past(&world["seen"]["face_ms_ago"]),
        world["watching_s"].as_u64(),
    ) {
        (Some(face), _) => format!("You see no face now. The last one you saw was {face}."),
        (None, Some(watching)) => format!(
            "You have seen no face since you began to watch, {}.",
            ago(Duration::from_secs(watching))
        ),
        (None, None) => return None,
    };
    if let Some(spoke) = past(&world["heard"]["spoke_ms_ago"]) {
        text.push_str(&format!(" Someone last spoke here {spoke}."));
    }
    if let Some(touch) = past(&world["touch"]["ms_ago"]) {
        text.push_str(&format!(" Someone last touched you {touch}."));
    }
    Some(text)
}

/// A stand this near the whole is the full height: the body's own reading of it wavers a little.
const FULL_SHARE: u64 = 95;

/// What `world/state` carries for other programs, and the talker is not told: the signals of the
/// senses and the mind, the words and the memory it has in the talk itself (0.149), and how warm each motor is, which waits for a count
/// on the real model (0.144). Taken out before the cut, so that they push nothing else out of it.
const NOT_TOLD: [&str; 4] = ["/signals", "/happened", "/memory", "/self/motors"];

/// The world view as the talker is told it: without [`NOT_TOLD`], and without which passing ids a
/// face has had (0.139) and memory's id for them (0.159), which are for the programs that match a
/// line to its person.
fn told_world(world: &Value) -> Value {
    let mut told = world.clone();
    for path in NOT_TOLD {
        if let Some((parent, name)) = path.rsplit_once('/')
            && let Some(Value::Object(fields)) = told.pointer_mut(parent)
        {
            fields.remove(name);
        }
    }
    if let Some(people) = told.get_mut("people").and_then(Value::as_array_mut) {
        for person in people.iter_mut().filter_map(Value::as_object_mut) {
            person.remove("ids");
            person.remove("person");
        }
    }
    told
}

/// The system message for one line: the persona, the moment, the lamp's local time and date, and
/// what memory recalled.
pub fn prompt(world: Option<&Value>, time: Option<&str>, recalled: &[String]) -> String {
    let mut text = String::from(PERSONA);
    text.push_str(&marks::note());
    match world {
        Some(world) => {
            let mut json = told_world(world).to_string();
            if json.len() > MOST_WORLD_BYTES {
                let mut end = MOST_WORLD_BYTES;
                while !json.is_char_boundary(end) {
                    end -= 1;
                }
                json.truncate(end);
                json.push_str(" (cut)");
            }
            text.push_str(
                "\n\nThe moment, from the lamp's own senses and body (the world view, counts and \
                 states only):\n",
            );
            text.push_str(&json);
            text.push_str(&now_note(world));
        }
        None => text.push_str("\n\nThe lamp's world view is not available now."),
    }
    if let Some(time) = time {
        text.push_str(time);
    }
    if !recalled.is_empty() {
        // Without this said, a name from anyone's chat was taken for the one here ("Good night,
        // Lynn": the main test lamp, 23 Dec).
        text.push_str(
            "\n\nWhat memory holds that may bear on this line: first what was said with nobody known \
             to have said it, then what people here told you, each oldest first. These are from \
             everyone who has talked with you. A line says whose it is when that is known; a name \
             in one that isn't from the person here now may be somebody else's:",
        );
        for line in recalled {
            text.push_str("\n- ");
            text.push_str(line);
        }
    }
    text
}

/// What the talker is told when the stream has said nothing of what it sees. Told nothing, it made
/// a thing up when asked about it: a mug it had not seen was "a nice deep blue" (24 Dec).
pub const SEES_NOTHING: &str = "What you see now: nothing clearly yet.";

/// A step's awareness answer, if it says anything, and what the step saw: the camera's pictures
/// go to the stream alone, so its words for them are the talker's eyes ("what's on my desk?" was
/// answered "Let me look", and nothing came: the main test lamp, 23 Dec). First the feeling it
/// named: what the lamp says, and how it moves saying it, starts from how it feels.
/// Each part with how long before `now_us` it was so, never "now": a picture 40 s old was told as
/// what it sees now (seam 4, 24 Dec).
pub fn awareness(step: &pai_msgs::ThoughtStep, now_us: u64) -> Option<String> {
    let since = |at_us: u64| ago(Duration::from_micros(now_us.saturating_sub(at_us)));
    let aware = step.answers.awareness.trim();
    let seeing = step.answers.seeing.trim();
    // Shown no picture, a step's own `seeing` is from none: what the last picture showed is told,
    // by when that one was taken.
    let saw = match (step.seen_at_us, &step.last_saw) {
        (Some(at_us), _) if !seeing.is_empty() => Some((at_us, seeing)),
        (None, Some(saw)) => Some((saw.at_us, saw.what.trim())),
        _ => None,
    };
    let sees = saw.map_or(SEES_NOTHING.to_owned(), |(at_us, saw)| {
        format!(
            "What you saw {}, and all you saw (the rest you haven't seen yet): {saw}",
            since(at_us)
        )
    });
    let mood = step
        .answers
        .mood
        .trim_matches(|c: char| !c.is_alphanumeric());
    let feels = match &step.felt {
        Some(felt) => Some(feeling(felt, now_us)),
        None => (!mood.is_empty()).then(|| format!("You feel {}.", mood.to_lowercase())),
    };
    let parts: Vec<String> = feels
        .into_iter()
        .chain((!aware.is_empty()).then(|| format!("{}: {aware}", since(step.at_us))))
        .chain([sees])
        .collect();
    // A feeling alone is no awareness: the newest step that had some stays.
    let some = !aware.is_empty() || saw.is_some();
    some.then(|| parts.join("\n"))
}

/// What `pai-learn` has learned, as the talker is told it at every line (the PM's 23:28 point 4 on
/// #12464, 23 Dec: both brains always have the list). It comes after what memory recalled, and
/// its heading is core-loop-m2's: with only old lines of a wrong name recalled, the talker used
/// that name alone in 0 of 144 answers, in 12 without the sentence on their name, and in 36 of 48
/// with a heading that didn't say the list is the newer (24 Dec). Nothing when there is no list.
pub fn learned_note(learned: &[String]) -> String {
    if learned.is_empty() {
        return String::new();
    }
    let mut text = String::from(
        "\n\nWhat you know of the person you live with, from talking with them, kept up to date. \
Where an older memory says otherwise, even in your own words, this is right, and what it replaced \
is gone. You bring one up when it fits what they just said. Their name is the one here, whatever \
an older memory called them. Someone who gives another name is a guest:",
    );
    for line in learned {
        text.push_str("\n- ");
        text.push_str(line);
    }
    text
}

/// The stream's awareness as the talker is told it, cut to [`MOST_AWARE_CHARS`]: the moment as
/// the lamp's own stream of thought holds it, so the talker answers from what the lamp has noticed.
pub fn aware_note(aware: &str) -> String {
    let mut text = String::from(
        "\n\nWhat you are aware of, from your own stream of thought (yours, not the person's):\n",
    );
    let aware = aware.trim();
    match aware.char_indices().nth(MOST_AWARE_CHARS) {
        Some((end, _)) => {
            text.push_str(&aware[..end]);
            text.push_str(" (cut)");
        }
        None => text.push_str(aware),
    }
    text
}

impl Mind {
    pub fn new(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
    ) -> Arc<Self> {
        Self::build(model, senses, decisions, actors, None)
    }

    /// [`Self::new`], with long work going to `tasks`.
    pub fn with_tasks(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
        tasks: Arc<dyn Tasks>,
    ) -> Arc<Self> {
        Self::build(model, senses, decisions, actors, Some(tasks))
    }

    fn build(
        model: Arc<dyn Model>,
        senses: Arc<dyn Senses>,
        decisions: Arc<dyn Decisions>,
        actors: Arc<dyn Actors>,
        tasks: Option<Arc<dyn Tasks>>,
    ) -> Arc<Self> {
        let (publishing, queue) = std::sync::mpsc::channel::<Publish>();
        let _ = std::thread::Builder::new()
            .name("mind-decisions".into())
            .spawn(move || {
                for (decision, said) in queue {
                    if let Some(decision) = decision {
                        decisions.publish(&decision);
                    }
                    if let Some(said) = said {
                        let _ = said.send(());
                    }
                }
            });
        Arc::new(Self {
            model,
            senses,
            publishing: std::sync::Mutex::new(publishing),
            actors,
            tasks,
            app_named: Arc::default(),
            offer: std::sync::Mutex::new(None),
            forgetting: std::sync::Mutex::default(),
            revoked: AtomicU64::new(0),
            newest: AtomicU64::new(0),
            newest_start: AtomicU64::new(0),
            aloud: AtomicU64::new(0),
            aloud_turn: tokio::sync::Mutex::default(),
            waiting: std::sync::Mutex::default(),
            answering: AtomicU64::new(0),
            last_say: std::sync::Mutex::default(),
            moments: AtomicU64::new(0),
            said_no: AtomicU64::new(0),
            spoken: repair::Spoken::default(),
            held: held::Held::default(),
            said_impulses: std::sync::Mutex::default(),
            lines: std::sync::Mutex::default(),
            line_ends: std::sync::Mutex::default(),
            saying: std::sync::Mutex::default(),
            line_ended: tokio::sync::Notify::new(),
            record: std::sync::OnceLock::new(),
            withheld_us: std::sync::Mutex::default(),
        })
    }

    /// Hands what it asks and is answered to the day's record from now on (contract 0.124).
    pub fn recording(&self, record: pai_ipc::day_record::DayRecord) {
        let _ = self.record.set(record);
    }

    /// The record's rows for the decision `id`, which begins now. `care`: a care turn's own.
    fn telling(&self, id: &str, cause: Value, care: bool) -> record::Telling {
        let mut telling = record::Telling::new(self.record.get(), id, cause);
        if care {
            self.withhold(Withheld::Care);
        }
        if let Some(why) = self.withheld() {
            telling.withhold(why);
        }
        telling
    }

    /// What an answer is told before it asks the model: the world view, and which of its first
    /// reads gave nothing. A forget read with them counts for it.
    fn told_from(&self, telling: &mut record::Telling, world: Option<&Value>, none: &[bool]) {
        if let Some(why) = self.withheld() {
            telling.withhold(why);
        }
        telling.facts(world, none);
    }

    /// The last row of `telling`. What it said may say again the words kept out of it, and the next
    /// answer is told of it.
    fn told(&self, telling: &record::Telling, decision: &Decision, ended: &str, sent: &str) {
        if decision.said
            && let Some(why) = telling.withheld().or_else(|| self.withheld())
        {
            self.withhold(why);
        }
        telling.ended(decision, ended, sent);
    }

    /// Words the record may not have were heard or said now.
    fn withhold(&self, why: Withheld) {
        if let Ok(mut told) = self.withheld_us.lock() {
            *told = Some((clock::now_us(), why));
        }
    }

    /// Whether an answer now is told of words the record may not have, a care turn's: the talker is
    /// told what was said for [`OWN_KEEPS`]. Nothing said before a forget is told after it.
    fn withheld(&self) -> Option<Withheld> {
        let since = |at_us| Duration::from_micros(clock::now_us().saturating_sub(at_us));
        self.withheld_since()
            .filter(|(at_us, _)| since(*at_us) < OWN_KEEPS)
            .map(|(_, why)| why)
    }

    /// When such words were last heard or said, however long ago, and why they may not be kept.
    fn withheld_since(&self) -> Option<(u64, Withheld)> {
        let ours = self.withheld_us.lock().ok().and_then(|told| *told);
        ours.filter(|(at_us, _)| *at_us > self.senses.forgot_us())
            .into_iter()
            // What the stream has in mind, and the talks it asks, may say them too.
            .chain(self.senses.step_withheld())
            .max_by_key(|(at_us, _)| *at_us)
    }

    /// The lamp's lines, as they were heard to their end: one within [`OWN_KEEPS`] of such words may
    /// say them, and it is told for as long from its own time, not from when it was written.
    fn withhold_while_told(&self, said: &[Own], now_us: u64) {
        if let Some((at_us, why)) = self.withheld_since()
            && let Ok(mut told) = self.withheld_us.lock()
        {
            *told = Some((record::carried_to(at_us, said, now_us), why));
        }
    }

    /// A decision handed to the decisions' thread, not waited for.
    fn publish_soon(&self, decision: Decision) {
        if let Ok(publishing) = self.publishing.lock() {
            let _ = publishing.send((Some(decision), None));
        }
    }

    /// A decision handed to the decisions' thread, and awaited without holding this runtime:
    /// once it returns, it and every decision before it have gone out.
    async fn publish(&self, decision: Decision) {
        self.published(Some(decision)).await;
    }

    /// Every decision handed over so far has gone out, awaited without holding this runtime.
    async fn published(&self, decision: Option<Decision>) {
        let (said, gone) = tokio::sync::oneshot::channel();
        let sent = self
            .publishing
            .lock()
            .map(|publishing| publishing.send((decision, Some(said))).is_ok())
            .unwrap_or(false);
        if sent {
            let _ = gone.await;
        }
    }

    /// One line: the moment and memory read, the model asked with the acts it may ask, each
    /// clause sent to `out` as soon as it is whole, each act asked of its actor, the model asked
    /// once more to word what the acts came to, and the decision published and returned. A newer
    /// line, from either door, stops this one at its next piece; a closed `out` stops it too.
    pub async fn hear(&self, line: Line, out: mpsc::Sender<String>) -> Heard {
        self.hear_marked(line, out, None).await
    }

    /// [`Self::hear`] for a caller that says when each phrase of the words begins: `marks` gets
    /// where each marked one is ([`marks`]), before the words it stands before go out, and its move
    /// or light waits for it. With none, a marked move or light goes as its words do.
    pub async fn hear_marked(
        &self,
        mut line: Line,
        out: mpsc::Sender<String>,
        marks: Option<WordMarks>,
    ) -> Heard {
        // Someone's words, not a sound or a program's note: what still waits is answered with them.
        let said = !line.is_note() && !line.words.trim().is_empty();
        let mut along = said.then(|| self.take_along(&mut line));
        // Before this line supersedes the answer it tells of.
        self.held.told_unheard(line.cut.as_ref());
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let heard = self
            .hear_as(turn, new_id("d"), line, out, marks, None)
            .await;
        if let Some(along) = &mut along {
            along.answered = heard.decision.said || !heard.decision.acts.is_empty();
        }
        heard
    }

    /// [`Self::hear_marked`] as the turn `turn`, with the decision's id given: who says the words by
    /// their own ask ([`aloud`]) names it, and tells by `aloud` whether any of them was heard.
    async fn hear_as(
        &self,
        turn: u64,
        id: String,
        line: Line,
        out: mpsc::Sender<String>,
        marks: Option<WordMarks>,
        aloud: Option<tokio::sync::oneshot::Receiver<bool>>,
    ) -> Heard {
        let _answering = aloud::Counted::begin(&self.answering);
        self.newest_start.fetch_max(line.start_us, Ordering::SeqCst);
        if let Ok(mut lines) = self.lines.lock() {
            for earlier in &line.earlier {
                lines.push_back((earlier.line.clone(), earlier.words.clone(), clock::now_us()));
            }
            lines.push_back((line.line.clone(), line.words.clone(), clock::now_us()));
            while lines.len() > LINES_KEPT {
                lines.pop_front();
            }
        }
        for earlier in &line.earlier {
            self.line_is(&earlier.line, moment::LineEnd::Answering);
        }
        self.line_is(&line.line, moment::LineEnd::Answering);
        if repair::takes_back(&line.words) {
            self.said_no.fetch_max(turn, Ordering::SeqCst);
        }
        // A sound with no words asks nothing of its own.
        if !line.words.trim().is_empty() {
            self.held
                .answering(&line.line, &line.all_words(), clock::now_us());
        }
        let asked = std::time::Instant::now();
        let began_us = clock::now_us();
        let mut answer = Answer {
            out,
            said: false,
            acts: Vec::new(),
            spaced: true,
            after_acts: false,
            id: id.clone(),
            cause_id: line.line.clone(),
            asked_us: line.said_us(),
            also: line.also(),
            told_acts: None,
            first: None,
            rounds: Vec::new(),
            reads: None,
            started: asked,
            fresh: None,
            read_back: false,
            heard: false,
            stopped: None,
            text: String::new(),
            back_at: None,
            marks: marks::Marks::default(),
            waiting: Vec::new(),
            marked: 0,
            sent_chars: 0,
            marks_out: marks,
            person: None,
            person_of_all: None,
            forget: None,
            forget_yes: None,
            asked: asked::Told::default(),
            forgot: false,
            telling: self.telling(
                &id,
                serde_json::json!({"cause": "line", "cause_id": line.line, "also": line.also()}),
                line.care,
            ),
        };
        // No words, of a sound that cut an answer: the model says what is said now.
        let wordless = line.words.trim().is_empty();
        let ended = if wordless && line.cut.is_none() {
            quiet::NO_WORDS
        } else if let (true, Some(cut)) = (wordless, line.cut.as_ref()) {
            self.answer_no_words(turn, &line, cut, &mut answer).await
        } else {
            self.answer(turn, &id, &line, &mut answer).await
        };
        // Marked after its last word, or with no words at all. A cut answer's go with its words.
        if ended == ended::WHOLE && answer.stopped.is_none() {
            let at = answer.sent_chars;
            self.ask_marked(&mut answer, at);
        }
        // Timing and how it ended, for the journal: never the words.
        eprintln!(
            "pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}",
            line.line,
            answer.first.map_or("none".to_owned(), |first| format!(
                "{} ms",
                first.as_millis()
            )),
            asked.elapsed().as_millis(),
            answer.acts.len(),
            told_rounds(&answer.rounds)
        );
        if let Some(reads) = &answer.reads {
            eprintln!("pai-mind: reads for {}: {}", line.line, told_reads(reads));
        }
        // Work offered in this answer waits for a yes only if the answer ended whole and said
        // something after the prepare returned, as the voice's `may_confirm` takes a heard line:
        // a read-back cut, superseded or never said asked nothing (words before the call are no
        // read-back). One not kept is let go: it lapses in pai-tasks.
        if let Some(fresh) = answer.fresh.take()
            && ended == ended::WHOLE
            && answer.read_back
        {
            self.keep(fresh);
        }
        // Answered whole with no yes taken, the question they were asked is over. Cut short, it
        // waits on: the model may not have come to their yes.
        if ended == ended::WHOLE
            && let Some(offer) = answer.forget_yes.take()
        {
            self.forget_over(&offer);
        }
        // The same for what somebody asked to have forgotten: their yes answers a question asked.
        if let Some(offer) = answer.forget.take()
            && ended == ended::WHOLE
            && answer.read_back
            && let Ok(mut forgetting) = self.forgetting.lock()
        {
            *forgetting = Some(offer);
        }
        // Said by the mind's own asks, it is said only once the voice has: words nobody heard are no
        // answer, and memory doesn't keep them as one.
        let by_ask = aloud.is_some();
        if by_ask {
            // No more words: who says them waits for that.
            answer.out = mpsc::channel(1).0;
        }
        let unheard = match aloud {
            Some(heard) => !heard.await.unwrap_or(false),
            None => false,
        };
        let unsaid = unheard && answer.said;
        if unsaid {
            answer.said = false;
            answer.text.clear();
        }
        let quiet = match ended {
            _ if answer.said => None,
            ended::WHOLE if unsaid => Some(moment::quiet::UNSAID),
            ended::WHOLE if answer.acts.is_empty() => Some(quiet::MODEL_EMPTY),
            ended::WHOLE => Some(quiet::ACTED),
            code => Some(code),
        };
        // Nothing said, nothing done, and not meant: the stream's talk may still answer the line.
        let silent = answer.acts.is_empty()
            && !(wordless && line.cut.is_some())
            && matches!(
                quiet,
                Some(
                    quiet::MODEL_FAILED
                        | quiet::MODEL_EMPTY
                        | quiet::NO_WORDS
                        | moment::quiet::UNSAID
                )
            );
        for id in line.also().iter().chain([&line.line]) {
            self.line_is(
                id,
                if silent {
                    moment::LineEnd::Silent
                } else {
                    moment::LineEnd::Answered
                },
            );
        }
        // The line that had something forgotten names it, so it isn't kept either.
        if answer.forgot {
            self.held.forget(clock::now_us());
        } else if !(unheard && (ended == quiet::SUPERSEDED || self.waits(&line.line))) {
            // One still to be answered is kept with that answer.
            self.journal(&line, &answer.text, answer.person_of_all.as_deref());
        }
        if let Ok(mut saying) = self.saying.lock() {
            let text = answer.text.trim();
            // One said by the mind's own asks is over by now.
            *saying =
                (answer.said && !answer.forgot && !by_ask).then(|| (began_us, text.to_owned()));
        }
        let decision = Decision {
            id,
            cause: "line".to_owned(),
            also: line.also(),
            cause_id: line.line,
            acts: answer.acts,
            said: answer.said,
            says: Vec::new(),
            quiet: quiet.map(str::to_owned),
        };
        self.told(&answer.telling, &decision, ended, &answer.text);
        // Said once its first words went: again, whole, only if it acted after them.
        if answer.told_acts != Some(decision.acts.len()) || unsaid {
            self.publish(decision.clone()).await;
        } else {
            // Said only at its first words: gone out before the line is done.
            self.published(None).await;
        }
        Heard {
            decision,
            ended,
            back_at: answer.back_at,
        }
    }

    /// Whether the person cut in on words not yet told of, told now; the last answer learns it too.
    fn take_cut(&self, line: &Line) -> bool {
        let cut = self.actors.cut(&self.spoken.recent());
        self.held.cut(cut.as_deref(), line.cut.as_ref());
        if let Some(cut) = &cut {
            self.spoken.told(cut);
        }
        cut.is_some()
    }

    async fn answer(&self, turn: u64, id: &str, line: &Line, answer: &mut Answer) -> &'static str {
        let mut answering = line.also();
        answering.push(line.line.clone());
        let words = line.all_words();
        // Read first, as it says whose memory to ask: it is the bus's latest, never waited for.
        let world = timed(self.world()).await;
        answer.person = line.person(world.0.as_ref());
        answer.person_of_all = line.person_of_all(world.0.as_ref());
        let asker = answer.person.as_deref();
        let (time, recalled, offered, aware, own, learned) = tokio::join!(
            timed(self.time()),
            timed(self.recall(&line.line, &words, asker, world.0.as_ref())),
            timed(async { tokio::join!(self.settings(), self.skills(), self.apps_running()) }),
            timed(self.aware()),
            timed(self.last_lines(&answering)),
            self.learned(asker, world.0.as_ref())
        );
        answer.reads = Some([world.1, time.1, recalled.1, offered.1, aware.1, own.1]);
        let (world, time, recalled, offered, aware) =
            (world.0, time.0, recalled.0, offered.0, aware.0);
        // Only the lamp's own settings reach the model, and only they may be asked (R11, R12).
        let (offered, catalog, running) = offered;
        let settings = rules::settings(&offered);
        let skills = acts::skill_functions(&catalog, &settings);
        let reminders = settings
            .iter()
            .any(|setting| setting["name"] == "list_reminders");
        let time = time.map(|time| crate::time::for_a_line(time, reminders));
        let none = [world.is_none(), time.is_none(), recalled.is_empty()];
        self.told_from(&mut answer.telling, world.as_ref(), &none);
        let mut system = prompt(world.as_ref(), time.as_deref(), &recalled);
        system.push_str(&learned_note(&learned));
        answer.asked = if line.is_note() {
            self.asked_here(world.as_ref()).await
        } else {
            self.asked_by(line.people(world.as_ref())).await
        };
        system.push_str(&answer.asked.note(!line.is_note()));
        system.push_str(&own_lines_note(&own.0));
        system.push_str(&aware_note(aware.as_deref().unwrap_or(SEES_NOTHING)));
        system.push_str(&earlier_note(line, world.as_ref(), clock::now_us()));
        system.push_str(&over_note(line));
        system.push_str(early_note(line));
        // The person cut in on the last words: this line is answered knowing it, once. Paused by
        // a "wait", it is told what they heard and what they did not.
        let cut = self.take_cut(line);
        let judged = self.senses.judged();
        let unheard = line
            .cut
            .as_ref()
            .and_then(|cut| self.held.unheard(cut, judged.as_ref()));
        let held = self.held.for_the_next(judged.as_ref());
        if let Some(held) = held.or(unheard) {
            system.push_str("\n\n");
            system.push_str(&held);
        } else if cut {
            system.push_str("\n\n");
            system.push_str(repair::CUT_NOTE);
        }
        let mut tools = acts::tools(&settings, &skills);
        // A program's note is only worded: nobody asked for anything to be forgotten, to stop,
        // not to be looked at, or about the reports.
        if !line.is_note() {
            tools.extend(asked::tools());
            tools.push(forget_me::tool());
            match self.forget_waiting(line, answer) {
                Some((offer, true)) => {
                    system.push_str("\n\n");
                    system.push_str(&offer.note());
                    tools.push(forget_me::confirm_tool());
                    answer.forget_yes = Some(offer);
                }
                Some((offer, false)) => {
                    system.push_str("\n\n");
                    system.push_str(&offer.not_theirs());
                }
                None => {}
            }
        } else {
            tools.retain(|tool| {
                let name = &tool["function"]["name"];
                ![acts::FORGET, acts::STOP, acts::WATCHING, reports::NAME]
                    .iter()
                    .any(|asked| name == asked)
            });
        }
        // What the lamp can't know itself (the weather, the news) is looked up in this answer,
        // through pai-cloud's search, and worded in the next round: never an agent's task.
        tools.push(search::tool());
        // The running apps' own tools: a name the lamp's own functions have stays theirs.
        let apps = {
            let taken: Vec<Value> = (tools.iter().cloned())
                .chain(tasks::tools(true))
                .chain([forget_me::confirm_tool()])
                .collect();
            let named = self
                .app_named
                .lock()
                .map(|named| named.clone())
                .unwrap_or_default();
            app_tools::offered(&running, &named, &line.all_words(), &taken)
        };
        tools.extend(app_tools::functions(&apps));
        if self.tasks.is_some() {
            let waiting = if self.declined(line, answer) {
                system.push_str("\n\n");
                system.push_str(tasks::DECLINED_NOTE);
                false
            } else if let Some(target) = self.waiting(line) {
                system.push_str("\n\n");
                system.push_str(&tasks::pending_note(&target));
                true
            } else {
                false
            };
            tools.extend(tasks::tools(waiting));
        }
        let mut ask = Ask::line(&system, &line.words, tools);
        // The first round may ask acts; the second only words what they came to, and is not called
        // when the first's words already said it ([`acts::said_already`]).
        for round in 0..2 {
            let calls = match self.round(turn, ask.clone(), answer).await {
                Ok(calls) => calls,
                Err(code) => return code,
            };
            // Stopped with nothing called: it ends as it was stopped.
            if let (true, Some(stopped)) = (calls.is_empty(), answer.stopped) {
                return stopped;
            }
            if calls.is_empty() || round == 1 {
                break;
            }
            // As the model asked them, which it is told them back as, and as the acts they are.
            let asked: Vec<Call> = calls.into_iter().take(acts::MOST_ACTS).collect();
            let calls: Vec<Call> = asked
                .iter()
                .map(|call| acts::as_run(call.clone(), &skills))
                .collect();
            let results = self
                .act(turn, id, line, (&settings, &apps), &calls, answer)
                .await;
            for (at, (call, result)) in calls.iter().zip(&results).enumerate() {
                let ask = format!("{id}-a{}", at + 1);
                answer.telling.result(&ask, &call.name, result);
            }
            // Stopped once its words were heard: the acts they promised are asked, and nothing
            // more is said.
            if let Some(stopped) = answer.stopped {
                return stopped;
            }
            answer.after_acts = true;
            if self.newest.load(Ordering::SeqCst) != turn {
                return quiet::SUPERSEDED;
            }
            if answer.out.is_closed() {
                return quiet::CUT;
            }
            // Its words went before its acts, and every act did what was asked or is a motion under
            // way: those words were the answer, and the second call, which would only say it
            // again, goes.
            if answer.heard && acts::said_already(&calls, &results) {
                break;
            }
            ask.messages.push(serde_json::json!({
                "role": "assistant",
                "content": Value::Null,
                "tool_calls": asked.iter().map(|call| serde_json::json!({
                    "id": call.id, "type": "function",
                    "function": {"name": call.name, "arguments": call.args.to_string()},
                })).collect::<Vec<_>>(),
            }));
            for (call, result) in calls.iter().zip(results) {
                ask.messages.push(serde_json::json!({
                    "role": "tool", "tool_call_id": call.id, "content": result.to_string(),
                }));
            }
            ask.tools.clear();
        }
        ended::WHOLE
    }

    /// The model's choice when a sound cut the answer `cut` names and no words came of it: go on
    /// with it, ask, or stay quiet. It gets no functions: nobody asked for anything. A model that
    /// fails says nothing, as does an answer no longer held.
    async fn answer_no_words(
        &self,
        turn: u64,
        line: &Line,
        cut: &pai_msgs::CutHeard,
        answer: &mut Answer,
    ) -> &'static str {
        // The last lines first: they let go of an answer from before a forget.
        let (world, own) = tokio::join!(self.world(), self.last_lines(&[]));
        // The voice tells the line before it asks, so it is here by now.
        let heard = self.senses.heard_sound(&line.line);
        let sound = held::sound(heard.as_ref(), line.was.as_ref());
        let Some(asked) = self.held.for_no_words(cut, &sound) else {
            return quiet::NO_WORDS;
        };
        self.told_from(&mut answer.telling, world.as_ref(), &[world.is_none()]);
        let mut system = prompt(world.as_ref(), None, &[]);
        system.push_str(&own_lines_note(&own));
        // That cut alone: these words may be cut in on too, and the next line is told of that one.
        let cut = self.actors.cut(&self.spoken.recent());
        let ended = match self
            .round(turn, Ask::line(&system, &asked, Vec::new()), answer)
            .await
        {
            Ok(_) => answer.stopped.unwrap_or(ended::WHOLE),
            // Nobody asked, so there is no failure to tell a person of (contract 0.110).
            Err(why @ (quiet::MODEL_FAILED | quiet::USAGE_LIMIT)) if !answer.said => {
                eprintln!("pai-mind: a sound with no words: the model said nothing: {why}");
                quiet::NO_WORDS
            }
            Err(code) => code,
        };
        // Gone on from, it is over: the next line isn't told the rest wasn't heard. After a quiet
        // it wasn't, so that line is.
        if let Some(cut) = cut.filter(|_| answer.said) {
            self.spoken.told(&cut);
        }
        ended
    }

    /// One round with the model: its text sent on as it comes (the voice cuts its own pieces, so
    /// its first sound waits for a few words, not a clause), and the calls it asked.
    async fn round(
        &self,
        turn: u64,
        ask: Ask,
        answer: &mut Answer,
    ) -> Result<Vec<Call>, &'static str> {
        let may_stop = ask
            .tools
            .iter()
            .any(|tool| tool["function"]["name"] == acts::STOP);
        let mut pieces = answer.telling.ask(self.model.as_ref(), ask);
        answer.rounds.push(Round {
            asked: answer.asked_at(),
            came: None,
            done: None,
        });
        let mut calls = Vec::new();
        let mut promised_by = None;
        loop {
            let piece = if answer.stopped.is_some() {
                let by = *promised_by
                    .get_or_insert_with(|| tokio::time::Instant::now() + PROMISED_WITHIN);
                tokio::time::timeout_at(by, pieces.recv())
                    .await
                    .unwrap_or(None)
            } else {
                pieces.recv().await
            };
            let now = answer.asked_at();
            if let Some(round) = answer.rounds.last_mut() {
                match piece {
                    Some(Piece::Text(_) | Piece::Calls(_)) => {
                        round.came.get_or_insert(now);
                    }
                    Some(Piece::Done) => round.done = Some(now),
                    Some(Piece::Failed(_) | Piece::UsageLimit(_)) | None => {}
                }
            }
            if answer.stopped.is_none() && self.newest.load(Ordering::SeqCst) != turn {
                // Words heard promise the acts that follow them: the rest of the round is read
                // for its calls. None heard: nothing was promised, and it ends here. Words the
                // voice had and never said were not heard.
                if !answer.heard || self.held.nobody_heard(&answer.cause_id) {
                    if may_stop && !self.taken_back(turn) {
                        if let Some(Piece::Calls(asked)) = piece {
                            calls.extend(asked);
                        }
                        tokio::spawn(stop_found_late(
                            self.actors.clone(),
                            pieces,
                            calls,
                            (answer.cause_id.clone(), answer.asked_us),
                            format!("{}-late", answer.id),
                        ));
                    }
                    return Err(quiet::SUPERSEDED);
                }
                answer.stopped = Some(quiet::SUPERSEDED);
            }
            match piece {
                Some(Piece::Text(_)) if answer.stopped.is_some() => {}
                // Cut: the voice let it go, which a person's stop or touch does too, and it doesn't
                // say which: a stop ends the acts too.
                Some(Piece::Text(text)) => {
                    let bits = answer.marks.push(&text);
                    if !self.send_bits(answer, bits).await {
                        return Err(quiet::CUT);
                    }
                }
                Some(Piece::Calls(asked)) => calls.extend(asked),
                Some(Piece::Done) => {
                    let bits = answer.marks.finish();
                    if answer.stopped.is_none() && !self.send_bits(answer, bits).await {
                        return Err(quiet::CUT);
                    }
                    return Ok(calls);
                }
                Some(Piece::UsageLimit(back_at)) => {
                    eprintln!(
                        "pai-mind: line {}: the model's usage limit is reached",
                        answer.cause_id
                    );
                    answer.back_at = back_at;
                    return Err(answer.stopped.unwrap_or(quiet::USAGE_LIMIT));
                }
                Some(Piece::Failed(why)) => {
                    // The reason is a short code of the client's (a status, `transport`,
                    // `stalled`), never the model's words.
                    eprintln!(
                        "pai-mind: line {}: the model failed: {why}",
                        answer.cause_id
                    );
                    return Err(answer.stopped.unwrap_or(quiet::MODEL_FAILED));
                }
                // A stopped answer keeps the calls that came before its round's end or its bound.
                None if answer.stopped.is_some() && !calls.is_empty() => return Ok(calls),
                None => return Err(answer.stopped.unwrap_or(quiet::MODEL_FAILED)),
            }
        }
    }

    /// Whether a line after `turn`'s took back what was asked before it ([`repair::takes_back`]).
    fn taken_back(&self, turn: u64) -> bool {
        self.said_no.load(Ordering::SeqCst) > turn
    }

    /// The model's words sent on, each mark among them kept until the words it stands before.
    async fn send_bits(&self, answer: &mut Answer, bits: Vec<marks::Bit>) -> bool {
        for bit in bits {
            match bit {
                marks::Bit::Text(text) => {
                    if !self.send(answer, text).await {
                        return false;
                    }
                }
                marks::Bit::Mark(mark) => answer.waiting.push(mark),
            }
        }
        true
    }

    /// The marks waiting, asked of `pai-act`: with the phrase that begins `at` characters into the
    /// answer, when it has words and its caller says when they begin; else at once.
    fn ask_marked(&self, answer: &mut Answer, at: u32) {
        for mark in std::mem::take(&mut answer.waiting) {
            let Some(act) = mark.act() else { continue };
            if answer.marked as usize == pai_msgs::WordMark::MOST {
                break;
            }
            answer.marked += 1;
            let name = format!("m{}", answer.marked);
            let out = answer.marks_out.as_ref().filter(|_| answer.said);
            let when = out.map(|out| {
                if let Ok(mut out) = out.lock() {
                    out.push(pai_msgs::WordMark {
                        id: name.clone(),
                        at,
                    });
                }
                pai_msgs::ActWhen {
                    of: answer.cause_id.clone(),
                    mark: name.clone(),
                }
            });
            let id = format!("{}-{name}", answer.id);
            if let Some(request) = mark.request(id, &answer.cause_id, when) {
                self.actors.request(&request);
                answer.acts.push(act);
            }
        }
    }

    /// One piece of text to the door. Before the first words, the decision is said: pai-world
    /// gives a reply to the decision said before it began (`world/src/outcome.rs`). Text after
    /// the acts that would run on from the words before them gets a space. False: the caller
    /// stopped reading.
    async fn send(&self, answer: &mut Answer, text: String) -> bool {
        if text.is_empty() {
            return true;
        }
        let visible = text.chars().any(|c| !c.is_whitespace());
        // Whitespace before the first words says nothing.
        if !visible && !answer.said {
            return true;
        }
        // Only the first words after the acts are spaced from those before them: a model streams
        // parts of words ("stand", "ing") and stops (",") with no space, and those stay as written.
        let after_acts = visible && std::mem::take(&mut answer.after_acts);
        let text = if after_acts && !answer.spaced && !text.starts_with(char::is_whitespace) {
            format!(" {text}")
        } else {
            text
        };
        // Words after the prepare returned: the read-back the offer waits on.
        if visible && (answer.fresh.is_some() || answer.forget.is_some()) {
            answer.read_back = true;
        }
        let begins = visible && !answer.said;
        answer.said |= visible;
        // Before its words go: the voice and the body each have the mark no later than its phrase.
        if visible {
            let space = text.chars().take_while(|c| c.is_whitespace()).count();
            let at = answer.sent_chars + u32::try_from(space).unwrap_or(0);
            self.ask_marked(answer, at);
        }
        if begins {
            self.spoken.said(&answer.id);
            for id in answer.also.iter().chain([&answer.cause_id]) {
                self.line_is(id, moment::LineEnd::Answered);
            }
            answer.told_acts = Some(answer.acts.len());
            // Handed to the decisions' thread, never waited for here: the first words go now.
            self.publish_soon(Decision {
                id: answer.id.clone(),
                cause: "line".to_owned(),
                cause_id: answer.cause_id.clone(),
                also: answer.also.clone(),
                acts: answer.acts.clone(),
                said: true,
                says: Vec::new(),
                quiet: None,
            });
        }
        if answer.first.is_none() && visible {
            answer.first = Some(answer.asked_at());
        }
        answer.spaced = text.ends_with(char::is_whitespace);
        answer.sent_chars += u32::try_from(text.chars().count()).unwrap_or(0);
        // Kept before it goes, so a pause that comes as it is said finds it.
        self.held.telling(&answer.cause_id, &answer.id, &text);
        let kept = text.clone();
        let sent = answer.out.send(text).await.is_ok();
        if sent {
            answer.text.push_str(&kept);
        }
        answer.heard |= sent && visible;
        sent
    }

    /// The line and what was said to it, journalled in memory (`memory/remember`'s `append`)
    /// under `person`, who said all of it, or as the room's where nobody can tell, so it can be
    /// recalled later by its words (the PM's 21:18 item 3 on #12464: the talk has no other writer
    /// in Brain v3) and goes when they have everything about them forgotten. A line with no words
    /// is not kept, nor a program's note ([`Line::is_note`]): nobody said it, so it is never
    /// recalled or learned as the person's words; nor a care turn. Off the answer's path, and a refusal changes
    /// nothing but the journal's line.
    fn journal(&self, line: &Line, said: &str, person: Option<&str>) {
        let heard = line.all_words();
        let heard = heard.trim();
        if heard.is_empty() || line.is_note() || line.care {
            return;
        }
        let at_unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let mut body = serde_json::json!({"op": "append", "at_unix_ms": at_unix_ms,
                                          "heard": heard, "said": said.trim()});
        if let Some(person) = person {
            body["person"] = person.into();
        }
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(why) = actors.journal(&new_id("journal"), &body) {
                eprintln!("pai-mind: a line not journalled: {why}");
            }
        });
    }

    /// Waits while the voice has a line newer than `line` that may yet have words for the lamp
    /// ([`newer_line_pending`]), and not once a newer line reached the mind or the voice let this
    /// answer go, nor past [`NEWER_LINE_WAIT_MOST`].
    async fn wait_on_newer_lines(&self, turn: u64, line: &Line, answer: &Answer) {
        let began = std::time::Instant::now();
        let mut said = false;
        let pending = || {
            let newer = self.senses.voice_line();
            let verdict = newer
                .as_ref()
                .and_then(|(turn, _)| turn.request)
                .and_then(|request| self.senses.voice_verdict(request));
            newer_line_pending(
                newer.as_ref(),
                verdict,
                &line.line,
                line.start_us,
                clock::now_us(),
            )
        };
        while self.newest.load(Ordering::SeqCst) == turn
            && !answer.out.is_closed()
            && began.elapsed() < NEWER_LINE_WAIT_MOST
            && pending()
        {
            if !std::mem::replace(&mut said, true) {
                eprintln!(
                    "pai-mind: line {}: its acts wait: a newer line of the voice's is under way",
                    line.line
                );
            }
            tokio::time::sleep(NEWER_LINE_LOOK_EVERY).await;
        }
        if said {
            let most = began.elapsed() >= NEWER_LINE_WAIT_MOST;
            eprintln!(
                "pai-mind: line {}: its acts waited {} ms on a newer line{}",
                line.line,
                began.elapsed().as_millis(),
                if most { ", still under way: asked" } else { "" }
            );
        }
    }

    /// Each call asked of its actor, in order, off the answer's task: what the model is told of
    /// each. Before each ask the rules are checked again (`rules`): once the answer is cut or a
    /// newer line has come, nothing more is asked, and the gate is asked of each act as a person's
    /// (`GateHold::holds`), which no scope holds (contract 0.9). The hold is read afresh before
    /// each act (a local read of the newest world view), so the gate's own answer is the one at
    /// that act.
    async fn act(
        &self,
        turn: u64,
        id: &str,
        line: &Line,
        (settings, apps): (&[Value], &[app_tools::Offered]),
        calls: &[Call],
        answer: &mut Answer,
    ) -> Vec<Value> {
        let cause = line.line.as_str();
        // A newer line of the voice's under way: its acts wait until it is known to have words.
        // With words it reaches the mind and supersedes this answer, or the voice lets this one go
        // (closed: cut); with none it never does, and they are asked. Before, the voice closed
        // this answer at the newer line's start; now it reads on, so a line of room sound costs
        // the answer nothing, and a person's repeat ("set a timer" twice) still sets one.
        // A round of only moves and heights doesn't wait: asked twice, the body plays one again,
        // and nothing is set twice (the main test lamp, 23 Dec 16:12: a look asked for came 14 s
        // late, behind an 11 s line of room sound).
        // A stop goes before that wait and before all that is asked beside it, wherever the model put
        // it. A newer line, or the voice letting this answer go, doesn't keep it: it ends only what
        // was asked before its own line ended (contract 0.122). Taken back by a newer line, or in a
        // program's note, it isn't asked.
        let stopped = match calls.iter().position(|call| call.name == acts::STOP) {
            None => Value::Null,
            Some(_) if line.is_note() => serde_json::json!({"ok": false, "why": "not_asked"}),
            Some(_) if self.taken_back(turn) => {
                serde_json::json!({"ok": false, "why": rules::why::SUPERSEDED})
            }
            Some(at) => {
                let asked = (line.line.clone(), line.said_us());
                stop(self.actors.clone(), asked, format!("{id}-a{}", at + 1)).await
            }
        };
        if calls
            .iter()
            .any(|call| !acts::is_harmless_twice(&call.name))
        {
            self.wait_on_newer_lines(turn, line, answer).await;
        }
        let mut results = Vec::new();
        // Each act its actor took: where its result is, and its ask's id.
        let mut awaited = Vec::new();
        for (at, call) in calls.iter().enumerate() {
            if call.name == acts::STOP {
                results.push(stopped.clone());
                continue;
            }
            // A superseded answer's acts were promised by its words heard: asked, unless a newer
            // line took them back.
            let promised = answer.stopped.is_some()
                && !self.taken_back(turn)
                && !self.held.nobody_heard(cause);
            let not_asked = if line.is_note()
                && matches!(
                    call.name.as_str(),
                    acts::FORGET | acts::WATCHING | reports::NAME
                ) {
                Some("not_asked")
            } else if !promised && answer.out.is_closed() {
                Some(rules::why::CUT)
            } else if !promised && self.newest.load(Ordering::SeqCst) != turn {
                Some(rules::why::SUPERSEDED)
            } else if rules::is_held(&call.name, &rules::hold(self.world().await.as_ref())) {
                Some(rules::why::HELD)
            } else {
                None
            };
            if let Some(why) = not_asked {
                results.push(serde_json::json!({"ok": false, "why": why}));
                continue;
            }
            self.held
                .acted(cause, &call.id, format!("{} {}", call.name, call.args));
            if call.name == search::NAME {
                results.push(self.web_search(line, call).await);
                continue;
            }
            if asked::is(&call.name) {
                let result = if line.is_note() {
                    serde_json::json!({"ok": false, "why": "not_asked"})
                } else {
                    self.asked_call(call, format!("{id}-a{}", at + 1), answer)
                        .await
                };
                results.push(result);
                continue;
            }
            if matches!(
                call.name.as_str(),
                forget_me::FORGET_ME | forget_me::CONFIRM
            ) {
                let result = if line.is_note() {
                    serde_json::json!({"ok": false, "why": "not_asked"})
                } else {
                    self.forget_call(call, format!("{id}-a{}", at + 1), line, answer)
                        .await
                };
                results.push(result);
                continue;
            }
            if let Some(app) = apps.iter().find(|app| app.function == call.name) {
                let (act, result) = self.app_call(app, call).await;
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            if let Some(tasks) = &self.tasks
                && matches!(call.name.as_str(), tasks::START_TASK | tasks::CONFIRM_TASK)
            {
                let ask = format!("{id}-a{}", at + 1);
                let (act, result) = self.task_call(tasks, call, ask, line, answer).await;
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            let actors = self.actors.clone();
            let (ask, cause, settings, call, person) = (
                format!("{id}-a{}", at + 1),
                cause.to_owned(),
                settings.to_vec(),
                call.clone(),
                // Only theirs who said all that is answered here: with two people's lines
                // together, a remember or a forget is nobody's own.
                answer.person_of_all.clone(),
            );
            let done = tokio::task::spawn_blocking(move || {
                acts::act(
                    actors.as_ref(),
                    &settings,
                    &call,
                    &ask,
                    &cause,
                    person.as_deref(),
                )
            })
            .await;
            match done {
                Ok((act, result)) => {
                    // An act its actor took ends with an outcome under the ask's id; one refused
                    // has none, and neither has a read (`list_reminders`): it is told at once.
                    if act.is_some()
                        && result["ok"] == true
                        && pai_actions::server::has_outcome(&calls[at].name)
                    {
                        // With nothing heard yet, the end of a motion, or of a skill whose note
                        // is there to be worded, is not waited for: silence.
                        let goes_on = acts::goes_on(&calls[at].name) || !result["next"].is_null();
                        let most = if goes_on && !answer.heard {
                            outcomes::MOTION_WAIT
                        } else {
                            outcomes::OUTCOME_WAIT
                        };
                        awaited.push((results.len(), format!("{id}-a{}", at + 1), most));
                    }
                    answer.forgot |= calls[at].name == acts::FORGET && result["ok"] == true;
                    answer.acts.extend(act);
                    results.push(result);
                }
                Err(_) => results.push(serde_json::json!({"ok": false, "why": "failed"})),
            }
        }
        self.not_done(cause, calls, &results);
        // The words after the acts say only what the outcomes say (checklist test 35): waited
        // for together, so a round's acts wait no longer than one of them.
        // No words follow a stopped answer's acts: nothing waits for their outcomes.
        if answer.stopped.is_some() {
            return results;
        }
        let asked = std::time::Instant::now();
        for (at, ask, most) in awaited {
            let actors = self.actors.clone();
            let until = asked + most;
            let outcome = tokio::task::spawn_blocking(move || actors.outcome(&ask, until))
                .await
                .ok()
                .flatten();
            results[at] = outcomes::told(results[at].take(), outcome.as_ref());
        }
        self.not_done(cause, calls, &results);
        results
    }

    /// Which of `calls`, asked for `line`, were not done, for the line after one whose answer
    /// nobody heard.
    fn not_done(&self, line: &str, calls: &[Call], results: &[Value]) {
        for (call, result) in calls.iter().zip(results) {
            if result["ok"] == false {
                let why = result["why"].as_str().unwrap_or("failed");
                self.held.not_done(line, &call.id, why);
            }
        }
    }

    /// The person's plain no ([`tasks::plain_no`]) to the work waiting, on a line that could
    /// have said yes to it: dropped at once, as the voice's `declined` does, so a later yes
    /// starts nothing (R12, row 135); it lapses in pai-tasks. The model is told with
    /// [`tasks::DECLINED_NOTE`], and the decision has the mind's `cancel`, `accepted`.
    fn declined(&self, line: &Line, answer: &mut Answer) -> bool {
        if !tasks::plain_no(&line.words) {
            return false;
        }
        let dropped = self.offer.lock().ok().and_then(|mut offer| {
            // A no revokes the offer even while a confirm has it out: bumped under the lock, so
            // a confirm's put-back sees it.
            self.revoked.fetch_add(1, Ordering::SeqCst);
            offer
                .as_ref()
                .is_some_and(|held| {
                    tasks::unconfirmable(held, &line.line, Duration::ZERO).is_none()
                })
                .then(|| offer.take())
                .flatten()
        });
        if dropped.is_none() {
            return false;
        }
        answer
            .acts
            .push(Act::new("tasks", "cancel", Some("accepted".to_owned())));
        true
    }

    /// Whether a yes on this line could start the prepared work waiting
    /// ([`tasks::unconfirmable`]), with time left for the model's answer
    /// ([`tasks::ANSWER_MARGIN`]): only then is the model told of it and offered
    /// [`tasks::CONFIRM_TASK`]. Gives where the work goes. A lapsed offer is let go here.
    fn waiting(&self, line: &Line) -> Option<String> {
        let mut offer = self.offer.lock().ok()?;
        match offer.as_ref()? {
            held if held.at.elapsed() <= tasks::CONFIRM_WITHIN => {
                tasks::unconfirmable(held, &line.line, tasks::ANSWER_MARGIN)
                    .is_none()
                    .then(|| held.prepared.target.clone())
            }
            _ => {
                *offer = None;
                None
            }
        }
    }

    /// `fresh` kept as the offer waiting; one a line overlapping put there meanwhile is let go.
    /// Not kept if a plain no or another start came after its prepare (the revocation counter
    /// moved): that line revoked it. Work let go is never asked of pai-tasks again: pai-mind is
    /// no caller of `tasks/cancel` (contract 0.6), so it lapses there after `CONFIRM_MS`.
    fn keep(&self, fresh: Offer) {
        if let Ok(mut offer) = self.offer.lock()
            && self.revoked.load(Ordering::SeqCst) == fresh.generation
        {
            *offer = Some(fresh);
        }
    }

    /// The work a `talk` of the stream's offers (contract 0.109), prepared by pai-tasks under the
    /// lamp's own claim: its act for the decision, and the offer to keep once it is asked whole.
    /// None without work. Not prepared while other work waits for its yes: what a person asked
    /// for is never let go for the lamp's own idea. One not prepared by `until` isn't offered, so
    /// the talk is still said in time; it lapses in pai-tasks.
    async fn offer_of(
        &self,
        id: &str,
        cause: &str,
        task: Option<&str>,
        until: Option<std::time::Instant>,
    ) -> Option<(Act, Option<Offer>)> {
        let task = task?.trim().to_owned();
        let act = |why: &str| Act::new("tasks", "prepare", Some(why.to_owned()));
        let Some(tasks) = self.tasks.clone() else {
            return Some((act("unavailable"), None));
        };
        let waiting = self.offer.lock().map_or(true, |offer| {
            offer
                .as_ref()
                .is_some_and(|held| held.at.elapsed() <= tasks::CONFIRM_WITHIN)
        });
        if waiting {
            return Some((act("offer_waits"), None));
        }
        let generation = self.revoked.load(Ordering::SeqCst);
        let (now, clock_id) = self.actors.clock();
        let ask = TaskAsk {
            id: format!("{id}-a1"),
            cause: Some(cause.to_owned()),
            claim: pai_msgs::Claim {
                source: "pai-mind".to_owned(),
                priority: pai_msgs::Priority::Conversation,
                clock_id,
                until_us: now.saturating_add(acts::CLAIM_US),
            },
        };
        let left = until.map_or(Duration::ZERO, |until| {
            until.saturating_duration_since(std::time::Instant::now())
        });
        let prepare = blocking(move || tasks.prepare(&ask, &task));
        let prepared = match tokio::time::timeout(left, prepare).await {
            Ok(Ok(prepared)) => prepared,
            Ok(Err(code)) => return Some((act(&tasks::short_code(&code)), None)),
            Err(_) => return Some((act("late"), None)),
        };
        let offer = Offer {
            line: cause.to_owned(),
            who: None,
            prepared,
            at: std::time::Instant::now(),
            generation,
        };
        Some((act("accepted"), Some(offer)))
    }

    /// A task function the model called: its act for the decision (the answer's code as its
    /// setting) and what the model is told. [`tasks::START_TASK`] with its work is prepared by
    /// pai-tasks; any offer before it is let go first, whatever the prepare's answer, and the new
    /// one waits for a yes once this answer ends whole. [`tasks::CONFIRM_TASK`] takes the offer
    /// out, so no overlapping line can start or let it go while it runs, only on a later line than the
    /// offer's, within [`tasks::CONFIRM_WITHIN`], with no check of who said it (R12, as the
    /// voice's `may_confirm` and contract 0.6's consent); otherwise nothing is asked. A run that surely
    /// started nothing ([`tasks::NotRun::waits`]) puts the offer back for the next yes, unless a start or a no
    /// revoked it meanwhile (then it is let go); any other end forgets it, since the work may
    /// run. Work let go is never cancelled in pai-tasks (pai-mind is no caller of
    /// `tasks/cancel`): it lapses there. Each ask carries its id, its cause (this line) and a claim at the
    /// person's priority, as the other acts' do.
    async fn task_call(
        &self,
        tasks: &Arc<dyn Tasks>,
        call: &Call,
        id: String,
        line: &Line,
        answer: &mut Answer,
    ) -> (Option<Act>, Value) {
        let (now, clock_id) = self.actors.clock();
        let ask = TaskAsk {
            id,
            cause: Some(line.line.clone()),
            claim: pai_msgs::Claim {
                source: "pai-mind".to_owned(),
                priority: pai_msgs::Priority::Person,
                clock_id,
                until_us: now.saturating_add(acts::CLAIM_US),
            },
        };
        let tasks = tasks.clone();
        let (verb, outcome) = if call.name == tasks::START_TASK {
            let Some(task) = call.args["task"]
                .as_str()
                .map(str::trim)
                .filter(|task| !task.is_empty())
                .map(str::to_owned)
            else {
                return (None, serde_json::json!({"ok": false, "why": "no_task"}));
            };
            // Any offer before it is let go.
            let mut generation = 0;
            if let Ok(mut offer) = self.offer.lock() {
                generation = self.revoked.fetch_add(1, Ordering::SeqCst) + 1;
                *offer = None;
            }
            answer.fresh = None;
            answer.read_back = false;
            let prepared = blocking(move || tasks.prepare(&ask, &task)).await;
            if let Ok(prepared) = &prepared {
                answer.fresh = Some(Offer {
                    line: line.line.clone(),
                    who: line.who,
                    prepared: prepared.clone(),
                    at: std::time::Instant::now(),
                    generation,
                });
            }
            ("prepare", prepared.map(drop))
        } else {
            let refused = |why: &str| {
                let act = Act::new("tasks", "run", Some(why.to_owned()));
                (Some(act), serde_json::json!({"ok": false, "why": why}))
            };
            if answer.fresh.is_some() {
                // Offered in this very answer: no yes has come yet.
                return refused(tasks::confirm_refused::SAME_LINE);
            }
            let mut generation = 0;
            let taken = self.offer.lock().ok().map(|mut offer| {
                // Read under the lock every revocation is bumped under.
                generation = self.revoked.load(Ordering::SeqCst);
                let why = match offer.as_ref() {
                    None => Some(tasks::confirm_refused::NO_OFFER),
                    Some(held) => tasks::unconfirmable(held, &line.line, Duration::ZERO),
                };
                match why {
                    None => offer.take().ok_or(tasks::confirm_refused::NO_OFFER),
                    Some(why) => Err(why),
                }
            });
            let offer = match taken.unwrap_or(Err(tasks::confirm_refused::NO_OFFER)) {
                Ok(offer) => offer,
                Err(why) => return refused(why),
            };
            let prepared = offer.prepared.clone();
            // Who offered and who said yes, by slot, for the record: consent checks neither
            // (contract 0.6).
            eprintln!(
                "pai-mind: tasks: line {}: a yes from slot {:?} starts the work offered by slot {:?}",
                line.line, line.who, offer.who
            );
            let ran = tokio::task::spawn_blocking(move || tasks.run(&ask, &prepared))
                .await
                .unwrap_or_else(|_| {
                    Err(tasks::NotRun {
                        why: "failed".to_owned(),
                        waits: false,
                    })
                });
            if ran.as_ref().is_err_and(|not| not.waits) {
                // Revoked meanwhile, or replaced: let go.
                if let Ok(mut held) = self.offer.lock() {
                    let revoked = self.revoked.load(Ordering::SeqCst) != generation;
                    if held.is_none() && !revoked {
                        *held = Some(offer);
                    }
                }
            }
            ("run", ran.map_err(|not| not.why))
        };
        let code = outcome.as_ref().err().map(|code| tasks::short_code(code));
        let setting = code.clone().unwrap_or_else(|| "accepted".to_owned());
        let told = match code {
            None => serde_json::json!({"ok": true}),
            Some(why) => serde_json::json!({"ok": false, "why": why}),
        };
        (Some(Act::new("tasks", verb, Some(setting))), told)
    }

    async fn skills(&self) -> Value {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || actors.skills())
            .await
            .unwrap_or_default()
    }

    async fn settings(&self) -> Vec<Value> {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || actors.settings())
            .await
            .unwrap_or_default()
    }

    /// The running apps' tools, as pai-control lists them.
    async fn apps_running(&self) -> Vec<pai_msgs::AppsTools> {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || {
            actors
                .apps()
                .map(app_tools::Apps::running)
                .unwrap_or_default()
        })
        .await
        .unwrap_or_default()
    }

    /// A running app's tool the model called: its act for the decision when the app was asked, and
    /// what the model is told, which it words as data from the app.
    async fn app_call(&self, app: &app_tools::Offered, call: &Call) -> (Option<Act>, Value) {
        let (actors, named) = (self.actors.clone(), self.app_named.clone());
        let (one, args) = (app.clone(), call.args.clone());
        let (asked, told) = tokio::task::spawn_blocking(move || match actors.apps() {
            Some(apps) => app_tools::call(apps, &named, &one, &args),
            None => (false, serde_json::json!({"ok": false, "why": "not_there"})),
        })
        .await
        .unwrap_or_else(|_| (false, serde_json::json!({"ok": false, "why": "failed"})));
        let act = asked.then(|| Act::new("apps", "call", Some(app.app.clone())));
        (act, told)
    }

    fn newest_start_us(&self) -> u64 {
        self.newest_start.load(Ordering::SeqCst)
    }

    async fn world(&self) -> Option<Value> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.world())
            .await
            .ok()
            .flatten()
    }

    async fn time(&self) -> Option<String> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.time())
            .await
            .ok()
            .flatten()
    }
    /// The words of a line heard lately, by its id: none once it is older than [`LINES_KEPT`]. One
    /// the voice never handed the mind, or handed it empty, by the voice's own telling of it: the
    /// stream answers those too, and without their words the talker answered blind (#12464, 24 Dec).
    pub(crate) fn line_words(&self, line: &str) -> Option<String> {
        let handed = self.lines.lock().ok().and_then(|lines| {
            let mut newest = lines.iter().rev();
            newest
                .find(|(id, words, _)| id == line && !words.trim().is_empty())
                .map(|(_, words, _)| words.clone())
        });
        handed.or_else(|| self.senses.heard_words(line))
    }

    /// The lamp's own last lines and the ones said to it, oldest first, but for `now`: the
    /// lines being answered, which the model is given by themselves.
    async fn last_lines(&self, now: &[String]) -> Vec<Own> {
        let senses = self.senses.clone();
        let (mut said, forgot_us) =
            tokio::task::spawn_blocking(move || (senses.own_lines(), senses.forgot_us()))
                .await
                .unwrap_or_default();
        let now_us = clock::now_us();
        self.withhold_while_told(&said, now_us);
        if let Ok(mut saying) = self.saying.lock() {
            saying.take_if(|(began_us, _)| *began_us <= forgot_us);
        }
        self.held.forget(forgot_us);
        if let Ok(mut lines) = self.lines.lock() {
            lines.retain(|(_, _, at_us)| *at_us > forgot_us);
            said.extend(
                lines
                    .iter()
                    .filter(|(id, words, _)| !now.contains(id) && !words.trim().is_empty())
                    .map(|(_, words, at_us)| Own {
                        ago: Duration::from_micros(now_us.saturating_sub(*at_us)),
                        theirs: true,
                        text: words.trim().to_owned(),
                        cut: false,
                    })
                    .filter(|line| line.ago < OWN_KEEPS),
            );
        }
        self.held.forget_asked(forgot_us);
        said.sort_by_key(|line| std::cmp::Reverse(line.ago));
        said
    }

    /// The answer the lamp is still saying, as a last line after [`own_lines_note`]'s: the lamp's
    /// own remark, worded meanwhile, doesn't begin the same story again. Empty once `own` has a
    /// line of the lamp's from since that answer began, or when its words must be over.
    fn saying_note(&self, own: &[Own]) -> String {
        let Some(text) = self.still_saying(own) else {
            return String::new();
        };
        let words: String = text.chars().take(OWN_CHARS).collect();
        let words = words.replace('"', "'").replace(['\n', '\r'], " ");
        format!("\n- now, you are still saying: \"{words}\"")
    }

    /// The words of the last answer to a line while it is still being said, as [`Self::saying_note`]
    /// has it.
    fn still_saying(&self, own: &[Own]) -> Option<String> {
        let saying = self.saying.lock().ok().and_then(|saying| saying.clone());
        let (began_us, text) = saying.filter(|(_, text)| !text.is_empty())?;
        let since = Duration::from_micros(clock::now_us().saturating_sub(began_us));
        let lasts = Duration::from_secs(text.chars().count() as u64 / SPOKEN_CHARS) + BEGINS_WITHIN;
        let over = since > lasts || own.iter().any(|line| !line.theirs && line.ago < since);
        (!over).then_some(text)
    }

    /// What each of `people` and the room asked of the lamp.
    async fn asked_by(&self, people: Vec<String>) -> asked::Told {
        let senses = self.senses.clone();
        let read = move || asked::Told::of(people, |person| senses.asked(person));
        tokio::task::spawn_blocking(read).await.unwrap_or_default()
    }

    /// What everybody in view and the room asked of the lamp, for words nobody's line called for.
    async fn asked_here(&self, world: Option<&Value>) -> asked::Told {
        self.asked_by(asked::people_in(world)).await
    }

    /// One call that changes what the person asked of the lamp ([`asked::act`]).
    async fn asked_call(&self, call: &Call, ask: String, answer: &Answer) -> Value {
        let (actors, call) = (self.actors.clone(), call.clone());
        let (person, told) = (answer.person_of_all.clone(), answer.asked.clone());
        tokio::task::spawn_blocking(move || {
            asked::act(actors.as_ref(), &call, &ask, person.as_deref(), &told)
        })
        .await
        .unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"}))
    }

    /// What waits for a yes, if anything does, and whether this line may say it
    /// ([`forget_me::Offer::may_be_answered`]). It waits until the yes is taken, or a line that may
    /// say it was answered whole without one, or its time is up. Any other line leaves it: with
    /// somebody else's words in it, or nobody known to have said it, the yes may not be theirs.
    fn forget_waiting(&self, line: &Line, answer: &Answer) -> Option<(forget_me::Offer, bool)> {
        let mut forgetting = self.forgetting.lock().ok()?;
        if (forgetting.as_ref()).is_some_and(|held| held.at.elapsed() > tasks::CONFIRM_WITHIN) {
            *forgetting = None;
        }
        let held = forgetting.clone().filter(|held| held.line != line.line)?;
        let may = held.may_be_answered(&line.line, answer.person_of_all.as_deref());
        Some((held, may))
    }

    /// `offer` waits no more: whether it still did.
    fn forget_over(&self, offer: &forget_me::Offer) -> bool {
        let Ok(mut forgetting) = self.forgetting.lock() else {
            return false;
        };
        forgetting.take_if(|held| held == offer).is_some()
    }

    /// Either function of [`forget_me`]: the first offers, the second does what this line's person
    /// was asked about, once.
    async fn forget_call(
        &self,
        call: &Call,
        ask: String,
        line: &Line,
        answer: &mut Answer,
    ) -> Value {
        if call.name == forget_me::FORGET_ME {
            let person = answer.person_of_all.as_deref();
            return match forget_me::Offer::of(&call.args, person, &line.line) {
                Ok(offer) => {
                    let next = offer.what.asks();
                    answer.forget = Some(offer);
                    answer.read_back = false;
                    serde_json::json!({"ok": true, "done": false, "next": next})
                }
                Err(told) => told,
            };
        }
        let yes = answer.forget_yes.take();
        let Some(offer) = yes.filter(|offer| self.forget_over(offer)) else {
            return serde_json::json!({"ok": false, "why": "nothing_asked"});
        };
        // Whatever went, this line isn't kept: it would begin them again.
        answer.forgot = true;
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || forget_me::run(actors.as_ref(), &offer, &ask))
            .await
            .unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"}))
    }

    /// The learned lists, beside the recall and inside the same wait: the room's, then that of the
    /// one who said the line (`asker`), or, with nobody known to have, of each person in view.
    /// Nobody else's is asked for.
    async fn learned(&self, asker: Option<&str>, world: Option<&Value>) -> Vec<String> {
        let senses = self.senses.clone();
        let room = tokio::task::spawn_blocking(move || senses.learned());
        let (senses, known) = (self.senses.clone(), asker.is_some());
        let people = whose_memory(asker, world);
        let theirs = tokio::task::spawn_blocking(move || senses.learned_of(&people, known));
        both(room, theirs).await
    }

    async fn aware(&self) -> Option<String> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.aware())
            .await
            .ok()
            .flatten()
    }

    /// A `web_search` the model called: what the search found, as the model is told it, or why
    /// nothing, inside [`search::WITHIN`]. A read, not an act: nothing joins the decision's acts.
    async fn web_search(&self, line: &Line, call: &Call) -> Value {
        let Some(query) = search::query_of(&call.args) else {
            return serde_json::json!({"ok": false, "why": search::why::NO_QUERY});
        };
        let senses = self.senses.clone();
        let asked = tokio::task::spawn_blocking(move || senses.web_search(&query));
        // A little past the search's own wait, so its own late is the one told.
        let told =
            match tokio::time::timeout(search::WITHIN + Duration::from_millis(250), asked).await {
                Ok(Ok(Ok(told))) => told,
                Ok(Ok(Err(why))) => serde_json::json!({"ok": false, "why": why}),
                Ok(Err(_)) => serde_json::json!({"ok": false, "why": search::why::FAILED}),
                Err(_) => serde_json::json!({"ok": false, "why": search::why::LATE}),
            };
        // The query is never logged: only how it went.
        eprintln!(
            "pai-mind: line {}: web_search: {}",
            line.line,
            told["why"].as_str().unwrap_or("found")
        );
        told
    }

    /// What memory recalls for `words`: the room's, then what was kept under the one who said the
    /// line (`asker`), or, with nobody known to have, under each person in view. Asked at once,
    /// each inside the same wait, so one that is late never loses the other.
    async fn recall(
        &self,
        line: &str,
        words: &str,
        asker: Option<&str>,
        world: Option<&Value>,
    ) -> Vec<String> {
        let (senses, line, said) = (self.senses.clone(), line.to_owned(), words.to_owned());
        let room = tokio::task::spawn_blocking(move || senses.recall(&line, &said));
        let people = whose_memory(asker, world);
        let (senses, known, said) = (self.senses.clone(), asker.is_some(), words.to_owned());
        let theirs = tokio::task::spawn_blocking(move || {
            if people.is_empty() {
                return Vec::new();
            }
            senses.recall_of(&people, known, &said)
        });
        both(room, theirs).await
    }
}

/// Whose own memory is asked: theirs who said the line, or everybody's in view.
fn whose_memory(asker: Option<&str>, world: Option<&Value>) -> Vec<String> {
    asker.map_or_else(|| asked::people_in(world), |one| vec![one.to_owned()])
}

/// The room's lines and then theirs, waited for at once, so one that is late never loses the other.
async fn both(room: JoinHandle<Vec<String>>, theirs: JoinHandle<Vec<String>>) -> Vec<String> {
    let (room, theirs) = tokio::join!(
        tokio::time::timeout(RECALL_WITHIN, room),
        tokio::time::timeout(RECALL_WITHIN, theirs)
    );
    let lines = |asked: Result<Result<Vec<String>, _>, _>| match asked {
        Ok(Ok(lines)) => lines,
        _ => Vec::new(),
    };
    let mut all = lines(room);
    all.extend(lines(theirs));
    all
}

/// A decision for the decisions' thread, and who waits for it to have gone out.
type Publish = (Option<Decision>, Option<tokio::sync::oneshot::Sender<()>>);

/// One answer as it is made: where its clauses go, what is still to be cut, and what it did.
struct Answer {
    out: mpsc::Sender<String>,
    said: bool,
    acts: Vec<Act>,
    /// The text sent so far ends in whitespace, or none was sent.
    spaced: bool,
    /// The acts have run, and the next words are the first after them.
    after_acts: bool,
    id: String,
    cause_id: String,
    /// When its line was asked ([`Line::said_us`]).
    asked_us: u64,
    /// The earlier lines it answers too.
    also: Vec<String>,
    /// How many acts the decision held when it was said at the first words.
    told_acts: Option<usize>,
    /// Each ask of the model, in order.
    rounds: Vec<Round>,
    /// How long each read before the first ask of the model took, as [`READS`] names them.
    reads: Option<[std::time::Duration; READS.len()]>,
    /// How long after the line came its first words went.
    first: Option<std::time::Duration>,
    started: std::time::Instant,
    /// Work offered in this answer, kept as the offer once the answer ends whole.
    fresh: Option<Offer>,
    /// Visible words went out after `fresh` was prepared: its read-back.
    read_back: bool,
    /// The words that reached the door, as sent: what the line is journalled as answered with.
    text: String,
    /// Visible words reached the door: the person heard what the answer was doing.
    heard: bool,
    /// Superseded once its words were heard: it reads the model's round to its end and asks the
    /// acts it called, which its words promised ([`PROMISED_WITHIN`]), unless a newer line took
    /// it back ([`repair::takes_back`]); and it says no more.
    stopped: Option<&'static str>,
    /// [`Heard::back_at`].
    back_at: Option<i64>,
    /// The model's text, its marks taken out of it.
    marks: marks::Marks,
    /// The marks whose phrase has not come yet.
    waiting: Vec<marks::Marked>,
    /// How many were asked.
    marked: u32,
    /// How many characters went to the door.
    sent_chars: u32,
    /// Where the marked phrases go, for a caller that says when each begins.
    marks_out: Option<WordMarks>,
    /// Memory's id for who said the line ([`Line::person`]).
    person: Option<String>,
    /// Whose the line is kept as, with those answered with it ([`Line::person_of_all`]).
    person_of_all: Option<String>,
    /// What they asked in this answer to have forgotten, not yet asked back.
    forget: Option<forget_me::Offer>,
    /// What this line may say yes to, until the model takes it as said.
    forget_yes: Option<forget_me::Offer>,
    /// What the model was told that they asked of the lamp.
    asked: asked::Told,
    /// Something was forgotten at this line's ask ([`acts::FORGET`]).
    forgot: bool,
    /// Its rows of the day's record.
    telling: record::Telling,
}

/// Where an answer's marked phrases begin, for the door that gives the voice its words.
pub type WordMarks = Arc<std::sync::Mutex<Vec<pai_msgs::WordMark>>>;

/// The most a stopped answer waits for the rest of its model's round: what its words promised
/// is asked within this, or not at all.
pub const PROMISED_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The model's stop, asked of `pai-gate` off the answer's task: what the model is told of it.
async fn stop(actors: Arc<dyn acts::Actors>, asked: (String, u64), ask: String) -> Value {
    tokio::task::spawn_blocking(move || acts::stop(actors.as_ref(), &asked.0, asked.1, &ask))
        .await
        .unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"}))
}

/// An answer a newer line ended before a word of it was heard: what is left of its model's round is
/// read for a stop alone, beside the newer line's answer, and `calls` are those already read. "Be
/// quiet." stays asked when somebody says "Okay." a second later. It ends as the model's client does.
async fn stop_found_late(
    actors: Arc<dyn acts::Actors>,
    mut pieces: mpsc::Receiver<Piece>,
    mut calls: Vec<Call>,
    asked: (String, u64),
    ask: String,
) {
    while !calls.iter().any(|call| call.name == acts::STOP) {
        match pieces.recv().await {
            Some(Piece::Text(_)) => {}
            Some(Piece::Calls(more)) => calls.extend(more),
            Some(Piece::Done | Piece::Failed(_) | Piece::UsageLimit(_)) | None => return,
        }
    }
    let line = asked.0.clone();
    let told = stop(actors, asked, ask).await;
    eprintln!(
        "pai-mind: line {line}: a newer line came, and its stop is asked all the same: {told}"
    );
}

/// A blocking ask of pai-tasks, off the answer's task.
async fn blocking<T: Send + 'static>(
    ask: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(ask)
        .await
        .unwrap_or_else(|_| Err("failed".to_owned()))
}

/// One ask of the model, timed from when the line came.
#[derive(Debug, Clone, Copy)]
struct Round {
    asked: Duration,
    /// Its first words, or its acts when it said none before them.
    came: Option<Duration>,
    /// Its end. Its acts are asked only now, so words said before them never make the model's
    /// time read as the acts'.
    done: Option<Duration>,
}

/// What a line's answer reads before it asks the model, all at once: the slowest one is the wait.
const READS: [&str; 6] = ["world", "time", "memory", "settings", "stream", "own lines"];

/// What `read` gave, and how long it took.
async fn timed<T>(read: impl Future<Output = T>) -> (T, std::time::Duration) {
    let began = std::time::Instant::now();
    let got = read.await;
    (got, began.elapsed())
}

/// The reads' times for the journal: "world 2 ms, time 0 ms, memory 190 ms, ...".
fn told_reads(reads: &[std::time::Duration; READS.len()]) -> String {
    READS
        .iter()
        .zip(reads)
        .map(|(name, took)| format!("{name} {} ms", took.as_millis()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Each ask of the model for the journal, so a slow answer says where its time went: before the
/// first ask (the world, memory and the settings read), in the model, or in the acts between two
/// asks. Times only.
fn told_rounds(rounds: &[Round]) -> String {
    let at = |name: &str, time: Option<Duration>| {
        time.map_or(format!("not {name}"), |time| {
            format!("{name} at {} ms", time.as_millis())
        })
    };
    rounds
        .iter()
        .enumerate()
        .map(|(n, round)| {
            format!(
                "; model {}: {}, {}, {}",
                n + 1,
                at("asked", Some(round.asked)),
                at("begun", round.came),
                at("done", round.done)
            )
        })
        .collect()
}

impl Answer {
    fn asked_at(&self) -> std::time::Duration {
        self.started.elapsed()
    }
}

#[cfg(test)]
mod tests;
