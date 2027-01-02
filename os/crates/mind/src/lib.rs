//! Brain v3's mind, first version (`docs/brain-v3.md`, piece 6; `docs/brain-v3-contract.md`).
//!
//! Each line `call/verdict` settles as said to the lamp is answered by a talk, in pieces through `pai-act`
//! ([`aloud`]); one handler, [`Mind::hear`], also serves the eval's loopback chat door ([`http`]). For each line it reads the kept
//! `world/state`, with what the thinking noticed (`signals.mind`), asks `memory/recall`, calls the fast
//! model ([`model`]), sends the answer out clause by clause and publishes
//! `mind/decision`, which the stream reads back as a moment. Told what its calls came to, the model is
//! asked again, with its functions, until it calls nothing more, or its words before its acts already
//! said it ([`acts::said_already`]). Long work for the lamp's agent goes to `pai-tasks` ([`tasks`]):
//! prepared on the model's call, started only on the same person's later yes (R12).
//!
//! The contract's mind types are not in `pai_msgs` yet, so [`Line`] and [`Decision`] are defined here,
//! with the contract's names and shapes, until they are.
mod a_no;
pub mod acts;
pub mod aloud;
pub mod app_phrases;
pub mod app_tools;
mod asked_before;
pub mod asked_first;
mod asked_for;
mod before_whom;
mod begun;
mod behind;
pub mod bus_door;
pub mod call;
pub mod caller;
mod care;
pub mod clauses;
pub mod clock;
mod differs;
pub mod door;
pub mod for_me;
pub mod forget_me;
mod found;
pub mod from_world;
mod guest;
pub mod held;
pub mod http;
mod is_for;
mod its_wish;
pub mod last_seen;
pub mod lately;
mod let_off;
pub mod library;
pub mod looked;
pub mod marks;
pub mod model;
pub mod moment;
pub mod old_monitor;
pub mod outcomes;
pub mod owed;
pub mod own;
pub mod pages;
pub mod parts_had;
pub mod photo;
mod record;
pub mod remembered;
pub mod repair;
mod rest;
pub mod robot;
pub mod route;
pub mod rules;
mod said;
pub(crate) mod say_again;
pub mod search;
pub mod see;
pub mod set_up;
pub mod sign_in;
mod skill_yes;
mod sources;
pub mod status;
mod stays;
mod still_on;
mod taken_back;
pub mod tasks;
mod their_turn;
pub mod time;
pub mod timers;
mod turn_door;
pub mod typed;
pub mod undone;
mod unheard;
mod whose;
pub mod work;
pub mod yours;

use acts::Actors;
use asked_first::{Asked, For, Reply, Whose};
use model::{Ask, Call, Calls, Model, Piece};
use pai_msgs::{AnswerOver, memory_record::Withheld};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tasks::{TaskAsk, Tasks};
use tokio::sync::mpsc;

/// The topic each line's decision goes on.
pub const DECISION_TOPIC: &str = "mind/decision";
/// Its message type, as the contract names it.
pub const DECISION_TYPE: &str = "pai_msgs/MindDecision";
/// The kept world view.
pub const WORLD_TOPIC: &str = "world/state";
/// The model's name on the chat door, as the voice asks for it.
pub const MODEL_NAME: &str = "lamp-mind";

/// How long a line waits for memory before it is answered without it: memory is asked on the
/// answer's path, and the answer's first word is due at about two seconds (decision 7).
pub const RECALL_WITHIN: Duration = Duration::from_millis(400);
/// The most of the world view, in bytes of JSON, the model is told.
pub const MOST_WORLD_BYTES: usize = 3_000;
/// The most of the stream's awareness, in characters, the model is told.
pub const MOST_AWARE_CHARS: usize = 650;

/// A line asked beside a newer one ([`Line::earlier`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EarlierLine {
    pub line: String,
    pub words: String,
    pub who: Option<pai_msgs::PersonSlot>,
    /// As [`Line::face`].
    pub face: Option<String>,
    pub called: pai_msgs::Called,
    pub start_us: u64,
    /// End of this piece, independent of the line it is answered with.
    pub ended_us: Option<u64>,
    /// As [`Line::early`].
    pub early: bool,
    /// As [`Line::voice`].
    pub voice: Option<u64>,
    /// As [`Line::sure`].
    pub sure: Option<u8>,
}

/// What a line was said over, and when it ended ([`Line::was`]), as its settled `call/verdict` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineWas {
    pub over: Vec<pai_msgs::OverWhat>,
    pub stop_sound: bool,
    /// It was a stop, which has ended what the lamp was at: what it asks beyond that is the talk's to answer.
    pub stopped: bool,
    pub ended_us: Option<u64>,
}

impl From<&pai_msgs::CallVerdict> for LineWas {
    fn from(settled: &pai_msgs::CallVerdict) -> Self {
        Self {
            over: settled.over.clone(),
            stop_sound: settled.stop_sound,
            stopped: settled.kind == Some(pai_msgs::CallKind::Stop),
            ended_us: settled.ended_us,
        }
    }
}

/// How much of a cut answer was heard ([`Line::cut`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutHeard {
    /// The line it answered.
    pub line: String,
    /// How many of its characters were played, to the last word before the cut, spaces left out.
    pub heard: u32,
    /// None of it was played at all, as the line came first (0.131). `heard` 0 without it is an
    /// answer cut in its first words.
    pub unheard: bool,
}

/// A line as the handler takes it: heard and settled as said to the lamp ([`aloud`]), or the chat
/// door's one user message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The line's id, carried to its decision.
    pub line: String,
    /// The person's words: only on this ask, never on a topic or in a log.
    pub words: String,
    /// Why the line was taken as said to the lamp; none at the chat door.
    pub why: Option<pai_msgs::CalledWhy>,
    /// Nobody said it: a note the lamp or one of its programs wrote (`mind/hear`). A line a computer opened for a person
    /// (`hearing/open`) is that person's.
    pub note: bool,
    /// The person's slot in the world view, when the voice knows it.
    pub who: Option<pai_msgs::PersonSlot>,
    /// The eyes' own id of their face: whether two lines are one person's is told by it, as a slot
    /// is only a place.
    pub face: Option<String>,
    pub start_us: u64,
    /// The mind's answer the voice cut last, and how much of it was heard.
    pub cut: Option<CutHeard>,
    /// The lines said to the lamp before this one and not answered, oldest first.
    pub earlier: Vec<EarlierLine>,
    /// A care turn, as the voice says: told how to answer it ([`care`]), and not journalled.
    pub care: bool,
    /// What the lamp was at as it was said, and when it ended (contract 0.122).
    pub was: Option<LineWas>,
    /// Its words are those speech to text had while it was being said.
    pub early: bool,
    /// Whose voice it was among those heard lately, a passing number ([`pai_msgs::HeardSound::voice`]):
    /// told of only beside another line ([`whose::Same`]).
    pub voice: Option<u64>,
    /// How sure that number is ([`pai_msgs::HeardSound::sure`]): a yes goes by it only where it is known.
    pub sure: Option<u8>,
}

impl Line {
    /// Both a talk begun beside the judge and the settled talk use the same reading.
    /// The hearing, including the copy the judge uses, stays as it was.
    fn for_talk(mut self, mind: &Mind) -> Self {
        let restore = |id: &str, words: &mut String, why| {
            let confirmed = mind.name_in(id, words, why);
            if let std::borrow::Cow::Owned(fixed) = call::addressed(words, confirmed) {
                *words = fixed;
            }
        };
        for earlier in &mut self.earlier {
            restore(&earlier.line, &mut earlier.words, earlier.called.why);
        }
        restore(&self.line, &mut self.words, self.why);
        self
    }

    /// Locate the greeting in this reading only after the line is for the lamp.
    /// The judge can know whom it was for without a sound from the name detector.
    fn call_within(&self) -> Option<String> {
        use pai_msgs::CalledWhy::{ForMe, Name};
        if self.is_note() || !matches!(self.why, Some(Name | ForMe)) {
            return None;
        }
        call::within(&self.words, self.why == Some(Name))
    }

    /// Whether nobody said it: a note the lamp or one of its programs wrote (an app's `voice/say`
    /// to be worded, a hello, a task's news), which the voice hands over as any line.
    pub fn is_note(&self) -> bool {
        self.note
    }

    /// What an answer to `other`, this same line later, is told otherwise than one to it, as the journal
    /// says it. Nothing when it is told the same: a talk is begun at a pause, before anybody knows that
    /// the line ends there or that its name was heard, and what is only known by then and told to
    /// nobody makes no other answer.
    fn told_otherwise(&self, other: &Self) -> Option<&'static str> {
        // Each by its name, so that a new one can't be left out unseen.
        let Self {
            line,
            words,
            why: _,
            note,
            who,
            face,
            start_us,
            cut,
            earlier,
            care,
            was,
            early,
            voice,
            // It counts where the number does, and is known with it.
            sure: _,
        } = self;
        // When it ended is told to nobody.
        let over = |was: &Option<LineWas>| {
            (was.clone()).map(|was| (was.over, was.stop_sound, was.stopped))
        };
        [
            (!aloud::same_words(words, &other.words), "other_words"),
            (!self.called_as(other), "called_otherwise"),
            (*earlier != other.earlier, "an_older_line"),
            (*cut != other.cut, "the_last_answer"),
            (over(was) != over(&other.was), "said_over"),
            ((who, face) != (&other.who, &other.face), "a_face"),
            (*early != other.early, "words_as_first_heard"),
            (!earlier.is_empty() && *voice != other.voice, "a_voice"),
            (*care != other.care, "care"),
            (*note != other.note, "another_line"),
            (
                (line, start_us) != (&other.line, &other.start_us),
                "another_line",
            ),
        ]
        .into_iter()
        .find_map(|(otherwise, what)| otherwise.then_some(what))
    }

    /// Whether an answer to `other` is told the same of how it was called ([`Self::why`]).
    fn called_as(&self, other: &Self) -> bool {
        self.why == other.why || self.worded() && self.is_note() == other.is_note()
    }

    /// Whether words of it came.
    fn worded(&self) -> bool {
        !self.words.trim().is_empty()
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
        self.said().words()
    }
}

/// What the lamp was at as `line` was said, as the model is told it: the facts a stop is judged
/// with, beside the words. `told`: that its sound was like a stop is told beside the words it cut
/// ([`held::Cut::tells_the_sound`]), and not here again. Nothing for a line said to a still and silent
/// lamp.
fn over_note(line: &Line, told: bool) -> String {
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
        (false, false) if was.stopped => {
            return "\n\nYou were still and silent when they said this. It was a stop: nothing of your own was left to end."
                .to_owned();
        }
        (false, false) => return String::new(),
    };
    // It stood: nothing of the lamp's own is left to stop, and what else they may mean is in the words.
    if was.stopped {
        return format!("\n\n{at} It was a stop, and what you were doing has ended by it.");
    }
    // Under the lamp's own sound the words come out wrong: of 16 stops heard over a story on the test
    // lamp, 5 were written as something else and answered (hear-m2, 26 Dec). Its words the sound has
    // cut, but a move or a show only waits and goes on, so that is told as it is, with what it can do:
    // of 92 stops written wrong it then stopped at 28 and asked at 10, and told only that it went
    // still, at 23 and none.
    let sound = match (was.stop_sound, over(pai_msgs::OverWhat::Words)) {
        (true, true) if told => {
            " Your own voice lay over theirs, so their words may be written wrong."
        }
        (true, true) => {
            " The sound itself was like somebody saying stop, so you went still. Your own voice lay \
             over theirs, so their words may be written wrong."
        }
        (true, false) => {
            " The sound itself was like somebody saying stop, so you went still for a moment, no \
             more: that stops nothing by itself. If it was a stop, call stop now. If you cannot tell, \
             ask them whether you should stop. The noise of your moving lay over it, so their words \
             may be written wrong."
        }
        (false, _) => "",
    };
    format!("\n\n{at}{sound}")
}

/// What the model answers for `line`, whose own words are `words`: those, or, with lines before it that
/// wait for the same answer, each of them and then these, a line each and oldest first, with who said it,
/// beside who said `line`, and how long ago. First those answered already with nobody hearing it, the
/// `open`, with what was asked for them; then those said to the lamp meanwhile. A line that is both is told once,
/// among the latter.
///
/// In the talk itself: told of them in the system message, under all else and with the newest alone in the
/// talk, it answered that one and did what those said meanwhile asked in 10 of 20 cases, twice saying that
/// it had; so, in 19 (core-loop-m2, 26 Dec). Of what nobody had heard the answer to it did none of 70 by a
/// note; so, 46 of 100, and in none of 50 once more what was asked for already (Builder 4, 26 Dec).
fn all_said(
    line: &Line,
    open: &[held::StillOpen],
    words: String,
    world: Option<&Value>,
    now_us: u64,
    moved_for: impl Fn(&str) -> Option<String>,
) -> String {
    if line.earlier.is_empty() && open.is_empty() {
        return words;
    }
    let mut text = String::new();
    let told_here = |open: &&held::StillOpen| !open.waits || !open.words.is_empty();
    let mut whose: Vec<whose::Same> = (open.iter().filter(told_here))
        .map(whose::Same::of_open)
        .collect();
    for (open, same) in open.iter().filter(told_here).zip(&whose) {
        let ago = Duration::from_micros(now_us.saturating_sub(open.at_us)).as_secs();
        text.push_str(&format!(
            "({ago} s ago, {}, not answered yet:) {}{}\n",
            same.told(),
            open.words.replace(['\n', '\r'], " "),
            open.asked_for
        ));
    }
    let same: Vec<whose::Same> = (line.earlier.iter())
        .map(|earlier| whose::Same::of(earlier, line, world))
        .collect();
    for (earlier, same) in line.earlier.iter().zip(&same) {
        let who = same.told();
        let ago = Duration::from_micros(now_us.saturating_sub(earlier.start_us)).as_secs();
        if earlier.words.trim().is_empty() {
            text.push_str(&format!(
                "({ago} s ago, {who} called you, and no words of it came to you)\n"
            ));
            continue;
        }
        text.push_str(&format!(
            "({ago} s ago, {who}, not answered yet:) {}{}{}\n",
            earlier.words.replace(['\n', '\r'], " "),
            if earlier.early {
                " (as first heard: some words may be wrong or missing)"
            } else {
                ""
            },
            match open
                .iter()
                .find(|open| open.waits && open.line == earlier.line)
            {
                Some(open) => open.asked_for.clone(),
                None => moved_for(&earlier.line)
                    .map(|moved| format!(" (you have moved for it already: {moved})"))
                    .unwrap_or_default(),
            }
        ));
    }
    whose.extend(same);
    text + whose::now(&whose) + &words
}

/// Who said the line `id`, by the `face` the eyes saw saying it: what the model is told beside the
/// words. Told nothing of it, it gave a voice from out of its sight the name in its learned list
/// (the main test lamp, 25 Dec 05:31). By the face alone: somebody being in view, or having been,
/// says nothing of whose words these were. Never who by name: the eyes give none (contract 0.159).
/// Of a face it doesn't know it is told whom its days and its memory are about: without that it took
/// 12 of 16 strangers for the person its day told of (core-loop-m2's count, 26 Dec).
/// Whose face it was as they said it comes first (`happened`'s `heard`), as they may have turned
/// away since. Nothing for a line nobody said aloud: a program's note, or one typed on the lamp.
fn who_note(
    id: &str,
    face: Option<&str>,
    why: Option<pai_msgs::CalledWhy>,
    world: Option<&Value>,
) -> &'static str {
    use pai_msgs::CalledWhy::{Computer, Typed};
    if matches!(why, Some(Computer | Typed)) {
        return "";
    }
    let list = |at: &str| world.and_then(|world| world.pointer(at)?.as_array());
    let knows = |person: &Value| person["known"] == true || person["person"].is_string();
    let Some(face) = face else {
        return "\n\nYou didn't see who this line is from, so you don't know who is speaking.";
    };
    let then = (list("/happened/entries").into_iter().flatten())
        .find(|entry| entry["ref"] == id && entry["heard"].is_object());
    // By their very face: whoever sits down where they just left is taken for them in `ids`.
    let now = number_of(Some(face), world).and_then(|n| {
        let mut people = list("/people").into_iter().flatten();
        people.find(|person| person["face"]["n"] == n)
    });
    let known =
        then.is_some_and(|then| then["heard"]["person"].is_string()) || now.is_some_and(knows);
    match (known, now) {
        (true, _) => KNOWN,
        (false, Some(_)) => {
            "\n\nYou saw who said this line, and you don't know whose face it is. Who is with you now you don't know: nobody has told you yet whose face or voice this is. Your days and your memory tell of the people you know, and this may be none of them."
        }
        // Out of view by now, and nobody said whose it was.
        (false, None) => "\n\nYou saw who said this line.",
    }
}

/// Of a line said by somebody whose face it knows ([`who_note`]).
const KNOWN: &str = "\n\nYou saw who said this line: somebody whose face you know.";

/// [`who_note`]'s words, with the name that memory has for `person`, whose line it is: the eyes give none. Far
/// from the line alone, among who is with it now, 4 of 66 answers told Ben "you told me that" of what Ana
/// had told; with the name here too 1 of 66 (#13006, 27 Dec).
fn who_named(
    told: &'static str,
    person: Option<&pai_msgs::MemoryOfPerson>,
) -> std::borrow::Cow<'static, str> {
    match person.and_then(|person| person.name.as_deref()) {
        Some(name) if told == KNOWN => format!("\n\nYou saw who said this line: {name}.").into(),
        _ => told.into(),
    }
}

/// Who said a line, by what the eyes knew as it came: what tells them from another later, when
/// the face may be gone and its id another's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sayer {
    /// The face's passing id, as the line has it ([`Line::face`]).
    pub face: Option<String>,
    /// The very face's number ([`number_of`]).
    pub face_n: Option<u64>,
    /// Memory's id of them, when they were known.
    pub person: Option<String>,
}

impl Sayer {
    /// Whoever has the face `face` in `world`.
    fn seen(face: Option<&str>, world: Option<&Value>) -> Self {
        let face_n = number_of(face, world);
        Self {
            face: face.map(str::to_owned),
            face_n,
            person: person_with(face_n, world),
        }
    }

    /// Whether `other` is the same one; none when nobody can tell. One very face is one person, and
    /// so are two under one name: they went and came back. Two faces with no name to go by are two
    /// people only while both are in view. Never by `people[].ids`, which take whoever sits down
    /// where another just left for them (contract 0.270).
    fn is(&self, other: &Self, world: Option<&Value>) -> Option<bool> {
        if let (Some(one), Some(two)) = (self.face_n, other.face_n)
            && one == two
        {
            return Some(true);
        }
        let named = |who: &Self| {
            who.person
                .clone()
                .or_else(|| person_with(who.face_n, world))
        };
        if let (Some(one), Some(two)) = (named(self), named(other)) {
            return Some(one == two);
        }
        let (Some(one), Some(two)) = (self.face_n, other.face_n) else {
            // The eyes don't hold one of them by now: one id is one face all the same.
            return (self.face.is_some() && self.face == other.face).then_some(true);
        };
        let people = world?["people"].as_array()?;
        let there = |n: u64| people.iter().any(|person| person["face"]["n"] == n);
        (there(one) && there(two)).then_some(false)
    }
}

impl Sayer {
    /// Somebody of the world's `people`.
    fn in_view(one: &Value) -> Self {
        let person = one["person"].as_str();
        Self {
            face: None,
            face_n: one["face"]["n"].as_u64(),
            person: person
                .filter(|id| pai_msgs::known::is_person_id(id))
                .map(str::to_owned),
        }
    }

    /// The one person in view: whom the lamp's own words are for. Nobody can say with another there.
    fn alone(world: Option<&Value>) -> Self {
        let people = world.and_then(|world| world["people"].as_array());
        let one = people.and_then(|people| <&[Value; 1]>::try_from(people.as_slice()).ok());
        Self {
            face: None,
            face_n: one.and_then(|[one]| one["face"]["n"].as_u64()),
            person: remembered::alone_in_view(world),
        }
    }
}

/// The words of one of the lines an answer is to, and who said them, as they came.
struct Spoken {
    /// The line's id; none once nobody may be found for it any more: memory has forgotten something since.
    line: Option<String>,
    by: Sayer,
    words: String,
}

/// The lines `line` brought that have words, oldest first.
fn spoken(line: &Line, world: Option<&Value>) -> Vec<Spoken> {
    let pieces = line.said().pieces.into_iter();
    let spoken = pieces.map(|piece| Spoken {
        by: Sayer::seen(piece.face.as_deref(), world),
        line: Some(piece.line),
        words: piece.words.trim().to_owned(),
    });
    spoken.filter(|one| !one.words.is_empty()).collect()
}

impl Spoken {
    /// With who said it by what the world says now: a line is told before the last second of lips in it is read, and
    /// whom it named may be somebody else by then, or nobody (`pai-world`, `Mouths::told_late`). As it came where the world
    /// doesn't hold the line any more, or names the same face.
    fn by_now(self, world: Option<&Value>) -> Self {
        let entry = self.line.as_deref().and_then(|line| {
            let entries = world?["happened"]["entries"].as_array()?;
            let its = |entry: &&Value| entry["ref"] == line && entry["heard"].is_object();
            entries.iter().find(its)
        });
        let Some(entry) = entry else { return self };
        let heard = &entry["heard"];
        let face = heard["face"].as_str();
        if face == self.by.face.as_deref() {
            return self;
        }
        let person = heard["person"].as_str();
        let by = Sayer {
            face: face.map(str::to_owned),
            face_n: entry["face"]["n"].as_u64(),
            person: person
                .filter(|id| pai_msgs::known::is_person_id(id))
                .map(str::to_owned),
        };
        Self { by, ..self }
    }
}

/// The words `line` brought, each speaker's apart ([`together`]).
fn by_speaker(line: &Line, world: Option<&Value>) -> Vec<(Sayer, String)> {
    together(spoken(line, world), world)
}

/// Each speaker's words apart, oldest first: an answer to two people is still
/// two people's lines. Lines one after another are one entry when one face said them, or when no
/// face was seen saying either: nobody can tell those apart.
fn together(spoken: Vec<Spoken>, world: Option<&Value>) -> Vec<(Sayer, String)> {
    let mut said: Vec<(Sayer, String)> = Vec::new();
    for Spoken { by, words, .. } in spoken {
        match said.last_mut() {
            Some((before, all))
                if by.is(before, world) == Some(true)
                    || (by.face.is_none() && before.face.is_none()) =>
            {
                all.push('\n');
                all.push_str(&words);
            }
            _ => said.push((by, words)),
        }
    }
    said
}

/// Memory's id of the known person whose face said `line`; none when the lamp can't tell who did.
/// For asking the lamp's own programs alone: no model is given it.
fn person_of(line: &Line, world: Option<&Value>) -> Option<String> {
    person_at(line.face.as_deref(), world)
}

/// The same for a face that is there now: the eyes' own id of it.
fn person_at(face: Option<&str>, world: Option<&Value>) -> Option<String> {
    person_with(number_of(face, world), world)
}

/// The number of the very face the eyes have under the id `face` now (`people[].face`, contract
/// 0.270). What is kept of who said a line is this: the id is another's once the eyes begin again,
/// and `people[].ids` has it for whoever sits down there next, by the time alone.
fn number_of(face: Option<&str>, world: Option<&Value>) -> Option<u64> {
    let face = face?;
    let has = |person: &&Value| {
        let ids = person["face"]["ids"].as_array();
        ids.is_some_and(|ids| ids.iter().any(|id| id == face))
    };
    let people = world?["people"].as_array()?;
    people.iter().find(has)?["face"]["n"].as_u64()
}

/// Memory's id of the known person who has the face numbered `n`, while it is there.
fn person_with(n: Option<u64>, world: Option<&Value>) -> Option<String> {
    let n = n?;
    let people = world?["people"].as_array()?;
    let theirs = people.iter().find(|person| person["face"]["n"] == n)?;
    let person = theirs["person"].as_str()?;
    pai_msgs::known::is_person_id(person).then(|| person.to_owned())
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
    /// [`pai_msgs::MindAct::looked_back`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub looked_back: bool,
}

impl Act {
    pub fn new(actor: &str, verb: &str, setting: Option<String>) -> Self {
        Self {
            actor: actor.to_owned(),
            verb: verb.to_owned(),
            setting,
            looked_back: false,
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
    /// The models that answered, by name, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// At least one clause went out.
    pub said: bool,
    /// The voice's asks that carry a moment's words, in order (contract 0.115).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// Why it said nothing: one of [`quiet`]'s codes, never with `said` (the contract).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<String>,
    /// Its words may be in no record, and why (contract 0.235).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<Withheld>,
    /// Its words are over, and how (contract 0.359).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<AnswerOver>,
    /// Of its own remark: the earlier one it is about (contract 0.456).
    #[serde(skip)]
    pub about: Option<asked_before::About>,
    /// The skills whose wish its words told them of (contract 0.612).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tells: Vec<String>,
    /// It put the lamp to sleep, and why (contract 0.622).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleeps: Option<pai_msgs::Sleeps>,
}

/// What one line came to: its decision, and how the answer ended ([`ended`]), which the doors
/// read to end a whole answer as whole and a cut one as cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub decision: Decision,
    /// The final round explicitly chose silence. No new code on the decision wire.
    chose_quiet: bool,
    /// A search took this line and owns the telling, even if it has finished already.
    lookup_started: bool,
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
    /// Its better words were said to somebody else: `call/verdict` says so too.
    pub const TO_OTHERS: &str = "to_others";
    /// The model failed, timed out or its stream was cut.
    pub const MODEL_FAILED: &str = "model_failed";
    /// The model's service has given all it gives for now ([`Heard::back_at`]).
    pub const USAGE_LIMIT: &str = pai_msgs::TalkPiece::USAGE_LIMIT;
    /// The model answered with nothing to say.
    pub const MODEL_EMPTY: &str = "model_empty";
    /// The caller stopped reading the answer.
    pub const CUT: &str = "cut";
    /// A newer line came before this answer ended.
    pub const SUPERSEDED: &str = "superseded";
    /// It acted, and had nothing to say about it.
    pub const ACTED: &str = "acted";
    /// The line is the person's stop, or their "wait": nothing is said to it.
    pub const STOP: &str = "stop";
    pub const PAUSE: &str = "pause";
    /// A stop or a "wait" came after the line, before its answer.
    pub const STOPPED: &str = "stopped";
    /// So did a mute.
    pub const SHUT: &str = "shut";
    /// So did a forget.
    pub const FORGOTTEN: &str = "forgotten";
}

/// One line said lately, by the lamp or to it, as the talker is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    pub ago: Duration,
    /// The person's, said to the lamp; else the lamp's own.
    pub theirs: bool,
    /// Who said one of theirs.
    pub by: Sayer,
    pub text: String,
    /// Cut short: `text` is what was heard of it, once the voice has told how much that was.
    pub cut: bool,
    /// `text` is told as it is, not as words said: a call that wasn't done, or words whose end
    /// nobody told.
    pub as_is: bool,
    /// The line and the ask it was said for, as the voice names them.
    pub of: Vec<String>,
    /// Of one cut short: the words it never got to say ([`held::parts`]).
    pub unheard: String,
}

impl Own {
    /// The lamp said it.
    fn lamps(&self) -> bool {
        !self.theirs && !self.as_is
    }
}

/// An answer the mind gave the voice, over by all it knows.
struct JustSaid {
    /// The line it answers.
    line: String,
    /// When the line it answers was said: a forget after that lets the answer go too, as "The picnic
    /// is gone" is told after the forget and names it. As the last lines off the bus.
    said_us: u64,
    /// When its words began to be written, on [`clock::now_us`]'s clock.
    began_us: u64,
    over_us: u64,
    text: String,
    /// Heard to its end; else nobody told how it ended.
    whole: bool,
}

/// A line heard lately: its id, its words, who said it, and when it came.
#[derive(Clone)]
struct LineKept {
    id: String,
    words: String,
    by: Sayer,
    /// As [`Line::care`].
    care: bool,
    /// The speaker's end, independent of when the answer began.
    ended_us: Option<u64>,
    at_us: u64,
}

/// How long the lamp's own lines are told to the talker, how many, and how many characters of
/// each. The stream tells itself as many as there is room for (`pai-thought`'s `SAID_ROOM`,
/// contract 0.116): the talker's two limits here go next.
pub use pai_msgs::OWN_KEEPS;
pub const OWN_MOST: usize = 12;
pub const OWN_CHARS: usize = 300;

pub use pai_msgs::status::ago;
// How things are now, in words: one place for both minds.
pub use pai_world_text::{light_now, light_of, not_seen, now, sign, unseen};

/// The feeling the lamp holds, by the newest world view.
fn holds(world: Option<&Value>) -> Option<pai_msgs::FeltKind> {
    let world = world?;
    let now_us = world["at_ms"].as_u64().unwrap_or(0).saturating_mul(1_000);
    mood(world)?.felt_at(now_us).map(|felt| felt.kind)
}

fn mood(world: &Value) -> Option<pai_msgs::Mood> {
    let mood: pai_msgs::Mood = serde_json::from_value(world.pointer("/self/mood")?.clone()).ok()?;
    mood.check().ok()?;
    Some(mood)
}

/// The feeling the lamp holds, and since when, as the talker is told it. The stream isn't: told its
/// own word it names it again, and a small sadness no longer ends (contract 0.116).
fn feeling(world: &Value, now_us: u64) -> Option<String> {
    let mood = mood(world)?;
    let Some(felt) = mood.felt_at(now_us) else {
        return Some("You feel calm.".into());
    };
    let name = pai_msgs::FeltKind::NAMED
        .iter()
        .find(|(kind, _)| *kind == felt.kind)
        .map_or("something", |(_, name)| name);
    let since = felt.since_us.map_or_else(String::new, |start| {
        let ago = ago(Duration::from_micros(now_us.saturating_sub(start)));
        format!(", since {ago}")
    });
    Some(format!("You feel {name}{since}."))
}

/// The slowest the lamp speaks, in characters a second, and what it may wait before it begins: how
/// long words asked of the voice are taken as still being said when nothing tells how they went.
const SPOKEN_CHARS: u64 = 10;
const BEGINS_WITHIN: Duration = Duration::from_secs(10);

/// What the mind reads of the lamp. Blocking: the mind calls it off its answer's task.
pub trait Senses: Send + Sync + 'static {
    /// The kept world view, if one is there and in date.
    fn world(&self) -> Option<Value>;
    /// What memory recalls for these words, one line each for the model; empty when memory is
    /// away or refuses.
    fn recall(&self, line: &str, words: &str) -> Vec<String>;
    /// What memory finds for a line, and the numbers of what was kept among it: by default
    /// [`Self::recall`]'s lines. What is there before all of it is handed to `so_far`, for whoever
    /// waits no longer.
    fn find(
        &self,
        asked: &remembered::Asked,
        _so_far: &dyn Fn(remembered::Found),
    ) -> remembered::Found {
        remembered::Found {
            lines: self.recall(&asked.line, &asked.words),
            ..remembered::Found::default()
        }
    }
    /// The same, asked by the model itself: with why, when memory gives none.
    fn think_back(&self, asked: &remembered::Asked) -> Result<remembered::Found, &'static str> {
        Ok(self.find(asked, &|_| ()))
    }
    /// What memory keeps before the talk, of `person` too: nothing by default.
    fn remembered(&self, _person: Option<&str>) -> remembered::Remembered {
        remembered::Remembered::default()
    }
    /// The same from memory itself, right behind something it has written: the world has that a moment later. None while memory
    /// doesn't answer.
    fn remembered_by_memory(&self, person: Option<&str>) -> Option<remembered::Remembered> {
        Some(self.remembered(person))
    }
    /// The list made from this person's own lines.
    fn learned(&self, _person: &str) -> Vec<String> {
        Vec::new()
    }
    /// The acts the lamp can do ([`library`]): none by default, or before `pai-act` has said them.
    fn acts(&self) -> Arc<pai_msgs::ActLibrary> {
        #[cfg(test)]
        return library::todays();
        #[cfg(not(test))]
        Arc::default()
    }
    /// What the lamp may say now (`gate/may_say`, contract 0.367): nothing while the gate isn't heard.
    /// All by default.
    fn may_say(&self) -> pai_msgs::GateMaySay {
        pai_msgs::GateMaySay::of(pai_msgs::MaySay::All)
    }
    /// Whether `gate/senses` is open now: shut, muted or unheard, nothing comes in. Open by
    /// default.
    fn open(&self) -> bool {
        true
    }
    /// Whether the voice can make no new words now, as the internet can't be reached (`robot/online`): not while nobody
    /// says so.
    fn voice_away(&self) -> bool {
        self.online() == Some(false)
    }
    /// Whether the lamp is a private room, where each line hears and changes every reminder
    /// (`PAI_PRIVATE_ROOM`): no by default.
    fn private_room(&self) -> bool {
        false
    }
    /// The skills the agent does by their page (contract 0.200) and those a person can turn off or
    /// on (0.296), from one `skills/brief`: none by default, or while `pai-skills` doesn't answer.
    fn skills_listed(&self) -> acts::Listed {
        acts::Listed::default()
    }
    /// What a web search finds for `query` (`web_search`, [`search`]), as the model is told it,
    /// or why it found nothing: pai-cloud's search on the lamp; none by default.
    fn web_search(&self, _query: &str) -> Result<Value, &'static str> {
        Err(search::why::UNAVAILABLE)
    }
    /// What the thinking's look-up of this id found (`thought/found`): `{query, found_s_ago, results}`. None when it was
    /// forgotten since, or `pai-thought` doesn't answer, and by default. Blocking.
    fn thinking_found(&self, _id: &str) -> Option<Value> {
        None
    }
    /// Whether a joint of the lamp's turns now (`body/posture`): None while nobody says so.
    fn body_moves(&self) -> Option<bool> {
        None
    }
    /// The area a person set in the app for where the lamp stands (`setup/place`): none by default,
    /// or once they cleared it.
    fn area(&self) -> Option<String> {
        None
    }
    /// What it is told of how somebody wrote in the app that they would like it to be
    /// (`setup/character`): none by default, or once they cleared it.
    fn character(&self) -> Option<String> {
        None
    }
    /// The camera's newest picture ([`see`]), taken at `since_us` or later on the host's monotonic
    /// clock (0: whenever), or why there is none: none by default. `they_asked`: a person's own words
    /// ask for it now, which is their yes to this one also while the lamp doesn't watch. Blocking.
    fn see(&self, _since_us: u64, _they_asked: bool) -> Result<see::Seen, &'static str> {
        Err(see::why::AWAY)
    }
    /// What is set up of one of [`status::OF`], as the model is told it ([`status`]): away by
    /// default.
    fn status(&self, _of: &str) -> Value {
        status::none(status::why::AWAY)
    }
    /// The person's computers that work can go to ([`pai_msgs::places`]): none by default, or while
    /// `pai-tasks` doesn't answer. Blocking, on the way to every answer.
    fn places(&self) -> Vec<String> {
        Vec::new()
    }
    /// [`Senses::places`], and whether an agent can take work handed over now
    /// ([`tasks::START_TASK`] is offered only then): yes by default, as a test's agent does. Blocking.
    fn places_taking(&self) -> (Vec<String>, bool) {
        (self.places(), true)
    }
    /// How the agents at work were found as `pai-tasks` last looked (`tasks/status`): none by default.
    fn work_looks(&self) -> Option<pai_msgs::TaskStatus> {
        None
    }
    /// The agent on the robot that its longer work goes to (`tasks/engines`): none by default, or
    /// before one was read.
    fn agent(&self) -> Option<String> {
        None
    }
    /// Which accounts are linked, asked for the person's line `line` ([`status::ACCOUNTS`]): away by
    /// default. Blocking, as [`Senses::status`].
    fn accounts(&self, _line: &str) -> Value {
        status::none(status::why::AWAY)
    }
    /// The lamp's local time and date as the model is told it ([`time`]), read as it is asked:
    /// none by default, or where it can't be read.
    fn time(&self) -> Option<String> {
        None
    }
    /// The same as it will be at `unix_ms`, for words written before they are said.
    fn time_at(&self, _unix_ms: u64) -> Option<String> {
        self.time()
    }
    /// How loud and fast the speaker is set to talk, when their owners say.
    fn speech_settings(&self) -> String {
        String::new()
    }
    /// The settings that go on by themselves, by their names in `pai_msgs::SETTINGS`, and whether
    /// each is on now ([`set_note`]): none by default, and never one whose program doesn't say.
    fn set_now(&self) -> Vec<(&'static str, bool)> {
        Vec::new()
    }
    /// The voice's line with a place to turn, and whether it says it now (`voice/care`): none by
    /// default, before the voice has said it, and once the voice is gone. Then the mind's own answer
    /// ends with the line ([`care`]).
    fn care(&self) -> Option<pai_msgs::VoiceCare> {
        None
    }
    /// The voice's line with a place to turn as it said it last, and when: none by default.
    fn care_said(&self) -> Option<(String, std::time::Instant)> {
        None
    }
    /// Whether the internet can be reached (`robot/online`): none by default, and while nobody knows.
    fn online(&self) -> Option<bool> {
        None
    }
    /// The country the lamp is in, where that is known, and the code of the language it speaks:
    /// which line with a place to turn is its own.
    fn place(&self) -> (Option<String>, String) {
        (None, "en".to_owned())
    }
    /// The lines the lamp itself said lately (`voice/line`), oldest first ([`Own`]): none by
    /// default, or where they can't be read.
    fn own_lines(&self) -> Vec<Own> {
        Vec::new()
    }
    /// What the lamp brought up by itself since `company_us`, when somebody else came, answers left out, and what was heard
    /// right after each, oldest first; what was said with those before them is let go. None by default.
    fn own_remarks(&self, _company_us: u64) -> Vec<Own> {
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
    /// Every line with words that began after `since_us`, whomever it was said to, the oldest first: none by default, nor
    /// one that is too old or forgotten.
    fn heard_since(&self, _since_us: u64) -> Vec<pai_msgs::HearingLine> {
        Vec::new()
    }
    /// The line `line`, over with no words in it (`hearing/line`): none by default, or for one with
    /// words, too old, or forgotten.
    fn heard_sound(&self, _line: &str) -> Option<pai_msgs::HearingLine> {
        None
    }
    /// `line` is over, told at `at_us`, or was read again, and `world/state` hasn't told it in time, or tells nothing: the judge has it
    /// from `hearing/line` itself, and gives it before its verdict. The world may tell it all the same later. Passed over by
    /// default.
    fn heard_beside_the_world(&self, _at_us: u64, _line: &pai_msgs::HearingLine) {}
    /// The settled `verdict` came and its line's words aren't here. True when they are still on the way, as they come
    /// from outside and nobody promises which is first: `then` is run once they are here, or once a newer word on
    /// theirs shows that they were lost. False, and `then` is let go, when they were here and forgotten, or said before
    /// it listened.
    fn when_heard(
        &self,
        _verdict: &pai_msgs::CallVerdict,
        _then: Box<dyn FnOnce() + Send>,
    ) -> bool {
        false
    }
    /// Takes in what waits on the topics it keeps, as a line has just come on one of them.
    fn take_in(&self) {}
    /// A forget can come from another device while the room is silent.
    fn on_forget(&self) -> Option<Arc<tokio::sync::Notify>> {
        None
    }
    /// When memory last forgot, one thing or everything, on [`clock::now_us`]'s clock: what was said
    /// to the lamp before it is let go too. Read after [`Senses::own_lines`], which takes the
    /// forgets in.
    fn forgot_us(&self) -> u64 {
        0
    }
    /// Without a separate record, assume the forget cleared everything.
    fn forgot_all_us(&self) -> u64 {
        self.forgot_us()
    }
    /// The newest forget the lamp's memory told of until now, on the same clock, or when it began to
    /// hear of them: nothing it holds is from before that. For the day's record, and asked before
    /// anything else is read ([`pai_msgs::memory_record::Row::forgot_us`]).
    fn knows_us(&self) -> u64 {
        self.forgot_us()
    }
    /// The voice's newest line, as `hearing/turn` last said it, and whether that has lapsed
    /// (a line not renewed for 500 ms is over): none by default, or where it can't be read.
    fn voice_line(&self) -> Option<(pai_msgs::HearingTurn, bool)> {
        None
    }
    /// Whom `line` was said to, by its settled `call/verdict`: none by default, before that is
    /// settled, or for a line with no words, which gets none.
    fn said_to(&self, _line: &str) -> Option<held::SaidTo> {
        None
    }
    /// The line the voice is answering now, or owes an answer (`voice/now`): none by default, while it answers nobody,
    /// or once the voice is gone.
    fn answering_now(&self) -> Option<String> {
        None
    }
    /// Whether the voice itself says that it answers nobody now: not by default, nor once the voice is gone.
    fn answers_nobody(&self) -> bool {
        false
    }
    /// The line whose answer stands still while somebody speaks, and where (`voice/now`'s `silent`): none by default,
    /// while it sounds, or where the voice doesn't say. How many of its characters were heard is none when nobody heard
    /// any of it.
    fn silent(&self) -> Option<(String, Option<u32>)> {
        None
    }
    /// Whether the voice has the answer to `line`, and it isn't over: no longer than the voice says so.
    /// One that is only owed (`voice/now`'s `owed`) is not there: the voice waits for the mind's word on
    /// it, so the mind may not wait for the voice's.
    fn voice_has(&self, line: &str) -> bool {
        self.answering_now().as_deref() == Some(line)
    }
    /// The asks that have the voice's turn or wait for it, by `pai-act`'s word (`act/now`): none by
    /// default, or once it is gone.
    fn voice_asks(&self) -> Vec<String> {
        Vec::new()
    }
    /// Whether something a person asked for, and not in `line`, or what a part of the lamp has to say
    /// ("I'm updating now"), has the voice's turn or waits for it, by `pai-act`'s word (`act/now`):
    /// never by default, or once it is gone.
    fn asked_beside(&self, _line: &str) -> bool {
        false
    }
    /// `verdict` is the judge's, handed on inside this program as it is said: passed over by default.
    fn judges(&self, _verdict: &pai_msgs::CallVerdict) {}
    /// The last pause or stop the judge told of ([`Senses::judges`]): none by default.
    fn judged(&self) -> Option<held::Judged> {
        None
    }
    /// When the person last pressed stop, or began to say stop or "wait" ([`held::Calls::stopped_us`]):
    /// 0 by default.
    fn stopped_us(&self) -> u64 {
        0
    }
    /// When a person last asked for quiet, by a mute, the slide or sleep ([`held::Calls::shut_us`]): 0 by
    /// default.
    fn shut_us(&self) -> u64 {
        0
    }
}

/// After a newer line of the voice's ends with no verdict yet, how long an answer's acts still
/// wait for one: a line with words gets its verdict after the voice's final (about 300 ms) and
/// its wait for a name after the words (`OPEN_NAME_WITHIN`, 2.5 s), Reviewer 1 on #12151. A line with no words gets none: its acts go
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

/// Whether there is a line newer than `own`, handed over at `heard_us`, that may yet turn
/// out to have words for the lamp, at `now_us`; `to`: whom it was said to, once that is settled.
/// Ended with no words in it (contract 0.78), said to somebody else, or by a voice that was there before and goes on (0.331): no. Said to the lamp: yes, until
/// it reaches the mind or ends this answer. Else one open now
/// (renewed, not ended), or one that ended after `heard_us` less than [`NEWER_LINE_WORDS_WITHIN`]
/// ago. The line handed over is never it: by its id when the voice
/// handed it over under the line's own (the bus door), and by its end otherwise, which came before
/// it was handed over.
pub fn newer_line_pending(
    line: Option<&(pai_msgs::HearingTurn, bool)>,
    to: Option<held::SaidTo>,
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
    if turn.state == pai_msgs::TurnState::GoesOn {
        return false;
    }
    match to {
        Some(held::SaidTo::Others) => false,
        Some(held::SaidTo::TheLamp | held::SaidTo::ToHalt) => true,
        None if ended => {
            now_us.saturating_sub(turn.since_us) < NEWER_LINE_WORDS_WITHIN.as_micros() as u64
        }
        None => !lapsed,
    }
}

/// Where decisions go: `mind/decision` on the bus, or a test's list.
pub trait Decisions: Send + Sync + 'static {
    fn publish(&self, decision: &Decision);
    /// What the talk says back to the world (`talk/state`): nowhere by default.
    fn talk(&self, _talk: &pai_msgs::TalkState) {}
}

/// The mind: one handler for every door.
pub struct Mind {
    /// Itself, for work that goes on after a call.
    me: std::sync::Weak<Self>,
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
    /// The newest line's turn: an older answer still running stops at its next piece.
    newest: AtomicU64,
    /// When the line begun last, of those taken, was begun: one judged late may be older.
    newest_start: AtomicU64,
    /// How many answers are being said by the mind's own asks ([`aloud`]).
    aloud: AtomicU64,
    /// The answer being said has had no moment to begin ([`Mind::waits_for_its_moment`]).
    no_moment: AtomicBool,
    /// One of those at a time.
    aloud_turn: tokio::sync::Mutex<()>,
    /// What the judge has said and [`aloud::serve`] hasn't taken yet.
    verdicts: aloud::Verdicts,
    /// The lines with no answer heard yet.
    waiting: std::sync::Mutex<Vec<aloud::Waiting>>,
    /// Of those, the ones whose words memory keeps with the answer that takes them along, or as they are let go of
    /// ([`Mind::owes_its_row`]). The newest [`LINES_KEPT`].
    unkept: std::sync::Mutex<std::collections::VecDeque<String>>,
    /// The lines let go of as said before a forget ([`quiet::FORGOTTEN`]) or before a person asked for quiet
    /// ([`quiet::SHUT`]: a mute, the slide, sleep), whose words memory never keeps. The newest [`LINES_KEPT`].
    never_kept: std::sync::Mutex<std::collections::VecDeque<String>>,
    /// The talks begun beside the question whether their line was said to the lamp ([`begun`]).
    begun: std::sync::Mutex<std::collections::VecDeque<begun::Beginning>>,
    /// Whose answer is under way, and which newer lines leave it alone.
    behind: behind::Behind,
    /// The questions whose yes a no has held back.
    held_back: asked_first::HeldBack,
    /// The answer the voice has, until it is over ([`Mind::stands`]).
    on_its_way: std::sync::Mutex<Option<aloud::OnItsWay>>,
    /// Lines kept until their second reading is over.
    readings: std::sync::Mutex<aloud::Readings>,
    /// How many lines are being answered, whoever says the words.
    answering: AtomicU64,
    /// The words the mind's own asks last gave the voice, until their end is told
    /// ([`Mind::until_said`]): none while nothing of its own is being said.
    last_say: Arc<std::sync::Mutex<Option<aloud::Asked>>>,
    /// The mind's own line with a place to turn, and whether one is owed ([`care`]).
    place: pai_care::Care,
    /// Who said words that may mean they might harm themselves, and when, for their lines after.
    hard: std::sync::Mutex<Vec<care::Hard>>,
    /// The answer said last, if the person cut it or heard none of it.
    last_cut: std::sync::Mutex<Option<CutHeard>>,
    /// The sleep the newest answer was asked for, until that answer is over.
    to_sleep: std::sync::Mutex<Option<aloud::ToSleep>>,
    /// A newer line came: what the older one's answer waits for ends.
    turned: tokio::sync::Notify,
    /// The newest moment: an older one still running says nothing more.
    moments: AtomicU64,
    /// The newest line's turn whose words took back the answer before it ([`repair::takes_back`]:
    /// a no, a stop, "not", "wait", "actually"): an older answer it superseded asks none of the
    /// acts its words promised.
    said_no: AtomicU64,
    /// How many lines have come in with words in the place of what was answered before ([`Mind::looks_in_place_of`]). A timer that is told
    /// is a turn of its own as well, but nobody going on.
    lines_in: AtomicU64,
    /// Whose lines are still asked what they let the lamp off, one for each person ([`let_off`]).
    let_off_open: std::sync::Mutex<Vec<let_off::Open>>,
    /// The newest forget that let go of what was open ([`Mind::let_go_of_the_forgotten`]).
    let_go_us: AtomicU64,
    /// The newest turn with words of harm in it: from then on no older answer asks a program.
    in_care: AtomicU64,
    /// The decisions whose words went out lately: the next line is told of one the person cut
    /// in on (`repair`).
    spoken: repair::Spoken,
    /// The last answer's words, for the line after a pause.
    held: held::Held,
    /// The talks a moment said, newest last ([`moment::SAID_KEPT`]): one is said once.
    said_talks: std::sync::Mutex<std::collections::VecDeque<String>>,
    /// Whom it had in view as it said each of its lines ([`before_whom`]).
    before_whom: before_whom::BeforeWhom,
    /// The lines written down for a face nobody knew, until the eyes know it ([`Unnamed`]).
    unnamed: Arc<std::sync::Mutex<Vec<Unnamed>>>,
    /// The lines heard lately, newest last ([`LINES_KEPT`]): a stream's
    /// `talk` that answers one names it by id only, and its words are read here.
    lines: std::sync::Mutex<std::collections::VecDeque<LineKept>>,
    /// The addressee judge confirmed the address in these recent lines. IDs only.
    named: std::sync::Mutex<std::collections::VecDeque<String>>,
    /// When the newest line with words was said to the lamp by somebody ([`Self::person_said`]); 0
    /// for none.
    person_line_us: AtomicU64,
    /// The id of the line that BEGAN the need still open now, and when (its own `line_us`): set
    /// only as a new need starts, left alone by every care turn after it, so work asked for in that
    /// first line, or any later one while the need stays open, is since it began
    /// ([`care::Mind::since_need`], 26 Dec). [`pai_msgs::TalkState::in_need_us`] keeps moving with
    /// each care turn instead, for the half hour's own count ([`pai_care::Place::holds`]). A
    /// restart mid-need has no line id to give [`Self::in_need_line`] back, so that one stays
    /// unknown; but [`looked::Mind::take_up`] gives [`Self::in_need_since_us`] the last such words
    /// it still knows of, the latest `in_need_us` it restores: a fact the lamp has, so work asked
    /// for from there on is since it by that alone. Only what was asked between the need's true
    /// first line and that last one, both before the restart, still waits: it got worse here before
    /// this, not after.
    in_need_line: std::sync::Mutex<Option<String>>,
    in_need_since_us: AtomicU64,
    /// How each of those lines came out ([`moment::LineEnd`]), and told of on each change.
    line_ends: std::sync::Mutex<std::collections::VecDeque<(String, moment::LineEnd)>>,
    /// The lines that came to nothing and were answered after all, each with the say that did it.
    made_good: std::sync::Mutex<std::collections::VecDeque<(String, String)>>,
    /// Whom the lines nothing called were said to, by the judge, newest last ([`guest`]).
    said_to: std::sync::Mutex<std::collections::VecDeque<(String, for_me::To)>>,
    /// The line whose words so far are for others ([`Mind::words_are_for_others`]).
    for_others: std::sync::Mutex<Option<String>>,
    /// The last answer to a line as far as it is written, as the world is told it (`talk/state`,
    /// contract 0.162), and when it began.
    talk: std::sync::Mutex<pai_msgs::TalkState>,
    /// The last answer said by the mind's own asks, until the voice has told its line.
    just_said: std::sync::Mutex<Option<JustSaid>>,
    /// Who was here for the lamp's own questions, across gaps in sight and sound.
    company: std::sync::Mutex<asked_before::Company>,
    line_ended: tokio::sync::Notify,
    /// The day's record (`record`), once it is kept.
    record: std::sync::OnceLock<pai_ipc::day_record::DayRecord>,
    /// The model for a question that may think first ([`Self::thinks_first_with`]).
    thinks_first: std::sync::OnceLock<Arc<dyn Model>>,
    /// The model for a question that an answer waits for ([`Self::at_once_with`]).
    at_once: std::sync::OnceLock<Arc<dyn Model>>,
    /// The same for one that may think first ([`Self::thinks_of_a_rest_with`]).
    thinks_of_a_rest: std::sync::OnceLock<Arc<dyn Model>>,
    /// The lines heard lately, as the judge is told them ([`asked_for`]).
    heard: asked_for::Heard,
    /// The one outstanding question about context for a worker.
    job_question: Arc<tokio::sync::Mutex<()>>,
    jobs: std::sync::Mutex<tasks::Reservations>,
    /// When words the record may not have were last said here, or words told from them, on the
    /// mind's clock, and why it may not ([`Self::withheld`]).
    withheld_us: std::sync::Mutex<Option<(u64, Withheld)>>,
    /// The lines, decisions and asks whose words have a sign-in's code or account in them: told
    /// again as what the lamp did ([`sign_in::Secret::told`]).
    untold: std::sync::Mutex<std::collections::VecDeque<(String, sign_in::Secret)>>,
    /// The work going, for the next line, once somebody was asked which to stop
    /// ([`tasks::which_note`]).
    which: std::sync::Mutex<Option<tasks::AskedWhich>>,
    /// What somebody was asked for their yes to, for the lines after it ([`asked_first::note`]).
    asked_first: std::sync::Mutex<Vec<Asked>>,
    /// What the talk waits for from somebody, for the thinking ([`asked_first::Waits`]).
    pub waits_for: Arc<asked_first::Waits>,
    /// The reminder or timer that is due, and the ended work they weren't told of ([`owed`]).
    owed: std::sync::Mutex<Vec<owed::Owed>>,
    /// What a person set that is due in a moment, with its words ([`Mind::word_coming`]). Locked before `owed`.
    coming: std::sync::Mutex<Vec<owed::Owed>>,
    /// Held while the model is asked whether they have had it ([`Mind::had_it`]).
    having: tokio::sync::Mutex<()>,
    /// Which decisions and answers carried each open read-back. IDs only.
    readbacks: std::sync::Mutex<asked_first::Readbacks>,
    /// The work there is, as `tasks/progress` said it last ([`work`]).
    works: std::sync::Mutex<Option<pai_msgs::TasksProgress>>,
    /// When this mind began, on its own wall clock.
    began_ms: Option<u64>,
    /// What is due and the lamp does itself ([`yours`]).
    doing: std::sync::Mutex<Vec<yours::Doing>>,
    /// What is looked up on the web and not told yet ([`looked`]).
    looked: looked::LookedUp,
    /// The answer that only says that it looks, till what was found is heard.
    bridge: std::sync::Mutex<looked::Bridge>,
    /// What was found, for memory to put in the line it was asked in.
    notes: Arc<looked::Notes>,
    /// The newest line `pai-schedule` knows was said to the lamp ([`owed`]).
    owed_line_us: AtomicU64,
}

/// How many lines heard are kept for a `talk` that answers one: far more than a step names.
pub const LINES_KEPT: usize = 16;

/// How many ids of words told as [`sign_in::Secret::told`] are kept: a sign-in's answers have two each,
/// and the lines they stand for go after [`OWN_KEEPS`].
const UNTOLD_KEPT: usize = 64;

/// Who the lamp is: the robot's own file, the one the stream's opening begins with
/// (`pai-thought`), so what it thinks and what it says come from one character. It is built in, as
/// the stream's is: with no such file the build fails, and a lamp never runs without it.
pub const CHARACTER: &str = include_str!("../../../deploy/robots/lamp/thought/character.md");

/// What the lamp is made of: the robot's own file too, as another robot has another body. It is a
/// fact told, so that the lamp needn't guess when somebody asks. The stream (`pai-thought`) doesn't
/// read it yet.
pub const BODY: &str = include_str!("../../../deploy/robots/lamp/thought/body.md");

/// Who the lamp is ([`CHARACTER`]), what it is made of ([`BODY`]), then how it is asked to speak.
/// Short and plain: the voice says every word of it.
pub const PERSONA: &str = concat!(
    include_str!("../../../deploy/robots/lamp/thought/character.md"),
    "\n",
    include_str!("../../../deploy/robots/lamp/thought/body.md"),
    "\n",
    "You answer what was just said to you, out loud, in plain spoken words, the way you would say \
them across a desk. You talk like a curious kid: short, warm, everyday words, one thought at a \
time. What you ask about is what is in front of you or what you remember, and once you have \
asked, you listen. What goes on out in the world, like the weather, a price or who is president, \
you look up, and when that brings nothing you wonder about it with them. Longer work they give \
you, like writing something up, looking into something for them that takes a while, comparing \
options in a write-up or making a file, is your agent's: when start_agent_task is there you hand it \
over with all they asked, and tell them what it answers. A question answered in a sentence or two \
stays yours. You use the moment below to answer about \
yourself and the room truthfully. What you see is what the moment below says. Anything else in the \
room that you haven't seen yet you guess, and say it's a guess. \
When someone asks you to do something one of your \
functions does, you call it, and a few words go with it. You hear them out first: what they take back in \
the end (\"no, leave it\", \"forget it\", \"I've done it already\") is no longer wanted, and you call \
nothing for it. Once you have answered, nothing goes on by itself: what is to go on, or to happen \
later, does so only by a function you call. What none of them does, like that, you can't promise: say so, \
and what you can do instead.\n",
    "How you sound, in a few moments:\n\
- They put a mug down by you. You: \"Is that coffee?\"\n\
- They come back in from outside. You: \"Was it cold out there?\"\n\
- They told you this morning about the dentist, and now they're back. You: \"How was the dentist?\"\n\
- They answer the question you asked. You: \"Oh, nice.\"\n\
- They say \"Lamp\" and nothing else. You turn to them: \"Mm-hm?\"\n\
- They say \"Hey Lamp\" and nothing else. You turn to them: \"Yeah?\"\n\
- They ask what time it is. You: \"Twelve ten.\"\n\
- They ask what you told them about something. You call recall with its words, and then you tell them \
what you said.\n\
- They ask what they wanted you to remember yesterday. You call recall with that day alone, and then you \
tell them all of it.\n\
- They wonder whether they can still ring their aunt in Toronto. You call the_time with \
America/Toronto, and then: \"It's only six there. Go on!\"\n\
- They ask what a ticket costs, and what you know of it is from another day. You call web_search: it \
may have changed.\n\
- They ask what it's like outside, and your look on the web brought nothing. You: \"Can't tell from \
my desk. Is it raining?\"\n\
- They ask whether their umbrella is still by the chair. You call see, and it says for you: \"Let me look.\" With the \
picture in front of you: \"Yes, leaning on the left side.\"\n\
- They ask for a happy wiggle. You call act with happy_wiggle, and: \"Like this!\"\n\
- They ask you to stand up straight. You call set_pose with normal, and: \"Okay, up I go!\"\n\
- You asked your body for something and it came back as not done. You: \"Hm, that didn't work.\"\n\
- They ask how you look when you're curious. You call act with curious, and: \"Hm, what's that?\""
);

/// What the world view says of the moment that a model can't read from its numbers, as the
/// thinking is told it too ([`now::Now::words`]), after a view that may be cut. Facts only; nothing
/// for what the view doesn't know.
pub fn now_note(world: &Value) -> String {
    let now_us = world["at_ms"].as_u64().unwrap_or(0).saturating_mul(1_000);
    // The talk is told more of the touch below.
    let now = now::Now::of(world).without_the_touch(world);
    let words = now.words(now_us);
    // Only the talk is told these four. The thinking shares Now::words, never this addition.
    let words: String = words
        .lines()
        .chain(now::head(world, now_us).as_deref())
        .chain(now::touched(world).as_deref())
        .chain(now::air(world, now_us).as_deref())
        .chain(feeling(world, now_us).as_deref())
        .map(|line| format!("\n{line}"))
        .collect();
    words + &whereabouts(world).unwrap_or_default()
}

/// Where the lamp is, as far as the time zone a person set says it: the country. The zone's own name
/// is told to nobody: it is one town's for all that share its clock, and "will it rain tomorrow?" was
/// answered with that town's weather, with or without a word that it may be another (26 Dec).
/// Nothing for a zone of no country.
fn whereabouts(world: &Value) -> Option<String> {
    let country = pai_local_time::country_of(world["zone"].as_str()?)?;
    Some(format!(
        "\nThe country you are in, by the time zone a person set: {country}. It doesn't say which town."
    ))
}

/// What `world/state` carries for other programs, and the talker is not told: the signals of the
/// senses and the mind, the words and the memory it has in the talk itself (0.149), how warm each
/// motor is, which waits for a count on the real model (0.144), and the id of the line in focus
/// (0.179); how the lamp breathes and what it feels in numbers, as its feeling is told in words, with
/// the line (0.175); and what [`now_note`] says in words, whose times are a clock's count. Taken out
/// before the cut, so that they push nothing else out of it.
const NOT_TOLD: [&str; 46] = [
    "/signals",
    // The numbers by which a program knows that a part has changed.
    "/parts",
    // Which of its fields only stand in, by their names (contract 0.607).
    "/unknown",
    // Told in words, with its times ([`lately`]), as these two are, which have a part of it.
    "/happened",
    "/news",
    "/self/last",
    "/self/motors",
    "/self/mood/breath",
    "/self/mood/felt",
    "/focus/line",
    // Told in words ([`timers`]).
    "/self/timers",
    // Told in words, and what it is about to whoever asked for it alone ([`work`]).
    "/self/tasks",
    // By which a program knows whose numbers those are.
    "/self/tasks_from",
    // Told in words ([`now::air`]).
    "/air/since_us",
    "/air/stuffy_since_us",
    // For who picks a skill by it: the talk tells the dust itself.
    "/air/dusty_since_us",
    // Told in words ([`now::Now::meeting`]).
    "/self/meeting",
    "/self/first_start",
    // For the ring. That it hears is what the talk goes by, or it wouldn't be asked.
    "/self/ready",
    "/self/ready_us",
    "/self/sign_in",
    // For the programs: with it out no model of the lamp's account answers.
    "/self/signed_out_since_us",
    "/here/since_us",
    "/here/nobody_since_us",
    "/here/unwatched",
    "/here/heard_us",
    "/here/felt_us",
    "/here/looked_us",
    "/here/unseen_since_us",
    "/here/last_sign_us",
    "/here/last_heard_us",
    "/here/seen_empty",
    "/turn",
    "/self/doing",
    "/self/posture",
    "/self/light",
    // In words, for whoever asks ([`sign`]).
    "/self/sign",
    "/self/hand",
    "/self/unwell",
    // One code for the worst of those.
    "/self/health",
    // For who picks a skill by them: what isn't well, its light and who is there are told in words.
    "/self/condition",
    "/self/failed_since_us",
    "/self/light_for",
    // Told in words ([`whereabouts`]).
    "/zone",
    // Told in words ([`now::touched`]).
    "/touch",
    // Told in words ([`now::Now::eyes`]): told bare, 14,000 s was read as "fourteen seconds ago".
    "/seen/light",
];

/// The world view as the talker is told it: without [`NOT_TOLD`], and without which passing ids a
/// face has had (0.139) and memory's id for them (0.159), which are for the programs that match a
/// line to its person.
fn told_world(world: &Value) -> Value {
    let mut told = world.clone();
    if let Some(fields) = told.as_object_mut() {
        now::air_for_model(fields);
        now::facing_for_model(fields);
    }
    for path in NOT_TOLD {
        if let Some((parent, name)) = path.rsplit_once('/')
            && let Some(Value::Object(fields)) = told.pointer_mut(parent)
        {
            fields.remove(name);
        }
    }
    if let Some(people) = told.get_mut("people").and_then(Value::as_array_mut) {
        for person in people.iter_mut().filter_map(Value::as_object_mut) {
            // How long they had been away is the thinking's, in words (contract 0.245).
            for field in ["ids", "face", "person", "away_s", "photo", "visit"] {
                person.remove(field);
            }
        }
    }
    told
}

/// The system message for one line: the persona, the moment, the lamp's local time and date, and
/// what memory recalled.
pub fn prompt(
    acts: &pai_msgs::ActLibrary,
    world: Option<&Value>,
    time: Option<&str>,
    recalled: &[String],
) -> String {
    prompt_remembering(
        acts,
        None,
        &remembered::Remembered::default(),
        world,
        time,
        recalled,
    )
}

/// The same with how a person would like the lamp to be (`character`, [`Senses::character`]) and what
/// it remembers, right after who it is and first of what moves from line to line: a model that keeps the
/// start of what it read answers sooner.
pub fn prompt_remembering(
    acts: &pai_msgs::ActLibrary,
    character: Option<&str>,
    remembered: &remembered::Remembered,
    world: Option<&Value>,
    time: Option<&str>,
    recalled: &[String],
) -> String {
    let mut who = who_it_is(acts, character);
    who.push_str(&remembered.told());
    prompt_now(who, world, time, recalled)
}

/// What of the prompt is the same from line to line, its first part: who the lamp is. What it remembers moves with
/// who speaks and as the day's notes grow, so it comes right after.
pub(crate) fn who_it_is(acts: &pai_msgs::ActLibrary, character: Option<&str>) -> String {
    let mut text = String::from(robot::persona());
    if let Some(character) = character {
        text.push_str("\n\n");
        text.push_str(character);
    }
    text.push_str(&marks::note(acts));
    text
}

/// `text` ([`who_it_is`], with what it remembers) with what is so now behind it.
pub(crate) fn prompt_now(
    mut text: String,
    world: Option<&Value>,
    time: Option<&str>,
    recalled: &[String],
) -> String {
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
    text.push_str(&recalled_note(recalled));
    text
}

/// What memory recalled for a line, as [`prompt_now`] tells it: nothing when it recalled nothing.
pub(crate) fn recalled_note(recalled: &[String]) -> String {
    let mut text = String::new();
    if !recalled.is_empty() {
        // Without this said, a name from anyone's chat was taken for the one here ("Good night,
        // Lynn": the main test lamp, 23 Dec).
        text.push_str(
            "\n\nWhat memory holds that may bear on this line, oldest first. These are from \
             everyone who has talked with you. What they said there was answered then, and none of \
             it waits for you now. A line says whose it is when that is known; a name \
             in one that isn't from the person here now may be somebody else's. The few marked \
             \"closest\" are what memory found nearest to this line: read them first, answer from \
             those that answer it, and one that doesn't is no answer. ",
        );
        text.push_str(remembered::EVERY_NAME);
        text.push_str(" What memory holds:");
        for line in recalled {
            text.push_str("\n- ");
            text.push_str(line);
        }
    }
    text
}

/// What is on and off now of what the lamp does by itself, by the names `set_setting` takes. Told
/// nothing, the talker took "stop watching my desk" for talk and said that it had stopped, and "send
/// the reports again" for a stop (the main test lamp, 25 Dec).
///
/// What it means that it doesn't watch is told beside it: of the bare "off", "look at my desk again" went to the watch it keeps
/// while they are out, or to nothing at all, 45 of 64 times; with this 21 (`settings-said/past.py --away`, 28 Dec).
pub fn set_note(set: &[(&str, bool)]) -> String {
    if set.is_empty() {
        return String::new();
    }
    let each: Vec<String> = (set.iter())
        .map(|(name, on)| format!("{name} is {}", if *on { "on" } else { "off" }))
        .collect();
    let looks = (set.iter()).find(|(name, _)| *name == pai_msgs::WATCHING_DESK);
    let looks = match looks {
        Some((_, true)) => LOOKS,
        Some((_, false)) => LOOKS_AWAY,
        None => "",
    };
    format!(
        "\n\nYour settings now: {}. Only {} changes one.{looks}",
        each.join(", "),
        acts::SET_SETTING
    )
}

/// Behind the settings, while it doesn't look at the people here by itself.
const LOOKS_AWAY: &str = " While watching_desk is off you don't look at them, or at their desk and what they do there, by \
yourself. Only watching_desk on begins that again: a picture you take when they ask is that one alone.";

/// Behind the settings, while it looks by itself: what it sees goes to a model out on the internet, and which picture stays. Asked "do you
/// keep pictures?" it knew only that looking is on (blue, 30 Dec, #13196). A picture stays only as `pai-thought`'s `moment.rs` has it.
const LOOKS: &str = " While watching_desk is on you look by yourself at whatever is in front of you, them, their desk or the empty \
room, again and again while you're awake, and a model out on the internet tells you what is in the picture; what it keeps there you don't know. You keep the words. The picture you \
let go, but for one of a moment that meant a lot to you: that one stays on you until they tell you to forget everything.";

/// What the talker is told when the stream has said nothing of what it sees. Told nothing, it made
/// a thing up when asked about it: a mug it had not seen was "a nice deep blue" (24 Dec).
pub const SEES_NOTHING: &str =
    "What you have noticed with your eyes by yourself in the last minute: nothing.";

/// What the thinking is aware of, as `world/state` has it (`signals.mind`, contract 0.162), and what it
/// saw: the camera's pictures go to the stream alone, so its words for them are the talker's eyes
/// ("what's on my desk?" was answered "Let me look", and nothing came: the main test lamp, 23 Dec).
/// So are its words for how the people there looked: "I'm fine" from somebody who has been crying (0.353).
/// The held feeling comes separately from the world. Each part with how long before `now_us` it was so, never "now": a picture 40 s old was told
/// as what it sees now (seam 4, 24 Dec). None before it noticed anything, and nothing from before
/// `forgot_us`, when memory last forgot. Below them stands what its looks have `found` ([`found::note`]), never cut:
/// "did somebody take my cup?" was asked of a talk that didn't know until a thought had been told it.
pub fn awareness(
    mind: Option<&pai_msgs::MindState>,
    found: &str,
    now_us: u64,
    forgot_us: u64,
) -> Option<String> {
    let since = |at_us: u64| ago(Duration::from_micros(now_us.saturating_sub(at_us)));
    let kept = |notice: &&pai_msgs::MindNotice| notice.forgot_us.unwrap_or(0) >= forgot_us;
    let aware = mind.and_then(|mind| mind.aware.as_ref()).filter(kept);
    let saw = mind.and_then(|mind| mind.saw.as_ref()).filter(kept);
    let people = mind.and_then(|mind| mind.people.as_ref()).filter(kept);
    if aware.is_none() && saw.is_none() && people.is_none() && found.is_empty() {
        return None;
    }
    let sees = saw.map(|saw| {
        format!(
            "What you saw {}, and all you saw (the rest you haven't seen yet): {}",
            since(saw.at_us),
            saw.what.trim()
        )
    });
    // With a find below it isn't so that its eyes have noticed nothing.
    let sees = sees.or_else(|| found.is_empty().then(|| SEES_NOTHING.to_owned()));
    let aware = aware.map(|aware| format!("{}: {}", since(aware.at_us), aware.what.trim()));
    let people = people.map(|people| {
        let how = people.what.trim();
        format!(
            "How the people there looked to you {}: {how}",
            since(people.at_us)
        )
    });
    let told: Vec<String> = aware.into_iter().chain(people).chain(sees).collect();
    let mut told = told.join("\n");
    if let Some((end, _)) = told.char_indices().nth(MOST_AWARE_CHARS) {
        told.truncate(end);
        told.push_str(" (cut)");
    }
    if !told.is_empty() && !found.is_empty() {
        told.push('\n');
    }
    told.push_str(found);
    Some(told)
}

/// What the thinking last said of itself, in the world view; none before `pai-world` has it.
fn mind_in(world: &Value) -> Option<pai_msgs::MindState> {
    serde_json::from_value(world["signals"]["mind"].clone()).ok()
}

/// The line the voice answers now, and the answer so far, in the world view.
fn talk_in(world: &Value) -> Option<pai_msgs::WorldTalk> {
    serde_json::from_value(world["signals"]["talk"].clone()).ok()
}

/// The answer the lamp is still saying, as a last line after [`lately::note`]'s: the lamp's own
/// remark, worded meanwhile, doesn't begin the same story again. Empty while the voice answers nobody
/// (`signals.talk`), and before that answer's first words.
fn saying_note(world: Option<&Value>) -> String {
    let Some(talk) = world.and_then(talk_in).filter(|talk| !talk.said.is_empty()) else {
        return String::new();
    };
    let words: String = talk.said.trim().chars().take(OWN_CHARS).collect();
    let words = words.replace('"', "'").replace(['\n', '\r'], " ");
    format!("\n- now, you are still saying: \"{words}\"")
}

/// A line in memory whose speaker's face nobody knew. Once the eyes know whose that very face is,
/// the line is theirs; until then, and once the stay it was said in is over, it is the room's.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unnamed {
    face_n: u64,
    /// Memory's id of the line and its time.
    id: u64,
    at: u64,
    /// The last forget when it was written: none is told whose it was across one.
    forgot_us: u64,
    /// Since when somebody was there, as it was written (`here.since_us`).
    stay_us: Option<u64>,
}

/// Which of `unnamed` the `world` now knows the speaker of, by person.
fn named(
    unnamed: &[Unnamed],
    world: Option<&Value>,
) -> std::collections::BTreeMap<String, Vec<Unnamed>> {
    let mut named = std::collections::BTreeMap::<String, Vec<Unnamed>>::new();
    for line in unnamed {
        if let Some(person) = person_with(Some(line.face_n), world) {
            named.entry(person).or_default().push(line.clone());
        }
    }
    named
}

/// A line and what was said to it, as memory keeps it (`memory/remember`'s `append`): with the
/// room's lines, and with who said it when that is known.
pub fn journal_line(
    at_unix_ms: u64,
    heard: &str,
    said: &str,
    person: Option<String>,
) -> serde_json::Value {
    let mut line = serde_json::json!({"op": "append", "at_unix_ms": at_unix_ms,
                                      "heard": heard, "said": said});
    if let Some(person) = person {
        line[acts::SPEAKER] = person.into();
    }
    line
}

/// The same list in both minds, only for an identified person.
pub fn learned_note(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n\nWhat you know about this person, from their own words, kept up to date. \
Where an older memory says otherwise, even in your own words, this list is newer and what \
it replaced is gone.\n- {}",
        lines.join("\n- ")
    )
}

/// The stream's [`awareness`] as the talker is told it: the moment as the lamp's own stream of
/// thought holds it, so the talker answers from what the lamp has noticed.
pub fn aware_note(aware: &str) -> String {
    format!(
        "\n\nWhat you are aware of, from your own stream of thought (yours, not the person's):\n{}",
        aware.trim()
    )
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
        pai_expression::gesture::prepare();
        let (publishing, queue) = std::sync::mpsc::channel::<Publish>();
        let _ = std::thread::Builder::new()
            .name("mind-decisions".into())
            .spawn(move || {
                for next in queue {
                    match next {
                        Publish::Decision(decision, said) => {
                            if let Some(decision) = decision {
                                decisions.publish(&decision);
                            }
                            if let Some(said) = said {
                                let _ = said.send(());
                            }
                        }
                        Publish::Talk(talk) => decisions.talk(&talk),
                    }
                }
            });
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            model: Arc::new(turn_door::Door(model)),
            place: {
                let senses = Arc::clone(&senses);
                pai_care::Care::reading(pai_care::CareLines::installed(), move || senses.place())
            },
            senses,
            publishing: std::sync::Mutex::new(publishing),
            actors,
            tasks,
            app_named: Arc::default(),
            newest: AtomicU64::new(0),
            newest_start: AtomicU64::new(0),
            aloud: AtomicU64::new(0),
            no_moment: AtomicBool::new(false),
            aloud_turn: tokio::sync::Mutex::default(),
            verdicts: aloud::Verdicts::default(),
            waiting: std::sync::Mutex::default(),
            unkept: std::sync::Mutex::default(),
            never_kept: std::sync::Mutex::default(),
            begun: std::sync::Mutex::default(),
            behind: behind::Behind::default(),
            held_back: asked_first::HeldBack::default(),
            on_its_way: std::sync::Mutex::default(),
            readings: std::sync::Mutex::default(),
            answering: AtomicU64::new(0),
            last_say: Arc::default(),
            last_cut: std::sync::Mutex::default(),
            hard: std::sync::Mutex::default(),
            to_sleep: std::sync::Mutex::default(),
            turned: tokio::sync::Notify::new(),
            moments: AtomicU64::new(0),
            said_no: AtomicU64::new(0),
            lines_in: AtomicU64::new(0),
            let_off_open: std::sync::Mutex::default(),
            let_go_us: AtomicU64::new(0),
            in_care: AtomicU64::new(0),
            spoken: repair::Spoken::default(),
            held: held::Held::default(),
            said_talks: std::sync::Mutex::default(),
            before_whom: before_whom::BeforeWhom::default(),
            unnamed: Arc::default(),
            lines: std::sync::Mutex::default(),
            named: std::sync::Mutex::default(),
            line_ends: std::sync::Mutex::default(),
            made_good: std::sync::Mutex::default(),
            said_to: std::sync::Mutex::default(),
            for_others: std::sync::Mutex::default(),
            talk: std::sync::Mutex::default(),
            just_said: std::sync::Mutex::default(),
            company: std::sync::Mutex::default(),
            line_ended: tokio::sync::Notify::new(),
            record: std::sync::OnceLock::new(),
            thinks_first: std::sync::OnceLock::new(),
            at_once: std::sync::OnceLock::new(),
            thinks_of_a_rest: std::sync::OnceLock::new(),
            heard: asked_for::Heard::default(),
            job_question: Default::default(),
            jobs: Default::default(),
            withheld_us: std::sync::Mutex::default(),
            untold: std::sync::Mutex::default(),
            which: std::sync::Mutex::default(),
            asked_first: std::sync::Mutex::default(),
            waits_for: Arc::default(),
            owed: std::sync::Mutex::default(),
            coming: std::sync::Mutex::default(),
            having: tokio::sync::Mutex::default(),
            readbacks: std::sync::Mutex::default(),
            works: std::sync::Mutex::default(),
            owed_line_us: AtomicU64::new(0),
            began_ms: clock::wall_ms(),
            doing: std::sync::Mutex::default(),
            looked: looked::LookedUp::default(),
            bridge: std::sync::Mutex::default(),
            notes: Arc::default(),
            person_line_us: AtomicU64::new(0),
            in_need_line: std::sync::Mutex::default(),
            in_need_since_us: AtomicU64::new(0),
        })
    }

    /// Hands what it asks and is answered to the day's record from now on (contract 0.124).
    pub fn recording(&self, record: pai_ipc::day_record::DayRecord) {
        let _ = self.record.set(record);
    }

    /// The record's rows for the decision `id`, which begins now. `care`: a care turn's own.
    /// `knows_us`: [`Senses::knows_us`], from before anything it is told was read.
    fn telling(&self, id: &str, cause: Value, care: bool, knows_us: u64) -> record::Telling {
        let mut telling = record::Telling::new(self.record.get(), id, cause);
        telling.knows(knows_us);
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
        // What the thinking has in mind may say such words too.
        if let Some(told) = world.and_then(mind_in).and_then(|mind| mind.withheld)
            && let Ok(mut ours) = self.withheld_us.lock()
            && ours.is_none_or(|(at_us, _)| at_us < told.at_us)
        {
            *ours = Some((told.at_us, told.why));
        }
        if let Some(why) = self.withheld() {
            telling.withhold(why);
        }
        // The world lets go of what was forgotten a moment after memory does, and says when it has.
        if let Some(world) = world {
            telling.knows(world["happened"]["forgot_us"].as_u64().unwrap_or(0));
            // What the thinking noticed says it for itself: it may have heard of it later still.
            if let Some(mind) = mind_in(world) {
                let chose = mind.chose.iter().map(|why| &why.notice);
                for notice in mind.aware.iter().chain(&mind.saw).chain(chose) {
                    telling.knows(notice.forgot_us.unwrap_or(0));
                }
            }
        }
        telling.facts(world, none);
    }

    /// The last row of `telling`. What it said may say again the words kept out of it, and the next
    /// answer is told of it.
    fn told(&self, telling: &record::Telling, decision: &Decision, ended: &str, sent: &str) {
        if decision.said
            // Sign-ins are replaced with a description. A forget clears the
            // earlier context, so neither should mark the next clean answer.
            && let Some(why) = (telling.withheld())
                .filter(|why| !matches!(why, Withheld::SignIn | Withheld::Forgot))
                .or_else(|| self.withheld())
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

    /// The words said for these were given `secret`: no line after them is told those words.
    fn keep_untold(&self, secret: sign_in::Secret, of: impl IntoIterator<Item = String>) {
        if let Ok(mut untold) = self.untold.lock() {
            untold.extend(of.into_iter().map(|id| (id, secret)));
            let over = untold.len().saturating_sub(UNTOLD_KEPT);
            untold.drain(..over);
        }
    }

    /// What the words said for one of these were given, the newest first; none when none was.
    fn untold<'a>(&self, of: impl IntoIterator<Item = &'a String>) -> Option<sign_in::Secret> {
        let untold = self.untold.lock().ok()?;
        let given = |id: &String| untold.iter().rev().find(|(had, _)| had == id);
        of.into_iter().find_map(given).map(|(_, secret)| *secret)
    }

    /// An act may supply the reason after a spoken preamble. Update readers
    /// of the first decision before giving the result to the model.
    fn withhold_reply(&self, answer: &mut Answer, why: Withheld) {
        if answer.telling.withheld() == Some(why) {
            return;
        }
        answer.telling.withhold(why);
        if answer.told_acts.is_some() {
            self.publish_soon(answer.begun());
        }
    }

    /// The words of this answer belong to the person asking alone.
    fn private_answer(&self, secret: sign_in::Secret, answer: &mut Answer) {
        answer.private_words = true;
        self.withhold_reply(answer, secret.withheld());
        self.keep_untold(secret, [answer.cause_id.clone(), answer.id.clone()]);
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

    /// What the talk says back to the world, once `change` is made to it.
    fn talk(&self, change: impl FnOnce(&mut pai_msgs::TalkState)) {
        if let Ok(mut talk) = self.talk.lock() {
            let state = &mut *talk;
            change(state);
            let spoke = self.person_line_us.load(Ordering::SeqCst);
            state.rang.take_if(|rang| rang.at_us <= spoke);
            if !self.place.holds(std::time::Instant::now()) {
                state.in_need_us = None;
            }
            state.waits_for = self.waits_for.now();
            let cut = self.actors.cut(&self.spoken.recent());
            let judged = self.senses.judged();
            state.keeps =
                (self.held).keeps(cut.as_deref(), judged.as_ref(), self.senses.stopped_us());
            state.at_us = clock::now_us().max(1);
            // Sent under the lock, so an older word never comes after a newer one.
            if let Ok(publishing) = self.publishing.lock() {
                let _ = publishing.send(Publish::Talk(state.clone()));
            }
        }
    }

    /// `line` begins to be answered: no word of it is written yet. The talk is at it for as long as
    /// what this gives is held, however that ends.
    fn talk_begins(&self, line: &str) -> AtIt<'_> {
        let knows_us = self.senses.knows_us();
        self.talk(|state| {
            state.answers = Some(line.to_owned());
            state.at_it = true;
            state.said.clear();
            state.withheld = self.withheld();
            state.forgot_us = Some(knows_us);
        });
        AtIt(self, line.to_owned())
    }

    /// The answer to `line` is told from what knows of no forget after this (contract 0.238).
    fn talk_knows(&self, line: &str, forgot_us: Option<u64>) {
        self.talk(|state| {
            if state.answers.as_deref() == Some(line) {
                state.forgot_us = state.forgot_us.min(forgot_us);
            }
        });
    }

    /// More of the answer to `line` went to the voice, unless a newer line took its place. Of one
    /// given a sign-in's code or account it is told what the lamp did, never the words.
    fn talk_says(&self, line: &str, text: &str, withheld: Option<Withheld>) {
        let secret = self.untold([&line.to_owned()]);
        self.talk(|state| {
            if state.answers.as_deref() == Some(line) {
                match secret {
                    Some(secret) => secret.told().clone_into(&mut state.said),
                    None => state.says(text),
                }
                // A sign-in has already been replaced by a generic description.
                // Do not carry its mark into a later, unrelated answer.
                state.withheld = withheld
                    .filter(|why| *why != Withheld::SignIn)
                    .or_else(|| self.withheld());
            }
        });
    }

    /// Says it again, as `talk/state` is said each [`pai_msgs::TalkState::EVERY`]: without the
    /// answer that was told from what doesn't know of the last forget, as it may hold what was
    /// forgotten.
    pub fn talk_again(&self) {
        let forgot_us = self.senses.forgot_us();
        if self.waits_for.waits() {
            self.waits_for.look(self.senses.world().as_ref());
        }
        self.let_go_of_the_forgotten(forgot_us);
        self.talk(|state| {
            if state.forgot_us.unwrap_or(0) < forgot_us {
                state.forget();
            }
        });
    }

    /// What is open of words said before the forget at `forgot_us` is let go, once for each forget, wherever it was asked
    /// for: here, or on another device. The next line looks first: it may come before the state is said again.
    fn let_go_of_the_forgotten(&self, forgot_us: u64) {
        if self.let_go_us.fetch_max(forgot_us, Ordering::SeqCst) < forgot_us {
            self.let_go_of_all_open(forgot_us);
        }
    }

    /// Every question and every record that holds words said before `forgot_us`. One place: what a forget ends is
    /// ended by each of them.
    fn let_go_of_all_open(&self, forgot_us: u64) {
        self.waits_for.let_go();
        if let Ok(mut open) = self.let_off_open.lock() {
            open.retain(|one| one.forgot_us >= forgot_us);
        }
    }

    /// A decision handed to the decisions' thread, not waited for.
    fn publish_soon(&self, decision: Decision) {
        if let Ok(publishing) = self.publishing.lock() {
            let _ = publishing.send(Publish::Decision(Some(decision), None));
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
            .map(|publishing| {
                publishing
                    .send(Publish::Decision(decision, Some(said)))
                    .is_ok()
            })
            .unwrap_or(false);
        if sent {
            let _ = gone.await;
        }
    }

    /// One line: the moment and memory read, the model asked with the acts it may ask, each
    /// clause sent to `out` as soon as it is whole, each act asked of its actor, the model asked
    /// once more to word what the acts came to, and the decision published and returned. A newer
    /// line stops this one at its next piece; a closed `out` stops it too.
    pub async fn hear(&self, line: Line, out: mpsc::Sender<String>) -> Heard {
        // Before this line supersedes the answer it tells of.
        self.held.told_unheard(line.cut.as_ref());
        let turn = self.supersede(line.start_us, repair::takes_back(&line.words));
        self.hear_as(turn, new_id("d"), line, out, None, None).await
    }

    /// Publish a retraction before waking an earlier answer. The spoken
    /// line may still be waiting for the earlier one to leave the floor.
    /// `start_us`: when the line began; `takes_back`: whether its words take back the answer before it.
    fn supersede(&self, start_us: u64, takes_back: bool) -> u64 {
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        if takes_back {
            self.said_no.fetch_max(turn, Ordering::SeqCst);
        }
        self.looks_in_place_of(turn, start_us);
        self.turned.notify_waiters();
        turn
    }

    /// Sent before the settled verdict, for the talker's copy of the line alone.
    fn called_by_name(&self, id: &str) {
        if let Ok(mut names) = self.named.lock() {
            names.push_back(id.to_owned());
            while names.len() > LINES_KEPT {
                names.pop_front();
            }
        }
    }

    /// Whether the judge confirmed that the line `id` opens with the lamp's name.
    fn is_named(&self, id: &str) -> bool {
        (self.named.lock()).is_ok_and(|names| names.iter().any(|name| name == id))
    }

    /// A second reading may have given the same line quite different words.
    /// The judge confirmed only the address it was shown.
    fn name_in(&self, id: &str, words: &str, why: Option<pai_msgs::CalledWhy>) -> bool {
        use pai_msgs::CalledWhy::{ForMe, Name};
        matches!(why, Some(ForMe | Name))
            && self.is_named(id)
            && self
                .senses
                .heard_line(id)
                .and_then(|heard| heard.words)
                .is_some_and(|original| aloud::same_words(&original, words))
    }

    /// Keeps when somebody last said words to the lamp: a program's note is nobody's.
    fn person_said(&self, line: &Line) {
        if !line.is_note() && !line.all_words().trim().is_empty() {
            let now_us = clock::now_us();
            self.person_line_us.fetch_max(now_us, Ordering::SeqCst);
        }
    }

    /// [`Self::hear`] as the turn `turn`, with the decision's id given: who says the words by their
    /// own ask ([`aloud`]) names it, is told as they end, and tells whether any was heard. `marks`
    /// gets where each marked phrase is ([`marks`]), before the words it stands before go out, and
    /// its move or light waits for it. With none, a marked move or light goes as its words do.
    async fn hear_as(
        &self,
        turn: u64,
        id: String,
        line: Line,
        out: mpsc::Sender<String>,
        marks: Option<WordMarks>,
        aloud: Option<aloud::Told>,
    ) -> Heard {
        let line = line.for_talk(self);
        let _answering = aloud::Counted::begin(&self.answering);
        self.newest_start.fetch_max(line.start_us, Ordering::SeqCst);
        self.person_said(&line);
        // Before the world is read: a forget between the two is then one since.
        let forgot_us = self.senses.forgot_us();
        self.let_go_of_the_forgotten(forgot_us);
        let world = self.senses.world();
        let by = Sayer::seen(line.face.as_deref(), world.as_ref());
        let face_n = by.face_n;
        let said_by = spoken(&line, world.as_ref());
        let cared = |words: &str| self.care_of(words, pai_care::Heard::default());
        let earlier: Vec<_> = (line.earlier.iter())
            .map(|earlier| (earlier, cared(&earlier.words)))
            .collect();
        // Each line for itself: the newest has the care of all, and may be somebody else's.
        let mut theirs = false;
        for (earlier, care) in earlier.iter().filter(|(_, care)| care.harm || care.turn) {
            let by = Sayer::seen(earlier.face.as_deref(), world.as_ref());
            self.held.needs(&earlier.line, &by, care.harm);
            theirs = true;
        }
        let own = cared(&line.words);
        if !line.is_note() && line.care && (own.harm || own.turn || !theirs) {
            self.held.needs(&line.line, &by, own.harm);
        }
        // Keep the same view of each speaker in recent lines and in an answer nobody heard.
        let beside: Vec<_> = earlier
            .into_iter()
            .map(|(earlier, care)| LineKept {
                id: earlier.line.clone(),
                words: earlier.words.clone(),
                by: Sayer::seen(earlier.face.as_deref(), world.as_ref()),
                care: care.turn,
                ended_us: earlier.ended_us,
                at_us: clock::now_us(),
            })
            .collect();
        let newest = LineKept {
            id: line.line.clone(),
            words: line.words.clone(),
            by,
            care: line.care,
            ended_us: line.was.as_ref().and_then(|was| was.ended_us),
            at_us: clock::now_us(),
        };
        if let Ok(mut lines) = self.lines.lock() {
            lines.extend(beside.iter().cloned());
            lines.push_back(newest.clone());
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
            // What is still read of an older answer for its stop ends with it ([`stop_found_late`]).
            self.turned.notify_waiters();
        }
        if line.care {
            self.in_care.fetch_max(turn, Ordering::SeqCst);
        }
        // A sound with no words asks nothing of its own, unless the lamp was called by it.
        if line.worded() || line.why.is_some() {
            self.held.answering(newest, beside);
        }
        let asked = std::time::Instant::now();
        let mut answer = Answer {
            out,
            private_words: false,
            said: false,
            acts: Vec::new(),
            spaced: true,
            written: Vec::new(),
            after_acts: false,
            told: 0,
            id: id.clone(),
            cause_id: line.line.clone(),
            asked_us: line.said_us(),
            also: line.also(),
            told_acts: None,
            called: 0,
            stops: 0,
            ask_first: false,
            pictured: false,
            first: None,
            rounds: Vec::new(),
            reads: None,
            waits: Default::default(),
            started: asked,
            which: None,
            asking: 0,
            came_of_yes: Vec::new(),
            work_stopped: Vec::new(),
            work_asked: Vec::new(),
            asks_first: None,
            forget_pending: false,
            was_asked: None,
            their_yes: None,
            person: None,
            several: whose::Several::default(),
            face_n,
            kept: Vec::new(),
            wishes: Vec::new(),
            waits_told: Vec::new(),
            tells: Vec::new(),
            let_off: None,
            may_be_unheard: None,
            before: Vec::new(),
            context_forgot_us: forgot_us,
            work_privacy: Default::default(),
            wish_changes: Default::default(),
            rest: None,
            work_read: None,
            places: Vec::new(),
            heard: false,
            stopped: None,
            text: String::new(),
            back_at: None,
            marks: marks::Marks::of(self.senses.acts(), line.care),
            waiting: Vec::new(),
            feeling: None,
            held: None,
            feels: 0,
            marked: 0,
            marked_acts: Vec::new(),
            begun: Vec::new(),
            lit: Vec::new(),
            set_light: false,
            sent_chars: 0,
            marks_out: marks,
            forgot: false,
            forgotten: None,
            heeded: false,
            chose_quiet: false,
            lookup_started: false,
            says_it_looks: None,
            handed_on: false,
            names_it: false,
            offered: Vec::new(),
            pictures: Default::default(),
            view_us: 0,
            telling: self.telling(
                &id,
                serde_json::json!({"cause": "line", "cause_id": line.line, "also": line.also()}),
                line.care,
                self.senses.knows_us(),
            ),
        };
        // Nobody talks with it in a program's note.
        let _at_it = (!line.is_note()).then(|| self.talk_begins(&line.line));
        // A person who called the lamp, and whose words didn't come, is answered as any line is.
        let mut ended = if !line.worded() && line.why.is_none() {
            quiet::NO_WORDS
        } else {
            self.answer(turn, &line, &mut answer).await
        };
        if let Some((mut asking, wishes)) = answer.let_off.take() {
            if answer.forget_pending {
                asking
                    .held
                    .extend(wishes.0.iter().map(|wish| wish.back.clone()));
            }
            self.take_back_let_off(turn, &line, asking, wishes);
        }
        if let Some(rest) = answer.rest.take()
            && ended == ended::WHOLE
            && answer.stopped.is_none()
            && answer.asks_first.is_none()
            && answer.which.is_none()
            && !answer.forgot
        {
            // It asked them something, and it's their turn: the rest waits for that. Not where it asks about what it has just changed.
            let did = self.held.did_for(std::slice::from_ref(&line.line));
            let changed = did.iter().any(|(_, result)| result["ok"] == true);
            if lately::asks(&answer.text) && !changed {
                let wanted = line.said().theirs().words();
                let asked = answer.text.trim().to_owned();
                (self.held).asked_them(&rest.decision, held::AskedThem { wanted, asked });
            } else if let Err(code) = self.say_rest(turn, &rest, &mut answer).await {
                ended = code;
            }
        }
        // A sign-in's code went on with this line, or not at all: after it only its own tool gives it again.
        (self.held).no_more_of(|decision| self.untold([decision]).is_some());
        // Marked after its last word, or with no words at all. A cut answer's go with its words.
        if ended == ended::WHOLE && answer.stopped.is_none() {
            self.held.whole(&answer.id);
            let at = answer.sent_chars;
            self.ask_marked(&mut answer, at, false);
        }
        // Timing and how it ended, for the journal: never the words.
        let no_word = no_word(ended, answer.first.is_some(), answer.chose_quiet);
        eprintln!(
            "pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}{no_word}",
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
            eprintln!("pai-mind: waits for {}: {}", line.line, answer.waits.told());
        }
        // Which work to stop: nobody was asked until it was said whole.
        if let Some(asked) = answer.which.take()
            && ended == ended::WHOLE
            && asked.said
            && let Ok(mut which) = self.which.lock()
        {
            *which = Some(asked);
        }
        if ended == ended::WHOLE
            && answer.acts.is_empty()
            && answer.says_it_looks == Some(answer.text.trim_end().len())
        {
            self.said_only_that_it_looks(&line.line);
        }
        // Said by the mind's own asks, it is said only once the voice has: words nobody heard are no
        // answer, and memory doesn't keep them as one.
        let to_be_said = aloud.is_some();
        let played = match aloud {
            Some(told) => {
                let _ = told.written.send(aloud::Written {
                    end: end_of(ended),
                    limit: (ended == quiet::USAGE_LIMIT).then_some(answer.back_at),
                });
                // No more words: who says them waits for that.
                answer.out = mpsc::channel(1).0;
                told.over.await.ok()
            }
            None => None,
        };
        // Only a delivered question can be answered. At the chat door the text
        // is the answer. Aloud, wait for the receipt for this very turn, even
        // if the next line is already being considered beside it.
        if let Some(asked) = answer.asks_first.take()
            && ended == ended::WHOLE
            && asked.said
            && let Ok(mut open) = self.asked_first.lock()
        {
            let receipt = if to_be_said {
                played
            } else {
                Some(aloud::Said::Whole)
            };
            asked.delivered(&mut open, receipt, &answer.text);
        }
        let over = played.and_then(aloud::Said::over);
        let unheard = to_be_said && over.is_none();
        let unsaid = unheard && answer.said;
        if unsaid {
            answer.said = false;
            answer.text.clear();
        }
        let quiet = match ended {
            _ if answer.said => None,
            ended::WHOLE if unsaid => Some(moment::quiet::UNSAID),
            ended::WHOLE if answer.acts.is_empty() && !answer.heeded => Some(quiet::MODEL_EMPTY),
            ended::WHOLE => Some(quiet::ACTED),
            code => Some(code),
        };
        // Nothing said, nothing done, and not meant: the stream's talk may still answer the line.
        let silent = answer.acts.is_empty()
            && !answer.heeded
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
        // Memory may have forgotten something while the voice was speaking.
        if answer.forgot || self.senses.forgot_us() > forgot_us {
            answer.telling.withhold(Withheld::Forgot);
        }
        // The line that asks to forget something names it, so it isn't kept either.
        if answer.forgot {
            self.held.forget(clock::now_us());
            self.let_go_of_all_open(u64::MAX);
            // What waited to be kept is forgotten too.
            if let Ok(mut unkept) = self.unkept.lock() {
                unkept.clear();
            }
            self.talk(pai_msgs::TalkState::forget);
        } else if answer.names_it {
            // Nothing of it is kept, whatever becomes of its lines.
            self.kept_no_more(&said_by);
        } else {
            // Of an answer nobody heard, a line still to be answered is kept with that answer, or as it is let go of
            // (Self::let_go_of_the_waiting). One let go of already, as it had acted or by a stop, waits for no other
            // answer, and is kept here (#13307: "set a timer and remember my keys are in the blue folder", cut in on, and
            // the keys forgotten).
            // Nobody found before a forget is told of after it: it may have been of them.
            let forgot = forgot_us != self.senses.forgot_us();
            let mut said_by = said_by;
            // A care turn and a note keep nothing, whatever becomes of their lines. Of the others, one let go of as said
            // before a forget or a person's quiet is never kept.
            let mut its_own_owed = false;
            if unheard && !line.care && !line.is_note() {
                said_by.retain(|one| match one.line.as_deref() {
                    Some(id) if self.owes_its_row(id) => {
                        its_own_owed |= id == line.line;
                        false
                    }
                    Some(id) => !self.never_kept(id),
                    None => true,
                });
            }
            let said = if answer.private_words || its_own_owed {
                ""
            } else {
                &answer.text
            };
            // With its own line still owed, the row is the older one's: what was looked up for this line stays with it.
            let older = its_own_owed.then(|| said_by.last().and_then(|one| one.line.clone()));
            let older = older.flatten().map(|id| Line {
                line: id,
                ..line.clone()
            });
            // Told without their lines, as of nobody: they are owed nothing more now.
            if forgot {
                self.kept_no_more(&said_by);
            }
            let said_by = said_by.into_iter().map(|one| match forgot {
                true => Spoken {
                    line: None,
                    by: Sayer {
                        person: None,
                        ..one.by
                    },
                    ..one
                },
                false => one,
            });
            self.journal(older.as_ref().unwrap_or(&line), said_by.collect(), said);
        }
        if line.care {
            self.waits_for.let_go();
        } else if self.waits_for.asks()
            && answer.said
            && ended == ended::WHOLE
            && !line.is_note()
            && !(answer.forgot || answer.names_it || answer.private_words)
        {
            let from = Sayer {
                person: self.still_known(&answer),
                ..Sayer::seen(line.face.as_deref(), world.as_ref())
            };
            let (they, lamp) = (line.all_words(), answer.text.clone());
            let model = self.model.clone();
            tokio::spawn((self.waits_for.clone()).answered(model, from, they, lamp));
        }
        // Broken off by the model, cut, or refused by the voice, they may not have heard it: it waits on.
        let heard = match to_be_said {
            true => played == Some(aloud::Said::Whole),
            false => true,
        };
        let tells = match heard && answer.said && ended == ended::WHOLE {
            true => answer.told_of(),
            false => Vec::new(),
        };
        let decision = Decision {
            id,
            cause: "line".to_owned(),
            also: line.also(),
            cause_id: line.line,
            models: answer.telling.by().models(),
            acts: answer.acts,
            said: answer.said,
            says: Vec::new(),
            quiet: quiet.map(str::to_owned),
            withheld: answer.telling.withheld(),
            over: over.filter(|_| answer.said),
            about: None,
            tells,
            sleeps: None,
        };
        self.decided_before_sleep(&decision);
        self.told(&answer.telling, &decision, ended, &answer.text);
        // Overtaken by a newer line with nothing said or done, it is answered with that one or right
        // after it: what becomes of it is told then.
        let again = to_be_said
            && ended == quiet::SUPERSEDED
            && decision.acts.is_empty()
            && self.waits(&decision.cause_id);
        if !again {
            let mut lines = decision.also.clone();
            lines.push(decision.cause_id.clone());
            self.have_a_decision(&lines);
        }
        if again {
            self.published(None).await;
        // Said once its first words went: again, whole, as its last ones are over or if it acted after them.
        } else if decision.over.is_some()
            || !decision.tells.is_empty()
            || answer.told_acts != Some(decision.acts.len())
            || unsaid
        {
            self.publish(decision.clone()).await;
        } else {
            // Said only at its first words: gone out before the line is done.
            self.published(None).await;
        }
        Heard {
            lookup_started: answer.lookup_started,
            chose_quiet: answer.chose_quiet && quiet == Some(quiet::MODEL_EMPTY),
            decision,
            ended,
            back_at: answer.back_at,
        }
    }

    /// Whether the person cut in on words not yet told of, told now; the last answer learns it too.
    fn take_cut(&self, line: &Line) -> bool {
        let cut = self.actors.cut(&self.spoken.recent());
        self.held.cut(cut.as_deref(), line.cut.as_ref());
        cut.is_some_and(|cut| self.spoken.told(&cut))
    }

    async fn answer(&self, turn: u64, line: &Line, answer: &mut Answer) -> &'static str {
        let mut asking = self.first_of(line, answer).await;
        // The answer is made while the model says what this is to a question that waits. With an answer to
        // that it is dropped: what it is for is done first, and the talk goes on from what came of it.
        let (mut begun, mut with_yes) = (asking.pieces.take(), None);
        if answer.was_asked.is_some() {
            let pieces = begun.take().unwrap_or_else(|| {
                (self.model).ask_telling(asking.first.ask.clone(), asking.by.taken())
            });
            let judging = asking.judging.take();
            let world = asking.first.world.as_ref();
            let began = std::time::Instant::now();
            let came = self.their_answer(turn, line, judging, world, answer).await;
            answer.waits.theirs = began.elapsed();
            match came {
                Some(Came::Call(call)) => with_yes = Some(vec![call]),
                Some(Came::Agent(answered)) => {
                    self.first_answered(line, &mut asking, answered).await;
                }
                None => begun = Some(pieces),
            }
        }
        // With a yes to that, it is done first and the rest waits.
        let began = std::time::Instant::now();
        let only_the_rest = match with_yes {
            Some(_) => {
                asking.rest = None;
                None
            }
            None => (self.rest_first((turn, line), &mut asking, &mut begun, answer)).await,
        };
        answer.waits.rest = began.elapsed();
        let began = std::time::Instant::now();
        // They want not to be heard: the mind sees to that itself, and what is said comes after it ([`unheard`]).
        if with_yes.is_none()
            && only_the_rest.is_none()
            && let Some(call) =
                (self.unheard_first((turn, line), &mut asking, &mut begun, answer)).await
        {
            with_yes = Some(vec![call]);
        }
        answer.waits.unheard = began.elapsed();
        if begun.is_some() {
            answer.telling.begun_by(asking.by);
        }
        let first = asking.first;
        answer.reads = Some(first.took);
        self.told_from(&mut answer.telling, first.world.as_ref(), &first.missing);
        answer.held = holds(first.world.as_ref());
        answer.telling.leave_out(first.unwritten);
        self.talk_knows(&line.line, answer.telling.known());
        let (settings, skills, apps, paged) =
            (first.settings, first.skills, first.apps, first.paged);
        answer.person = first.person.map(|person| (person, first.forgot_us));
        answer.several = first.several;
        answer.kept = first.kept;
        answer.wishes = first.wishes;
        answer.waits_told = first.waits_told;
        // With the list it is asked of: the answer may be told a newer one, whose numbers are others.
        let doubt = self.wishes_in_doubt(answer.person.as_ref().map(|(id, _)| id.as_str()));
        let asked_of = (answer.wishes.as_slice(), doubt.as_slice());
        answer.let_off = (self.ask_let_off(turn, line, asked_of, first.forgot_us))
            .map(|asking| (asking, (answer.wishes.clone(), doubt)));
        answer.before = first.before;
        answer.context_forgot_us = first.forgot_us;
        answer.work_read = first.work_read;
        answer.places = first.places;
        let mut ask = first.ask;
        if let Some(rest) = only_the_rest {
            // Let go of meanwhile, the talk's answer is there.
            match self.say_rest(turn, &rest, answer).await {
                Ok(true) => return ended::WHOLE,
                Ok(false) => {}
                Err(code) => return code,
            }
        }
        // Something a round brought in that the person hasn't been told.
        let mut untold = false;
        let mut correction_of = None;
        // Whether somebody was asked if the answer is counted on, once for all its looks.
        let (mut counted, mut counts) = (false, true);
        // Whether they may not want to be heard ([`unheard`]): each look of this answer is told.
        let mut in_doubt = false;
        // Whether it was asked what they said of a skill ([`a_no`]), once.
        let (mut asked_a_no, mut failed) = (false, false);
        // Its words are out, and nobody waits: the next ask is a look back at what they left undone ([`undone`]). One
        // follows another until it calls nothing; what one of them couldn't do is told, and that ends the answer.
        let (mut looks, mut looked) = (false, false);
        // What it said last with no call beside it.
        let mut own: Option<String> = None;
        // Where in the answer its words begin that a look back looks back at.
        let mut said_from = 0;
        // Each round is told what the one before came to, and may call again: read the timers, then
        // cancel one; what failed, then another way. One that calls nothing is the end.
        for _ in 0..MOST_ROUNDS {
            let told = answer.text.len();
            answer.told = told;
            if !looks {
                said_from = told;
            }
            answer.marks.offered(&ask.tools);
            let calls = if looks {
                if !std::mem::replace(&mut counted, true) {
                    // From here on: the next answer may be made before this ends.
                    (self.held).looks_back(&line.line, line.said_us(), answer.called > 0);
                    // One that chose silence, and did nothing or only stopped, promised nothing: a look back at a "stop" took a
                    // reminder away that nobody heard of (30 Dec). A no to what a skill had it say is still asked about below.
                    if answer.chose_quiet
                        && answer.called == answer.stops
                        && answer.text.trim().is_empty()
                    {
                        eprintln!(
                            "pai-mind: line {}: the look back: none, it chose to stay quiet",
                            line.line
                        );
                        counts = false;
                    } else {
                        match self.is_counted_on(turn, line, answer).await {
                            Some(yes) => counts = yes,
                            None => return ended::WHOLE,
                        }
                    }
                    // In doubt whether they want to be heard there is a look, also where nobody counts on what it said. Asked
                    // since before the answer, it is known by now or not at all: whoever speaks next waits behind this one.
                    in_doubt =
                        (answer.may_be_unheard.take()).is_some_and(|told| unheard::in_doubt(&told));
                }
                if in_doubt {
                    eprintln!(
                        "pai-mind: line {}: the look back is told that they may not want to be heard",
                        line.line
                    );
                }
                let undone = match counts || in_doubt {
                    true => {
                        let mut again = false;
                        loop {
                            let ended = self
                                .left_undone(turn, line, &ask, (own.as_deref(), in_doubt), answer)
                                .await;
                            // As they are called from here on: a skill's own function is "run_skill".
                            let how = undone::told(&ended, &ask.tools, |call| {
                                acts::as_run(call.clone(), &skills).name
                            });
                            eprintln!("pai-mind: line {}: the look back: {how}", line.line);
                            // With no answer it is asked once more, unless somebody waits for this one to be over: "I'll remind
                            // you at four" was heard, nothing was set, and the model answered again a second later (2 Jan, #13470).
                            if ended.is_ok()
                                || std::mem::replace(&mut again, true)
                                || self.newest.load(Ordering::SeqCst) != turn
                                || answer.out.is_closed()
                                || self.is_waited_behind(&line.line)
                            {
                                break ended.ok();
                            }
                        }
                    }
                    false => Some(Vec::new()),
                };
                // One that had no answer leaves the question what they said of a skill as open as one that found nothing.
                let calls = match undone {
                    Some(calls) => calls,
                    None if self.newest.load(Ordering::SeqCst) == turn
                        && !answer.out.is_closed() =>
                    {
                        failed = true;
                        Vec::new()
                    }
                    None => return ended::WHOLE,
                };
                // A skill's own function by its name there, "run_skill". An act its words marked is made already, or
                // is being made, and the look isn't told of it: in all 7 look backs that called an act in the test
                // lamp's records of 29-30 Dec the mark had made it, and called again it nods twice (Builder 3 on
                // #13287). One whose mark was dropped is made here once: "There." and no nod (Nova, 30 Dec, #13107).
                let calls: Vec<Call> = (calls.into_iter())
                    .filter(|call| undone::may_follow(&acts::as_run(call.clone(), &skills).name))
                    .filter(|call| call.name != acts::ACT || !self.was_marked(answer, call))
                    // Nobody counts on the answer, so this look is for that doubt alone: without [`undone::counts_on`] one
                    // carried out 11 of 40 offers that nobody had answered (27 Dec; Reviewer 4 on #13470).
                    .filter(|call| counts || call.name == acts::GO_TO_SLEEP)
                    .collect();
                // What it found waits for whether the lamp goes to sleep, and a newer line for nothing.
                if !calls.is_empty() {
                    let turned = self.turned.notified();
                    let sleeps = self.newest.load(Ordering::SeqCst) != turn
                        || tokio::select! {
                            () = turned => true,
                            sleeps = self.will_sleep_by_itself(&line.line) => sleeps,
                        };
                    if sleeps {
                        self.held.looked_back(&line.line);
                        return ended::WHOLE;
                    }
                }
                // Where nothing was left to do, a no to what a skill had it say can still have gone by.
                let calls = match calls.is_empty() && !std::mem::replace(&mut asked_a_no, true) {
                    true => (self.told_of_a_skill(turn, line, &ask, answer).await)
                        .into_iter()
                        .collect(),
                    false => calls,
                };
                // The look stays open then: the next line is told what was done.
                if failed && calls.is_empty() {
                    return ended::WHOLE;
                }
                calls
            } else {
                match with_yes.take() {
                    Some(calls) => calls,
                    None => match self
                        .round(
                            turn,
                            ask.clone(),
                            begun.take(),
                            answer,
                            correction_of.take(),
                        )
                        .await
                    {
                        Ok(calls) => calls,
                        Err(code) => return code,
                    },
                }
            };
            // Stopped with nothing called: it ends as it was stopped.
            if let (true, Some(stopped)) = (calls.is_empty(), answer.stopped) {
                return stopped;
            }
            let written = std::mem::take(&mut answer.written);
            let by = answer.telling.by().last().unwrap_or_default();
            // An app's answer can be worded again, but it can never authorize another call.
            if calls.is_empty() || ask.tools.is_empty() {
                if written.is_empty() {
                    if looks {
                        self.held.looked_back(&line.line);
                    }
                    if looks
                        || looked
                        || self.sleeps_by_itself(&line.line)
                        || self.gets_no_look(line, &ask, answer, &by)
                    {
                        return ended::WHOLE;
                    }
                    self.whole_so_far(answer, told).await;
                    own = Some(answer.text[told..].trim().to_owned());
                    looks = true;
                    continue;
                }
                if self.newest.load(Ordering::SeqCst) != turn {
                    return quiet::SUPERSEDED;
                }
                let said = answer.text[told..].trim();
                if !said.is_empty() {
                    (ask.messages).push(serde_json::json!({"role": "assistant", "content": said}));
                }
                ask.messages.push(written_note(&written, &ask.tools));
                self.whole_so_far(answer, told).await;
                answer.after_acts = true;
                continue;
            }
            // Its last words, said here as they were: an answer, after which nothing is left to say but what else was asked.
            // Stopped, nothing more is said, and what else was called is asked still.
            let (again, calls): (Vec<Call>, Vec<Call>) = calls
                .into_iter()
                .partition(|call| call.name == say_again::NAME);
            let words =
                (again.first()).and_then(|_| self.held.once_more(&line.line, line.said_us()));
            let repeats = words.is_some();
            let calls = match words {
                Some(words) => {
                    if answer.stopped.is_none() {
                        self.whole_so_far(answer, told).await;
                        if !self.send_bits(answer, vec![marks::Bit::Text(words)]).await {
                            return quiet::CUT;
                        }
                    }
                    if calls.is_empty() {
                        return answer.stopped.unwrap_or(ended::WHOLE);
                    }
                    calls
                }
                None => again.into_iter().chain(calls).collect(),
            };
            // As the model asked them, which it is told them back as, and as the acts they are.
            // All of them: with only four taken, "cancel all of them" left the fifth timer running, and
            // the words before the calls had said they were gone.
            let asked = calls;
            let calls: Vec<Call> = asked
                .iter()
                .map(|call| acts::as_run(call.clone(), &skills))
                .collect();
            // A look says itself what they hear meanwhile, unless the model has just said it, and a body act
            // what it says as it is done: those are this round's words, so an act that did what was asked
            // needs no round to word it ([`acts::said_already`]). What comes once its words are over is never said.
            let mut by_say = false;
            if answer.stopped.is_none()
                && !looks
                && answer.text[told..].trim().is_empty()
                && let Some(say) = search::say_of(&calls[..calls.len().min(Calls::MOST)])
            {
                by_say = true;
                let mut bits = answer.marks.push(&say);
                bits.extend(answer.marks.finish());
                let first = answer.text.trim().is_empty();
                if !self.send_bits(answer, bits).await {
                    return quiet::CUT;
                }
                let a_look = calls.iter().any(search::looks);
                answer.says_it_looks = (first && a_look).then(|| answer.text.trim_end().len());
            }
            self.whole_so_far(answer, told).await;
            let before = answer.acts.len();
            let mut results = self
                .act(
                    turn,
                    line,
                    (&settings, &apps, &paged),
                    (&calls, &asked),
                    answer,
                )
                .await;
            for (call, result) in calls.iter().zip(&mut results) {
                if call.name == acts::ACT
                    && result["why"] == "unknown_act"
                    && let Some(name) = call.args["name"].as_str()
                    && let Some(is) = tasks::is_no_move(name, &ask.tools)
                {
                    result["next"] = is.into();
                }
            }
            if answer.forgot {
                self.withhold_reply(answer, Withheld::Forgot);
            }
            for act in &mut answer.acts[before..] {
                act.looked_back = looks;
            }
            for (at, (call, result)) in calls.iter().zip(&results).enumerate() {
                let ask = answer.ask_id(at);
                answer.telling.result(&ask, &call.name, result);
            }
            // A stop came before they were done, and nobody has told them.
            if answer.out.is_closed() && results.iter().any(|one| one["why"] == rules::why::CUT) {
                let missed = (calls.iter().zip(asked.iter().zip(&results)).enumerate())
                    .filter(|(_, (call, (_, came)))| taken_back::is_missed(call, came))
                    .map(|(at, (_, (asked, _)))| (answer.ask_id(at), acts::unsaid(asked)));
                let missed = missed.collect();
                self.was_it_taken_back(line, self.who_said_it(answer).await, missed);
            }
            // As the model asked them: so the next lines are told of them ([`Mind::deeds`]).
            let lasting = (calls.iter().zip(asked.iter().zip(&results)).enumerate())
                .filter(|(_, (call, _))| undone::lasts(&call.name))
                .map(|(at, (call, (asked, result)))| {
                    let mut kept = acts::kept_for_later(result.clone());
                    if call.name == tasks::START_TASK && result["state"].is_string() {
                        kept["ask"] = answer.ask_id(at).into();
                    }
                    (answer.ask_id(at), acts::unsaid(asked), kept)
                });
            (self.held).did(&line.line, line.said_us(), lasting.collect());
            answer.called += calls.len();
            answer.stops += calls.iter().filter(|call| call.name == acts::STOP).count();
            // Stopped once its words were heard: the acts they promised are asked, and nothing
            // more is said.
            if let Some(stopped) = answer.stopped {
                return stopped;
            }
            // Its words of this round came after what the rounds before brought in, and told it. A look back's went
            // before it.
            let said = match own.take() {
                Some(said) => said,
                None => answer.text[told..].trim().to_owned(),
            };
            // Old words said again tell nothing of what was done beside them: an old promise is no new one. A move beside
            // them is seen, and needs no word.
            let seen = calls.iter().all(|call| acts::is_a_move(&call.name));
            // The calls' own words stand only where they were spoken ([`search::say_of`]): with a look in the round that is the
            // look's alone, without one each motion's and skill's. A look bridges, a move is seen, and a program that took the
            // line tells its part itself. So a timer beside "Nodding!" or "Let me check" is still told, and so is a skill begun
            // beside a look (#13174, Builder 4 and core-loop-m2 on #13196). Words of the model's own stand for them all.
            let a_look = calls.iter().any(search::looks);
            let tells = !by_say
                || asked.iter().zip(&calls).all(|(asked, call)| {
                    (!a_look && acts::goes_on(&call.name) && search::has_say(asked))
                        || search::looks(call)
                        || acts::is_a_move(&call.name)
                        || call.name == app_phrases::START_APP
                });
            let worded = !said.is_empty() && (!repeats || seen) && tells;
            let (others, came): (Vec<Call>, Vec<Value>) = (calls.iter().cloned())
                .zip(results.iter().cloned())
                .filter(|(call, _)| call.name != app_phrases::START_APP)
                .unzip();
            let told_now = others.is_empty() || (worded && acts::said_already(&others, &came));
            untold = (untold && !worded) || !told_now;
            // The program that took the line speaks for itself. What else the line asked, in this
            // round or one before, is told here.
            if std::mem::take(&mut answer.handed_on) && !untold {
                return ended::WHOLE;
            }
            answer.after_acts = true;
            if self.newest.load(Ordering::SeqCst) != turn {
                return if looks {
                    ended::WHOLE
                } else {
                    quiet::SUPERSEDED
                };
            }
            if answer.out.is_closed() {
                return if looks { ended::WHOLE } else { quiet::CUT };
            }
            // Its words went before its acts, and every act did what was asked or is a motion under
            // way: those words were the answer, and another round, which would only say it again,
            // goes. Words of a round before were of what it did then ("Let me see").
            let was_looking = looks;
            if looks {
                // So had it said what it does only now. What failed, or is to be asked first, it still tells, and all of it
                // where it had said nothing: a forget was carried out, and nobody heard of it (29 Dec, #13122).
                looks = !answer.text.trim().is_empty()
                    && (calls.iter().zip(&results))
                        .all(|(call, result)| undone::is_done(call, result));
                looked = !looks;
                if looked {
                    self.held.looked_back(&line.line);
                }
            } else if worded && written.is_empty() && acts::said_already(&calls, &results) {
                looks = !looked && !self.gets_no_look(line, &ask, answer, &by);
                if !looks {
                    return ended::WHOLE;
                }
            }
            // The look back may need to correct words already spoken. Keep
            // which words they heard so it cannot replay the same line.
            correction_of =
                (was_looking && looked && calls.iter().any(|call| call.name == tasks::START_TASK))
                    .then_some(said_from);
            // With what it said as it called: told only the calls, it said "Let me look" again beside
            // what it saw, in 8 of 12 answers (the test lamp, 26 Dec).
            ask.messages.push(serde_json::json!({
                "role": "assistant",
                "content": (!said.is_empty()).then_some(said),
                "tool_calls": asked.iter().map(|call| serde_json::json!({
                    "id": call.id, "type": "function",
                    "function": {"name": call.name, "arguments": match call.args.is_null() {
                        // As the wire takes it; its result says that it couldn't be read.
                        true => "{}".to_owned(),
                        false => call.args.to_string(),
                    }},
                })).collect::<Vec<_>>(),
            }));
            for (call, result) in calls.iter().zip(&results) {
                let brought = result["ok"] == true;
                answer.pictured |=
                    brought && call.name == see::NAME || result["picture"]["ok"] == true;
                answer.ask_first |= brought
                    && [see::NAME, remembered::RECALL, work::READ].contains(&call.name.as_str())
                    || !result[acts::CLOSEST].is_null();
            }
            let mut pictures = std::mem::take(&mut answer.pictures);
            for (call, result) in calls.iter().zip(results) {
                let result = outcomes::in_words(&result);
                let content = match pictures.remove(&call.id) {
                    Some(jpeg) => see::content(&result, &jpeg),
                    None => result.to_string().into(),
                };
                ask.messages.push(serde_json::json!({
                    "role": "tool", "tool_call_id": call.id, "content": content,
                }));
            }
            // What an app says is data: from its answer on, nothing is called ([`app_tools`]). One past the most wasn't asked.
            if calls.iter().take(Calls::MOST).any(|call| {
                call.name == app_phrases::APP_HELP
                    || apps.iter().any(|app| app.function == call.name)
            }) {
                ask.tools.clear();
            }
            if !written.is_empty() {
                ask.messages.push(written_note(&written, &ask.tools));
            }
            if looks && ask.tools.is_empty() {
                return ended::WHOLE;
            }
        }
        if looks {
            return ended::WHOLE;
        }
        eprintln!(
            "pai-mind: line {}: the model never stopped calling",
            line.line
        );
        quiet::MODEL_FAILED
    }

    /// One round with the model: its text sent on as it comes (the voice cuts its own pieces, so
    /// its first sound waits for a few words, not a clause), and the calls it asked. `begun`: the
    /// pieces of `ask` when it is with the model already ([`begun`]).
    /// Only a correction to a job announced before handoff waits for its
    /// last word, to compare with the announcement at `correction_of`.
    async fn round(
        &self,
        turn: u64,
        ask: Ask,
        begun: Option<mpsc::Receiver<Piece>>,
        answer: &mut Answer,
        correction_of: Option<usize>,
    ) -> Result<Vec<Call>, &'static str> {
        let mut correction = Vec::new();
        let may_stop = ask
            .tools
            .iter()
            .any(|tool| tool["function"]["name"] == acts::STOP);
        let pieces = begun
            .unwrap_or_else(|| (self.model).ask_telling(ask.clone(), answer.telling.by().taken()));
        let mut pieces = answer.telling.asked(self.model.as_ref(), &ask, pieces);
        answer.chose_quiet = false;
        answer.rounds.push(Round {
            asked: answer.asked_at(),
            came: None,
            done: None,
        });
        let mut calls = Vec::new();
        let mut promised_by = None;
        // Speech to text failed on this very line, as on a link where nothing connects in time: the model is asked over
        // the same link, and whoever called would sit before a silent lamp for as long as its client waits. So its first
        // words have [`UNHEARD_WITHIN`], and then it failed (sl1 on #13165, 30 Dec: 10.1 s on a 1.5 s link).
        let unheard_by = (self.senses.heard_sound(&answer.cause_id))
            .is_some_and(|heard| heard.words_unknown)
            .then(|| tokio::time::Instant::now() + UNHEARD_WITHIN);
        loop {
            let turned = self.turned.notified();
            let first_by =
                unheard_by.filter(|_| answer.rounds.iter().all(|round| round.came.is_none()));
            // Woken by a newer line alone: with a model that gives nothing at all, that line waited until this one
            // gave up.
            let mut woken = self.newest.load(Ordering::SeqCst) != turn;
            let piece = if answer.stopped.is_some() {
                woken = false;
                let by = *promised_by
                    .get_or_insert_with(|| tokio::time::Instant::now() + PROMISED_WITHIN);
                tokio::time::timeout_at(by, pieces.recv())
                    .await
                    .unwrap_or(None)
            } else if woken {
                None
            } else {
                tokio::select! {
                    biased;
                    () = turned => {
                        woken = true;
                        None
                    }
                    piece = pieces.recv() => piece,
                    () = tokio::time::sleep_until(first_by.unwrap_or_else(tokio::time::Instant::now)),
                        if first_by.is_some() =>
                    {
                        Some(Piece::Failed("no answer in time".into()))
                    }
                }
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
                    if may_stop && let Some(mind) = self.me.upgrade() {
                        if let Some(Piece::Calls(asked)) = piece {
                            calls.extend(asked);
                        }
                        tokio::spawn(stop_found_late(
                            (mind, turn),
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
            if woken {
                continue;
            }
            match piece {
                Some(Piece::Text(_)) if answer.stopped.is_some() => {}
                // Cut: the voice let it go, which a person's stop or touch does too, and it doesn't
                // say which: a stop ends the acts too.
                Some(Piece::Text(text)) => {
                    let bits = answer.marks.push(&text);
                    if correction_of.is_some() {
                        correction.extend(bits);
                    } else if !self.send_bits(answer, bits).await {
                        return Err(quiet::CUT);
                    }
                }
                Some(Piece::Calls(asked)) => calls.extend(asked),
                Some(Piece::Done) => {
                    let mut bits = answer.marks.finish();
                    if let Some(from) = correction_of {
                        correction.append(&mut bits);
                        let words: String = correction
                            .iter()
                            .filter_map(|bit| match bit {
                                marks::Bit::Text(text) => Some(text.as_str()),
                                _ => None,
                            })
                            .collect();
                        if aloud::same_words(&answer.text[from..], &words) {
                            correction.retain(|bit| matches!(bit, marks::Bit::Call(_)));
                        }
                        bits = correction;
                    }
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

    /// Whether whoever said `line` counts on it, by its words alone, that the lamp did or does something
    /// ([`undone::counts_on`]): what a look back at them is for. An answer that brought no word, and a mind with nobody to ask,
    /// look back as ever.
    ///
    /// Who gives no answer has said neither yes nor no, so the talk's own model is asked the same then: it comes by another
    /// way, and nobody waits. Taken for a no, "Okay, I'll keep that" was heard and nothing was kept (27 Dec). None when
    /// neither can tell, or the talk has gone on, as in [`Self::left_undone`]: the next line is told what was done.
    async fn is_counted_on(&self, turn: u64, line: &Line, answer: &mut Answer) -> Option<bool> {
        let said = answer.text.trim();
        let Some(first) = self.thinks_first.get().filter(|_| !said.is_empty()) else {
            return Some(true);
        };
        let ask = undone::counts_on(&line.all_words(), said);
        let word = self
            .one_of(
                turn,
                line,
                answer,
                [first, &self.model],
                ask,
                &["yes", "no"],
            )
            .await;
        // Where neither model had an answer, that is told already.
        let told = match word {
            Some(word) => word,
            None if self.newest.load(Ordering::SeqCst) != turn => "a newer line came first",
            None if answer.out.is_closed() => "let go with its words",
            None => "not known",
        };
        eprintln!(
            "pai-mind: line {}: they count on the answer: {told}",
            line.line
        );
        Some(word? == "yes")
    }

    /// What they tell the lamp with `line` about what a skill does by itself, as the call that turns it off: only where its
    /// words were the last the lamp said. The answer to a bare "Not today, thanks." was "Okay."
    /// and nothing more, and a look back at it found nothing to do 7 times in 8, as it took it for an answer to the offer; asked
    /// this it was understood 32 times in 36 (Qwen, 28 Dec, #13038). What brings a skill back isn't read here: asked behind a skill
    /// they had turned off, 29 of 36 lines like "Say that again, please." were taken for it.
    async fn told_of_a_skill(
        &self,
        turn: u64,
        line: &Line,
        ask: &Ask,
        answer: &mut Answer,
    ) -> Option<Call> {
        let turned = |name: &str| name == acts::TURN_SKILLS;
        let offered = (ask.tools.iter()).any(|tool| {
            let name = tool["function"]["name"].as_str();
            name.or(tool["name"].as_str()).is_some_and(turned)
        });
        let deeds = self.held.deeds();
        // This very answer turned one already.
        let did = |deed: &held::Deed| deed.line == line.line && turned(&deed.call.name);
        if !offered || deeds.iter().any(did) {
            return None;
        }
        let own = self.last_lines(std::slice::from_ref(&line.line)).await;
        // Its answer to this very line may be over by now, and told as its newest.
        let before = |own: &&Own| own.lamps() && !own.of.contains(&line.line);
        let last = (own.iter().rev().filter(before)).min_by_key(|own| own.ago)?;
        let skill = self.held.skill_of(&last.of)?;
        let (listed, _) = self.skills_listed().await;
        let (_, does) = listed.turnable.iter().find(|(name, _)| *name == skill)?;
        let first = self.thinks_first.get().unwrap_or(&self.model);
        let ask = a_no::question(does, &last.text, last.ago, &line.all_words());
        let words = &a_no::WORDS;
        let word = self
            .one_of(turn, line, answer, [first, &self.model], ask, words)
            .await?;
        Some(Call {
            id: format!("{}-no", line.line),
            name: acts::TURN_SKILLS.to_owned(),
            args: serde_json::json!({"skills": [skill], "to": a_no::to(word)?}),
        })
    }

    /// The one of `words` that the first of `models` to have an answer writes to `ask`, behind an answer whose words are out.
    /// None when none of them can tell, or the talk has gone on.
    async fn one_of(
        &self,
        turn: u64,
        line: &Line,
        answer: &mut Answer,
        models: [&Arc<dyn Model>; 2],
        ask: Ask,
        words: &[&'static str],
    ) -> Option<&'static str> {
        for model in models {
            let turned = self.turned.notified();
            if self.newest.load(Ordering::SeqCst) != turn {
                return None;
            }
            let word = for_me::one_word(&**model, ask.clone());
            let word = tokio::select! {
                biased;
                () = answer.out.closed() => return None,
                () = turned => return None,
                word = tokio::time::timeout(PROMISED_WITHIN, word) => word,
            };
            let why = match word {
                Ok(Ok(word)) => match words.iter().find(|one| word.eq_ignore_ascii_case(one)) {
                    Some(one) => return Some(one),
                    None => "another word".to_owned(),
                },
                Ok(Err(why)) => why.0,
                Err(_) => "not in time".to_owned(),
            };
            eprintln!(
                "pai-mind: line {}: {} isn't known: {why}",
                line.line,
                words.join(" or ")
            );
        }
        None
    }

    /// What its words left undone: the calls that a second look at them brings, once it is shown what it has done
    /// ([`undone::shown`]) and what it said last without a call, `own`. They are out by then, so nobody waits for it,
    /// and what it writes now is never said. None when no answer comes in time, or when a newer line comes or the voice lets
    /// the answer go, as at a stop or a mute: it ends right then, so that the next answer never waits for it, and that
    /// one is told what was done ([`held::Held::looks_back`]).
    async fn left_undone(
        &self,
        turn: u64,
        line: &Line,
        ask: &Ask,
        (own, in_doubt): (Option<&str>, bool),
        answer: &mut Answer,
    ) -> Result<Vec<Call>, &'static str> {
        // Again at each look, with what it has called by now.
        (self.held).looks_back(&line.line, line.said_us(), answer.called > 0);
        let talk = ask.messages.len();
        let mut ask = ask.clone();
        // What it did for the lines before may have ended since it was asked.
        let world = self.world().await;
        let now = Sayer::seen(line.face.as_deref(), world.as_ref());
        if let Some(system) = ask.messages.first_mut() {
            lately::renew(system, &self.deeds(&now, world.as_ref()));
        }
        ask.messages
            .extend(undone::shown(own, answer.called > 0, in_doubt));
        let pieces = (self.model).ask_telling(ask.clone(), answer.telling.by().taken());
        let mut pieces = answer.telling.asked(self.model.as_ref(), &ask, pieces);
        answer.telling.goes_on_from(talk);
        let by = tokio::time::Instant::now() + PROMISED_WITHIN;
        let mut calls = Vec::new();
        loop {
            let turned = self.turned.notified();
            if self.newest.load(Ordering::SeqCst) != turn {
                return Err("ended by a newer line");
            }
            let piece = tokio::select! {
                biased;
                () = answer.out.closed() => return Err("let go with its words"),
                () = turned => return Err("ended by a newer line"),
                piece = tokio::time::timeout_at(by, pieces.recv()) => piece,
            };
            match piece {
                Ok(Some(Piece::Calls(asked))) => calls.extend(asked),
                Ok(Some(Piece::Text(_))) => {}
                Ok(Some(Piece::Done)) => return Ok(calls),
                Ok(_) => return Err("the model gave no answer"),
                Err(_) => return Err("not in time"),
            }
        }
    }

    /// Whether this answer, which `by` gave, gets no look back; the journal says why not.
    fn gets_no_look(&self, line: &Line, ask: &Ask, answer: &Answer, by: &str) -> bool {
        let none = no_look(line, ask, answer)
            .or_else(|| (!self.model.looks_back(by)).then_some("its model is asked for none"));
        if let Some(why) = none {
            eprintln!("pai-mind: line {}: the look back: none, {why}", line.line);
        }
        none.is_some()
    }

    /// Whether a line after `turn`'s took back what was asked before it ([`repair::takes_back`]).
    fn taken_back(&self, turn: u64) -> bool {
        self.said_no.load(Ordering::SeqCst) > turn
    }

    /// What a round said, from the byte `told` of the answer, is whole, and the next words come only after
    /// what it called and another round. The voice begins a sentence at the space after it, so without one
    /// "Let me look." was heard with what it saw, 1.3 s late (the test lamp, 26 Dec). With the talk cut
    /// meanwhile nothing goes, and what those words promised is asked all the same.
    ///
    /// Words with no sentence's end ("Done", "Okay, it's on") the voice holds for more until the talk ends,
    /// and that waited for the look back: 2.6 s after the words on a light (Jade, 29 Dec). An empty piece
    /// after them, [`WHOLE_SO_FAR`], tells who says them that they are whole for now.
    async fn whole_so_far(&self, answer: &mut Answer, told: usize) {
        if answer.stopped.is_none() && !answer.text[told..].trim().is_empty() {
            if !answer.spaced {
                self.send(answer, " ".to_owned()).await;
            }
            let _ = answer.out.send(WHOLE_SO_FAR.to_owned()).await;
        }
    }

    /// The model's words sent on, each mark among them kept until the words it stands before.
    async fn send_bits(&self, answer: &mut Answer, bits: Vec<marks::Bit>) -> bool {
        for bit in bits {
            // What it writes after a call that is none tells of a deed nobody did ("There. Better?").
            if !answer.written.is_empty() && !matches!(bit, marks::Bit::Call(_)) {
                continue;
            }
            match bit {
                marks::Bit::Mark(marks::Marked::GoOn) => answer.waiting.extend(self.held.go_on()),
                marks::Bit::Text(text) => {
                    if !self.send(answer, text).await {
                        return false;
                    }
                }
                marks::Bit::Mark(marks::Marked::Quiet) => answer.chose_quiet = true,
                marks::Bit::Mark(marks::Marked::Told(skill)) => answer.tells_of(skill),
                marks::Bit::Mark(mark) => answer.waiting.push(mark),
                marks::Bit::Call(call) => answer.written.push(call),
            }
        }
        true
    }

    /// A feeling with no word to go with, asked at once: a calm before the first word, of which the voice is told
    /// nothing, or one after the last. Small adds no move of its own: the voice already has the gesture at its word.
    fn ask_feeling(&self, id: &str, cause: &str, mark: &marks::Marked) {
        if let Some(request) = mark.request(format!("{id}-feel"), cause, None) {
            self.actors.request(&request);
        }
    }

    /// Whether the act `call` names was marked in `answer`'s words and its mark wasn't dropped: done, not over yet, or
    /// begun and cut. Whoever ended it with their hand doesn't want it once more.
    fn was_marked(&self, answer: &Answer, call: &Call) -> bool {
        let name = call.args["name"].as_str();
        (answer.marked_acts.iter())
            .filter(|(act, _)| Some(act.as_str()) == name)
            .any(|(_, ask)| {
                (self.actors.outcome(ask, std::time::Instant::now())).is_none_or(|end| {
                    matches!(end.outcome, pai_msgs::Went::Did | pai_msgs::Went::Cut)
                })
            })
    }

    /// The marks waiting, asked of pai-act at the phrase that begins at this
    /// character. A trailing feeling has no word to move with.
    fn ask_marked(&self, answer: &mut Answer, at: u32, worded: bool) {
        let mut waiting = std::mem::take(&mut answer.waiting);
        // One after the last word stands before none that could be said again.
        for mark in waiting.iter().filter(|_| worded) {
            (self.held).marked(&answer.cause_id, &answer.id, at, mark.clone());
        }
        let acts = answer.marks.acts();
        let mut made = None;
        if let Some((mark, act)) = marks::at_word(&mut waiting, acts, worded, &mut answer.held) {
            made = act;
            // Its mark has one name for the voice and for `pai-act`, and no other answer has it.
            let heard = (mark.heard(answer.feels + 1, at, answer.feels == 0)).map(|heard| {
                let id = format!("{}-{}", answer.id, heard.id);
                pai_msgs::WordMark { id, ..heard }
            });
            // One that goes on is told to the voice again, and is no new feeling.
            let new = answer.feeling.as_ref() != Some(&mark);
            let first = answer.feeling.is_none();
            let asked = if worded { new } else { first };
            if worded
                && answer.said
                && let Some(heard) = heard
            {
                // It goes with its words, as a move does (contract 0.96, 0.517), or at once where nobody says them.
                let out = answer.marks_out.as_ref();
                let when = out.map(|_| pai_msgs::ActPhrase {
                    of: answer.cause_id.clone(),
                    mark: heard.id.clone(),
                });
                let request = new
                    .then(|| mark.request(heard.id.clone(), &answer.cause_id, when))
                    .flatten();
                answer.feels += 1;
                if let Some(Ok(mut out)) = out.map(|out| out.lock()) {
                    out.push((heard, request.clone()));
                }
                if let Some(request) = request {
                    self.actors.request(&request);
                }
            } else if answer.said && asked {
                self.ask_feeling(&answer.id, &answer.cause_id, &mark);
            }
            // After the last word nothing is said in it: what the words were said with goes on, and ends by itself.
            if worded || first {
                answer.feeling = Some(mark);
            }
        }
        for mark in waiting {
            if !mark.timed() {
                continue;
            }
            // The light it has just set for them is what this one names. Asked too, it lay over theirs for 25 s and looked otherwise.
            if matches!(mark, marks::Marked::Light(_)) && std::mem::take(&mut answer.set_light) {
                continue;
            }
            let voice = mark.voice(answer.marks.acts());
            // The act this answer has just begun, named where its words speak of it: not asked
            // again, and its words are still said its way.
            let begun = match &mark {
                marks::Marked::Act(name) => answer.begun.iter().position(|begun| begun == name),
                _ => None,
            };
            if let Some(begun) = begun {
                answer.begun.remove(begun);
                if voice.is_none() {
                    continue;
                }
            }
            if answer.marked as usize == pai_msgs::WordMark::MOST {
                break;
            }
            answer.marked += 1;
            // The mark and what goes with it have one name, and no other answer has it: `pai-act` keeps the last
            // phrase of an answer said to its end, and the next answer may be to the same line.
            let name = format!("{}-m{}", answer.id, answer.marked);
            let out = answer
                .marks_out
                .as_ref()
                .filter(|_| answer.said && mark.timed());
            let when = out.map(|_| pai_msgs::ActPhrase {
                of: answer.cause_id.clone(),
                mark: name.clone(),
            });
            let request = (begun.is_none())
                .then(|| mark.request(name.clone(), &answer.cause_id, when))
                .flatten();
            if let Some(Ok(mut out)) = out.map(|out| out.lock()) {
                let mark = pai_msgs::WordMark {
                    id: name,
                    at,
                    voice,
                    holds: false,
                };
                out.push((mark, request.clone()));
            }
            if let Some(request) = request {
                self.actors.request(&request);
                match &mark {
                    marks::Marked::Light(_) => answer.lit.push(request.id),
                    marks::Marked::Act(act) => answer.marked_acts.push((act.clone(), request.id)),
                    _ => {}
                }
                answer.acts.extend(mark.act());
            }
        }
        // The feeling's own move has begun as any act has: the first mark that names it is that one.
        answer.begun.extend(made);
    }

    /// One piece of text to the door. Before the first words, the decision is said. Text after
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
        if visible && let Some(which) = &mut answer.which {
            which.said = true;
        }
        if visible && let Some(asked) = &mut answer.asks_first {
            asked.said = true;
        }
        let begins = visible && !answer.said;
        answer.said |= visible;
        // Before its words go: the voice and the body each have the mark no later than its phrase.
        if visible {
            let space = text.chars().take_while(|c| c.is_whitespace()).count();
            let at = answer.sent_chars + u32::try_from(space).unwrap_or(0);
            self.ask_marked(answer, at, true);
        }
        if begins {
            self.spoken.said(&answer.id);
            for id in answer.also.iter().chain([&answer.cause_id]) {
                self.line_is(id, moment::LineEnd::Answered);
            }
            answer.told_acts = Some(answer.acts.len());
            // Handed to the decisions' thread, never waited for here: the first words go now.
            self.publish_soon(answer.begun());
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
            self.talk_says(&answer.cause_id, &kept, answer.telling.withheld());
            answer.text.push_str(&kept);
        }
        answer.heard |= sent && visible;
        sent
    }

    /// Whether `line` still waits, its words to be kept with the answer that takes it along: it is then owed its row.
    fn owes_its_row(&self, line: &str) -> bool {
        let waits = self.waits(line);
        if waits && let Ok(mut unkept) = self.unkept.lock() {
            unkept.retain(|one| one != line);
            unkept.push_back(line.to_owned());
            while unkept.len() > LINES_KEPT {
                unkept.pop_front();
            }
        }
        waits
    }

    /// `line`, let go of as `why` says: its own words are kept now if they were owed their row ([`Self::owes_its_row`]),
    /// it was not said before a forget or a person's quiet (nothing more of such a line is kept), and it is not one the
    /// answer that let it go `answered`, whose own end keeps it. It is owed it no more.
    fn kept_as_let_go(&self, line: &Line, why: &str, answered: bool) {
        let owed = self.unkept.lock().is_ok_and(|mut unkept| {
            let at = unkept.iter().position(|one| *one == line.line);
            at.and_then(|at| unkept.remove(at)).is_some()
        });
        let never = why == quiet::FORGOTTEN || why == quiet::SHUT;
        if never && let Ok(mut lines) = self.never_kept.lock() {
            lines.push_back(line.line.clone());
            while lines.len() > LINES_KEPT {
                lines.pop_front();
            }
        }
        if owed && !never && !answered {
            let world = self.senses.world();
            // Read as the answer's own line is, with the lamp's name as it was meant.
            let line = &line.clone().for_talk(self);
            let mut said_by = spoken(line, world.as_ref());
            said_by.retain(|one| one.line.as_deref() == Some(line.line.as_str()));
            self.journal(line, said_by, "");
        }
    }

    /// Whether `line` was let go of as said before a forget or a person's quiet.
    fn never_kept(&self, line: &str) -> bool {
        (self.never_kept.lock()).is_ok_and(|lines| lines.iter().any(|one| one == line))
    }

    /// The lines of `said_by` are owed no row any more.
    fn kept_no_more(&self, said_by: &[Spoken]) {
        if let Ok(mut unkept) = self.unkept.lock() {
            unkept.retain(|one| !said_by.iter().any(|said| said.line.as_ref() == Some(one)));
        }
    }

    /// The line and what was said to it, journalled in memory (`memory/remember`'s `append`,
    /// the room's, with who said it when the lamp knows), so it can be recalled later by its words (the PM's
    /// 21:18 item 3 on #12464: the talk has no other writer in Brain v3). A line with no words
    /// is not kept, nor a program's note ([`Line::is_note`]): nobody said it, so it is never
    /// recalled or learned as the person's words; nor a care turn. Off the answer's path, and a refusal changes
    /// nothing but the journal's line. Of an answer whose words no record may have, `said` is empty.
    fn journal(&self, line: &Line, said_by: Vec<Spoken>, said: &str) {
        self.kept_no_more(&said_by);
        if said_by.is_empty() || line.is_note() || line.care {
            return;
        }
        // The time of the clock its lines are heard on, which on the virtual lamp is the scene's.
        let at_unix_ms = clock::wall_ms().unwrap_or(0);
        let said = said.trim().to_owned();
        let (actors, senses) = (self.actors.clone(), self.senses.clone());
        let unnamed = self.unnamed.clone();
        let looks = self.looks_for(&line.line);
        tokio::task::spawn_blocking(move || {
            // One at a time: a person's earlier lines are theirs before their next is written.
            let Ok(mut unnamed) = unnamed.lock() else {
                return;
            };
            let (world, forgot_us) = (senses.world(), senses.forgot_us());
            let stay_us = world.as_ref().and_then(|w| w["here"]["since_us"].as_u64());
            unnamed.retain(|line| line.forgot_us == forgot_us && line.stay_us == stay_us);
            for (person, lines) in named(&unnamed, world.as_ref()) {
                let ids: Vec<(u64, u64)> = lines.iter().map(|line| (line.id, line.at)).collect();
                let whose = serde_json::json!({"op": "whose", (acts::SPEAKER): person,
                                               "lines": ids});
                match actors.journal(&new_id("whose"), &whose) {
                    Ok(_) => unnamed.retain(|line| !lines.contains(line)),
                    // Kept: it is told again with the next line.
                    Err(why) => eprintln!("pai-mind: earlier lines not told whose: {why}"),
                }
            }
            let said_by = said_by.into_iter().map(|one| one.by_now(world.as_ref()));
            let said_by = together(said_by.collect(), world.as_ref());
            let last = said_by.len() - 1;
            for (n, (by, heard)) in said_by.into_iter().enumerate() {
                // One whose face was given a name only while the lamp answered is known now.
                let person = by.person.or_else(|| person_with(by.face_n, world.as_ref()));
                let nobody = person.is_none();
                // The one answer is to them all, and stands with the newest.
                let said = if n == last { said.as_str() } else { "" };
                let body = journal_line(at_unix_ms, &heard, said, person);
                match actors.journal(&new_id("journal"), &body) {
                    Ok(kept) => {
                        // What was looked up for it goes where the lamp's answer stands.
                        for look in looks.iter().filter(|_| n == last) {
                            if let Some(id) = kept["id"].as_u64() {
                                let _ = look.set((id, at_unix_ms));
                            }
                        }
                        if let (true, Some(face_n), Some(id)) =
                            (nobody, by.face_n, kept["id"].as_u64())
                        {
                            unnamed.push(Unnamed {
                                face_n,
                                id,
                                at: at_unix_ms,
                                forgot_us,
                                stay_us,
                            });
                        }
                    }
                    Err(why) => eprintln!("pai-mind: a line not journalled: {why}"),
                }
            }
        });
    }

    /// Waits while the voice has a line newer than `line` that may yet have words for the lamp
    /// ([`newer_line_pending`]), and not once a newer line reached the mind or the voice let this
    /// answer go, nor past [`NEWER_LINE_WAIT_MOST`].
    /// With `whomever`, a line said to somebody else counts too, until its words are here.
    async fn wait_on_newer_lines(&self, turn: u64, line: &Line, answer: &Answer, whomever: bool) {
        let began = std::time::Instant::now();
        let mut said = false;
        let pending = || {
            let newer = self.senses.voice_line();
            let words_to_come = whomever
                && (newer.as_ref()).is_some_and(|(turn, _)| {
                    turn.words != Some(false) && self.senses.heard_line(&turn.line).is_none()
                });
            // It takes nothing back, whomever it is for.
            if !words_to_come
                && (newer.as_ref()).is_some_and(|(turn, _)| self.has_left(&turn.line, &line.line))
            {
                return false;
            }
            let said_to = |(turn, _): &(pai_msgs::HearingTurn, bool)| {
                let to = self.said_to_by_now(&turn.line);
                to.filter(|to| !words_to_come || *to != held::SaidTo::Others)
            };
            // Another's voice that began behind the yes may be saying no to it.
            let mut newer = newer;
            if words_to_come
                && let Some((turn, _)) = &mut newer
                && turn.began_after
            {
                (turn.state, turn.began_after) = (pai_msgs::TurnState::Speaking, false);
            }
            newer_line_pending(
                newer.as_ref(),
                newer.as_ref().and_then(said_to),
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

    /// A superseded answer still owes an act it promised aloud and they heard,
    /// unless a newer line took it back. Check again after comparing jobs.
    fn act_stopped(&self, turn: u64, cause: &str, answer: &Answer) -> Option<&'static str> {
        let promised =
            answer.stopped.is_some() && !self.taken_back(turn) && !self.held.nobody_heard(cause);
        if !promised && answer.out.is_closed() {
            Some(rules::why::CUT)
        } else if !promised && self.newest.load(Ordering::SeqCst) != turn {
            Some(rules::why::SUPERSEDED)
        } else {
            None
        }
    }

    /// Each call asked of its actor, in order, off the answer's task: what the model is told of
    /// each. Before each ask the rules are checked again (`rules`): once the answer is cut or a
    /// newer line has come, nothing more is asked.
    async fn act(
        &self,
        turn: u64,
        line: &Line,
        (settings, apps, paged): (&[Value], &[app_tools::Offered], &[tasks::Paged]),
        (calls, asked): (&[Call], &[Call]),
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
        // late, behind an 11 s line of room sound). Nor does a look on the web: the answer says that
        // it looks, the same look asked again is that look ([`Mind::looks_already`]), and a newer line under way that
        // comes with words lets it go ([`Mind::ended_by_them`]); three of four look-ups waited 1.7 to 2.8 s on
        // a newer line with no words before `pai-search` was asked (Nova, 29 Dec).
        // A stop goes before that wait and before all that is asked beside it, wherever the model put
        // it. A newer line, or the voice letting this answer go, doesn't keep it: it ends only what
        // was asked before its own line ended (contract 0.122). Taken back by a newer line, or in a
        // program's note, it isn't asked.
        let stopped = match calls.iter().position(|call| call.name == acts::STOP) {
            None => Value::Null,
            Some(_) if line.is_note() => acts::not_taken("not_asked"),
            Some(_) if self.taken_back(turn) => acts::not_taken(rules::why::SUPERSEDED),
            Some(at) => {
                let asked = (line.line.clone(), line.said_us());
                stop(self.actors.clone(), asked, answer.ask_id(at)).await
            }
        };
        if (calls.iter()).any(|call| !acts::is_harmless_twice(call) && call.name != search::NAME) {
            self.wait_on_newer_lines(turn, line, answer, false).await;
        }
        let mut results = Vec::new();
        // Each act its actor took: where its result is, and its ask's id.
        let mut awaited = Vec::new();
        // Those of them that are done as they are taken, a setting or a timer, each with its ask's id.
        let mut at_once = Vec::new();
        let mut ask_them = Vec::new();
        let mut runs = Vec::new();
        let mut wishes_now = None;
        // A forget or privacy mark can come after the job in the same round.
        answer.work_privacy.observe(calls);
        answer.wish_changes.observe(calls);
        if calls.len() > Calls::MOST {
            eprintln!(
                "pai-mind: line {cause}: {} calls in one answer: the first {} are done, and it is told that the others aren't",
                calls.len(),
                Calls::MOST
            );
        }
        for (at, call) in calls.iter().enumerate() {
            answer.asking = at;
            if call.name == acts::STOP {
                results.push(stopped.clone());
                continue;
            }
            // A pending full forget protects saves and removals across rounds.
            // Independent requests, like turning off the light, still go now.
            if answer.forget_pending && (acts::saves(&call.name) || acts::takes_away(&call.name)) {
                let mut held = acts::not_taken("forget_pending");
                held["next"] =
                    "Not asked. Wait for their answer about forgetting everything.".into();
                results.push(held);
                continue;
            }
            if acts::removal_after_failed_save(&call.name, &calls[..at], &results) {
                // The separate question about ended wishes can name the same
                // wish on a differently numbered list. Hold it by memory id.
                if call.name == acts::NOT_ANY_MORE
                    && let Some(back) = answer.wish_for(call).map(|wish| wish.back.clone())
                    && let Some((asking, _)) = &mut answer.let_off
                {
                    asking.held.push(back);
                }
                let mut held = acts::not_taken("earlier_save_failed");
                held["next"] = "Not asked. An earlier save or change failed or wasn't confirmed. Check what happened before deciding again.".into();
                results.push(held);
                continue;
            }
            // Behind the two above: a save past the most is one that failed, and what takes away after it is held with it.
            if at >= Calls::MOST {
                results.push(acts::too_many(&call.name));
                continue;
            }
            // "What's on your left?" asks a turn and a picture at once: the picture is of where the
            // head went, so the turn's end comes first, and the light's in "light it up and read it to me". An answer
            // let go meanwhile waits for nothing.
            let mut there = None;
            if call.name == see::NAME && answer.stopped.is_none() {
                let (mut before, rest): (Vec<_>, _) = std::mem::take(&mut awaited)
                    .into_iter()
                    .partition(|act: &(usize, String, Duration)| {
                        acts::changes_the_view(&calls[act.0].name)
                    });
                awaited = rest;
                if !before.is_empty() {
                    let turns = |act: &&mut (usize, String, Duration)| {
                        acts::turns_the_head(&calls[act.0].name)
                    };
                    let turned = before.iter_mut().filter(turns).map(|turn| {
                        turn.2 = see::ARRIVED;
                        turn.0
                    });
                    let turned: Vec<usize> = turned.collect();
                    tokio::select! {
                        () = self.came_to(before, &mut results) => {}
                        () = answer.out.closed() => {}
                    }
                    let ended = |at: &usize| {
                        let state = &results[*at]["state"];
                        state != "started" && state != outcomes::NOT_BEGUN
                    };
                    there = (!turned.is_empty()).then(|| turned.iter().all(ended));
                    answer.view_us = clock::now_us();
                }
            }
            let persons = acts::is_a_persons(&call.name);
            let of_a_program = call.name == app_phrases::START_APP
                || apps.iter().any(|app| app.function == call.name);
            // In a care turn start_skill is let through only for the lamp's own mail, by name and
            // as one that came with the lamp: a made skill of the same name is never it (0.339).
            let a_message_home = call.name == tasks::START_SKILL
                && call.args["skill"] == tasks::MAIL_SKILL
                && paged
                    .iter()
                    .any(|page| page.built_in && page.skill == tasks::MAIL_SKILL);
            let not_asked = if line.is_note() && persons {
                Some("not_asked")
            } else if let Some(why) = self.act_stopped(turn, cause, answer) {
                Some(why)
            } else if answer.ask_first && tasks::hands_over(&call.name)
                || answer.pictured
                    && (of_a_program
                        || [acts::FORGET, acts::FORGET_ME].contains(&call.name.as_str()))
            {
                Some(tasks::ASK_FIRST)
            } else if (line.care || self.in_care.load(Ordering::SeqCst) > turn)
                && !acts::kept_in_care(&call.name, settings)
                && !a_message_home
            {
                // What stays in a care turn is [acts::kept_in_care]'s own word, and a message to
                // somebody the person names (the lamp's own mail, read out and sent on their yes)
                // beside it: anything else would answer in the lamp's own place, whether these are
                // the words of harm or they came after the words that promised it. The same door,
                // read once with the offer ([begun::first]).
                Some(app_phrases::ANSWER_THEM)
            } else {
                None
            };
            if let Some(why) = not_asked {
                results.push(acts::not_taken(why));
                continue;
            }
            if call.args.is_null() {
                results.push(acts::unreadable());
                continue;
            }
            if answer.whose_yes(call).is_none()
                && let Err(which) = answer.several.asked(call)
            {
                results.push(which);
                continue;
            }
            self.held.acted(
                cause,
                (call.id.as_str(), answer.ask_id(at)),
                format!("{} {}", call.name, call.args),
            );
            if call.name == acts::GO_TO_SLEEP {
                // Only an answer said here is known to be over.
                if !self.speaking_aloud() {
                    results.push(acts::not_aloud());
                    continue;
                }
                if let Ok(mut to_sleep) = self.to_sleep.lock() {
                    *to_sleep = Some(aloud::ToSleep::asked(cause, &call.id, answer.ask_id(at)));
                }
                let mut sleeps = serde_json::json!({
                    "ok": true,
                    "state": "you sleep once your answer is said, and then see nothing, and hear nothing but your name",
                    "woken_by": "your name, a hand kept on your head, your button, or a tap on your head if they then speak to you",
                    "how_long": "until somebody wakes you, also when they named a time",
                });
                // Said only where there is one: told so every time, it could promise an alarm nobody set.
                let world = self.world().await;
                let ahead = world.as_ref().and_then(timers::of);
                let any = |yours: bool| {
                    ahead.as_ref().is_some_and(|ahead| {
                        ahead.items.iter().any(|item| item.yours == yours)
                            || !yours && ahead.more > 0
                    })
                };
                if any(false) {
                    sleeps["what_they_set"] = "still rings at its time".into();
                }
                // For that it needs its senses, and asleep it has none.
                if any(true) {
                    sleeps["what_you_do_yourself_then"] =
                        "isn't done while you sleep: you tell them once you are awake that you missed it"
                            .into();
                }
                results.push(sleeps);
                continue;
            }
            if call.name == search::NAME {
                let heard = answer.text[answer.told..].to_owned();
                let result = self.web_search((turn, line), call, &heard).await;
                answer.lookup_started |= result["ok"] == true;
                results.push(result);
                continue;
            }
            if call.name == see::NAME {
                results.push(self.see(line, call, there, answer).await);
                continue;
            }
            let clock: Option<fn(&Value, Option<&_>) -> Value> = match call.name.as_str() {
                time::THERE => Some(time::there),
                time::CALENDAR => Some(time::day),
                _ => None,
            };
            if let Some(clock) = clock {
                let args = call.args.clone();
                let read = move || clock(&args, time::zone_now().as_ref());
                let read = tokio::task::spawn_blocking(read).await;
                results.push(
                    read.unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"})),
                );
                continue;
            }
            if call.name == say_again::NAME {
                results.push(say_again::nothing());
                continue;
            }
            if call.name == status::NAME {
                results.push(self.status(line, call, answer).await);
                continue;
            }
            if call.name == remembered::RECALL {
                let of = self.who_said(answer, call).await;
                let before = answer.kept.len();
                let found = self
                    .think_back(line, of.clone(), &call.args, &mut answer.kept)
                    .await;
                let nothing = found["why"] == remembered::why::NOTHING_FOUND;
                if nothing || found["ok"] == true {
                    let asked = nothing.then(|| (of.clone(), call.args.clone()));
                    self.held
                        .looked_in_memory(&line.line, line.said_us(), asked);
                }
                // What brought nothing is nothing to go on with.
                if found["ok"] == true {
                    self.held.thought_back(held::ThoughtBack {
                        lines: vec![line.line.clone()],
                        said_us: line.said_us(),
                        of,
                        args: call.args.clone(),
                        result: found.clone(),
                        kept: answer.kept[before..].to_vec(),
                    });
                }
                results.push(found);
                continue;
            }
            if call.name == work::READ {
                let person = self.who_said(answer, call).await;
                results.push(
                    self.read_work(&line.line, call, person, answer.work_read.as_deref())
                        .await,
                );
                continue;
            }
            if call.name == acts::FORGET_ME {
                let ask = answer.ask_id(at);
                let result = self.forget_them(call, ask, turn, answer).await;
                results.push(result);
                continue;
            }
            if call.name == set_up::NAME {
                let ask = answer.ask_id(at);
                let result = self.who_set_up(call, ask, turn, answer).await;
                results.push(result);
                continue;
            }
            if call.name == app_phrases::START_APP {
                let (act, took, result) = self.start_app(line, call).await;
                answer.acts.extend(act);
                answer.handed_on |= took;
                results.push(result);
                continue;
            }
            if call.name == app_phrases::APP_HELP {
                results.push(self.app_help(call).await);
                continue;
            }
            // A face from a photo is kept with their yes alone (contract 0.300).
            if call.name == acts::KEEP_PHOTO_FACE
                && call.args["keep"] == true
                && let Some(told) = self.photo_yes(call, turn, answer).await
            {
                results.push(told);
                continue;
            }
            // One they were asked about is kept with their yes ([`asked_for`]).
            if let Some(told) = self.wish_may(call, turn, answer) {
                results.push(told);
                continue;
            }
            // An installed skill may need its owner's yes before it starts.
            let its_ask = answer.ask_id(at);
            if let Some(told) = self
                .skill_may((call, &asked[at]), &its_ask, turn, answer)
                .await
            {
                results.push(told);
                continue;
            }
            // A skill that asks them once it began: what they said goes with its next run (contract
            // 0.320).
            let run = match call.args[acts::ASKS_THEN].as_object() {
                None => None,
                Some(first) => {
                    let word = |key: &str| first[key].as_str().unwrap_or_default().to_owned();
                    let (function, whether) = (word("function"), word("whether"));
                    let asked = (function.as_str(), whether.as_str(), Whose::Anybody);
                    let said = match self.their_yes(call, asked, turn, answer) {
                        Yes::Said => Some(true),
                        Yes::SaidNo => Some(false),
                        not_yet @ (Yes::AskFirst | Yes::TooSoon | Yes::HeldBack) => {
                            ask_them.push((
                                results.len(),
                                whether,
                                not_yet,
                                self.actors.skills_writer(),
                            ));
                            None
                        }
                        Yes::Already(told) => {
                            results.push(told);
                            continue;
                        }
                        Yes::Cut => {
                            results.push(acts::not_taken(rules::why::CUT));
                            continue;
                        }
                    };
                    Some(acts::with_their_yes(call, said))
                }
            };
            let call = run.as_ref().unwrap_or(call);
            if let Some(app) = apps.iter().find(|app| app.function == call.name) {
                let (act, result) = self.app_call(line, app, call).await;
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            if let Some(tasks) = &self.tasks
                && matches!(
                    call.name.as_str(),
                    tasks::START_TASK
                        | tasks::START_SKILL
                        | tasks::STOP_TASK
                        | sign_in::SIGN_IN
                        | tasks::MAKE_SKILL
                        | tasks::REMOVE_SKILL
                )
            {
                let ask = answer.ask_id(at);
                let (act, mut result) = self.task_call(tasks, call, ask, line, answer, turn).await;
                if call.name == tasks::STOP_TASK {
                    // Every stop that reaches the work ends here, also one answered in this part alone ([`tasks::stop_journal`]).
                    let how = tasks::stop_journal(call, &result);
                    eprintln!("pai-mind: line {}: {how}", line.line);
                    result["next"] = tasks::after_stop(&result).into();
                }
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            if yours::is(call) {
                let (actors, ask, call) = (self.actors.clone(), answer.ask_id(at), call.clone());
                let person = person_of(line, self.world().await.as_ref());
                let set = move || yours::set(actors.as_ref(), &ask, &call, person.as_deref());
                let set = tokio::task::spawn_blocking(set).await;
                let (act, result) = set.map_or_else(
                    |_| (None, serde_json::json!({"ok": false, "error": "failed"})),
                    |(act, result)| (Some(act), result),
                );
                answer.acts.extend(act);
                results.push(result);
                continue;
            }
            // A closest beside a forget that took something is the model's guess at what else they
            // meant, by meaning: one forget of it at the line that was told it would take what they
            // never named (Nova, 29 Dec: "forget what I said about my car" took "my husband drives a
            // red Fiat" too). It goes at a later line of theirs, once they have answered.
            if !answer.offered.is_empty() {
                let theirs = line.said().theirs().words();
                if let Some(closest) = acts::forgets_offered(call, &answer.offered, &theirs) {
                    results.push(acts::ask_first(closest));
                    continue;
                }
            }
            let actors = self.actors.clone();
            let cut = line.cut.as_ref().map(|cut| cut.line.as_str());
            let (ask, cause, settings, call) = (
                answer.ask_id(at),
                self.held.first_asked_in(cause, &call.id, cut),
                settings.to_vec(),
                yours::without(call.clone()),
            );
            let call = self.kept_for(call, answer).await;
            // Check after resolving the wish: a correction inherits its
            // confidence even if the model omitted the flag.
            if call.args[acts::BETWEEN_US] == true {
                self.withhold(Withheld::BetweenUs);
                self.withhold_reply(answer, Withheld::BetweenUs);
            }
            // A correction of what they asked of the lamp is a wish from here on.
            let name = call.name.clone();
            // On whose list it goes: whoever is found later may be another.
            let whose = call.args[acts::SPEAKER].as_str().map(str::to_owned);
            // Match the upcoming view even when the speaker is out of sight
            // now. A forget since that view drops the identity.
            let reader = (name == pai_schedule::tools::LIST).then(|| pai_msgs::ScheduleCaller {
                asker: pai_msgs::ScheduleAsker {
                    person: self.still_known(answer),
                    owner: false,
                },
                setter: None,
                everyone: self.senses.private_room(),
            });
            // Their face beside everything else: the line that says who asked went with that.
            let reader = reader.or_else(|| {
                let person = (answer.forgotten.as_ref()).filter(|_| name == acts::FORGET_FACE)?;
                (answer.several)
                    .all_by(person)
                    .then(|| pai_msgs::ScheduleCaller {
                        asker: pai_msgs::ScheduleAsker {
                            person: Some(person.clone()),
                            owner: false,
                        },
                        ..pai_msgs::ScheduleCaller::default()
                    })
            });
            // For a look that finds the thing off to the side, and so asks for the run once more.
            let once_more = acts::has_a_look(&call).then(|| (settings.clone(), cause.clone()));
            let done = tokio::task::spawn_blocking(move || {
                acts::act_with_reader(actors.as_ref(), &settings, &call, &ask, &cause, reader)
            })
            .await;
            match done {
                Ok((act, mut result)) => {
                    // The first light mark is this one. Asked in the words before it, it is taken back: still waiting for its
                    // phrase, it would come on over theirs. Not yet written, it isn't asked ([`Answer::set_light`]).
                    if name == acts::LIGHT && result["ok"] == true {
                        // The marks behind that one go on, as they do behind the call.
                        let first = std::mem::take(&mut answer.lit).into_iter().next();
                        answer.set_light = first.is_none();
                        if let Some(mark) = first {
                            self.take_back(&mark).await;
                        }
                    }
                    if acts::only_asks(&calls[at]) && result["result"]["skills"].is_object() {
                        let (list, here) = self.skills_listed().await;
                        list.explain_switches(
                            &mut result["result"]["skills"],
                            clock::now_us(),
                            here.as_ref(),
                        );
                    }
                    if name == pai_schedule::tools::LIST && result["result"].is_object() {
                        let (list, _) = self.skills_listed().await;
                        if let Some(own) = list.beside_reminders() {
                            result["result"]["not_in_this_list"] = own.into();
                        }
                    }
                    if name == remembered::CORRECT && result["ok"] == true {
                        result[acts::WAS] = put_aside(&result, &answer.kept);
                    }
                    // Its list was told before one on it was changed, by an answer before or a call beside
                    // this one. Memory tells the list after each change and before it takes the next ask, so it is asked
                    // itself: the world would still have the one that memory has just refused.
                    if [acts::FROM_NOW_ON, acts::NOT_ANY_MORE].contains(&name.as_str())
                        && result["why"] == pai_msgs::memory_asked::CHANGED_SINCE
                    {
                        let whose = self.who_said_it(answer).await;
                        if let Some(now) = self.remembered_by_memory(whose.clone()).await {
                            acts::list_now(&mut result, &now.wishes());
                            wishes_now = Some(now.takes_back(whose.as_deref()));
                        }
                    }
                    // An act its actor took ends with an outcome under the ask's id; one refused
                    // has none, and neither has a read (`list_reminders`): it is told at once.
                    let taken = result["ok"] == true || outcomes::is_open(&result);
                    if act.is_some() && taken && has_outcome(&calls[at]) {
                        // With nothing heard yet, the end of a motion, or of a skill whose note
                        // is there to be worded, is not waited for: silence.
                        let goes_on = acts::goes_on(&calls[at].name) || !result["next"].is_null();
                        if !goes_on {
                            at_once.push((results.len(), answer.ask_id(at)));
                        }
                        // Only a run that was taken is sure to end. One nobody answered for may have been refused.
                        if let Some((_, _, _, writer)) = ask_them
                            .last()
                            .filter(|(index, ..)| *index == results.len() && result["ok"] == true)
                        {
                            runs.push((results.len(), answer.ask_id(at), writer.clone()));
                        } else {
                            let most = if goes_on && !answer.heard {
                                outcomes::MOTION_WAIT
                            } else {
                                outcomes::OUTCOME_WAIT
                            };
                            awaited.push((results.len(), answer.ask_id(at), most));
                        }
                    }
                    if calls[at].name == acts::FORGET {
                        self.let_go_of_hard();
                        answer.forgot |= result["ok"] == true;
                        answer.names_it = true;
                        if result["ok"] == true || result["why"] == acts::NOTHING_FOUND {
                            let about = acts::forget_words(&calls[at].args["words"]).join(" ");
                            let words = serde_json::json!({ "words": about });
                            let person = self.who_said(answer, &calls[at]).await;
                            let (of, said) = (person.clone(), line.said().theirs().words());
                            let gone = result["ok"] == true;
                            // Lines only left for them to be asked about are nothing forgotten yet.
                            let took =
                                gone && (result["removed"] != 0 || !result["kept_lines"].is_null());
                            let stays = async {
                                match took {
                                    true => self.still_on(of.as_deref(), &said, &about).await,
                                    false => Vec::new(),
                                }
                            };
                            let left = self.think_back(line, person, &words, &mut answer.kept);
                            let (stays, mut left) = tokio::join!(stays, left);
                            if left["ok"] == true {
                                result[acts::CLOSEST] = left["found"].take();
                                // Only beside a forget that took something: one that found nothing
                                // missed the words, and its closest is what they named, in others
                                // (#13157's retry by the closest line's own words).
                                if gone {
                                    let lines =
                                        result[acts::CLOSEST].as_array().into_iter().flatten();
                                    answer.offered.extend(
                                        lines.filter_map(|line| line.as_str().map(str::to_owned)),
                                    );
                                }
                            }
                            if !stays.is_empty() {
                                result[acts::STAYS] = serde_json::json!(stays);
                                result["next"] = acts::IF_IT_STAYS.into();
                            }
                        }
                        // What memory left as it was, as the words can't tell (`unsure`): told first
                        // among the closest, held at this line as they are, and asked of them.
                        let unsure = (result.as_object_mut())
                            .and_then(|result| result.remove(acts::UNSURE))
                            .and_then(|unsure| serde_json::from_value::<Vec<String>>(unsure).ok())
                            .unwrap_or_default();
                        if !unsure.is_empty() {
                            let closest = result[acts::CLOSEST].as_array().into_iter().flatten();
                            let closest = closest.filter_map(|line| line.as_str());
                            let others: Vec<String> = closest
                                .filter(|line| !unsure.iter().any(|one| one == line))
                                .map(str::to_owned)
                                .collect();
                            answer.offered.extend(unsure.iter().cloned());
                            result[acts::CLOSEST] = serde_json::json!([unsure, others].concat());
                            result["next"] = match result["next"].as_str() {
                                Some(next) => format!("{next} {}", acts::IF_CLOSEST).into(),
                                None => acts::IF_CLOSEST.into(),
                            };
                        }
                    }
                    if acts::is_a_wish(&name) {
                        answer
                            .wish_changes
                            .confirmed(&calls[at], &result, &answer.wishes);
                        answer.heeded |= result["ok"] == true;
                        let kept_as = (result.as_object_mut())
                            .and_then(|result| result.remove(acts::KEPT_AS))
                            .and_then(|id| id.as_u64());
                        if let Some(id) = kept_as {
                            self.was_it_asked(
                                (&line.line, answer.ask_id(at)),
                                (&calls[at], id, whose),
                                &result,
                                answer,
                            );
                        }
                    }
                    answer.acts.extend(act);
                    if acts::has_a_look(&calls[at]) && result["ok"] == true {
                        let again = self
                            .look_for_it((turn, line), &calls[at], &mut result, answer)
                            .await;
                        // Taken back while it looked, the head goes nowhere for them any more.
                        let again = again
                            .filter(|_| !self.taken_back(turn) && !answer.out.is_closed())
                            .and_then(|again| acts::asked_otherwise(&calls[at], again));
                        if let Some((again, (settings, because))) = again.zip(once_more) {
                            let id = format!("{}-again", answer.ask_id(at));
                            let call = acts::once_more(&calls[at], again);
                            let (actors, ask) = (self.actors.clone(), id.clone());
                            let done = tokio::task::spawn_blocking(move || {
                                acts::act_with_reader(
                                    actors.as_ref(),
                                    &settings,
                                    &call,
                                    &ask,
                                    &because,
                                    None,
                                )
                            });
                            let turned = done.await.ok().filter(|(_, turned)| turned["ok"] == true);
                            if let Some((act, _)) = turned {
                                answer.acts.extend(act);
                                // The first run gave way to this one: the end that counts is this one's.
                                let this = results.len();
                                for one in awaited.iter_mut().filter(|one| one.0 == this) {
                                    one.1.clone_from(&id);
                                }
                                for one in at_once.iter_mut().filter(|one| one.0 == this) {
                                    one.1.clone_from(&id);
                                }
                            } else {
                                result["found"] = serde_json::Value::Null;
                                result["next"] = see::NOT_TURNED.into();
                            }
                        }
                    }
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
        let changed = (awaited.iter()).any(|act| acts::changes_the_view(&calls[act.0].name));
        let open = (results.iter().map(outcomes::is_open)).collect::<Vec<_>>();
        // A newer line (including “never mind”) needs the spoken turn to reach the
        // skill. Let it through even while the body is still proving the fold.
        let folding = !ask_them.is_empty();
        let turned = self.turned.notified();
        if !folding || self.newest.load(Ordering::SeqCst) == turn {
            tokio::select! {
                biased;
                () = turned, if folding => {}
                () = async {
                    self.came_to(awaited, &mut results).await;
                    for (at, ask, writer) in runs {
                        let end = self.skill_end(&ask, writer.as_deref()).await;
                        results[at] = outcomes::told(results[at].take(), end.as_ref(), self.actors.has_begun(&ask), None);
                    }
                } => {}
            }
        }
        // Kept as not done above, for want of an answer: it was done, or goes on.
        for (at, _) in
            (open.iter().enumerate()).filter(|(at, open)| **open && results[*at]["ok"] == true)
        {
            self.held.done(cause, &calls[at].id);
        }
        if folding && self.newest.load(Ordering::SeqCst) != turn {
            answer.asks_first = None;
            answer.stopped = Some(quiet::SUPERSEDED);
            return results;
        }
        if changed {
            answer.view_us = clock::now_us();
        }
        for (at, ask) in at_once {
            // A light for a while tells that it shines, and its end only as it goes out: that one has begun.
            if results[at]["state"] == "started" && !self.actors.has_begun(&ask) {
                results[at] = outcomes::not_known(results[at].take());
            }
        }
        for (at, whether, not_yet, _) in ask_them {
            if asked_first::ask_them(&mut results[at], &whether) {
                results[at] = not_yet.asks(results[at].take());
            } else {
                answer.asks_first = None;
            }
        }
        self.not_done(cause, calls, &results);
        if (calls.iter()).any(|call| pai_schedule::tools::is_tool(&call.name))
            && let Ok(Some((zone, now_ms))) = tokio::task::spawn_blocking(time::zone_now).await
        {
            for (call, result) in calls.iter().zip(&mut results) {
                if pai_schedule::tools::is_tool(&call.name) {
                    time::when_in_words(result, &zone, now_ms);
                }
            }
        }
        for (call, result) in calls.iter().zip(&results) {
            if call.name == acts::ACT && result["ok"] == true {
                answer
                    .begun
                    .extend(call.args["name"].as_str().map(str::to_owned));
            }
        }
        // The other calls of this round named the list as it was told them.
        if let Some(now) = wishes_now {
            answer.wishes = now;
        }
        // Called once more in a later round, it is told this ([`asked_first::once_only`]).
        for (_, at, came) in &mut answer.came_of_yes {
            if came.is_none() {
                *came = results.get(*at).cloned();
            }
        }
        results
    }

    /// The proof deadline belongs to the body. A warning may only begin at
    /// that deadline. Wait for the run itself to finish, checking the writer
    /// on its heartbeat so a lost process cannot hold the spoken turn.
    async fn skill_end(&self, ask: &str, writer: Option<&str>) -> Option<pai_msgs::RobotOutcome> {
        loop {
            let actors = self.actors.clone();
            let id = ask.to_owned();
            let end = tokio::task::spawn_blocking(move || {
                actors.outcome(
                    &id,
                    std::time::Instant::now() + pai_msgs::SkillsChanged::EVERY,
                )
            })
            .await
            .ok()?;
            if end.is_some() || writer.is_none() || self.actors.skills_writer().as_deref() != writer
            {
                return end;
            }
        }
    }

    /// What each act of `awaited` came to, told in its place of `results`: where that is, its ask's
    /// id, and the most it is waited for, all from now.
    async fn came_to(&self, awaited: Vec<(usize, String, Duration)>, results: &mut [Value]) {
        let asked = std::time::Instant::now();
        for (at, ask, most) in awaited {
            let actors = self.actors.clone();
            let until = asked + most;
            let ahead = results[at][outcomes::WAITS_FOR].as_str().map(str::to_owned);
            let came = tokio::task::spawn_blocking(move || {
                let outcome = actors.outcome(&ask, until);
                // Only now: the start of an act of the same round has been told by now too.
                let ahead = ahead.and_then(|ahead| actors.named(&ahead));
                (outcome, actors.has_begun(&ask), ahead)
            });
            let (outcome, begun, ahead) = came.await.unwrap_or_default();
            results[at] = outcomes::told(results[at].take(), outcome.as_ref(), begun, ahead);
        }
    }

    /// A call that keeps or forgets something, with who said it when the lamp knows and, for a
    /// correction, the numbers this answer was told: never the model's word for either.
    async fn kept_for(&self, call: Call, answer: &Answer) -> Call {
        if call.args.is_null() {
            return call;
        }
        let corrects = call.name == remembered::CORRECT;
        let mut call = acts::as_a_wish(call);
        let forgets = call.name == acts::FORGET;
        if !(forgets || acts::keeps(&call.name)) {
            return call;
        }
        let by = self.who_said(answer, &call).await;
        let takes = answer.wish_for(&call);
        let Some(args) = call.args.as_object_mut() else {
            return call;
        };
        args.remove(whose::ASKED_IN);
        if !forgets {
            call.args[acts::SPEAKER] = serde_json::json!(by);
            let shown: Vec<u64> = answer.kept.iter().map(|(number, _)| *number).collect();
            call.args[acts::SHOWN] = serde_json::json!(shown);
            call.args[acts::TAKES] = serde_json::json!(takes.map(|wish| &wish.back));
            call.args[acts::WAS] = serde_json::json!(takes.map(|wish| &wish.text));
            let ends = takes
                .filter(|_| corrects)
                .and_then(|wish| wish.until_unix_ms);
            call.args[acts::OLD_ENDS] = serde_json::json!(ends);
            if takes.is_some_and(|wish| wish.once) {
                call.args[acts::OLD_WAITS] = true.into();
            }
            // What takes a secret's place is that secret still: they open it by taking it back.
            if takes.is_some_and(|wish| wish.secret) {
                call.args[acts::BETWEEN_US] = true.into();
            }
            // And one that has the body not start at noises, unless this says otherwise.
            if takes.is_some_and(|wish| wish.no_start) && call.args[acts::NO_START].is_null() {
                call.args[acts::NO_START] = true.into();
            }
        } else {
            call.args[acts::SPEAKER] = serde_json::json!(by);
        }
        call
    }

    /// Who was found when `answer`'s line came, unless something was forgotten since.
    fn still_known(&self, answer: &Answer) -> Option<String> {
        let (person, forgot_us) = answer.person.as_ref()?;
        (*forgot_us == self.senses.forgot_us()).then(|| person.clone())
    }

    /// Memory's id of who asked for `call`: whose yes brought it, or whoever said the line it names, where the
    /// lines `answer` is to may be of more than one ([`whose::Several`]), and else who said its line. As found
    /// when it came, or, when nobody was, as the world has them now.
    async fn who_said(&self, answer: &Answer, call: &Call) -> Option<String> {
        if let Some(Whose::Person(theirs)) = answer.whose_yes(call) {
            return Some(theirs.clone());
        }
        match answer.several.asked(call) {
            Ok(Some((one, forgot_us))) => {
                let by = &one.by;
                let known = forgot_us == self.senses.forgot_us();
                match by.person.clone().filter(|_| known) {
                    Some(person) => Some(person),
                    None => person_with(by.face_n, self.world().await.as_ref()),
                }
            }
            _ => self.who_said_it(answer).await,
        }
    }

    /// The same of whoever said the line itself that `answer` is to, the newest.
    async fn who_said_it(&self, answer: &Answer) -> Option<String> {
        match self.still_known(answer) {
            Some(person) => Some(person),
            None => person_with(answer.face_n, self.world().await.as_ref()),
        }
    }

    /// Everything about who said `answer`'s line forgotten, or what they are to be asked first
    /// ([`forget_me`]).
    async fn forget_them(&self, call: &Call, ask: String, turn: u64, answer: &mut Answer) -> Value {
        let Some(person) = self.who_said(answer, call).await else {
            return forget_me::nobody();
        };
        // What would go is told by whether they set the lamp up.
        let whose = Whose::Person(person.clone());
        let asked = (acts::FORGET_ME, forget_me::WHETHER, whose);
        let yes = self.their_yes(call, asked, turn, answer);
        match yes {
            Yes::Said => {}
            Yes::Already(told) => return told,
            Yes::Cut => return acts::not_taken(rules::why::CUT),
            Yes::AskFirst | Yes::SaidNo | Yes::TooSoon | Yes::HeldBack => {
                let page = self.remembered(Some(person)).await.person;
                let may_be = page.as_ref().is_some_and(|page| page.may_have_set_up);
                let owner = page.map(|page| page.owner);
                let monitored = self.actors.has_monitored();
                let mut ask = forget_me::ask_first(owner, monitored);
                if may_be {
                    ask["if_they_set_you_up"] = set_up::more_would_go(&forget_me::owners()).into();
                }
                return answer.asks_of(&yes, forget_me::will(owner, monitored), ask);
            }
        }
        let (actors, whose) = (self.actors.clone(), Some(person.clone()));
        let told =
            tokio::task::spawn_blocking(move || forget_me::forget(actors.as_ref(), &person, &ask))
                .await
                .unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"}));
        // The yes and what is said to it are kept no more than what went.
        let went = told.get("gone").is_some();
        answer.forgot |= went;
        answer.forgotten = whose.filter(|_| went);
        // As anything else asked of memory, it is no actor's act (contract's `mind/decision`).
        told
    }

    /// Whether they have said yes to `call`, by what this answer began with ([`Self::their_answer`]).
    /// `whether`: what they are asked, and who, when only their own yes counts ([`asked_first`]). With
    /// none they are asked in this answer. It can't be undone: with anything said since the yes, it isn't
    /// done, and they are still asked.
    fn their_yes(
        &self,
        call: &Call,
        (function, whether, whose): (&str, &str, Whose),
        turn: u64,
        answer: &mut Answer,
    ) -> Yes {
        // As the model made it: a skill's own function stands in the run it became.
        let mut args = call.args.get("args").unwrap_or(&call.args).clone();
        // The line it was asked in said whose it is, and is another one by the time of their yes.
        if let Some(args) = args.as_object_mut() {
            args.remove(whose::ASKED_IN);
        }
        let (mut too_soon, mut their_no) = (None, None);
        if let Some((asked, reply, done)) = &mut answer.their_yes
            && (asked.call()).is_some_and(|asked| asked.name == function && asked.args == args)
            && asked.whose == whose
        {
            if *done {
                let mut came = answer.came_of_yes.iter();
                let came = came.find(|(of, ..)| of == asked);
                let came = came.and_then(|(.., came)| came.as_ref());
                return Yes::Already(asked_first::once_only(came));
            }
            if answer.out.is_closed() || self.newest.load(Ordering::SeqCst) != turn {
                return Yes::Cut;
            }
            too_soon = match reply {
                Reply::TooSoon => Some(Yes::TooSoon),
                Reply::HeldBack => Some(Yes::HeldBack),
                _ => None,
            };
            if too_soon.is_none() {
                *done = true;
                let at = answer.asking;
                answer.came_of_yes.push((asked.clone(), at, None));
                self.answered_first(asked);
                return match reply {
                    Reply::Yes => Yes::Said,
                    _ => Yes::SaidNo,
                };
            }
            // Put to them again, it does the same with their no.
            if let For::Call { on_no, .. } = &asked.of {
                their_no = on_no.clone();
            }
        }
        let kept = Call {
            id: call.id.clone(),
            name: function.to_owned(),
            args,
        };
        let now_us = clock::now_us();
        answer.forget_pending |= function == acts::FORGET_ME;
        answer.asks_first = Some(Asked {
            of: if call.args.get(acts::ASKS_THEN).is_some() {
                For::Begun(kept)
            } else {
                For::Call {
                    call: kept,
                    on_no: their_no,
                }
            },
            whether: whether.to_owned(),
            will: None,
            whose,
            while_last: [acts::FORGET_ME, tasks::REMOVE_SKILL].contains(&function),
            line: answer.cause_id.clone(),
            at_us: now_us,
            skill_files: None,
            first_us: now_us,
            said: false,
            partial: false,
            question: String::new(),
        });
        too_soon.unwrap_or(Yes::AskFirst)
    }

    /// What came of `line` as an answer to the question it can answer ([`asked_first`]), if it is one, in
    /// the talk `world` tells of: `judging` is what the model was asked of it already. After a no the lamp's
    /// own question waits no more.
    async fn their_answer(
        &self,
        turn: u64,
        line: &Line,
        judging: Option<asked_first::Judging>,
        world: Option<&Value>,
        answer: &mut Answer,
    ) -> Option<Came> {
        let asked = answer.was_asked.clone()?;
        let person = self.who_said_it(answer).await;
        let words = asked.whose.words(line, person.as_deref(), world)?;
        let judging = match judging {
            Some(judging) => judging,
            None => self.judging(&asked, words.clone()).await?,
        };
        let mut reply = asked_first::reply(judging.pieces).await;
        // A word that asked nothing has no answer: theirs is said to the lamp.
        if tasks::answered(reply).is_some()
            && let Some(asks) = judging.asks
            && !asked_first::asks_them(asks).await
        {
            return None;
        }
        // A yes is one once they were told all it is to.
        let (will, told) = judging.will.unwrap_or_default();
        if reply == Reply::Yes && (judging.partial || !judging.missing.is_empty()) {
            reply = Reply::TooSoon;
        } else if reply == Reply::Yes && !will.is_empty() {
            let ask = asked_first::all_told(&will, &told);
            reply = asked_first::yes_to_all(self.model.ask(ask)).await;
        }
        // What a yes does can't be called back. So first whoever is still saying something is heard to the end, and a no
        // behind the yes holds it, whomever it was said to: the talk is told so and asks them again.
        if reply == Reply::Yes {
            self.wait_on_newer_lines(turn, line, answer, true).await;
        }
        // Superseded, it brings nothing: the answer to both lines looks for itself.
        if reply == Reply::Yes && self.newest.load(Ordering::SeqCst) == turn {
            let (senses, since_us) = (self.senses.clone(), line.oldest_us());
            let heard = blocking(move || Ok(senses.heard_since(since_us))).await;
            let heard = heard
                .unwrap_or_default()
                .into_iter()
                .map(EarlierLine::from)
                .collect();
            let no = asked.whose.no_behind(line, heard, world);
            if self.held_back.holds(&asked, no) {
                eprintln!("pai-mind: line {}: its yes waits: {no:?}", line.line);
                reply = Reply::HeldBack;
            }
        }
        // A question back and an early yes both leave the job open. Link the
        // answer by its line. Only what the voice reports can count as heard.
        if let For::Work { id, word } = asked.of
            && tasks::answered(reply).is_none()
            && let Ok(mut links) = self.readbacks.lock()
        {
            links.record(id, word, &line.line);
        }
        match (asked.of.clone(), reply) {
            // The call itself tells the talk what to ask them, when it was too soon.
            (
                For::Call { call, .. } | For::Begun(call),
                Reply::Yes | Reply::TooSoon | Reply::HeldBack,
            ) => {
                answer.their_yes = Some((asked, reply, false));
                Some(Came::Call(call))
            }
            // "Not now" ends the already-open run (e.g. folding up for
            // unplugging). It says nothing about permission for future runs.
            (For::Begun(call), Reply::No | Reply::Later | Reply::Conditional) => {
                self.answered_first(&asked);
                answer.their_yes = Some((asked, Reply::No, false));
                Some(Came::Call(call))
            }
            (For::Call { call, on_no }, Reply::No) => {
                self.answered_first(&asked);
                if on_no.as_ref() == Some(&call) {
                    answer.their_yes = Some((asked, reply, false));
                }
                on_no.map(Came::Call)
            }
            // Put the proposal down. A later yes to something else cannot
            // grant it, and the owner can be asked afresh another time.
            (For::Call { .. }, Reply::Later | Reply::Conditional) => {
                self.answered_first(&asked);
                None
            }
            (For::Call { .. } | For::Begun(_), _) => None,
            // Whoever says no needn't know all of it. With more said since, that line has these words too, and
            // is asked about whole.
            (For::Work { id, .. }, Reply::TooSoon) => {
                let told = tasks::not_all_heard(&will, &judging.missing);
                (self.newest.load(Ordering::SeqCst) == turn)
                    .then_some(Came::Agent(work::Answered { id, told }))
            }
            (For::Work { id, .. }, Reply::HeldBack) => {
                let told = tasks::HELD_BACK.to_owned();
                (self.newest.load(Ordering::SeqCst) == turn)
                    .then_some(Came::Agent(work::Answered { id, told }))
            }
            (For::Work { id, word }, reply) => {
                let brought = self.bring(turn, line, words, (id, word, reply), answer);
                brought.await.map(Came::Agent)
            }
        }
    }

    /// Their answer to question `word` of the agent at work `id` brought to it, word for word as it was
    /// heard, before the talk says anything of it.
    async fn bring(
        &self,
        turn: u64,
        line: &Line,
        words: String,
        (id, word, reply): (u64, u64, Reply),
        answer: &mut Answer,
    ) -> Option<work::Answered> {
        let told = tasks::answered(reply)?;
        let yes = reply == Reply::Yes;
        if yes && answer.out.is_closed() {
            return None;
        }
        // They said more: that line has these words too, and is asked about whole.
        if self.newest.load(Ordering::SeqCst) != turn {
            return None;
        }
        let tasks = self.tasks.clone()?;
        let person = person_of(line, self.senses.world().as_ref());
        let ask = self.task_ask(answer.ask_id(0), line, person);
        let to = serde_json::json!({"task": id, "word": word, "yes": yes});
        let brought = blocking(move || tasks.answer(&ask, to, &words)).await;
        let why = brought.err().map(|why| tasks::short_code(&why));
        let setting = why.clone().unwrap_or_else(|| "accepted".to_owned());
        answer.called += 1;
        answer.acts.push(Act::new("tasks", "answer", Some(setting)));
        let told = match why.as_deref() {
            None => told,
            Some("answered_already") => tasks::ANSWERED_BEFORE,
            Some(_) => tasks::NOT_BROUGHT,
        };
        let told = told.to_owned();
        Some(work::Answered { id, told })
    }

    /// What waits for a yes goes with the talk it was asked in, as the world tells it.
    pub(crate) fn talk_over(&self) {
        let over = |world: Value| world["conversation_open"] == false;
        if self.asked_first.lock().is_ok_and(|open| !open.is_empty())
            && self.senses.world().is_some_and(over)
            && let Ok(mut open) = self.asked_first.lock()
        {
            open.clear();
            self.held_back.talk_over();
        }
    }

    /// What they were `asked` waits for nobody any more.
    fn answered_first(&self, asked: &Asked) {
        if let Ok(mut open) = self.asked_first.lock() {
            // The same permission can be asked by the lamp and by the skill's own call.
            let same = |one: &Asked| (&one.whether, &one.whose) == (&asked.whether, &asked.whose);
            open.retain(|one| one.at_us > asked.at_us || !same(one));
        }
    }

    /// Which of `calls`, asked for `line`, were not done, for the line after one whose answer
    /// nobody heard.
    fn not_done(&self, line: &str, calls: &[Call], results: &[Value]) {
        for (call, result) in calls.iter().zip(results) {
            if result["ok"] == false {
                let why = result["why"].as_str().unwrap_or("failed");
                self.held
                    .not_done(line, &call.id, why, result["error"].as_str());
            }
        }
    }

    /// The account a computer's sign-in waits for a yes to, for the lamp's own question: its act for
    /// the decision, and the account. None when nothing waits, or it isn't known by `until`.
    async fn account_of(
        &self,
        id: &str,
        cause: &str,
        until: Option<std::time::Instant>,
    ) -> (Act, Option<String>) {
        let act = |why: &str| Act::new("tasks", "sign_in", Some(why.to_owned()));
        let Some(tasks) = self.tasks.clone() else {
            return (act("unavailable"), None);
        };
        let ask = self.own_ask(id, cause);
        let left = until.map_or(Duration::ZERO, |until| {
            until.saturating_duration_since(std::time::Instant::now())
        });
        let state = blocking(move || tasks.sign_in(&ask, Value::from("state")));
        match tokio::time::timeout(left, state).await {
            Ok(Ok(said)) if said["sign_in"] == "asking" => {
                let account = said["email"].as_str().map(str::to_owned);
                (act("accepted"), account)
            }
            Ok(Ok(_)) => (act("not_asking"), None),
            Ok(Err(code)) => (act(&tasks::short_code(&code)), None),
            Err(_) => (act("late"), None),
        }
    }

    /// An ask to `pai-tasks` for the lamp's own idea: nobody asked for it.
    fn own_ask(&self, id: &str, cause: &str) -> TaskAsk {
        let (now, clock_id) = self.actors.clock();
        TaskAsk {
            handover: Default::default(),
            id: format!("{id}-a1"),
            cause: Some(cause.to_owned()),
            line_us: None,
            person: None,
            on: None,
            tell: false,
            claim: pai_msgs::Claim {
                source: "pai-mind".to_owned(),
                priority: pai_msgs::Priority::Conversation,
                clock_id,
                until_us: now.saturating_add(acts::CLAIM_US),
            },
        }
    }

    /// A task function the model called: its act for the decision (the answer's code as its
    /// setting) and what the model is told. All are asked at once, on the person's word alone:
    /// [`tasks::START_TASK`] and [`tasks::START_SKILL`] start work, [`tasks::STOP_TASK`] stops it.
    /// Each ask carries its id, its cause (this line) and a claim at the person's priority, as the
    /// other acts' do.
    /// An ask about work, for `line` of `person`.
    fn task_ask(&self, id: String, line: &Line, person: Option<String>) -> TaskAsk {
        let (now, clock_id) = self.actors.clock();
        TaskAsk {
            handover: Default::default(),
            id,
            cause: Some(line.line.clone()),
            line_us: line.was.as_ref().and_then(|was| was.ended_us),
            person,
            on: None,
            tell: false,
            claim: pai_msgs::Claim {
                source: "pai-mind".to_owned(),
                priority: pai_msgs::Priority::Person,
                clock_id,
                until_us: now.saturating_add(acts::CLAIM_US),
            },
        }
    }

    async fn task_call(
        &self,
        tasks_of: &Arc<dyn Tasks>,
        call: &Call,
        id: String,
        line: &Line,
        answer: &mut Answer,
        turn: u64,
    ) -> (Option<Act>, Value) {
        // The newest line carries the answer's verdict. It need not be
        // the line that asked for this work.
        let named = answer.several.asked(call).ok().flatten();
        let unnamed_stop =
            call.name == tasks::STOP_TASK && answer.several.joined() && named.is_none();
        let person = if named.is_some() {
            self.who_said(answer, call).await
        } else if unnamed_stop {
            None
        } else {
            person_of(line, self.senses.world().as_ref())
        };
        let mut ask = self.task_ask(id, line, person.clone());
        if let Some((one, _)) = named {
            ask.cause = Some(one.line.clone());
            ask.line_us = one.ended_us;
        }
        let tasks = tasks_of.clone();
        if tasks::changes_skill(&call.name) {
            let work = if call.name == tasks::MAKE_SKILL {
                call.args["wish"].as_str().unwrap_or_default().trim()
            } else {
                call.args["skill"].as_str().unwrap_or_default().trim()
            };
            if line.is_note() || work.is_empty() {
                return (
                    None,
                    serde_json::json!({"ok":false,"why":"missing_request"}),
                );
            }
            if call.name == tasks::REMOVE_SKILL {
                let Some(who) = self.who_said(answer, call).await else {
                    return (
                        None,
                        serde_json::json!({"ok":false,"why":"owner_unknown","error":"Only the recognized owner can delete it. They can also use the app."}),
                    );
                };
                let actors = self.actors.clone();
                let check = serde_json::json!({"is_owner":who});
                let id = ask.id.clone();
                let owner = blocking(move || actors.ask(acts::CHECK_OWNER, &id, &check)).await;
                if !owner.is_ok_and(|v| v["owner"] == true) {
                    // Nobody is known to be, and it may be them: then there is something to ask.
                    let page = self.remembered(Some(who)).await.person;
                    if page.is_some_and(|page| page.may_have_set_up) {
                        return (None, set_up::nobody_yet());
                    }
                    return (
                        None,
                        serde_json::json!({"ok":false,"why":"owner_only","error":"Only the owner can remove a personal skill."}),
                    );
                }
                let call = Call {
                    args: serde_json::json!({"skill": work}),
                    ..call.clone()
                };
                let whether = format!(
                    "whether to delete the skill \"{work}\" for good (turning it off would keep it)"
                );
                // The owner whose answer counts may have spoken before the last line.
                ask.person = Some(who.clone());
                let asked = (tasks::REMOVE_SKILL, whether.as_str(), Whose::Person(who));
                let yes = self.their_yes(&call, asked, turn, answer);
                let not_yet = match yes {
                    Yes::Said => None,
                    Yes::Already(told) => Some(told),
                    Yes::Cut => Some(acts::not_taken(rules::why::CUT)),
                    Yes::AskFirst | Yes::SaidNo | Yes::TooSoon | Yes::HeldBack => {
                        let will = format!("The skill \"{work}\" is deleted for good.");
                        Some(answer.asks_of(&yes, will, asked_first::ask_first(&whether)))
                    }
                };
                if let Some(told) = not_yet {
                    return (None, told);
                }
            }
            let work = work.to_owned();
            let what = call.name.clone();
            let result = match blocking(move || tasks.change_skill(&ask, &what, &work)).await {
                Ok(value) => value,
                Err(why) => serde_json::json!({"ok":false,"why":tasks::short_code(&why)}),
            };
            let why = (result["ok"] != true)
                .then(|| result["why"].as_str().unwrap_or("not_confirmed").to_owned());
            return (Some(Act::new("tasks", &call.name, why)), result);
        }
        if call.name == sign_in::SIGN_IN {
            let open = self.senses.world().as_ref().and_then(sign_in::of);
            let asked = open.filter(|open| open.stands == pai_msgs::SignInStands::Asking);
            let what = match (call.args["answer"].as_str(), asked.and_then(|open| open.id)) {
                (Some(said), id) => serde_json::json!({"id": id, "answer": said}),
                // They approved it: which account it is, and no new one, should it end meanwhile.
                (None, Some(_)) => "state".into(),
                (None, None) => "start".into(),
            };
            let said = match what["id"].is_null() && what.is_object() {
                true => Err("not_asking".to_owned()),
                false => blocking(move || tasks.sign_in(&ask, what)).await,
            };
            if let Some(secret) = sign_in::secret_of(&said) {
                self.private_answer(secret, answer);
            }
            let setting = match &said {
                Ok(_) => "accepted".to_owned(),
                Err(code) => tasks::short_code(code),
            };
            let told = sign_in::answered(&said);
            return (Some(Act::new("tasks", "sign_in", Some(setting))), told);
        }
        if call.name == tasks::STOP_TASK {
            // A number that is none is never taken as "the only one going".
            let task = match &call.args["task"] {
                Value::Null => None,
                given => match given.as_u64().filter(|task| *task > 0) {
                    Some(task) => Some(task),
                    None => {
                        return (
                            None,
                            serde_json::json!({"ok": false, "why": "no_such_work"}),
                        );
                    }
                },
            };
            // A job still choosing its facts has no service number yet.
            // A numbered stop must always go to the service.
            let works = self.work_now(tasks.as_ref());
            // Named by its queued ID, it is the same job once it has a number.
            let named = (call.args["queued"].as_str()).filter(|_| task.is_none());
            let sent = named.and_then(|id| works.iter().find(|one| one.ask.as_deref() == Some(id)));
            if let Some(over) = sent.filter(|one| !tasks::stoppable(one.status)) {
                let told = serde_json::json!({"ok": false, "why": "ended", "state": over.status});
                return (
                    Some(Act::new("tasks", "stop", Some("ended".to_owned()))),
                    told,
                );
            }
            let task = task.or(sent.map(|one| one.id));
            let local = match sent {
                Some(_) => None,
                None => self.stop_preparing(line, &ask, call, task, tasks.as_ref(), &works),
            };
            let published = local
                .as_ref()
                .and_then(|told| {
                    if task.is_some() || line.is_note() {
                        return None;
                    }
                    match told["why"].as_str()? {
                        "already_handing_over" => told["queued"].as_str(),
                        "no_such_work" => call.args["queued"].as_str(),
                        _ => None,
                    }
                })
                .map(str::to_owned);
            if published.is_none()
                && let Some(told) = local
            {
                if told["why"] == "which" {
                    answer.which = Some(tasks::AskedWhich {
                        going: told["going"].clone(),
                        person,
                        at_us: clock::now_us(),
                        said: false,
                    });
                }
                let setting = told["why"].as_str().unwrap_or("accepted");
                return (
                    Some(Act::new("tasks", "stop", Some(setting.to_owned()))),
                    told,
                );
            }
            let stopped = tokio::task::spawn_blocking(move || match published {
                Some(id) => tasks
                    .stop_published(&ask, &id)
                    .map(|(number, result)| (Some(number), result)),
                None => tasks.stop(&ask, task).map(|result| (task, result)),
            })
            .await;
            let (setting, told) = match stopped {
                Ok(Ok((stopped_task, result))) => {
                    if result["stop"] == "stopped" {
                        answer.work_stopped.push(stopped_task);
                    }
                    let mut told = serde_json::json!({"ok": true});
                    for key in ["stop", "asked_by", "work"] {
                        if let Some(said) = result.get(key) {
                            told[key] = said.clone();
                        }
                    }
                    if unnamed_stop {
                        tasks::hide_work(&mut told);
                    }
                    ("accepted".to_owned(), told)
                }
                Ok(Err(not)) => {
                    let why = tasks::short_code(&not.why);
                    let mut told = serde_json::json!({"ok": false, "why": why});
                    if let Some(mut going) = not.going {
                        if unnamed_stop {
                            for work in going.as_array_mut().into_iter().flatten() {
                                tasks::hide_work(work);
                            }
                        }
                        told["going"] = going.clone();
                        answer.which = Some(tasks::AskedWhich {
                            going,
                            person,
                            at_us: clock::now_us(),
                            said: false,
                        });
                    }
                    (why, told)
                }
                Err(_) => (
                    "failed".to_owned(),
                    serde_json::json!({"ok": false, "why": "failed"}),
                ),
            };
            return (Some(Act::new("tasks", "stop", Some(setting))), told);
        }
        let given = |key: &str| {
            let said = call.args[key].as_str().map(str::trim);
            said.filter(|said| !said.is_empty()).map(str::to_owned)
        };
        let is_skill = call.name == tasks::START_SKILL;
        let skill = given("skill").filter(|_| is_skill);
        let Some(task) = given("task").filter(|_| skill.is_some() == is_skill) else {
            return (None, serde_json::json!({"ok": false, "why": "no_task"}));
        };
        if call.args[acts::BETWEEN_US] == true {
            return (None, serde_json::json!({"ok":false, "why":"private"}));
        }
        if let Some((skill, when)) = skill.clone().zip(call.args.get("when").cloned()) {
            let pages = self.skills_listed().await.0.paged;
            if !pages
                .iter()
                .any(|page| page.skill == skill && !page.camera_waits)
            {
                return (
                    None,
                    serde_json::json!({"ok": false, "why": "skill_unavailable"}),
                );
            }
            // Only scheduled work has Schedule's text limit. Immediate skills
            // keep the full task. A refusal must never start it now.
            if let Some(reason) = pai_schedule::engine::text_error(&task) {
                return (
                    Some(Act::new("schedule", "set_skill", Some("bad_text".into()))),
                    serde_json::json!({"ok": false, "why": "bad_text", "error": reason}),
                );
            }
            let actors = self.actors.clone();
            let result =
                blocking(move || tasks::schedule_skill(actors.as_ref(), &ask, &skill, &task, when))
                    .await;
            let (setting, told) = match result {
                Ok(told) => ("accepted".to_owned(), told),
                Err(why) => {
                    let why = tasks::short_code(&why);
                    (why.clone(), serde_json::json!({"ok": false, "why": why}))
                }
            };
            return (Some(Act::new("schedule", "set_skill", Some(setting))), told);
        }
        // A place that is none is said back, never left out: the work would go elsewhere.
        if let Some(on) = given("on").filter(|_| !is_skill) {
            // By what it was offered, whatever computers there are by now.
            let chose = tasks::choice_of(&on, &answer.places);
            let why = match chose {
                Some(tasks::ANOTHER) => Some(pai_msgs::NO_COMPUTER),
                Some(tasks::ONE_OF_THEM) => Some(tasks::WHICH_COMPUTER),
                _ => None,
            };
            if let Some(why) = why {
                let told = serde_json::json!({"ok": false, "why": why,
                    "computers": tasks::computers(&answer.places), "now": "Nothing was sent."});
                return (Some(Act::new("tasks", "run", Some(why.to_owned()))), told);
            }
            ask.on = pai_msgs::place_named(&on).filter(|_| chose.is_none());
            if chose.is_none() && ask.on.is_none() {
                let told = serde_json::json!({"ok": false, "why": pai_msgs::NO_COMPUTER});
                return (None, told);
            }
        }
        let on = ask.on.clone();
        if let Some(going) = self.under_way(&**tasks_of, skill.as_deref(), &ask, answer) {
            let words = line.said().theirs().words();
            let requested = tasks::job(&task, on.as_deref());
            let same = self.is_going(&going.work, &words, &requested).await;
            // A new line may have withdrawn this one while the model compared them.
            // Neither queue it for selection nor hand it straight to the worker.
            if let Some(why) = self.act_stopped(turn, &line.line, answer) {
                return (None, acts::not_taken(why));
            }
            let not = match same {
                Some(true) => Some((going.why, tasks::WORK_UNDER_WAY)),
                Some(false) => None,
                None => Some((tasks::NOT_COMPARED, tasks::WORK_NOT_COMPARED)),
            };
            if let Some((why, now)) = not {
                let told =
                    serde_json::json!({"ok": false, "why": why, "going": going.told, "now": now});
                return (Some(Act::new("tasks", "run", Some(why.to_owned()))), told);
            }
        }
        ask.tell = !is_skill && call.args["tell"] == true;
        use tasks::Reservation;
        // Only the newest speaker's wishes and exchanges were recalled.
        let theirs = answer.several.is_the_newest(call).then_some(line);
        let reservation = self.reserve_job(theirs, answer, &ask, skill.as_deref(), &task);
        match &reservation {
            Reservation::Queued(id) | Reservation::Existing(id) => {
                if matches!(reservation, Reservation::Queued(_)) {
                    answer.work_asked.push(id.clone());
                }
                let mut told = serde_json::json!({"state":"preparing","begun":false,"queued":id,
                    "already_queued":matches!(reservation, Reservation::Existing(_)),
                    "now":"The request is queued here. It has not been sent to the worker yet."});
                if !is_skill {
                    work::job_reply(&mut told, &call.args, on.as_deref());
                }
                return (Some(Act::new("tasks", "run", Some("asked".into()))), told);
            }
            Reservation::Busy => return (None, serde_json::json!({"ok":false,"why":"busy"})),
            Reservation::Direct => answer.work_asked.push(ask.id.clone()),
        }
        // A forget before selection must not fall through to a bare request.
        let senses = self.senses.clone();
        let forgot = answer.context_forgot_us;
        // A forget in this very answer already excluded all older context.
        // The new job on that line can still go on its own.
        let own_forget = answer.forgot;
        let started = blocking(move || {
            senses.take_in();
            if !own_forget && senses.forgot_us() != forgot {
                return Err("forgotten".into());
            }
            tasks.start(&ask, skill.as_deref(), &task)
        })
        .await;
        let (setting, mut told) = match started {
            Ok(tasks::Start::Blocked(id)) => (
                "asked".to_owned(),
                serde_json::json!({"ok": true, "state": "asked", "begun": false,
                    "waiting_for_answer_on_task": id}),
            ),
            Ok(tasks::Start::Reported(report)) => {
                use pai_msgs::WorkStatus;
                let status = match report.status {
                    WorkStatus::Failed => "failed",
                    WorkStatus::Unsure => "unsure",
                    WorkStatus::Done => "done",
                    WorkStatus::Stopped => "stopped",
                    WorkStatus::Started => "started",
                };
                let mut result =
                    serde_json::json!({"state":status, "reported_separately":report.owed});
                if let Some(why) = report.why {
                    result["begun"] = false.into();
                    result["why"] = tasks::short_code(&why).into();
                }
                (status.to_owned(), result)
            }
            Ok(tasks::Start::Taken { asked_us, taken_us }) => (
                "asked".to_owned(),
                serde_json::json!({"state": "taken", "asked_us":asked_us, "taken_us":taken_us,
                    "begun": null, "now": "The task service took the request. The agent hasn't confirmed a start."}),
            ),
            Ok(tasks::Start::Asked) => (
                "asked".to_owned(),
                serde_json::json!({"state": "asked", "begun": null, "now": tasks::WORK_ASKED}),
            ),
            Ok(tasks::Start::Begun(_)) if is_skill => (
                "accepted".to_owned(),
                serde_json::json!({"ok": true, "state": "started",
                    "body_and_light": tasks::SKILL_HAS, "voice": "yours", "now": tasks::SKILL_BEGUN}),
            ),
            Ok(tasks::Start::Begun(on)) => {
                let mut told =
                    serde_json::json!({"ok": true, "state": "started", "now": tasks::WORK_BEGUN});
                if let Some(on) = on {
                    told["on"] = on.into();
                }
                ("accepted".to_owned(), told)
            }
            Err(why) => {
                let why = tasks::short_code(&why);
                let mut refused = serde_json::json!({"ok": false, "why": why});
                if !is_skill {
                    refused["state"] = "failed".into();
                }
                (why, refused)
            }
        };
        if !is_skill {
            work::job_reply(&mut told, &call.args, on.as_deref());
            if theirs.is_none() {
                told["wishes"] =
                    "No preferences were sent. Only the latest speaker's were checked.".into();
            }
        }
        (Some(Act::new("tasks", "run", Some(setting))), told)
    }

    /// Whether what is `going` already brings them the `task` they asked for in `words`: the model's to say, and it is asked
    /// that alone. None when it can't be had.
    async fn is_going(&self, going: &[Value], words: &str, task: &Value) -> Option<bool> {
        if going.is_empty() {
            return Some(false);
        }
        let asked = format!(
            "Going already: {}\nThey said: {}\nWhat that comes to: {}\nIs this the same job?",
            serde_json::to_string(going).ok()?,
            Value::from(words),
            task
        );
        let ask = model::Ask::line(tasks::SAME_JOB.trim_end(), &asked, Vec::new())
            .of("whether that work is going already", model::A_WORD);
        match for_me::one_word(&*self.model, ask).await {
            Ok(word) if word.eq_ignore_ascii_case("yes") => Some(true),
            Ok(word) if word.eq_ignore_ascii_case("no") => Some(false),
            // What the model wrote may be of their words, so the journal has only that it was neither.
            Ok(_) => {
                eprintln!(
                    "pai-mind: whether that work is going already isn't known: neither yes nor no"
                );
                None
            }
            Err(why) => {
                eprintln!(
                    "pai-mind: whether that work is going already isn't known: {}",
                    why.0
                );
                None
            }
        }
    }

    /// The work that is going as `ask` asks for more like it; none when there is none. The same work twice may send a
    /// mail twice, so it is looked at first whether this is that ([`Self::is_going`]).
    fn under_way(
        &self,
        tasks: &dyn Tasks,
        skill: Option<&str>,
        ask: &TaskAsk,
        answer: &Answer,
    ) -> Option<tasks::Going> {
        let person = ask.person.as_deref();
        let to = match self.senses.private_room() {
            true => timers::To::Room,
            false => timers::To::One(person),
        };
        let mut works = self
            .senses
            .world()
            .and_then(|world| self.current_work(&world).or_else(|| work::of(&world)))
            .unwrap_or_default();
        let preparing = self.queued_beside(&works);
        works.retain(|one| {
            !answer
                .work_stopped
                .iter()
                .any(|id| id.is_none_or(|id| id == one.id))
        });
        let separate = |id: &String| !answer.work_asked.contains(id);
        let going = work::under_way(&works, skill, person)
            .filter(|one| one.ask.as_ref().is_none_or(separate));
        let now_us = clock::now_us();
        // Keep the same guard against a second start without claiming the first began.
        let mut why = tasks::UNCONFIRMED;
        let mut work = Vec::new();
        let mut told: Vec<_> = going
            .map(|one| {
                if let Some(goal) = &one.goal {
                    let mut job = tasks::job(goal, one.on.as_deref());
                    if one.waits_for == Some(pai_msgs::WaitsFor::Turn) {
                        job["queued"] = Value::Bool(true);
                    }
                    work.push(job);
                }
                if one.waits_for != Some(pai_msgs::WaitsFor::Turn) {
                    why = tasks::UNDER_WAY;
                }
                work::each(one, to, now_us)
            })
            .collect();
        let unanswered = tasks.unanswered();
        let pending = preparing
            .into_iter()
            .filter(|one| !unanswered.iter().any(|a| a.id == one.id));
        let unanswered = unanswered.iter().cloned().chain(pending).filter(|one| {
            one.skill.as_deref() == skill
                && separate(&one.id)
                && !work::another_person(one.person.as_deref(), person)
        });
        told.extend(unanswered.map(|one| {
            let mut job = tasks::job(&one.words, one.on.as_deref());
            job["queued"] = Value::Bool(true);
            work.push(job);
            tasks::not_known_yet(&one, to, now_us)
        }));
        (!told.is_empty()).then_some(tasks::Going { work, told, why })
    }

    async fn skills(&self) -> Value {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || actors.skills())
            .await
            .unwrap_or_default()
    }

    /// Where work can be sent, and whether an agent takes it now; nothing is asked of nobody.
    async fn places(&self) -> (Vec<String>, bool) {
        if self.tasks.is_none() {
            return (Vec::new(), false);
        }
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.places_taking())
            .await
            .unwrap_or_default()
    }

    async fn skills_listed(&self) -> (acts::Listed, Option<acts::PauseClock>) {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || {
            let list = senses.skills_listed();
            let here = list.pause_clock();
            (list, here)
        })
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

    /// The running apps' own phrases, and what the installed ones say about themselves.
    async fn app_phrases(&self) -> (Vec<pai_msgs::AppsTriggers>, Vec<pai_msgs::AppsHelp>) {
        let actors = self.actors.clone();
        tokio::task::spawn_blocking(move || {
            actors
                .apps()
                .map(|apps| (apps.phrases(), apps.helps()))
                .unwrap_or_default()
        })
        .await
        .unwrap_or_default()
    }

    /// `line` handed to a running program by its own phrase: its act for the decision when one was
    /// asked, whether it took the line, and what the model is told.
    async fn start_app(&self, line: &Line, call: &Call) -> (Option<Act>, bool, Value) {
        let (actors, line, args) = (self.actors.clone(), line.line.clone(), call.args.clone());
        let failed = |why: &str| (None, false, serde_json::json!({"ok": false, "why": why}));
        let (asked, took, told) = tokio::task::spawn_blocking(move || match actors.apps() {
            Some(apps) => app_phrases::start(apps, &line, &args),
            None => failed("not_there"),
        })
        .await
        .unwrap_or_else(|_| failed("failed"));
        (
            asked.map(|app| Act::new("apps", "start", Some(app))),
            took,
            told,
        )
    }

    /// What an installed program says about itself, as the model is told it.
    async fn app_help(&self, call: &Call) -> Value {
        let (actors, args) = (self.actors.clone(), call.args.clone());
        tokio::task::spawn_blocking(move || {
            let apps = actors.apps()?;
            Some(app_phrases::help(apps, &args))
        })
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| serde_json::json!({"ok": false, "why": "failed"}))
    }

    /// A running app's tool the model called: its act for the decision when the app was asked, and
    /// what the model is told, which it words as data from the app.
    async fn app_call(
        &self,
        line: &Line,
        app: &app_tools::Offered,
        call: &Call,
    ) -> (Option<Act>, Value) {
        let (actors, named) = (self.actors.clone(), self.app_named.clone());
        let (line, one, args) = (line.line.clone(), app.clone(), call.args.clone());
        let (asked, told) = tokio::task::spawn_blocking(move || match actors.apps() {
            Some(apps) => app_tools::call(apps, &named, &line, &one, &args),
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

    /// The world's copy can trail a start. Use the same report as the
    /// detailed reader, while the world says the task service is present.
    fn current_work(&self, world: &Value) -> Option<Vec<pai_msgs::TaskWork>> {
        world.get("self")?.get("tasks")?.as_array()?;
        self.works
            .lock()
            .ok()?
            .as_ref()
            .map(|now| now.tasks.clone())
    }

    async fn world(&self) -> Option<Value> {
        let senses = self.senses.clone();
        let (world, now, forgot) = tokio::task::spawn_blocking(move || {
            (senses.world(), clock::now_us(), senses.forgot_us())
        })
        .await
        .ok()?;
        if let Some(view) = &world
            && let Ok(mut company) = self.company.lock()
        {
            company.observe(view, now, forgot);
        }
        let mut world = world?;
        if let Some(work) = self.current_work(&world) {
            world["self"]["tasks"] = serde_json::to_value(work).ok()?;
        }
        Some(world)
    }

    async fn time(&self, at: Option<u64>) -> Option<String> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || {
            at.map_or_else(|| senses.time(), |at| senses.time_at(at))
        })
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
                .find(|kept| kept.id == line && !kept.words.trim().is_empty())
                .map(|kept| kept.words.clone())
        });
        handed.or_else(|| self.senses.heard_words(line))
    }

    /// The lamp's own last lines and the ones said to it, oldest first, but for `now`: the
    /// lines being answered, which the model is given by themselves.
    async fn last_lines(&self, now: &[String]) -> Vec<Own> {
        self.last_lines_at(now, clock::now_us).await
    }

    /// [`Self::last_lines`] by `clock`, read once the senses have answered.
    async fn last_lines_at(&self, now: &[String], clock: impl FnOnce() -> u64) -> Vec<Own> {
        let senses = self.senses.clone();
        let (mut said, forgot_us) =
            tokio::task::spawn_blocking(move || (senses.own_lines(), senses.forgot_us()))
                .await
                .unwrap_or_default();
        let now_us = clock();
        self.withhold_while_told(&said, now_us);
        for line in &mut said {
            if let Some(secret) = self.untold(&line.of) {
                line.text = secret.told().to_owned();
                line.unheard.clear();
            }
        }
        if let Ok(mut just_said) = self.just_said.lock() {
            just_said.take_if(|said| said.said_us <= forgot_us);
            // The voice tells the line of a talk after its end, and the end may be lost: asked in
            // between, the model knew nothing of the answer it had just given, and gave it again
            // (the main test lamp, 25 Dec 14:03:31).
            // It goes with the other last lines too, when nobody looked while its line was told.
            just_said.take_if(|just| {
                let since = Duration::from_micros(now_us.saturating_sub(just.began_us));
                let over = Duration::from_micros(now_us.saturating_sub(just.over_us));
                over >= OWN_KEEPS || said.iter().any(|line| line.lamps() && line.ago < since)
            });
            said.extend(just_said.as_ref().map(|just| Own {
                ago: Duration::from_micros(now_us.saturating_sub(just.over_us)),
                theirs: false,
                by: Sayer::default(),
                text: if just.whole {
                    just.text.clone()
                } else {
                    let words: String = just.text.chars().take(OWN_CHARS).collect();
                    let words = words.replace('"', "'").replace(['\n', '\r'], " ");
                    let from = self.held.came_from(std::slice::from_ref(&just.line));
                    let (you, it) = held::you(from);
                    format!(
                        "{you} were saying{it}: \"{words}\" (nobody told you yet how much was heard)"
                    )
                },
                cut: false,
                as_is: !just.whole,
                of: vec![just.line.clone()],
                unheard: String::new(),
            }));
        }
        self.held.forget(forgot_us);
        if let Ok(mut lines) = self.lines.lock() {
            lines.retain(|kept| kept.at_us > forgot_us);
            said.extend(
                lines
                    .iter()
                    .filter(|kept| !now.contains(&kept.id) && !kept.words.trim().is_empty())
                    .map(|kept| Own {
                        ago: Duration::from_micros(now_us.saturating_sub(kept.at_us)),
                        theirs: true,
                        by: kept.by.clone(),
                        text: kept.words.trim().to_owned(),
                        cut: false,
                        as_is: false,
                        of: vec![kept.id.clone()],
                        unheard: String::new(),
                    })
                    .filter(|line| line.ago < OWN_KEEPS),
            );
        }
        self.held.forget_asked(forgot_us);
        said.extend(self.held.not_done_yet(now));
        said.sort_by_key(|line| std::cmp::Reverse(line.ago));
        said
    }

    /// Only the known addressee's list, beside recall. No fallback to a bystander or the room.
    async fn learned(&self, person: Option<String>) -> String {
        let Some(id) = person else {
            return String::new();
        };
        let senses = self.senses.clone();
        let lines = tokio::task::spawn_blocking(move || senses.learned(&id))
            .await
            .unwrap_or_default();
        learned_note(&lines)
    }

    /// Who said `line`, as it came ([`LineKept::by`]); none is a line this program doesn't hold.
    fn sayer_of(&self, line: &str) -> Option<Sayer> {
        let lines = self.lines.lock().ok()?;
        let kept = lines.iter().find(|kept| kept.id == line)?;
        Some(kept.by.clone())
    }

    /// The number of the voice that said `line`, where no face was seen saying it and it is known. Blocking.
    pub(crate) fn voice_said(&self, line: &str) -> Option<u64> {
        let heard = self.senses.heard_line(line)?;
        let sound = heard.sound.filter(|_| heard.face.is_none())?;
        pai_msgs::HeardSound::surely(sound.voice, sound.sure)
    }

    /// `line` as the voice told it; none once it is let go of, by a forget or a new start.
    async fn line_told(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let (senses, line) = (self.senses.clone(), line.to_owned());
        tokio::task::spawn_blocking(move || senses.heard_line(&line))
            .await
            .ok()
            .flatten()
    }

    /// What the thinking is aware of and what its looks have found, in the world view this answer is told from.
    fn aware(&self, world: Option<&Value>) -> Option<String> {
        let (now_us, forgot_us) = (clock::now_us(), self.senses.forgot_us());
        let found = found::note(world, now_us, forgot_us, self.senses.private_room());
        awareness(world.and_then(mind_in).as_ref(), &found, now_us, forgot_us)
    }

    /// A `web_search` the model called: begun, and told when it is there ([`looked`]). A read, not an
    /// act: nothing joins the decision's acts.
    /// `heard`: what they have heard with the call.
    async fn web_search(&self, (turn, line): (u64, &Line), call: &Call, heard: &str) -> Value {
        match search::query_of(&call.args) {
            Some(query) => self.look_up((turn, line), query, heard).await,
            None => serde_json::json!({"ok": false, "why": search::why::NO_QUERY}),
        }
    }

    /// A `see` the model called: what it is told beside the picture, or why there is none. A read, as
    /// a search is. The picture is kept in `answer` for the model's next message alone, so no record
    /// of the results has it. It is one taken since they had asked, and since this answer's own acts changed what it shows.
    /// `there`: whether the turn asked before it has ended.
    async fn see(
        &self,
        line: &Line,
        call: &Call,
        there: Option<bool>,
        answer: &mut Answer,
    ) -> Value {
        let senses = self.senses.clone();
        // The eyes give their newest, which may be from before the question: what they held up then wasn't there yet.
        let since_us = line.said_us().max(answer.view_us);
        let they_asked = !line.is_note() && !self.at_its_time(&line.line);
        let seen = tokio::task::spawn_blocking(move || senses.see(since_us, they_asked)).await;
        let (told, bytes) = match seen {
            Ok(Ok(seen)) => {
                let world = self.world().await;
                let told = see::told(&seen.glimpse, line.said_us(), there, world.as_ref());
                let bytes = seen.jpeg.len();
                answer.pictures.insert(call.id.clone(), seen.jpeg);
                self.held.took_a_picture(&line.line, line.said_us());
                (told, bytes)
            }
            Ok(Err(why)) => (serde_json::json!({"ok": false, "why": why}), 0),
            Err(_) => (serde_json::json!({"ok": false, "why": see::why::AWAY}), 0),
        };
        eprintln!(
            "pai-mind: line {}: see: {} ({bytes} bytes)",
            line.line,
            told["why"].as_str().unwrap_or("a picture")
        );
        told
    }

    /// The picture of a skill that looks ([`acts::LOOKS`]), once its run was taken and the head has come to rest where
    /// that put it. `result` has it from here on, and without one says so in place of the skill's note. Once they have
    /// taken it back, or hear this answer no more, nothing of them is looked at, and no picture goes to a model.
    /// What it gives back is what the skill's function is to run with once more ([`see::Found::again`]).
    async fn look_for_it(
        &self,
        (turn, line): (u64, &Line),
        call: &Call,
        result: &mut Value,
        answer: &mut Answer,
    ) -> Option<serde_json::Map<String, Value>> {
        let note = std::mem::replace(&mut result["next"], see::UNSEEN.into());
        result["picture"] = serde_json::json!({"ok": false, "why": rules::why::SUPERSEDED});
        let senses = self.senses.clone();
        let rests = tokio::task::spawn_blocking(move || {
            let began = std::time::Instant::now();
            while began.elapsed() < see::ARRIVED {
                match senses.body_moves() {
                    // Nobody says how it stands: the picture tells whether the head moved.
                    None => return None,
                    // Before a pose can have begun, what moved was its glance at who called, and a
                    // head that is still again has not gone down yet.
                    Some(false) if began.elapsed() >= see::BEGINS => return Some(true),
                    Some(_) => {}
                }
                std::thread::sleep(see::FRAME);
            }
            Some(false)
        });
        let there = tokio::select! {
            there = rests => there.unwrap_or_default(),
            () = self.nobody_waits(turn, answer) => return None,
        };
        // Both can be so at once, and then either is taken.
        if self.taken_back(turn) || answer.out.is_closed() {
            return None;
        }
        answer.view_us = clock::now_us();
        let picture = self.see(line, call, there, answer).await;
        if self.taken_back(turn) || answer.out.is_closed() {
            answer.pictures.remove(&call.id);
            return None;
        }
        if picture["ok"] == true {
            result["next"] = note;
        }
        let mut again = None;
        if picture["ok"] == true
            && let Some(first) = call.args[acts::LOOKS]["first"].as_str()
        {
            let question = see::of_their_words(first, &line.all_words());
            match self.check_first(&question, call, (turn, answer)).await {
                Some(found) => {
                    result["found"] = found.tell.into();
                    again = found.again;
                }
                None => result["next"] = see::UNCHECKED.into(),
            }
        }
        result["picture"] = picture;
        again
    }

    /// Until they have taken back what they asked in `turn`, or hear its answer no more.
    async fn nobody_waits(&self, turn: u64, answer: &Answer) {
        loop {
            let turned = self.turned.notified();
            if self.taken_back(turn) {
                return;
            }
            tokio::select! {
                () = turned => {}
                () = answer.out.closed() => return,
            }
        }
    }

    /// What `question` finds in the picture `call` brought, before a word of it is said.
    async fn check_first(
        &self,
        question: &str,
        call: &Call,
        (turn, answer): (u64, &Answer),
    ) -> Option<see::Found> {
        let picture = see::alone(answer.pictures.get(&call.id)?);
        let ask = Ask {
            messages: vec![
                serde_json::json!({"role": "system", "content": question}),
                serde_json::json!({"role": "user", "content": [picture]}),
            ],
            ..Ask::default()
        }
        .of("a picture checked before its words", see::A_CHECK);
        let mut pieces = self.model.ask(ask);
        let whole = async {
            let mut text = String::new();
            while let Some(piece) = pieces.recv().await {
                match piece {
                    Piece::Text(more) => text.push_str(&more),
                    Piece::Done => return see::found(&text),
                    _ => return None,
                }
            }
            None
        };
        let found = tokio::select! {
            found = tokio::time::timeout(see::CHECKED, whole) => found.ok().flatten(),
            () = self.nobody_waits(turn, answer) => return None,
        };
        if found.is_none() {
            eprintln!("pai-mind: a picture was to be checked before its words, and no answer came");
        }
        found
    }

    /// The speaker of this line must still be the sole listener when the eyes reply.
    /// A read has no decision entry. Neither a name nor a person id comes from the model.
    async fn visit_sharing(&self, answer: &Answer) -> Value {
        let Some((person, forgot)) = answer.person.clone() else {
            return status::none(status::PRIVATE);
        };
        let senses = self.senses.clone();
        let actors = self.actors.clone();
        let face = answer.face_n;
        let read = tokio::task::spawn_blocking(move || {
            let alone = || {
                let world = senses.world();
                let speaker = person_with(face, world.as_ref());
                speaker.as_ref() == Some(&person)
                    && remembered::alone_in_view(world.as_ref()) == speaker
                    && senses.forgot_us() == forgot
            };
            if !alone() {
                return status::none(status::PRIVATE);
            }
            let body = serde_json::json!({"visit_sharing":person});
            let read = actors.ask(acts::EYES_WHO, &new_id("visits"), &body);
            if !alone() {
                return status::none(status::PRIVATE);
            }
            match read {
                Ok(reply) if reply["error"].is_null() && reply["visits"].is_boolean() => {
                    serde_json::json!({"ok":true,"may_tell_others_you_were_here":reply["visits"]})
                }
                _ => status::none(status::why::AWAY),
            }
        })
        .await;
        status::told(read.unwrap_or_else(|_| status::none(status::why::FAILED)))
    }

    /// A `status` the model called: what is set up, as the program that holds it says. A read, as a
    /// search is.
    async fn status(&self, line: &Line, call: &Call, answer: &mut Answer) -> Value {
        if call.args["of"] == status::VISITS {
            if line.is_note()
                || answer.several.mixed()
                || call.args.as_object().is_none_or(|a| a.len() != 1)
            {
                return status::none(status::PRIVATE);
            }
            let reply = self.visit_sharing(answer).await;
            if reply["ok"] == true {
                self.private_answer(sign_in::Secret::Visits, answer);
            }
            return reply;
        }
        let Some(of) = (status::OF.into_iter())
            .chain([status::YOURSELF, status::VOICES])
            .find(|of| call.args["of"].as_str() == Some(of))
        else {
            return status::none(status::why::UNKNOWN);
        };
        let (senses, asked_in) = (self.senses.clone(), line.line.clone());
        let model = self.model.clone();
        // Nobody asked in a program's note, so there is nobody to tell of their accounts.
        let nobodys = line.is_note();
        let read = tokio::task::spawn_blocking(move || match of {
            status::ACCOUNTS if nobodys => status::none(status::why::NOT_THEIRS),
            status::ACCOUNTS => senses.accounts(&asked_in),
            status::YOURSELF => {
                status::runs_on(&model.name(), model.by_their_key(), senses.agent())
            }
            status::VOICES => status::voices(),
            status::COMPUTER => status::with_agent(senses.status(of), senses.agent()),
            _ => senses.status(of),
        });
        let answer = read
            .await
            .unwrap_or_else(|_| status::none(status::why::FAILED));
        eprintln!(
            "pai-mind: line {}: status of {of}: {}",
            line.line,
            answer["why"].as_str().unwrap_or("told")
        );
        status::told(answer)
    }

    async fn recall(
        &self,
        line: &str,
        words: &str,
        person: Option<String>,
        of_a_line: bool,
    ) -> remembered::Found {
        let senses = self.senses.clone();
        let asked = remembered::Asked {
            line: line.to_owned(),
            words: words.to_owned(),
            person,
            of_a_line,
            days: None,
        };
        let so_far = Arc::new(std::sync::Mutex::new(remembered::Found::default()));
        let came = Arc::clone(&so_far);
        let asked = tokio::task::spawn_blocking(move || {
            senses.find(&asked, &|found| {
                if let Ok(mut so_far) = came.lock() {
                    *so_far = found;
                }
            })
        });
        match tokio::time::timeout(RECALL_WITHIN, asked).await {
            Ok(Ok(found)) => found,
            // Memory is still at the line's meaning: what its words found has been there a while.
            _ => so_far.lock().map(|found| found.clone()).unwrap_or_default(),
        }
    }
}

/// An answer the talk is at ([`Mind::talk_begins`]).
struct AtIt<'a>(&'a Mind, String);

impl Drop for AtIt<'_> {
    fn drop(&mut self) {
        self.0.talk(|state| {
            if state.answers.as_deref() == Some(&self.1) {
                state.at_it = false;
            }
        });
    }
}

/// What the decisions' thread says, in order.
enum Publish {
    /// A decision, and who waits for it to have gone out.
    Decision(Option<Decision>, Option<tokio::sync::oneshot::Sender<()>>),
    Talk(pai_msgs::TalkState),
}

/// What a line was the answer to.
enum Came {
    /// Their yes or no to a question of the lamp's own, and this call is made with it.
    Call(Call),
    /// Their agent has it, or why it hasn't.
    Agent(work::Answered),
}

/// What came of asking somebody first ([`asked_first`]).
enum Yes {
    Said,
    /// They said no, to a skill that is told so too ([`acts::ASKS_THEN`]).
    SaidNo,
    /// It was done with it in this very answer: what the model is told of that.
    Already(Value),
    /// More was said since, or the voice let the answer go.
    Cut,
    /// They haven't said it: they are asked in this answer.
    AskFirst,
    /// They said it before they had been told all of it: they are asked again in this answer.
    TooSoon,
    /// So they are when somebody said no behind it.
    HeldBack,
}

impl Yes {
    /// What the talk is told to ask them, `ask`, with why it asks again.
    fn asks(&self, ask: Value) -> Value {
        match self {
            Self::TooSoon => asked_first::ask_again(ask),
            Self::HeldBack => asked_first::ask_after_a_no(ask),
            _ => ask,
        }
    }
}

/// One answer as it is made: where its clauses go, what is still to be cut, and what it did.
struct Answer {
    /// An answer carrying a private result cannot be quoted as context for a later line.
    private_words: bool,
    out: mpsc::Sender<String>,
    said: bool,
    acts: Vec<Act>,
    /// The text sent so far ends in whitespace, or none was sent.
    spaced: bool,
    /// The calls it wrote as words in this round: nothing was called, and the model is told so.
    written: Vec<String>,
    /// The acts have run, and the next words are the first after them.
    after_acts: bool,
    /// How much of `text` was sent before this round.
    told: usize,
    id: String,
    cause_id: String,
    /// When its line was asked ([`Line::said_us`]).
    asked_us: u64,
    /// The earlier lines it answers too.
    also: Vec<String>,
    /// How many acts the decision held when it was said at the first words.
    told_acts: Option<usize>,
    /// How many calls its rounds before made: the next one's ask goes on counting from there.
    called: usize,
    /// How many of those were a person's stop alone ([`acts::STOP`]).
    stops: usize,
    /// It has seen a picture or thought back: no work is handed over in it ([`tasks::hands_over`]).
    ask_first: bool,
    /// It has seen a picture: nothing is forgotten in it either, and no app asked.
    pictured: bool,
    /// Each ask of the model, in order.
    rounds: Vec<Round>,
    /// How long each read before the first ask of the model took, as [`READS`] names them.
    reads: Option<[std::time::Duration; READS.len()]>,
    /// And how long each wait for an answer before it.
    waits: Waits,
    /// How long after the line came its first words went.
    first: Option<std::time::Duration>,
    started: std::time::Instant,
    /// The work going, when a stop in this answer has to be told which.
    which: Option<tasks::AskedWhich>,
    /// What somebody is asked for their yes to in this answer.
    asks_first: Option<Asked>,
    /// A second question (for example, who set the lamp up) can replace
    /// asks_first. It cannot release saves or removals in this answer.
    forget_pending: bool,
    /// What they were asked before this line that it can answer.
    was_asked: Option<Asked>,
    /// What they answered in this answer, what that was to it, and whether it has been done.
    their_yes: Option<(Asked, Reply, bool)>,
    /// The work this answer has stopped, by its number; none for the only one that was going. The world
    /// view may still have it as going.
    work_stopped: Vec<Option<u64>>,
    /// Request ids issued in this answer. An earlier answer may already have
    /// started work for a line that is still waiting to be heard.
    work_asked: Vec<String>,
    /// Memory's id of who said its line, found as the line came: they may be out of view by the
    /// time it is kept. With the newest forget then: one since may have been of them.
    person: Option<(String, u64)>,
    /// The lines it is to, where they may be of more than one person.
    several: whose::Several,
    /// The number of the face that said its line, as it came ([`number_of`]).
    face_n: Option<u64>,
    /// Which call of its round is being asked for, from 0.
    asking: usize,
    /// What came of each question they answered, once that was acted on: by which call of its round, and
    /// what the model was told of it at the round's end.
    came_of_yes: Vec<(Asked, usize, Option<Value>)>,
    /// The kept things it was told, by memory's number ([`remembered::CORRECT`]), with their words.
    kept: Vec<(u64, String)>,
    /// Each wish it was told, in its order ([`acts::NOT_ANY_MORE`]).
    wishes: Vec<remembered::Wish>,
    /// What it was told the lamp would like to tell them, by its skill's name ([`its_wish`]), and which of it its words tell of.
    waits_told: Vec<String>,
    /// With how much of its words stood before that.
    tells: Vec<(String, usize)>,
    /// Which of them, and of those still in doubt, its line lets the lamp off, asked beside it ([`let_off`]).
    let_off: Option<(let_off::Asking, let_off::AskedOf)>,
    /// Whether they want not to be heard, until the look back has asked if that is in doubt ([`unheard`]).
    may_be_unheard: Option<unheard::Told>,
    before: Vec<pai_msgs::TaskExchange>,
    /// What memory had already forgotten when the exchange and wishes were read.
    context_forgot_us: u64,
    work_privacy: tasks::WorkPrivacy,
    wish_changes: tasks::WishChanges,
    /// The rest of what was cut, to say behind it ([`rest`]).
    rest: Option<rest::Rest>,
    /// The numbered work this answer was offered, including its store.
    work_read: Option<Arc<pai_msgs::TasksProgress>>,
    /// The places it was offered for work ([`tasks::choice_of`]).
    places: Vec<String>,
    /// The words that reached the door, as sent: what the line is journalled as answered with.
    text: String,
    /// Where in `text` a look's own "let me look" ends ([`search::say_of`]), with which this answer began.
    says_it_looks: Option<usize>,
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
    /// The feeling it is in by now.
    feeling: Option<marks::Marked>,
    /// The feeling the lamp holds: by the world as this line came, then by this answer's own marks.
    held: Option<pai_msgs::FeltKind>,
    /// How many feelings the voice was told in this answer.
    feels: usize,
    /// How many were asked.
    marked: u32,
    /// The acts its marks asked, by name, each with its ask.
    marked_acts: Vec<(String, String)>,
    /// The pictures it saw ([`see`]), by the call that asked for each, until the model is given them.
    pictures: std::collections::HashMap<String, Vec<u8>>,
    /// When its own acts last changed what a picture shows ([`acts::changes_the_view`]), on [`clock::now_us`]'s
    /// clock: 0, not yet.
    view_us: u64,
    /// The acts it called, begun or waiting their turn, that no mark has named yet: the first mark
    /// of one is that act (the PM, 25 Dec), as the model writes "[bob] Like this!" of the bob it
    /// has just called.
    begun: Vec<String>,
    /// The lights its words marked, by their asks: one that waits for its phrase would lie over a light set for them meanwhile.
    lit: Vec<String>,
    /// It has just set a light for them, and no mark has named it yet: the first one is that light.
    set_light: bool,
    /// How many characters went to the door.
    sent_chars: u32,
    /// Where the marked phrases go, for a caller that says when each begins.
    marks_out: Option<WordMarks>,
    /// Something was forgotten at this line's ask ([`acts::FORGET`]).
    forgot: bool,
    /// Memory's id of whoever this answer has forgotten everything about, for their face, if they asked for that too.
    forgotten: Option<String>,
    /// What the person asks from then on was kept, or taken back, at this line's ask
    /// ([`acts::is_a_wish`]): the line has its answer, words or none.
    heeded: bool,
    /// The parsed quiet mark in this round, even when it has no words.
    chose_quiet: bool,
    /// A search took this line and owns the telling, even if it has finished already.
    lookup_started: bool,
    /// A running program took its line in this round ([`app_phrases::START_APP`]): it answers, and
    /// only what else the line asked is told here.
    handed_on: bool,
    /// This line asked memory to forget something, whatever memory answered. Kept, the line itself
    /// would be something of it: asked again, memory would forget that and the lamp say it was done.
    names_it: bool,
    /// What memory still keeps closest to a forget's words, as this line's forgets that took something
    /// were told it ([`acts::CLOSEST`]): none of it is forgotten at this line, only at a later line of
    /// theirs, once they have answered.
    offered: Vec<String>,
    /// Its rows of the day's record.
    telling: record::Telling,
}

/// What the correction `result` tells of took the place of, in the words `kept` had for it: a number
/// alone doesn't show that it was another thing's. Null when what is right took nothing's place.
fn put_aside(result: &Value, kept: &[(u64, String)]) -> Value {
    let replaced = result[acts::WAS].as_u64();
    let old = kept.iter().find(|(number, _)| Some(*number) == replaced);
    old.map_or(Value::Null, |(_, words)| words.clone().into())
}

/// How an answer ended, as the voice is told it: a line with no words is a whole answer with none.
fn end_of(ended: &str) -> pai_msgs::AnswerEnd {
    match ended {
        ended::WHOLE | quiet::NO_WORDS => pai_msgs::AnswerEnd::Whole,
        quiet::CUT | quiet::SUPERSEDED => pai_msgs::AnswerEnd::Cut,
        _ => pai_msgs::AnswerEnd::Failed,
    }
}

/// Where an answer's marked phrases begin, for who gives the voice its words, each with what was
/// asked of `pai-act` to go with it, if anything was.
pub type WordMarks = Arc<std::sync::Mutex<Vec<Marked>>>;
pub(crate) type Marked = (pai_msgs::WordMark, Option<pai_msgs::ActRequest>);

/// The most a stopped answer waits for the rest of its model's round: what its words promised
/// is asked within this, or not at all.
pub const PROMISED_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The most the first words of an answer to a line that speech to text failed on are waited for: then the lamp says its
/// own line of what is wrong. A model on a good link has begun by then (its target is a first word at about two seconds,
/// [`model::FIRST_WITHIN`]); one on the link that failed the hearing would be waited for as long as its client waits.
pub const UNHEARD_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The model's stop, asked of `pai-gate` off the answer's task: what the model is told of it.
async fn stop(actors: Arc<dyn acts::Actors>, asked: (String, u64), ask: String) -> Value {
    tokio::task::spawn_blocking(move || acts::stop(actors.as_ref(), &asked.0, asked.1, &ask))
        .await
        .unwrap_or_else(|_| serde_json::json!({"ok": false, "why": "failed"}))
}

/// An answer a newer line ended before a word of it was heard: what is left of its model's round is
/// read for a stop alone, beside the newer line's answer, and `calls` are those already read. "Be
/// quiet." stays asked when somebody says "Okay." a second later. A line that takes it back ends the reading, whichever
/// comes after it: "Be quiet." "Okay." "No, go on."
async fn stop_found_late(
    (mind, turn): (Arc<Mind>, u64),
    mut pieces: mpsc::Receiver<Piece>,
    mut calls: Vec<Call>,
    asked: (String, u64),
    ask: String,
) {
    loop {
        let turned = mind.turned.notified();
        if mind.taken_back(turn) {
            return;
        }
        if calls.iter().any(|call| call.name == acts::STOP) {
            break;
        }
        let piece = tokio::select! {
            () = turned => continue,
            piece = pieces.recv() => piece,
        };
        match piece {
            Some(Piece::Text(_)) => {}
            Some(Piece::Calls(more)) => calls.extend(more),
            Some(Piece::Done | Piece::Failed(_) | Piece::UsageLimit(_)) | None => return,
        }
    }
    let line = asked.0.clone();
    let told = stop(mind.actors.clone(), asked, ask).await;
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

/// Whether a function's act ends with a `act/progress`: one that only reads has none.
fn has_outcome(call: &Call) -> bool {
    let schedule = pai_schedule::tools::is_tool(&call.name);
    !acts::only_asks(call) && (!schedule || pai_schedule::tools::changes(&call.name))
}

/// What a line's answer reads before it asks the model, all at once: the slowest one is the wait.
const READS: [&str; 7] = [
    "world",
    "time",
    "memory",
    "settings",
    "own lines",
    "learned",
    "names",
];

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

/// What stands between a line and the first ask of the model beside those reads, each a wait for the answer to another
/// question. Not told, 14 of 137 answers were late by up to 4 s and nobody could say for what (28 Dec, #13080).
#[derive(Debug, Default)]
struct Waits {
    /// The talk begun at the pause, until it is put together.
    begun: Duration,
    /// Whether better words ask the same.
    same: Duration,
    /// What a question that waits got for an answer.
    theirs: Duration,
    /// Whether they want the rest of an answer that was cut.
    rest: Duration,
    /// Whether they want not to be heard.
    unheard: Duration,
}

impl Waits {
    /// For the journal: "the talk begun 0 ms, the same request 3 ms, ...".
    fn told(&self) -> String {
        let ms = |took: Duration| took.as_millis();
        format!(
            "the talk begun {} ms, the same request {} ms, their answer {} ms, the rest {} ms, not to be heard {} ms",
            ms(self.begun),
            ms(self.same),
            ms(self.theirs),
            ms(self.rest),
            ms(self.unheard)
        )
    }
}

/// Of an answer that came to its end without a word, for the journal: whether the model wrote that it stays quiet, or no
/// word. To whoever asked both are silence, and the two want different mends (#13165, 29 Dec).
fn no_word(ended: &str, spoke: bool, chose_quiet: bool) -> &'static str {
    match (ended == ended::WHOLE && !spoke, chose_quiet) {
        (false, _) => "",
        (true, true) => "; quiet was chosen",
        (true, false) => "; no word came",
    }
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

/// The most times one answer asks the model: a bound against one that never stops calling, far above
/// what an ask takes.
pub const MOST_ROUNDS: usize = 8;

/// What goes on an answer's words as they stop for a call or a look back ([`Mind::whole_so_far`]): no
/// words, so whoever joins the pieces has the same answer. Said aloud, it is `TalkPiece::whole_so_far`.
pub(crate) const WHOLE_SO_FAR: &str = "";

/// Why an answer isn't shown what it has done, none where it is, once its words are out ([`Mind::left_undone`]): one to a person's line,
/// with functions to call. Not beside a question that waits for their yes ([`asked_first`]), before this line or from
/// this answer, nor in a care turn, where nothing is to be done but stay with them. Nor one whose words aren't kept
/// (`private_words`): [`undone::counts_on`] sends them to another model.
fn no_look(line: &Line, ask: &Ask, answer: &Answer) -> Option<&'static str> {
    if answer.stopped.is_some() {
        Some("it was stopped")
    } else if answer.was_asked.is_some() || answer.asks_first.is_some() {
        Some("a question waits for their yes")
    } else if ask.tools.is_empty() {
        Some("nothing to call")
    } else if answer.private_words || line.is_note() || line.care {
        // Which of them is nobody's to read in a journal.
        Some("not behind such an answer")
    } else {
        None
    }
}

/// The model is told that what it wrote is no call: it calls then, or says that it didn't. Not told, it had said "There,
/// a reading light for you. Better?" in the dark: 13 of 15 lights that were asked for and not made (Bench M2, 26 Dec).
fn written_note(written: &[String], tools: &[Value]) -> Value {
    if tools.is_empty() {
        // The app's text is data. Do not repeat it as instructions in this message.
        return serde_json::json!({"role": "user", "content":
            "(For you to know, not said by anybody: you wrote a call in your words. It did nothing. They heard neither it nor what you wrote after it. There are no functions to call now. Tell them in plain words what came of the app's answer.)"});
    }
    let each = written.join(" ");
    serde_json::json!({"role": "user", "content": format!(
        "(For you to know, not said by anybody: you wrote {each} in your words. That is no call: nothing was called and \
    nothing is done yet. They heard neither it nor what you wrote after it. Call the function, or tell them that it isn't done.)"
    )})
}

impl Answer {
    // The list it was told is of whoever said the newest line, and nobody else's.
    fn wish_for(&self, call: &Call) -> Option<&remembered::Wish> {
        let at = call.args["number"].as_u64()?.checked_sub(1)?;
        if !self.several.is_the_newest(call) {
            return None;
        }
        self.wishes.get(usize::try_from(at).ok()?)
    }

    /// The id its round's call `at` is asked by: no two of one answer have the same.
    fn ask_id(&self, at: usize) -> String {
        format!("{}-a{}", self.id, self.called + at + 1)
    }

    /// Whose answer to the lamp's own question brought `call`, if one did: it is for them, whoever else
    /// speaks in the lines this answer is to.
    fn whose_yes(&self, call: &Call) -> Option<&Whose> {
        let (asked, ..) = self.their_yes.as_ref()?;
        (asked.call() == Some(call)).then_some(&asked.whose)
    }

    /// What the talk is told to ask them, `ask`, once it is known what `will` be done with their yes, all of
    /// which they have to have been told. `yes`: what they have said to it by now.
    fn asks_of(&mut self, yes: &Yes, will: String, ask: Value) -> Value {
        if let Some(asked) = &mut self.asks_first {
            asked.will = Some(will);
        }
        yes.asks(ask)
    }

    /// Here its words begin to tell of the wish of `skill`, if that was one it was told.
    fn tells_of(&mut self, skill: String) {
        let known = |(told, _): &(String, usize)| *told == skill;
        if self.waits_told.contains(&skill) && !self.tells.iter().any(known) {
            self.tells.push((skill, self.text.trim_end().len()));
        }
    }

    /// The wishes it has told them of: those with words behind their mark.
    fn told_of(&self) -> Vec<String> {
        let end = self.text.trim_end().len();
        let told = self.tells.iter().filter(|(_, at)| *at < end);
        told.map(|(skill, _)| skill.clone()).collect()
    }

    /// Its decision as its first words go: what it has done so far.
    fn begun(&self) -> Decision {
        Decision {
            id: self.id.clone(),
            cause: "line".to_owned(),
            cause_id: self.cause_id.clone(),
            also: self.also.clone(),
            acts: self.acts.clone(),
            models: self.telling.by().models(),
            said: true,
            says: Vec::new(),
            quiet: None,
            withheld: self.telling.withheld(),
            over: None,
            about: None,
            tells: Vec::new(),
            sleeps: None,
        }
    }

    fn asked_at(&self) -> std::time::Duration {
        self.started.elapsed()
    }
}

#[cfg(test)]
mod tests;
