//! What a picture shows, written down fully beside the thought (the PM's 23:49 on #12464, point
//! 5): a call of its own to the stream's model, so no step waits for it. One runs at a time, and
//! the model says itself whether anything changed since the picture it last wrote down, which it is
//! shown beside the new one, each with its age (contract 0.123). It is never given its old words: a
//! mistake in them would be read as something seen. What it writes is kept for the day by
//! [`crate::seen::SeenDay`].
//!
//! It is asked only of a picture that is another one than the last it was asked of in that place, which the lamp tells by itself
//! ([`crate::another`]): the cheap question goes by the finest measure, any cell once nothing moves, as a cup is one cell, and what
//! it finds begins a thought (the product owner and the PM on #13196, 30 December).
use crate::another::{Grey, MUCH, Pictures};
use crate::record::labelled;
use crate::stream::{Call, Frame, View, Who, ago, for_how_long, quoted, with_pictures};
use pai_mind::model::{Ask, Model};
use pai_msgs::head_settle::Pose;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the model is asked of a picture alone (`deploy/robots/lamp/thought/describe.md`).
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/describe.md");
/// What it is asked of the picture last written down and the one of now.
pub const AGAIN: &str = include_str!("../../../deploy/robots/lamp/thought/describe-again.md");
/// The least time between two descriptions' starts.
pub const EVERY: Duration = Duration::from_secs(10);
/// But at once where half of a place is another picture than when it was last asked of ([`MUCH`]), so long behind the last look at the earliest. A flame of four seconds fell between two looks: on film such a
/// look has each fire that flares up, for 1.4 times the looks. A fall changes 20 to 42 of 100 cells, as sitting down does, and is seen with the next. From ten cells on it was 2.6 times the looks,
/// whenever somebody moved (the PM, Look-up, Radio, Quiet 2 and Quiet on #13270, 31 December; `tools/brain-counts/films/when_to_look.py`).
const SOONEST: Duration = Duration::from_secs(2);
/// A description not whole in this long is let go.
pub const WITHIN: Duration = Duration::from_secs(20);

/// How a description ended.
#[derive(Clone, PartialEq, Eq)]
pub enum Ended {
    /// Written, for the picture taken at `at_ms` on the wall clock.
    Written {
        at_ms: u64,
        text: String,
        /// What it shows that the one written down before didn't, if it was shown that one.
        new: Option<New>,
    },
    /// The picture taken at `at_ms` shows nothing else than the one last written down of the same place,
    /// taken at `of_ms`.
    Same {
        of_ms: u64,
        at_ms: u64,
    },
    Failed(String),
}

/// The most the lamp's own move may move a still thing in the picture (`Pose::moved`), as a share of its width or
/// height, for two pictures to be of the same place. Beside one moved by 5 % the model found the thing that came 6 of 6 times and
/// nothing where nothing came, 12 of 12; by 20 % it called what was there all along new, 18 of 18 (#13006).
pub const SAME_PLACE: f32 = 0.05;

/// The most places of which a picture is kept, a small one each: the newest. The arm has five joints, and could
/// stand in thousands of ways.
const MOST_PLACES: usize = 32;

/// Whether two pictures are of the same place. Of a body that doesn't say how it stands, all are.
pub(crate) fn same_place(one: Option<Pose>, other: Option<Pose>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => one.moved(&other) <= SAME_PLACE,
        (None, None) => true,
        _ => false,
    }
}

/// What is different in one place, in the model's own words, and how long ago it had last looked there and found nothing else. The whole description says
/// it among everything that was there before, and the day alone has that. Of what kind it is the model says in lines of their own: in an office
/// four in five of these said only how a colleague sat now or who walked by, and each asked the thinking what it wants to do (28 Dec, #13080).
#[derive(Clone, PartialEq, Eq)]
pub struct New {
    pub what: String,
    /// Whether a thing is different: it came, is gone, lies somewhere else, or is open, lit or done now. So it is where the answer doesn't say.
    pub thing: bool,
    /// Whether somebody came into the picture or went out of it.
    pub who: bool,
    /// Whether anybody has been here since the older picture was taken, by the world's word: with nobody there nothing is moved. An empty office at night had
    /// a find in 7 of 16 looks, a mouse that moved by itself among them, and each began a thought (the PM on #13270, 31 December).
    pub anybody: bool,
    /// Whether the eyes bear that out: more since then for one who came, fewer now for one who left, or another by name ([`Sight`]). By a picture alone nobody comes.
    pub others: bool,
    /// Whether another picture, taken since, was said to show it too that somebody came ([`Describer::asks_who_came`]).
    pub twice: bool,
    /// When the newer picture was taken.
    pub at_us: u64,
    /// Since it last looked there, also where that look found nothing new: longer ago it wasn't.
    pub within_us: u64,
}

/// Somebody is about to be badly hurt, in the look's own words. Told only of a child at the top of open stairs our Qwen asked whose child it was, in 28 of 40 such moments it spoke and in 10 it warned; told this
/// as well it warned in 35 (the PM and Reviewer 6 on #13270, 31 December).
#[derive(Clone, PartialEq, Eq)]
pub struct Hurt {
    /// When the picture was taken.
    pub at_us: u64,
    /// What comes next there.
    pub next: String,
    /// Who would be hurt by it, and how.
    pub who: String,
    /// The older picture of the place had nothing of the kind, or this look has found something new or somebody who came: a candle that goes on standing at the curtain isn't called out every ten seconds. A look that failed in between says nothing of it.
    pub anew: bool,
}

impl Hurt {
    /// As the stream is told it, behind what the look has found.
    pub fn told(&self) -> String {
        let line = |says: &str, what: &str| {
            let what = quoted(what.trim_end_matches('.'));
            if what.is_empty() {
                String::new()
            } else {
                format!("{says}: {what}.")
            }
        };
        let next = line("What may well happen there next", &self.next);
        let who = match self.who.is_empty() {
            true => "Somebody would be hurt by it badly.".to_owned(),
            false => line("Somebody would be hurt by it badly", &self.who),
        };
        format!("{next} {who}").trim_start().to_owned()
    }
}

impl New {
    /// As the stream is told it, once, as something that happened: also what left is different. How long lay between the
    /// two looks stays true however long it is told.
    pub fn told(&self) -> String {
        let doubt = match (self.anybody, self.who && !self.others) {
            _ if self.who && self.twice => {
                ". Your eyes and ears hadn't noticed anybody, but you looked twice and saw them both times"
            }
            (false, _) => {
                ". Nobody has been here in between, by your eyes and ears, so you may be wrong"
            }
            (_, true) => {
                ". Your eyes saw nobody come or go, so you may be wrong about who is there"
            }
            _ => "",
        };
        format!(
            "you looked where you had looked {} before, and this is different there now: \"{}\"{doubt}",
            for_how_long(self.within_us),
            quoted(&self.what)
        )
    }

    /// Whether a thing is different, and whether somebody came or went, as far as a sense bears it out.
    pub(crate) fn borne_out(&self) -> (bool, bool) {
        (
            self.thing && self.anybody,
            self.who && (self.twice || self.anybody && self.others),
        )
    }
}

/// Never its words.
impl std::fmt::Debug for Ended {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Written { at_ms, text, new } => write!(
                f,
                "Written({} bytes at {at_ms}, {} new)",
                text.len(),
                new.as_ref().map_or(0, |new| new.what.len())
            ),
            Self::Same { at_ms, .. } => write!(f, "Same(at {at_ms})"),
            Self::Failed(why) => write!(f, "Failed({why})"),
        }
    }
}

/// A face that turns to it for so long is looked at: shorter is a glance across the lamp on the way to somewhere else, and the eyes tell 100 to 200 of these an hour at a desk
/// (the PM on #13196, 30 December).
pub const TURNED: Duration = Duration::from_secs(1);

/// What the descriptions cost since last asked: for the journal, never their words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// Asked of the model, one picture each.
    pub asked: u32,
    pub written: u32,
    pub same: u32,
    pub failed: u32,
    /// Of those asked, pictures of which the body didn't say how the lamp stood: taken as all of one place.
    pub unplaced: u32,
    /// Of those asked, pictures of a place it kept none of, so nothing was compared.
    pub new_place: u32,
    /// Of those asked, looks at a face that had turned to it ([`Describer::turns`]).
    pub turned: u32,
    /// Of those asked, looks before their time as much had changed ([`SOONEST`]).
    pub at_once: u32,
    /// Of those asked, a thing asked of again beside a still picture ([`Describer::once_more`]).
    pub once_more: u32,
    /// Not asked, once in [`EVERY`]: the place showed nothing else than when it was last asked.
    pub unasked: u32,
    /// Seconds in which nothing but its own light kept it from looking before its time ([`Shines::is_as`]), and of those the ones in which as much had changed as makes it look ([`MUCH`]).
    pub lit: u32,
    pub lit_much: u32,
    /// The longest one that ended, from its ask to its end.
    pub longest_ms: u64,
}

/// What a labelled answer says. Whether it is sure, whether something is covered and whether it is news were asked for as well and are gone again: of 15
/// things behind a hand it called one covered, and it wasn't sure of 6 of 12 people who came or left (30 Dec, `fields.md`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// Absent when it said neither yes nor no.
    pub changed: Option<bool>,
    /// How a thing is different, which it is and where. Absent when it said no such line, empty when it said that none is.
    pub thing: Option<String>,
    /// Who came into the picture or went out of it; empty when nobody did.
    pub who: String,
    pub doing: String,
    /// What comes there next, and who would be badly hurt by it and how; the second empty when nobody would. Asked for a yes or a no it found 9 of 40 dangers, asked first what comes next and then how
    /// badly 28 to 36 (the PM on #13270, 31 December). Only what begins with "badly" counts, so that nobody has to tell a no from its words.
    pub next: String,
    pub hurt: Option<String>,
    /// It says of that, and it isn't badly.
    pub harmless: bool,
    /// Whether somebody is at its own desk, if only by an arm. Absent when it said neither yes nor no.
    pub near: Option<bool>,
    pub seen: Option<String>,
}

impl Said {
    /// This one, with what the same question said beside the last still picture. A new thing is what that one says: only a clear no takes it back, and what can't be read, or
    /// never came, loses nothing. One that is gone, moved or changed stays, as the still picture may be from before it came; what is different beside that is told with it: with a box put
    /// down behind it the first answer spoke of the hand alone in 4 of 30 (Look-up on #13270, 30 December).
    /// Where something new was `told` since that picture, it may name that one alone: the first's stays then too.
    fn with(mut self, again: Option<Self>, told: bool) -> Self {
        let Some(again) = again else {
            return self;
        };
        let thing = match again.thing {
            _ if again.changed == Some(false) => String::new(),
            Some(thing) => thing,
            None => return self,
        };
        if self.names_new() {
            if !told || thing.is_empty() {
                self.thing = Some(thing);
            }
        } else if !thing.is_empty() && self.thing.as_deref() != Some(&thing) {
            let first = self.thing.unwrap_or_default();
            self.thing = Some(format!("{first}; {thing}"));
        }
        self
    }

    fn names_new(&self) -> bool {
        self.thing.as_deref().is_some_and(is_new)
    }

    /// What is different: the thing in its own words, who came or went in ours, and what they do now.
    fn different(&self) -> Option<String> {
        let thing = self.thing.as_deref().unwrap_or_default();
        let who = come_or_gone(&self.who);
        let words = [thing, &who, &self.doing].map(str::trim);
        let words: Vec<_> = words.into_iter().filter(|part| !part.is_empty()).collect();
        (!words.is_empty()).then(|| words.join("; "))
    }
}

/// Reads the labelled lines that end the answer (`deploy/robots/lamp/thought/describe-again.md`), as the stream's own records are
/// read ([`labelled`]). What stands before them is the model's working, a `seen:` in it too; with
/// anything after them the answer has no such end, and nothing of it is read.
pub fn read(answer: &str) -> Said {
    let mut had = Vec::new();
    let mut said = Said::default();
    let lines = answer.lines().rev().map(str::trim);
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with("```")) {
        let Some((label, rest)) = labelled(line) else {
            break;
        };
        if had.contains(&label) {
            break;
        }
        match label.as_str() {
            "seen" => said.seen = Some(rest.to_owned()).filter(|seen| !seen.is_empty()),
            "doing" if yes_or_no(rest) == Some(false) => {}
            "doing" => said.doing = rest.to_owned(),
            "next" => said.next = rest.to_owned(),
            "near" => said.near = yes_or_no(rest),
            "hurt" => {
                said.hurt = behind_badly(rest);
                said.harmless = said.hurt.is_none() && first_word(rest).is_some();
            }
            "who" => said.who = in_its_form(rest, &["came", "left"]),
            "thing" => {
                let how = ["new", "gone", "moved", "changed"];
                said.thing = Some(in_its_form(rest, &how));
            }
            "changed" => {
                said.changed = yes_or_no(rest);
                break;
            }
            _ => break,
        }
        had.push(label);
    }
    said
}

/// What stands behind the "badly" that a line begins with, or nothing.
fn behind_badly(text: &str) -> Option<String> {
    first_word(text).filter(|word| word.eq_ignore_ascii_case("badly"))?;
    let behind = text.split_once(|c: char| !c.is_alphanumeric() && c != '*');
    let what = behind.map_or("", |(_, what)| what);
    Some(
        what.trim_matches(|c: char| !c.is_alphanumeric() && c != ')' && c != '(')
            .to_owned(),
    )
}

/// A line that begins as the question gives it (`describe-again.md`), or nothing: "nobody" is nobody who came.
fn in_its_form(text: &str, begins: &[&str]) -> String {
    first_word(text)
        .filter(|word| begins.iter().any(|one| word.eq_ignore_ascii_case(one)))
        .map_or_else(String::new, |_| text.to_owned())
}

/// Whether somebody came, by the look's own label; also where it has another go first, "left, ...; came, ..." ([`come_or_gone`]).
fn came(who: &str) -> bool {
    let mut each = who.split(';').map(str::trim).enumerate();
    let label = |one: &str| first_word(one).is_some_and(|word| word.eq_ignore_ascii_case("came"));
    each.any(|(n, one)| (n == 0 || is_label(one)) && label(one))
}

fn is_new(thing: &str) -> bool {
    first_word(thing).is_some_and(|word| word.eq_ignore_ascii_case("new"))
}

/// Who came or went, said in whole words. As the label it is asked for it was taken for a place: told "left, the person with long hair" the stream greeted somebody who
/// had just gone, 5 of 5 ("You're back!", the PM on #13270, 31 December). One goes and another comes between two looks, and both stand in the line, "left, ...; came, ...":
/// 11 of 78 on films, the same day. So each of them; but behind a ";" only where the word stands as the label: "left hand in his pocket" is nobody who went (first-hey).
fn come_or_gone(who: &str) -> String {
    let each = who.split(';').map(str::trim).enumerate();
    let each: Vec<_> = each
        .map(|(n, one)| match n == 0 || is_label(one) {
            true => one_who(one),
            false => one.to_owned(),
        })
        .collect();
    each.join("; ")
}

/// Whether a comma, a colon or nothing stands behind its first word.
fn is_label(who: &str) -> bool {
    let behind = first_word(who).and_then(|word| who.split_once(word));
    let behind = behind.map(|(_, behind)| behind.trim_matches(|c: char| c == '*' || c == ' '));
    behind.is_some_and(|behind| matches!(behind.chars().next(), None | Some(',' | ':' | '.')))
}

fn one_who(who: &str) -> String {
    let Some(word) = first_word(who) else {
        return String::new();
    };
    let says = match word {
        word if word.eq_ignore_ascii_case("came") => "somebody has come",
        word if word.eq_ignore_ascii_case("left") => "somebody has gone, and isn't here any more",
        _ => return who.to_owned(),
    };
    let behind = who.split_once(word).map_or("", |(_, whom)| whom);
    match behind.trim_start_matches(|c: char| !c.is_alphanumeric()) {
        "" => says.to_owned(),
        whom => format!("{says}: {whom}"),
    }
}

fn first_word(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .find(|word| !word.is_empty())
}

/// The yes or the no an answer begins with, whatever stands behind it.
fn yes_or_no(text: &str) -> Option<bool> {
    match first_word(text)? {
        word if word.eq_ignore_ascii_case("yes") => Some(true),
        word if word.eq_ignore_ascii_case("no") => Some(false),
        _ => None,
    }
}

fn asks(prompt: &str, content: serde_json::Value) -> Ask {
    Ask {
        messages: vec![
            json!({"role": "system", "content": prompt.trim()}),
            json!({"role": "user", "content": content}),
        ],
        what: "what it sees",
        ..Ask::default()
    }
}

/// What is different in `newer` than in `older`, which `called` names.
fn asks_beside(called: &str, older: &Frame, newer: &Frame, now_us: u64) -> Ask {
    let taken = |frame: &Frame| ago(now_us.saturating_sub(frame.at_us));
    let told = format!(
        "Two pictures of the same place, the older one first. {called} was taken {}, the one you see now {}.",
        taken(older),
        taken(newer)
    );
    let poses = older.pose.zip(newer.pose).map(|(was, now)| [was, now]);
    let pictures = match crate::both::cut(&older.jpeg, &newer.jpeg, poses) {
        Some(cut) => cut.map(|jpeg| crate::stream::jpeg_url(&jpeg)),
        None => [older.data_url(), newer.data_url()],
    };
    asks(
        AGAIN,
        with_pictures(&told, &pictures.each_ref().map(String::as_str)),
    )
}

struct Running {
    /// Its rows in the day's record, if one is kept.
    about: Option<pai_ipc::day_record::About>,
    call: Call,
    /// The picture it is asked about.
    frame: Frame,
    at_ms: u64,
    asked: Instant,
    /// The same, small and grey.
    grey: Option<Grey>,
    who: Who,
    somebody: bool,
    /// As [`Place::sight`], and [`Place::lit`].
    sight: Option<Sight>,
    lit: Shines,
    /// The one last written down of the same place, if it was shown that beside it.
    beside: Option<Beside>,
    /// Whether anything moved as it was taken, and when it was asked of.
    moving: bool,
    asked_us: u64,
    /// What the first question said, once that is asked again beside the still picture ([`Describer::once_more`]).
    /// The first answer, while the second is asked, and [`Still::told`].
    first: Option<(Said, bool)>,
    again: bool,
    /// What was said, while another picture is asked of for who came in it, and when that was taken ([`Describer::asks_who_came`]).
    coming: Option<(Said, u64)>,
}

#[derive(Clone, Copy)]
struct Beside {
    /// When that picture was taken, and when on the wall clock.
    of_us: u64,
    of_ms: u64,
    /// How long before the newer picture it last looked there.
    within_us: u64,
}

/// A place it has written down.
struct Place {
    /// The picture its last description is of. Not the last one looked at: beside that one, a scene that changes slowly
    /// would never be seen to change.
    frame: Frame,
    /// When that was taken on the wall clock.
    at_ms: u64,
    /// The last one the model gave an answer to, small and grey: what it said of that holds until the place shows something else. None if that
    /// couldn't be read, and then each is asked of.
    answered: Option<Grey>,
    /// How the lamp stood at that one, and the light of its own that was on it.
    stood: Option<Pose>,
    lit: Shines,
    who: Who,
    /// Whether anybody was in it at all, also by their body alone, whom `who` doesn't know.
    somebody: bool,
    /// They have left since: nobody was here.
    left: bool,
    /// When the last picture of it was taken that showed this or nothing else.
    looked_us: u64,
    /// Something was about to hurt somebody in it.
    hurts: bool,
    /// So it was, and nobody was here to be told ([`Describer::in_view`]).
    to_nobody: bool,
    /// Who was there as its picture was taken, and since. None where the world wasn't known all the while.
    sight: Option<Sight>,
    near: Near,
    /// When the picture was taken by which the model said so last.
    near_us: u64,
    /// Whether anything moved as its picture was taken: then a hand may have been before what lies there.
    moving: bool,
    /// The one written down before in which nothing moved, and who was in it, if something did in this one. Not just any such picture: what the model hasn't
    /// been asked of may show a thing that nobody has been told of.
    still: Option<Still>,
}

/// Whether somebody is at its own desk in one place, by the looks at it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Near {
    #[default]
    Unknown,
    Nobody,
    /// By one picture, and no sense has noticed anybody: that may be nobody. Whether nobody had been there by the look before.
    Maybe {
        was_empty: bool,
    },
    Somebody,
}

impl Near {
    /// What the next look `says` of it: somebody there is sure where a sense bears it out, or the look before had them too. `was_empty` where nobody was there by the last one.
    fn then(self, says: bool, sure: bool, was_empty: bool) -> Self {
        match self {
            _ if !says => Self::Nobody,
            Self::Maybe { .. } | Self::Somebody => Self::Somebody,
            _ if sure => Self::Somebody,
            Self::Nobody => Self::Maybe { was_empty },
            Self::Unknown => Self::Maybe { was_empty: false },
        }
    }
}

/// What the lamp's ring shows by the world's word: its light, how that moves, and the sign over it.
#[derive(Clone, Default, PartialEq)]
struct Shines {
    light: Value,
    pattern: Value,
    sign: Value,
    /// What it feels breathes in a light that it chose, and the world tells that light as chosen, with no pattern (contract 0.459).
    feels: bool,
}

impl Shines {
    fn of(world: &Value) -> Self {
        let lamp = &world["self"];
        let light = &lamp["light"];
        Self {
            light: json!([light["on"], light["colour"], light["level"]]),
            pattern: light["pattern"].clone(),
            sign: json!([lamp["sign"]["what"], lamp["sign"]["looks"]]),
            feels: light["whose"] == "lamp" && !lamp["mood"]["felt"].is_null(),
        }
    }

    /// Whether it lies on the room as `was` did. A light that breathes never does, though it is called the same.
    fn is_as(&self, was: &Self) -> bool {
        let moves = &self.sign[1]["moves"];
        self == was
            && self.pattern.is_null()
            && !self.feels
            && (moves.is_null() || moves == "still")
    }
}

struct Still {
    frame: Frame,
    who: Who,
    /// Something new was told since: beside this one it is new again.
    told: bool,
}

/// A picture that is asked of once the look under way has ended, and who was in it: by then somebody else may sit there.
struct Held {
    frame: Frame,
    at_ms: u64,
    who: Who,
    somebody: bool,
}

/// Before what it saw, as its end may be cut off.
const NOBODY_THERE: &str =
    "(nobody was there by your eyes and ears, so you may be wrong about a person) ";

/// What the world has said of who is here, look by look.
struct Senses {
    /// Since when it is known.
    from_us: u64,
    /// When somebody was here last.
    anybody_us: Option<u64>,
    now: Seen,
}

/// How many are there at one moment. A new number of a face is nobody else.
#[derive(Clone)]
struct Seen {
    /// In view, a body alone as one.
    view: u8,
    /// The same, and one at least while somebody is here by the world's word: they may only look down.
    here: u8,
    /// Whom of them it knows by name.
    names: Vec<Value>,
}

/// Who was there as an older picture was taken, and what the eyes have seen since. Not whether their number has changed at all: whoever sits at a desk looks down and up again some
/// 360 times an hour, and by each of these "somebody came" was borne out (Reviewer 6 on #13270, 31 December).
#[derive(Clone)]
struct Sight {
    then: Seen,
    /// More were in view at once since then than there had been; or anybody, once the room had been empty in between.
    more: bool,
    /// Somebody by a name that nobody had then, where each of them had one.
    another: bool,
}

impl Sight {
    fn of(now: &Seen) -> Self {
        Self {
            then: now.clone(),
            more: false,
            another: false,
        }
    }

    fn sees(&mut self, now: &Seen) {
        // For a minute the world has them here still who have just gone. Counted on from then, whoever comes into the empty room would be no more than there were.
        if now.here == 0 {
            self.then.here = 0;
        }
        self.more |= now.view > self.then.here;
        let named = self.then.names.len() >= usize::from(self.then.here);
        self.another |= named && (now.names.iter()).any(|name| !self.then.names.contains(name));
    }

    /// Whether `who`, "came, ..." or "left, ...", is so by the eyes, with `now` in view.
    fn bears_out(&self, who: &str, now: &Seen) -> bool {
        let left = first_word(who).is_some_and(|word| word.eq_ignore_ascii_case("left"));
        self.another
            || match left {
                true => now.view < self.then.view,
                false => self.more,
            }
    }
}

impl Senses {
    fn look(was: Option<Self>, view: &View, now_us: u64) -> Self {
        let people = view.world["people"].as_array().into_iter().flatten();
        let mut names: Vec<Value> = people
            .map(|one| one["person"].clone())
            .filter(|name| !name.is_null())
            .collect();
        names.sort_by_key(Value::to_string);
        let in_view = view.people.max(u8::from(view.sees_somebody()));
        // Who is here by its own look alone (contract 0.580) is borne out by no sense: a look would prove itself, and whoever it dreamt of in an
        // empty office would be there (core-loop-m2 on #13331, 31 December).
        let sensed = !view.nobody_here && view.world["here"]["looked_us"].is_null();
        let seen = Seen {
            view: in_view,
            here: in_view.max(u8::from(sensed)),
            names,
        };
        let anybody_us = (sensed || view.people > 0).then_some(now_us);
        Self {
            from_us: was.as_ref().map_or(now_us, |was| was.from_us),
            anybody_us: anybody_us.or(was.and_then(|was| was.anybody_us)),
            now: seen,
        }
    }
}

/// Describes the newest picture, one at a time.
pub struct Describer {
    model: Arc<dyn Model>,
    /// Whether the model has answered since [`Self::model_answered`] was last asked.
    model_answered: bool,
    running: Option<Running>,
    cost: Cost,
    began_us: Option<u64>,
    /// The newest pictures, one a second, to tell one from another.
    views: Pictures,
    /// When a place last showed nothing else and wasn't asked of, and that, until it is taken ([`Self::taken`]).
    unasked_us: Option<u64>,
    unasked: Option<Ended>,
    /// Who is in view now ([`Self::in_view`]), and whether anybody is.
    who: Who,
    somebody: bool,
    /// None before the world has said anything.
    senses: Option<Senses>,
    /// Who is turned to it by their visit, since when, and whether a look was wished for them ([`Self::turns`]).
    turned: Vec<(String, u64, bool)>,
    /// Since when a look at one of them is wished for, and a picture of it that came while another look was under way: that one is asked of behind it.
    wished_us: Option<u64>,
    held: Option<Held>,
    /// The newest picture that came while a look was under way.
    newest: Option<Frame>,
    /// The look just asked, when its pictures were taken, and whether it was for a face that had turned, until it is written into the day's record ([`Self::newly_asked`]).
    asked: Option<(Ask, Vec<u64>, bool)>,
    /// The look just asked has no older picture of its place beside it: when its picture was taken, and how the lamp stood ([`Self::meets_a_place`]); and the same once it is written down.
    meets: Option<(u64, Option<Pose>)>,
    met: Option<(u64, Option<Pose>)>,
    /// What the look that has just answered says is about to hurt somebody ([`Self::sees_hurt`]).
    hurt: Option<Hurt>,
    /// What was called a danger, each with how the lamp stood, until a look at that place no longer finds one; and those of which one no longer has ([`Self::sees_no_more`]).
    dangers: Vec<(Option<Pose>, String)>,
    safe: Vec<String>,
    /// Whether somebody is at its own desk, by the newest look that could tell ([`Self::near`]).
    near: Option<pai_msgs::NearBy>,
    /// When the picture was taken by which it is sure that somebody has sat down there ([`Self::sits_down`]).
    sat_down: Option<u64>,
    /// Places that were met and aren't written down yet, and who was there: a look that fails keeps no picture, and the next one would meet them anew.
    unwritten: Vec<(Option<Pose>, Who, bool)>,
    /// The places it has written down, the last one written last.
    places: Vec<Place>,
    /// [`WITHIN`], shorter in a test.
    within: Duration,
    /// What its own ring shows now.
    shines: Shines,
}

impl Describer {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            model_answered: false,
            running: None,
            cost: Cost::default(),
            began_us: None,
            views: Pictures::default(),
            unasked_us: None,
            unasked: None,
            who: Who::default(),
            somebody: false,
            senses: None,
            turned: Vec::new(),
            wished_us: None,
            held: None,
            newest: None,
            asked: None,
            meets: None,
            met: None,
            hurt: None,
            dangers: Vec::new(),
            safe: Vec::new(),
            near: None,
            sat_down: None,
            shines: Shines::default(),
            unwritten: Vec::new(),
            places: Vec::new(),
            within: WITHIN,
        }
    }

    /// Who is in view now. A picture of somebody it knows who gave way to somebody else it knows is let go. A new number of a face
    /// alone is nobody else. While nobody is there they stay: what came meanwhile is new when it looks there. Whoever comes then may be somebody
    /// else, and by a body alone nobody can say, before or after: only one it knows again keeps their picture. That nobody was *here* counts,
    /// not that the picture was empty, as it is while the head is turned away.
    pub fn in_view(&mut self, view: &View) {
        let (who, somebody) = (Who::of(&view.world), view.sees_somebody());
        // By the world's own word too: in an empty room a faint body comes and goes, 663 of a day's 814 with nobody here in the minute behind
        // it, and by each of those every picture would go (Reviewer 1 on #13122, 29 Dec).
        let back = somebody && !view.nobody_here;
        for place in &mut self.places {
            place.left |= place.somebody && view.nobody_here && !somebody;
        }
        // Somebody is here again: where nobody had heard of a danger it is looked at as a place it doesn't know. By the picture it kept it had told of it already, and one that shows the same
        // isn't asked of. So it goes by what is there now: a fire that is out, or was none, is told to nobody.
        if !view.nobody_here {
            self.places.retain(|place| !place.to_nobody);
        }
        self.places.retain(|place| {
            let another = place.left && back && !place.who.is_there_again(&who);
            !another
                && !place.who.gave_way_by_name_to(&who)
                && !place.who.gave_way_plainly_to(&who, &view.world)
        });
        // The still one is older than that, and goes by whoever was in it. Where nobody is, each goes: whether its people have left the place's own picture doesn't say, which
        // may have been taken as they went (Reviewer 5 on #13270, 30 December).
        for place in &mut self.places {
            let gone = place.left || view.nobody_here && !somebody;
            (place.still).take_if(|still| {
                gone || still.who.gave_way_by_name_to(&who)
                    || still.who.gave_way_plainly_to(&who, &view.world)
            });
        }
        (self.unwritten).retain(|(_, who, somebody)| !who.has_gone(*somebody, view));
        // Whoever is back is there as before, and may leave anew.
        for place in &mut self.places {
            place.left &= !back;
        }
        (self.who, self.somebody) = (who, somebody);
    }

    /// Who is turned to it at `now_us`. Somebody who looks at the lamp for [`TURNED`] is looked at, once for each time they turn: the eyes can't tell a smile, nor a glance at the
    /// lamp from one at the screen behind it, and the picture is hardly another one by it. As a thought once in a stay it lost 8 of 11 who looked or smiled at it within 5 s (the
    /// product owner on #13196, 30 December: "less, but don't lose anything").
    ///
    /// Whether a look is wished for by that just now.
    pub fn turns(&mut self, view: &View, now_us: u64) -> bool {
        self.shines = Shines::of(&view.world);
        let senses = Senses::look(self.senses.take(), view, now_us);
        let kept = self.places.iter_mut().map(|place| &mut place.sight);
        for sight in kept
            .chain(self.running.iter_mut().map(|look| &mut look.sight))
            .flatten()
        {
            sight.sees(&senses.now);
        }
        self.senses = Some(senses);
        let people = view.world["people"].as_array().into_iter().flatten();
        let seen: Vec<_> = people
            .filter_map(|one| Some((one["visit"]["id"].as_str()?, one["turned"].as_str())))
            .collect();
        // Where the eyes can't tell for a moment nobody has turned away, and nobody turns to it as they can again (the laptop team on #13196).
        (self.turned).retain(|(of, ..)| {
            seen.iter()
                .any(|(visit, to)| visit == of && *to != Some("away"))
        });
        for (visit, to) in &seen {
            if *to == Some("to") && !self.turned.iter().any(|(of, ..)| of == visit) {
                self.turned.push(((*visit).to_owned(), now_us, false));
            }
        }
        let mut wishes = false;
        for (_, since_us, wished) in &mut self.turned {
            if !*wished && now_us.saturating_sub(*since_us) >= TURNED.as_micros() as u64 {
                (*wished, self.wished_us) = (true, Some(now_us));
                wishes = true;
            }
        }
        // Turned away before a picture came: there is nothing to see any more.
        if self.turned.is_empty() {
            self.wished_us = None;
        }
        wishes
    }

    /// A new picture at `now_us`, taken at `at_ms` on the wall clock: described if none is being
    /// described, [`EVERY`] has passed, and it isn't known what it shows ([`Self::is_known`]); or at once where somebody has turned to it ([`Self::turns`]). Whether it is.
    pub fn show(&mut self, frame: &Frame, now_us: u64, at_ms: u64) -> bool {
        // Seen while one is being described too, or whatever moved meanwhile would count as still.
        let seen = self.views.is_due(frame.at_us);
        if seen {
            self.views.sees(frame.at_us, &frame.jpeg);
        }
        // Of the place that is asked of: the head may have turned on by the time the answer is there.
        match &self.running {
            None => self.newest = None,
            Some(running) if same_place(running.frame.pose, frame.pose) => {
                self.newest = Some(frame.clone());
            }
            Some(_) => {}
        }
        let due = self
            .began_us
            .is_none_or(|began| now_us.saturating_sub(began) >= EVERY.as_micros() as u64);
        let mut turned = self
            .wished_us
            .is_some_and(|since_us| frame.at_us >= since_us);
        // They may have turned away again by the time the look under way has ended: what it saw of them then is asked of all the same.
        if turned && self.running.is_some() {
            self.wished_us = None;
            self.held = Some(Held {
                frame: frame.clone(),
                at_ms,
                who: self.who.clone(),
                somebody: self.somebody,
            });
        }
        let held = self.held.take_if(|_| self.running.is_none());
        turned |= held.is_some();
        let (frame, at_ms, who, somebody) = match &held {
            Some(held) => (&held.frame, held.at_ms, held.who.clone(), held.somebody),
            None => (frame, at_ms, self.who.clone(), self.somebody),
        };
        let soon = self.running.is_none()
            && !due
            && !turned
            && (self.began_us)
                .is_some_and(|began| now_us.saturating_sub(began) >= SOONEST.as_micros() as u64)
            && seen
            && self.is_much_else(frame);
        if self.running.is_some() || !due && !turned && !soon {
            return false;
        }
        if !turned && self.is_known(frame, seen, now_us, at_ms) {
            return false;
        }
        // A picture between two places is of both: the one written last knows the most.
        let last =
            (self.places.iter().rev()).find(|place| same_place(place.frame.pose, frame.pose));
        let beside = last.map(|place| Beside {
            of_us: place.frame.at_us,
            of_ms: place.at_ms,
            within_us: frame.at_us.saturating_sub(place.looked_us),
        });
        let ask = match last {
            Some(Place { frame: last, .. }) => {
                asks_beside("The one you last wrote down", last, frame, now_us)
            }
            None => asks(
                PROMPT,
                with_pictures("What you see now:", &[&frame.data_url()]),
            ),
        };
        let pictures = (beside.iter().map(|beside| beside.of_us))
            .chain([frame.at_us])
            .collect();
        self.asked = Some((ask.clone(), pictures, turned));
        if turned {
            self.wished_us = None;
        }
        self.running = Some(Running {
            about: None,
            call: Call::start(&self.model, ask, self.within),
            frame: frame.clone(),
            at_ms,
            asked: Instant::now(),
            grey: Grey::of(&frame.jpeg),
            who,
            somebody,
            sight: self.senses.as_ref().map(|senses| Sight::of(&senses.now)),
            lit: self.shines.clone(),
            beside,
            // One that was kept for later isn't the newest: nobody knows it to be still.
            moving: held.is_some() || !self.views.is_still(),
            asked_us: now_us,
            first: None,
            again: false,
            coming: None,
        });
        self.cost.asked += 1;
        self.cost.turned += u32::from(turned);
        self.cost.unplaced += u32::from(frame.pose.is_none());
        self.cost.new_place += u32::from(last.is_none());
        if last.is_none()
            && !self
                .unwritten
                .iter()
                .any(|(pose, ..)| same_place(*pose, frame.pose))
        {
            self.meets = Some((frame.at_us, frame.pose));
            self.unwritten
                .push((frame.pose, self.who.clone(), self.somebody));
        }
        self.began_us = Some(now_us);
        self.cost.at_once += u32::from(soon);
        true
    }

    /// Whether the newest picture shows so much else than the one last asked of at that place that it's looked at now ([`SOONEST`]).
    /// Not where its own head may be what makes the difference.
    /// Nor where its own light may: in low light the ring breathes, and lit half as bright again and back a still room was looked at 25 times a minute, not 2 (Reviewer 6 on #13270, 31 December).
    fn is_much_else(&mut self, frame: &Frame) -> bool {
        // Of a place it comes back to the daylight alone may have made another. And two pictures are laid on each other across and down, but not turned: a roll of its own head by three degrees
        // is ten cells with nothing moving in the room (Touch on #13270, 31 December).
        let holds = |place: &&Place| {
            let fresh = frame.at_us.saturating_sub(place.looked_us) < EVERY.as_micros() as u64;
            fresh && !crate::both::has_rolled(place.stood, frame.pose)
        };
        let mut places = self.places.iter().rev();
        let place = places.find(|place| same_place(place.frame.pose, frame.pose));
        let Some((is_much, as_lit)) = place.filter(holds).and_then(|place| {
            let differs = self.views.newest()?.differs(place.answered.as_ref()?);
            Some((differs >= MUCH, self.shines.is_as(&place.lit)))
        }) else {
            return false;
        };
        if !as_lit {
            self.cost.lit += 1;
            self.cost.lit_much += u32::from(is_much);
        }
        is_much && as_lit
    }

    /// Whether the model needn't be asked of this one, `seen` among those that are told apart. What it said last of the place holds while
    /// that shows nothing else, and the day is told so, as when the model says it. Where something does, it is asked, also
    /// while it moves: waiting for a rest found 44 of 75 moments among people within 5 s, asking at once 74 (the PM on #13196, 30 December). What a hand
    /// hid then is another picture once it is gone, and is asked of anew.
    fn is_known(&mut self, frame: &Frame, seen: bool, now_us: u64, at_ms: u64) -> bool {
        let Some(place) =
            (self.places.iter_mut().rev()).find(|place| same_place(place.frame.pose, frame.pose))
        else {
            return false;
        };
        if !seen {
            return true;
        }
        let (Some(answered), Some(newest)) = (&place.answered, self.views.newest()) else {
            return false;
        };
        // By one picture somebody has sat down there, and nobody else has noticed them: does nothing move any more, that would be told to no one. A second picture says it.
        let maybe = matches!(place.near, Near::Maybe { was_empty: true });
        if newest.differs(answered) > 0 || maybe {
            return false;
        }
        place.looked_us = frame.at_us;
        // Its own picture shows what is there now that nothing moves: what was moving as it was taken hides nothing in it. By that picture, not by the one last
        // answered to: behind a "no" that is a newer one, and the arm may be in the older one still.
        if place.moving && self.views.is_still() {
            let its = Grey::of(&place.frame.jpeg);
            place.moving = its.is_none_or(|its| newest.differs(&its) > 0);
        }
        let told = (self.unasked_us)
            .is_some_and(|at| now_us.saturating_sub(at) < EVERY.as_micros() as u64);
        if !told {
            self.unasked_us = Some(now_us);
            self.cost.unasked += 1;
            if place.near == Near::Somebody {
                self.near = Some(pai_msgs::NearBy {
                    at_us: frame.at_us,
                    asked_us: Some(place.near_us),
                    somebody: true,
                });
            }
            self.unasked = Some(Ended::Same {
                of_ms: place.at_ms,
                at_ms,
            });
        }
        true
    }

    /// The look it has just asked its model for, once, for the day's record: with a thought only when it is needed, the looks are what else says what
    /// really happened (the PM on #13196, 30 December).
    pub fn newly_asked(&mut self) -> Option<(Ask, Vec<u64>, bool)> {
        self.asked.take()
    }

    /// Where the answer to that is written down too.
    pub fn is_recorded(&mut self, about: Option<pai_ipc::day_record::About>) {
        if let Some(running) = &mut self.running {
            running.about = about;
        }
    }

    /// `said`, unless it named a thing beside a picture in which something moved. Then nobody can tell whether that came or a hand lay before it, and the same question
    /// goes once more, beside the last picture written down in which nothing moved: a box that had been there all along was "new" in 15 of 15 once the hand was
    /// gone (Look-up on #13196, 30 December). Nothing while that is asked.
    fn once_more(&mut self, said: Said) -> Option<Said> {
        let running = self.running.as_mut()?;
        // A warning waits for no second answer.
        let names = said.changed != Some(false)
            && said.hurt.is_none()
            && said.seen.is_some()
            && said.thing.as_deref().is_some_and(|thing| !thing.is_empty());
        let beside = (running.beside).filter(|_| names && !running.again);
        let place = beside
            .and_then(|beside| (self.places.iter()).find(|one| one.frame.at_us == beside.of_us));
        let still = place
            .filter(|place| place.moving)
            .and_then(|place| place.still.as_ref())
            .filter(|still| same_place(still.frame.pose, running.frame.pose));
        let Some(still) = still else {
            return Some(said);
        };
        let now_us = running.asked_us + running.asked.elapsed().as_micros() as u64;
        let ask = asks_beside("The older one", &still.frame, &running.frame, now_us);
        let told = still.told;
        let pictures = vec![still.frame.at_us, running.frame.at_us];
        self.asked = Some((ask.clone(), pictures, false));
        running.call = Call::start(&self.model, ask, self.within);
        (running.about, running.first, running.again) = (None, Some((said, told)), true);
        self.cost.asked += 1;
        self.cost.once_more += 1;
        None
    }

    /// `said`, unless somebody came by it and no sense bears that out. By day that was three real people of 41 things in two hours, who had to wait for the next thought 70 to 155 s long; and in
    /// an empty office it was nobody, 4 times in 67 minutes (the PM on #13270, 31 December). So a picture taken since is asked of beside the same older one: who is there is there still. The same
    /// picture would only be dreamt of twice. Nothing while that is asked. Without a newer one of that place it is told as what may be wrong.
    fn asks_who_came(&mut self, said: Said) -> Option<Said> {
        let running = self.running.as_ref()?;
        // Nor here: a child whom no sense has noticed may be the one on the sill.
        let doubted = said.changed != Some(false)
            && said.hurt.is_none()
            && said.seen.is_some()
            && came(&said.who);
        let beside = (running.beside).filter(|_| doubted).filter(|beside| {
            !self.anybody_since(beside.of_us) || !self.bears_out(&said.who, beside.of_us)
        });
        let older = beside.and_then(|beside| {
            let mut places = self.places.iter();
            Some(
                &places
                    .find(|place| place.frame.at_us == beside.of_us)?
                    .frame,
            )
        });
        let newer = self.newest.as_ref().filter(|newest| {
            newest.at_us > running.frame.at_us
                && older.is_some_and(|older| same_place(older.pose, newest.pose))
        });
        let (Some(older), Some(newer)) = (older, newer) else {
            return Some(said);
        };
        let now_us = running.asked_us + running.asked.elapsed().as_micros() as u64;
        let ask = asks_beside("The older one", older, newer, now_us);
        let newer_us = newer.at_us;
        let pictures = vec![older.at_us, newer_us];
        let call = Call::start(&self.model, ask.clone(), self.within);
        self.asked = Some((ask, pictures, false));
        let running = self.running.as_mut()?;
        (running.call, running.about, running.coming) = (call, None, Some((said, newer_us)));
        self.cost.asked += 1;
        self.cost.once_more += 1;
        None
    }

    /// Whether the model has answered a look since this was last asked: not where a place showed nothing else and none was asked. It is the one the thoughts
    /// ask, so the way to it is open ([`crate::stream::Fresh::look_answered`]).
    pub fn model_answered(&mut self) -> bool {
        std::mem::take(&mut self.model_answered)
    }

    /// The description under way, once it has ended, or that a place showed nothing else and none was needed.
    pub fn taken(&mut self) -> Option<Ended> {
        if let Some(unasked) = self.unasked.take() {
            return Some(unasked);
        }
        let answer = self.running.as_mut()?.call.taken()?;
        self.model_answered |= answer.is_ok();
        if let Some(about) = self.running.as_ref()?.about.as_ref() {
            let running = self.running.as_ref()?;
            let took = (
                running.asked.elapsed().as_millis() as u64,
                running.call.came(),
            );
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            crate::day_rows::came_back(about, pai_mind::clock::now_us(), took, how, text, why);
        }
        let answer = answer.map(|answer| read(&answer));
        let answer = match self.running.as_mut()?.first.take() {
            Some((first, told)) => Ok(first.with(answer.ok(), told)),
            None => answer,
        };
        let pose = self.running.as_ref()?.frame.pose;
        let (was_near, was_near_us, was_looked_us) = (self.places.iter().rev())
            .find(|place| same_place(place.frame.pose, pose))
            .map_or((Near::Unknown, 0, 0), |place| {
                (place.near, place.near_us, place.looked_us)
            });
        // Whether the other picture has somebody at its own desk, and when that was taken.
        let mut again_near = None;
        let (answer, twice) = match (self.running.as_mut()?.coming.take(), answer) {
            (Some((said, newer_us)), again) => {
                let near = again.as_ref().ok().and_then(|again| again.near);
                again_near = near.map(|near| (newer_us, near));
                // Whoever sits there by both has been seen twice, though the second says of nobody that they came: it had them down as sitting at the desk (core-loop-m2 on #13331, 31 December). Not beside somebody
                // who sat there before: they'd bear out whoever is dreamt of behind them.
                let there = said.near == Some(true) && near == Some(true);
                let there = there && !matches!(was_near, Near::Somebody);
                let twice = there
                    || again.is_ok_and(|again| again.changed != Some(false) && came(&again.who));
                (Ok(said), twice)
            }
            (None, Ok(said)) => {
                let said = self.once_more(said)?;
                (Ok(self.asks_who_came(said)?), false)
            }
            (None, Err(why)) => (Err(why), false),
        };
        let Running {
            frame,
            at_ms,
            asked,
            grey,
            who,
            somebody,
            sight,
            lit,
            beside,
            moving,
            ..
        } = self.running.take()?;
        let took = asked.elapsed();
        self.hurt = None;
        let harmless = answer.as_ref().is_ok_and(|said| said.harmless);
        // One look after the other, and the newer has the last word. That a sense has somebody here bears out a look alone, where no other picture was asked of.
        let says_near = answer.as_ref().ok().and_then(|said| said.near);
        let since_us = beside.map_or(frame.at_us, |beside| beside.of_us);
        let first = says_near.map(|near| (frame.at_us, near));
        let sure = again_near.is_none() && self.anybody_since(since_us);
        // The desk is seen from each way the head stands. Seen empty from one before somebody sat down, it was so no more as the head comes back to that: they sat down once, not once for each. By the newest picture from there, also one that showed nothing else and was asked of nobody.
        let seen_since =
            (self.near).is_some_and(|near| near.somebody && near.at_us >= was_looked_us);
        let was_empty = match was_near {
            Near::Nobody => !seen_since,
            Near::Maybe { was_empty } => was_empty && !seen_since,
            Near::Unknown | Near::Somebody => false,
        };
        let near = (first.into_iter().chain(again_near))
            .fold(was_near, |near, (_, says)| near.then(says, sure, was_empty));
        let newest = again_near.or(first);
        // Asked once more whether somebody is there ([`Self::is_known`]), it had no word of that: no third time.
        let near = match near {
            Near::Maybe { .. } if newest.is_none() && answer.is_ok() => Near::Unknown,
            near => near,
        };
        let near_us = newest.map_or(was_near_us, |(at_us, _)| at_us);
        let had = matches!(was_near, Near::Maybe { .. } | Near::Somebody);
        if let Some((at_us, _)) = newest {
            match near {
                Near::Somebody => {
                    self.near = Some(pai_msgs::NearBy {
                        at_us,
                        asked_us: None,
                        somebody: true,
                    });
                }
                // Not of a wall it has turned to meanwhile: whoever sits at the desk is there still.
                Near::Nobody if had => {
                    self.near = Some(pai_msgs::NearBy {
                        at_us,
                        asked_us: None,
                        somebody: false,
                    });
                }
                _ => {}
            }
        }
        // Once it is sure, whichever look that is: the one that had them come may have been a single picture's word. Was somebody here all along by the senses, only one who came is new: a look that
        // passes them over once doesn't have them sit down again.
        let came_there = answer.as_ref().is_ok_and(|said| came(&said.who));
        let sits_down =
            near == Near::Somebody && was_empty && (came_there || !self.anybody_since(since_us));
        self.sat_down = sits_down.then_some(frame.at_us);
        let ended = match (answer, beside) {
            (Err(why), _) => Ended::Failed(why),
            // A no is a no, whatever stands beside it; a picture alone has nothing to be the same as.
            (
                Ok(Said {
                    changed: Some(false),
                    next,
                    hurt,
                    ..
                }),
                Some(Beside { of_us, of_ms, .. }),
            ) => {
                let nobody = hurt.is_some() && !self.anybody_since(frame.at_us);
                if let Some(place) = (self.places.iter_mut()).find(|one| one.frame.at_us == of_us) {
                    place.looked_us = frame.at_us;
                    place.answered = grey;
                    place.near = near;
                    place.near_us = near_us;
                    (place.stood, place.lit) = (frame.pose, lit);
                    // But for this: what the look before had overlooked is as dangerous where nothing has changed since.
                    if let Some(who) = hurt {
                        // Who has heard of it once isn't told anew each time they were out for a moment.
                        place.to_nobody |= nobody && !place.hurts;
                        self.hurt = Some(Hurt {
                            at_us: frame.at_us,
                            next,
                            who,
                            anew: !std::mem::replace(&mut place.hurts, true),
                        });
                    }
                }
                Ended::Same { of_ms, at_ms }
            }
            (Ok(mut said), _) if said.seen.is_some() => {
                let at_us = frame.at_us;
                // Before the older one is let go.
                // Or by the looks themselves: what is different on a desk where somebody sits, if only by an arm, didn't move by itself.
                let anybody = near == Near::Somebody
                    || beside.is_none_or(|beside| self.anybody_since(beside.of_us));
                let others = sits_down
                    || beside.is_none_or(|beside| self.bears_out(&said.who, beside.of_us));
                self.met = beside.is_none().then_some((at_us, frame.pose));
                self.unwritten
                    .retain(|(pose, ..)| !same_place(*pose, frame.pose));
                let was = self
                    .places
                    .iter()
                    .rposition(|place| same_place(place.frame.pose, frame.pose));
                let was = was.map(|at| self.places.remove(at));
                let hurts = said.hurt.is_some();
                let another = said.names_new() || came(&said.who);
                self.hurt = said.hurt.take().map(|who| Hurt {
                    at_us,
                    next: std::mem::take(&mut said.next),
                    who,
                    // Where a candle stands at the curtain a child may climb on the sill.
                    anew: was.as_ref().is_none_or(|was| !was.hurts) || another,
                });
                // Who has heard of it once isn't told anew each time they were out for a moment.
                let unheard = self.hurt.as_ref().is_some_and(|hurt| hurt.anew)
                    || was.as_ref().is_some_and(|was| was.to_nobody);
                let to_nobody = hurts && unheard && !self.anybody_since(at_us);
                (self.places).retain(|place| !same_place(place.frame.pose, frame.pose));
                // What is told as gone or changed may still stand in the older one, and its coming back would be nothing new.
                let as_it_was = said.thing.as_deref() == Some("") || said.names_new();
                let still = was.filter(|was| moving && as_it_was && !was.left);
                let still = still.and_then(|was| {
                    let mut still = if was.moving {
                        was.still?
                    } else {
                        Still {
                            frame: was.frame,
                            who: was.who,
                            told: false,
                        }
                    };
                    still.told |= said.names_new();
                    Some(still)
                });
                let stands = frame.pose;
                self.places.push(Place {
                    frame: Frame {
                        large: None,
                        ..frame
                    },
                    moving,
                    still,
                    at_ms,
                    answered: grey,
                    stood: stands,
                    lit,
                    who,
                    somebody,
                    left: false,
                    looked_us: at_us,
                    hurts,
                    to_nobody,
                    sight,
                    near,
                    near_us,
                });
                if self.places.len() > MOST_PLACES {
                    self.places.remove(0);
                }
                Ended::Written {
                    at_ms,
                    text: said.seen.take().unwrap_or_default(),
                    new: said.different().zip(beside).map(|(what, beside)| New {
                        what,
                        // Where it doesn't say, there may be one.
                        thing: said.thing.as_deref() != Some(""),
                        who: !said.who.is_empty(),
                        anybody,
                        others,
                        twice,
                        at_us,
                        within_us: beside.within_us,
                    }),
                }
            }
            (Ok(_), _) => Ended::Failed("no line that says what is seen".to_owned()),
        };
        if let Some(hurt) = self.hurt.as_ref().filter(|hurt| hurt.anew) {
            self.dangers.push((pose, hurt.told()));
            if self.dangers.len() > MOST_PLACES {
                self.dangers.remove(0);
            }
        }
        // An answer without that line says nothing of it.
        if harmless && matches!(ended, Ended::Written { .. }) {
            let gone = |(at, _): &mut (Option<Pose>, String)| same_place(*at, pose);
            let gone = self.dangers.extract_if(.., gone);
            self.safe.extend(gone.map(|(_, told)| told));
        }
        match ended {
            Ended::Written { .. } => self.cost.written += 1,
            Ended::Same { .. } => self.cost.same += 1,
            Ended::Failed(_) => self.cost.failed += 1,
        }
        self.cost.longest_ms = self.cost.longest_ms.max(took.as_millis() as u64);
        Some(ended)
    }

    /// Whether the look it has just asked for has no older picture to hold its own against, once: it won't be able to say what is new there, so all of it is, to the lamp. As it is asked and
    /// not as it answers: the head may have gone on by then, and a thought is shown where it looks now (Reviewer 5 on #13270, 30 December).
    pub fn meets_a_place(&mut self) -> Option<(u64, Option<Pose>)> {
        self.meets.take()
    }

    /// The same once that look has answered.
    pub fn met_a_place(&mut self) -> Option<(u64, Option<Pose>)> {
        self.met.take()
    }

    /// What is about to hurt somebody by the look that has just answered, once.
    pub fn sees_hurt(&mut self) -> Option<Hurt> {
        self.hurt.take()
    }

    /// The dangers that a look at their place no longer found, each as it had been told ([`Hurt::told`]), once.
    pub fn sees_no_more(&mut self) -> Vec<String> {
        std::mem::take(&mut self.safe)
    }

    /// Whether somebody is at its own desk, if only by an arm, and as of which picture: also of one that was asked of nobody, as the place shows nothing else. What one picture alone says, where no sense
    /// has noticed anybody, isn't in it.
    pub fn near(&self) -> Option<pai_msgs::NearBy> {
        self.near
    }

    /// Whether somebody has sat down at its own desk by the look that has just answered, where nobody was before, and when that picture was taken: once for each time they do.
    pub fn sits_down(&mut self) -> Option<u64> {
        self.sat_down.take()
    }

    /// The world isn't known just now: whoever comes and goes meanwhile, nobody will have told. So what it knew of before holds for no older picture any more.
    pub fn knows_nobody(&mut self) {
        self.senses = None;
        for place in &mut self.places {
            place.sight = None;
        }
        if let Some(running) = &mut self.running {
            running.sight = None;
        }
    }

    /// What a look at `at_us` saw where it had no older picture, as the stream is told it: with nobody there by its senses a person in it may be none. Of 25 pictures of an empty office at
    /// night 18 had one, in white, in orange and in dark within a minute (the PM on #13270, 31 December).
    pub fn saw_there(&self, at_us: u64, text: &str) -> String {
        match self.anybody_since(at_us) {
            true => text.to_owned(),
            false => format!("{NOBODY_THERE}{text}"),
        }
    }

    /// Whether anybody has been here since `at_us`. Where it hasn't known all the while: yes.
    fn anybody_since(&self, at_us: u64) -> bool {
        let known = self.senses.as_ref().filter(|now| now.from_us <= at_us);
        known.is_none_or(|now| now.anybody_us.is_some_and(|last| last >= at_us))
    }

    /// Whether the eyes bear out that somebody came or left since the picture of `of_us`. The same.
    fn bears_out(&self, who: &str, of_us: u64) -> bool {
        let place = self.places.iter().find(|place| place.frame.at_us == of_us);
        let sight = place.and_then(|place| place.sight.as_ref());
        let known = sight.zip(self.senses.as_ref());
        known.is_none_or(|(sight, senses)| sight.bears_out(who, &senses.now))
    }

    /// What they cost since this was last asked.
    pub fn take_cost(&mut self) -> Cost {
        std::mem::take(&mut self.cost)
    }

    /// The camera closed, or something was forgotten: every picture goes, those last written
    /// down and the one under way, which began before it.
    pub fn let_go(&mut self) {
        self.asked = None;
        self.running = None;
        self.places.clear();
        self.views.forget();
        self.unasked = None;
        self.turned.clear();
        self.wished_us = None;
        self.held = None;
        self.newest = None;
        (self.meets, self.met) = (None, None);
        self.hurt = None;
        self.dangers.clear();
        self.safe.clear();
        self.near = None;
        self.sat_down = None;
        self.unwritten.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_mind::model::Piece;
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use tokio::sync::mpsc;

    /// A model that says each answer in turn, 40 ms after it is asked, and keeps what it was
    /// asked; with none left it never answers.
    #[derive(Default)]
    struct Says {
        answers: Mutex<VecDeque<&'static str>>,
        asked: Mutex<Vec<String>>,
    }

    impl Model for Says {
        fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
            self.asked
                .lock()
                .unwrap()
                .push(serde_json::to_string(&ask.messages).unwrap());
            let answer = self.answers.lock().unwrap().pop_front();
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(40)).await;
                match answer {
                    Some(answer) => {
                        let _ = tx.send(Piece::Text(answer.to_owned())).await;
                        let _ = tx.send(Piece::Done).await;
                    }
                    None => tx.closed().await,
                }
            });
            rx
        }
    }

    const S: u64 = 1_000_000;

    fn describer(answers: &[&'static str]) -> (Arc<Says>, Describer) {
        let model = Arc::new(Says {
            answers: Mutex::new(answers.iter().copied().collect()),
            ..Says::default()
        });
        (Arc::clone(&model), Describer::new(model))
    }

    fn frame(at_us: u64, mark: u8) -> Frame {
        Frame {
            at_us,
            jpeg: vec![0xff, 0xd8, mark],
            changed_pct: None,
            large: None,
            pose: None,
        }
    }

    async fn ended(describer: &mut Describer) -> Ended {
        for _ in 0..200 {
            if let Some(ended) = describer.taken() {
                return ended;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never ended");
    }

    fn written(at_ms: u64, text: &str) -> Ended {
        Ended::Written {
            at_ms,
            text: text.to_owned(),
            new: None,
        }
    }

    /// A desk in front of a dark screen, `down` lines lower as the lamp breathes, with a cup on it or not, and a hand at `hand`.
    fn desk(at_us: u64, down: usize, cup: bool, hand: Option<usize>) -> Frame {
        drawn(at_us, down, |x, y| match (x, y) {
            (x, 76..=112) if hand.is_some_and(|hand| (hand..hand + 25).contains(&x)) => Some(40),
            (20..=34, 90..=107) if cup => Some(235),
            _ => None,
        })
    }

    /// The same desk with what `more` puts there.
    fn drawn(at_us: u64, down: usize, more: impl Fn(usize, usize) -> Option<u8>) -> Frame {
        let grey: Vec<u8> = (0..160 * 120)
            .map(|at| {
                let (x, y) = (at % 160, at / 160 + down);
                more(x, y).unwrap_or(match (x, y) {
                    (50..=110, 30..=70) => 40,
                    (_, 0..=75) => 200,
                    _ => 120,
                })
            })
            .collect();
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 75)
            .encode(&grey, 160, 120, jpeg_encoder::ColorType::Luma)
            .unwrap();
        Frame {
            jpeg,
            ..frame(at_us, 0)
        }
    }

    /// Shows it a breathing desk each second: in which it asked its model, and in which it knew by itself that nothing else is there.
    async fn looks(
        describer: &mut Describer,
        seconds: std::ops::Range<u64>,
        cup: bool,
        hand: bool,
    ) -> (Vec<u64>, Vec<u64>) {
        let (mut asked, mut known) = (Vec::new(), Vec::new());
        for at_s in seconds {
            let hand = hand.then_some(40 + (at_s % 4) as usize * 25);
            let picture = desk(at_s * S, (at_s % 3) as usize, cup, hand);
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                ended(describer).await;
            } else if let Some(same) = describer.taken() {
                assert!(matches!(same, Ended::Same { at_ms, .. } if at_ms == at_s * 1_000));
                known.push(at_s);
            }
        }
        (asked, known)
    }

    /// "left, ..." is the look's label for whoever has gone, and no place in the picture.
    #[test]
    fn who_came_or_went_is_told_in_whole_words() {
        for (who, told) in [
            (
                "came, somebody in green",
                Some("somebody has come: somebody in green"),
            ),
            (
                "left, the person with long hair",
                Some("somebody has gone, and isn't here any more: the person with long hair"),
            ),
            (
                "**Left:** the one on the left.",
                Some("somebody has gone, and isn't here any more: the one on the left."),
            ),
            ("left", Some("somebody has gone, and isn't here any more")),
            (
                "left, the woman; came, the man with short hair",
                Some(
                    "somebody has gone, and isn't here any more: the woman; somebody has come: the man with short hair",
                ),
            ),
            (
                "came, somebody with a vest; left, somebody in white",
                Some(
                    "somebody has come: somebody with a vest; somebody has gone, and isn't here any more: somebody in white",
                ),
            ),
            (
                "came, a man; he waves",
                Some("somebody has come: a man; he waves"),
            ),
            (
                "came, a man; left hand in his pocket",
                Some("somebody has come: a man; left hand in his pocket"),
            ),
            (
                "came, a woman; left of the desk",
                Some("somebody has come: a woman; left of the desk"),
            ),
            (
                "came, a man; **left:** a woman",
                Some(
                    "somebody has come: a man; somebody has gone, and isn't here any more: a woman",
                ),
            ),
            (
                "came, a man; left",
                Some("somebody has come: a man; somebody has gone, and isn't here any more"),
            ),
            ("no", None),
        ] {
            let said = read(&format!(
                "changed: yes\nthing: no\nwho: {who}\ndoing: no\nseen: A desk."
            ));
            assert_eq!(said.different().as_deref(), told, "{who}");
        }
    }

    /// Of a desk where nothing changes the model is asked once, and the day still hears that it is so. A cup is asked of
    /// as the hand puts it there, and once more when the hand has gone; what the model has said of a picture, a no as well, holds until there is another one (the product owner, 30 December, #13196).
    #[tokio::test]
    async fn it_asks_only_of_a_place_that_shows_something_else() {
        let (model, mut describer) = describer(&[
            "seen: A desk.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A hand and a cup.",
            "changed: no",
            "changed: no",
            "changed: no",
        ]);
        let still = looks(&mut describer, 0..60, false, false).await;
        assert_eq!(still, (vec![0], vec![10, 20, 30, 40, 50]));
        let hand = looks(&mut describer, 60..75, true, true).await;
        assert_eq!(hand, (vec![60, 70], vec![]), "a hand puts it there");
        let cup = looks(&mut describer, 75..100, true, false).await;
        assert_eq!(cup, (vec![80], vec![90]), "the hand has gone");
        let gone = looks(&mut describer, 100..125, false, false).await;
        assert_eq!(gone, (vec![100], vec![110, 120]), "it overlooks that");
        let cost = describer.take_cost();
        assert_eq!((cost.asked, cost.same, cost.unasked), (5, 3, 8));
        // That the model is there is told once behind its answers, and not of a place that was the same without asking it.
        assert!(describer.model_answered() && !describer.model_answered());
        let unasked = looks(&mut describer, 125..145, false, false).await;
        assert_eq!(unasked, (vec![], vec![130, 140]));
        assert!(!describer.model_answered());
        // Beside the picture it wrote down, as before.
        let asked = model.asked.lock().unwrap();
        assert!(asked[3].contains(&desk(80 * S, 2, true, None).data_url()));
        assert!(asked[3].contains(&desk(60 * S, 0, true, Some(40)).data_url()));
    }

    /// The look falls on an arm that reaches across the cup. What it says of that holds for that picture alone: with the arm gone it is another one, and is
    /// asked of again.
    #[tokio::test]
    async fn what_a_hand_hid_is_looked_at_again() {
        let (_model, mut describer) = describer(&[
            "seen: A desk and a cup.",
            "changed: yes\nthing: gone, a cup\nwho: no\nseen: An arm over a desk.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A desk and a cup.",
            "changed: no",
        ]);
        let mut asked = Vec::new();
        for at_s in 0..60 {
            let across = (20..23).contains(&at_s);
            let picture = drawn(at_s * S, (at_s % 3) as usize, |x, y| match (x, y) {
                (0..=60, 80..=112) if across => Some(40),
                (20..=34, 90..=107) => Some(235),
                _ => None,
            });
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                ended(&mut describer).await;
            }
            describer.taken();
        }
        assert_eq!(asked, [0, 20, 30]);
    }

    /// An arm reaches across the cup as it looks, and is off at the next look: the cup is "new" beside that picture, and none beside the last one in which nothing
    /// moved, so nobody is told. A box put down behind the arm is new beside both.
    #[tokio::test]
    async fn what_a_hand_only_hid_is_no_new_thing() {
        let answers = |again| {
            [
                "seen: A desk and a cup.",
                "changed: yes\nthing: no\nwho: no\ndoing: reaches over the desk\nseen: An arm over a desk.",
                "changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: A desk and a cup.",
                again,
            ]
        };
        for (again, told) in [
            ("changed: no", None),
            (
                "changed: yes\nthing: new, a cup\nseen: A desk.",
                Some("new, a cup"),
            ),
            // No answer to it loses nothing.
            ("I can't tell.", Some("new, a cup")),
        ] {
            let (model, mut describer) = describer(&answers(again));
            let mut news = Vec::new();
            for at_s in 0..60 {
                let across = (18..23).contains(&at_s);
                let picture = drawn(at_s * S, 0, |x, y| match (x, y) {
                    (0..=60, 80..=112) if across => Some(40 + at_s as u8 % 2 * 60),
                    (20..=34, 90..=107) => Some(235),
                    _ => None,
                });
                if describer.show(&picture, at_s * S, at_s * 1_000)
                    && let Ended::Written { new, .. } = ended(&mut describer).await
                {
                    news.push((at_s, new.filter(|new| new.thing).map(|new| new.what)));
                }
                describer.taken();
            }
            let told = told.map(str::to_owned);
            assert_eq!(news, [(0, None), (18, None), (28, told)], "{again}");
            assert_eq!(describer.take_cost().once_more, 1);
            let asked = model.asked.lock().unwrap();
            assert_eq!(asked.len(), 4);
            let was = drawn(0, 0, |x, y| match (x, y) {
                (20..=34, 90..=107) => Some(235),
                _ => None,
            });
            assert!(asked[3].contains(&was.data_url()));
            assert!(asked[3].contains("The older one was taken"));
        }
    }

    /// Somebody who never rests puts a cup down, takes it away and puts it there again: each is told, though the still picture is from before the first.
    #[tokio::test]
    async fn what_is_gone_again_is_told() {
        let (model, mut describer) = describer(&[
            "seen: A desk.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
            "changed: yes\nthing: gone, a cup\nwho: no\nseen: A desk.",
            "changed: no",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
        ]);
        let mut news = Vec::new();
        for at_s in 0..46 {
            let moves = (at_s >= 15).then(|| 45 + at_s as usize % 2 * 40);
            let picture = desk(at_s * S, 0, (15..25).contains(&at_s) || at_s >= 35, moves);
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                let Ended::Written { new, .. } = ended(&mut describer).await else {
                    panic!("{at_s}")
                };
                news.extend(new.map(|new| (at_s, new.what)));
            }
            if news.len() == 3 {
                break;
            }
            describer.taken();
        }
        let told = [(15, "new, a cup"), (25, "gone, a cup"), (35, "new, a cup")];
        assert_eq!(news, told.map(|(at_s, what)| (at_s, what.to_owned())));
        assert_eq!(model.asked.lock().unwrap().len(), 5);
    }

    /// Beside somebody who never rests a cup is put down, and then a pen. The still picture is from before both, so the second answer may name the cup alone,
    /// which was told: the pen is told all the same.
    #[tokio::test]
    async fn a_second_new_thing_is_not_lost_behind_the_first() {
        let (_model, mut describer) = describer(&[
            "seen: A desk.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
            "changed: yes\nthing: new, a pen\nwho: no\nseen: A cup and a pen.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup and a pen.",
        ]);
        let mut news = Vec::new();
        for at_s in 0..26 {
            let moves = (at_s >= 15).then(|| 45 + at_s as usize % 3 * 25);
            let picture = desk(at_s * S, 0, at_s >= 15, moves);
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                let Ended::Written { new, .. } = ended(&mut describer).await else {
                    panic!("{at_s}")
                };
                news.extend(new.map(|new| new.what));
            }
            describer.taken();
        }
        assert_eq!(news, ["new, a cup", "new, a pen"]);
    }

    /// What the second answer does to the first.
    #[test]
    fn two_answers_become_one() {
        let said = |thing: &str| read(&format!("changed: yes\nthing: {thing}\nseen: A desk."));
        let no = || Some(read("changed: no"));
        let after = |first: &str, again, told| said(first).with(again, told).thing.unwrap();
        let thing = |first: &str, again| after(first, again, false);
        // The cup was told since the still picture: what the second says may be that one, and only a clear no takes the pen back.
        assert_eq!(
            after("new, a pen", Some(said("new, a cup")), true),
            "new, a pen"
        );
        assert_eq!(after("new, a pen", no(), true), "");
        assert_eq!(thing("new, a cup", no()), "");
        assert_eq!(thing("new, a cup", Some(said("no"))), "");
        assert_eq!(
            thing("new, a cup", Some(said("new, a red cup"))),
            "new, a red cup"
        );
        assert_eq!(thing("new, a cup", Some(read("Well."))), "new, a cup");
        assert_eq!(thing("new, a cup", None), "new, a cup");
        assert_eq!(thing("gone, a cup", no()), "gone, a cup");
        assert_eq!(
            thing("gone, a hand", Some(said("new, a box"))),
            "gone, a hand; new, a box"
        );
        assert_eq!(
            thing("gone, a hand", Some(said("moved, a box"))),
            "gone, a hand; moved, a box"
        );
        assert_eq!(
            thing("gone, a cup", Some(said("gone, a cup"))),
            "gone, a cup"
        );
        assert_eq!(thing("gone, a cup", Some(said("no"))), "gone, a cup");
    }

    /// Ana sits in the still picture. She is made out in none of those taken as she goes, the head turns away and the room is empty. Hers doesn't go out beside a guest's.
    #[tokio::test]
    async fn nor_does_a_still_one_outlive_an_empty_room() {
        for (empty, asks) in [(true, 3), (false, 4)] {
            let (model, mut describer) = describer(&[
                "seen: Somebody at a desk.",
                "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.",
                "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
                "changed: no",
            ]);
            let ana = View {
                people: 1,
                world: json!({"people": [{"face": {"n": 1}, "person": "ana"}]}),
                ..View::default()
            };
            let guest = View {
                people: 1,
                world: json!({"people": [{"face": {"n": 2}, "person": null}]}),
                ..View::default()
            };
            let none = |nobody_here| View {
                nobody_here,
                ..View::default()
            };
            for at_s in 0..46 {
                let away = none(empty && at_s > 24);
                describer.in_view(match at_s {
                    0..=19 => &ana,
                    20..=34 => &away,
                    _ => &guest,
                });
                if (25..35).contains(&at_s) {
                    continue;
                }
                let arm = (at_s >= 20).then(|| 45 + at_s as usize % 2 * 40);
                let picture = desk(at_s * S, 0, at_s >= 35, arm);
                if model.asked.lock().unwrap().len() < asks
                    && describer.show(&picture, at_s * S, at_s * 1_000)
                {
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            let asked = model.asked.lock().unwrap();
            let hers = desk(0, 0, false, None).data_url();
            let hers = asked.iter().skip(2).filter(|asked| asked.contains(&hers));
            assert_eq!((asked.len(), hers.count()), (asks, asks - 3), "{empty}");
        }
    }

    /// The model overlooks that the arm has gone. The picture it goes on holding against is the one with the arm.
    #[tokio::test]
    async fn an_overlooked_arm_is_no_still_picture() {
        let (model, mut describer) = describer(&[
            "seen: A desk and a cup.",
            "changed: yes\nthing: no\nwho: no\nseen: An arm over a desk.",
            "changed: no",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A desk, a cup, a pen.",
            "changed: no",
        ]);
        let mut news = Vec::new();
        for at_s in 0..70 {
            let across = (18..23).contains(&at_s);
            let picture = drawn(at_s * S, 0, |x, y| match (x, y) {
                (0..=60, 80..=112) if across => Some(40 + at_s as u8 % 2 * 60),
                (20..=34, 90..=107) => Some(235),
                (100..=130, 90..=110) if at_s >= 45 => Some(235),
                _ => None,
            });
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                match ended(&mut describer).await {
                    Ended::Written { new, .. } => {
                        news.push((at_s, new.filter(|new| new.thing).map(|new| new.what)))
                    }
                    _ => news.push((at_s, Some("same".to_owned()))),
                }
            }
            describer.taken();
        }
        let same = Some("same".to_owned());
        assert_eq!(news, [(0, None), (18, None), (28, same), (45, None)]);
        assert_eq!(model.asked.lock().unwrap().len(), 5);
    }

    /// Beside a screen on which something always moves a cup is still found (Radio, 30 December), within ten seconds. Once the film is over nothing more is asked.
    #[tokio::test]
    async fn what_never_stops_moving_hides_no_cup() {
        let (_model, mut describer) = describer(&[
            "seen: A desk and a film.",
            "changed: no",
            "changed: no",
            "changed: no",
            "changed: no",
            "changed: no",
            "changed: no",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A desk, a film and a cup.",
            "changed: no",
            "changed: no",
            "changed: yes\nthing: changed, the film is over\nwho: no\nseen: A desk and a cup.",
        ]);
        let mut asked = Vec::new();
        for at_s in 0..180 {
            let film = |x: usize, y: usize| match (x, y) {
                (20..=34, 90..=107) if at_s >= 65 => Some(235),
                (50..=110, 30..=70) if at_s < 100 => {
                    Some(((at_s as usize * 53 + x / 20 * 90 + y / 20 * 40) % 200) as u8)
                }
                _ => None,
            };
            let picture = drawn(at_s * S, (at_s % 3) as usize, film);
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                ended(&mut describer).await;
            }
            describer.taken();
        }
        assert_eq!(asked, [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100]);
    }

    /// A place it has no older picture of, with nobody there: what it saw is told with that. Not with somebody there, nor where the world wasn't known in between.
    #[tokio::test]
    async fn a_person_seen_where_nobody_is_may_be_none() {
        let view = |people: u8| View {
            people,
            nobody_here: people == 0,
            world: json!({"people": []}),
            ..View::default()
        };
        let (_model, mut describer) = describer(&["seen: Somebody in white."; 3]);
        assert_eq!(
            describer.saw_there(S, "Somebody."),
            "Somebody.",
            "not known yet"
        );
        for at_s in 1..=10 {
            describer.in_view(&view(0));
            describer.turns(&view(0), at_s * S);
        }
        let told = describer.saw_there(9 * S, "Somebody in white.");
        assert!(
            told.starts_with("(nobody was there") && told.ends_with("Somebody in white."),
            "{told}"
        );
        describer.turns(&view(1), 11 * S);
        assert_eq!(describer.saw_there(10 * S, "Somebody."), "Somebody.");
        describer.turns(&view(0), 12 * S);
        assert!(describer.saw_there(12 * S, "x").starts_with("(nobody"));
        describer.knows_nobody();
        describer.turns(&view(0), 20 * S);
        assert_eq!(describer.saw_there(12 * S, "x"), "x");
        assert!(describer.saw_there(20 * S, "x").starts_with("(nobody"));
    }

    /// Who came and who left, by what the eyes have seen since the older picture. That somebody has gone is so at once, not only when the world says so a minute later.
    #[test]
    fn who_came_or_left_goes_by_the_number_of_them() {
        let seen = |view: u8, here: u8, names: &[&str]| Seen {
            view,
            here,
            names: names.iter().map(|name| json!(name)).collect(),
        };
        for (then, since, came, left) in [
            (seen(1, 1, &[]), vec![seen(0, 1, &[])], false, true),
            (
                seen(1, 1, &[]),
                vec![seen(0, 1, &[]), seen(1, 1, &[])],
                false,
                false,
            ),
            (seen(2, 2, &[]), vec![seen(1, 1, &[])], false, true),
            (
                seen(1, 1, &[]),
                vec![seen(2, 2, &[]), seen(1, 1, &[])],
                true,
                false,
            ),
            (
                seen(2, 2, &[]),
                vec![seen(1, 1, &[]), seen(2, 2, &[])],
                false,
                false,
            ),
            // They have just gone, and the world has them here still; the room is empty; somebody else comes, and stays or goes.
            (
                seen(0, 1, &[]),
                vec![seen(0, 0, &[]), seen(1, 1, &[])],
                true,
                false,
            ),
            (
                seen(0, 1, &[]),
                vec![seen(0, 0, &[]), seen(1, 1, &[]), seen(0, 0, &[])],
                true,
                false,
            ),
            // One in the place of the other, each with a name; and one it only knew again.
            (seen(1, 1, &["ana"]), vec![seen(1, 1, &["ben"])], true, true),
            (seen(1, 1, &[]), vec![seen(1, 1, &["ana"])], false, false),
        ] {
            let mut sight = Sight::of(&then);
            since.iter().for_each(|now| sight.sees(now));
            let now = since.last().unwrap();
            assert_eq!(sight.bears_out("came, somebody", now), came);
            assert_eq!(sight.bears_out("Left, somebody", now), left);
        }
    }

    /// Both pictures of a question are cut to what both show, where the lamp has breathed between them; the first of a place goes as it was taken.
    #[test]
    fn two_pictures_go_out_laid_on_each_other() {
        let look = |at_us, right| Frame {
            jpeg: crate::both::tests::office((right, 0), false, None),
            ..frame(at_us, 0)
        };
        let (older, newer) = (look(0, 0), look(S, 10));
        let asked = |older: &Frame, newer: &Frame| {
            let ask = asks_beside("The older one", older, newer, 2 * S);
            serde_json::to_string(&ask.messages).unwrap()
        };
        let sent = asked(&older, &newer);
        assert!(!sent.contains(&older.data_url()) && !sent.contains(&newer.data_url()));
        assert_eq!(sent.matches("data:image/jpeg;base64,").count(), 2);
        let as_they_are = asked(&older, &look(S, 0));
        assert!(as_they_are.contains(&older.data_url()));
    }

    /// Somebody comes in whom no sense has noticed. A picture taken since shows them too, and they count. Does it show nobody, or fails, or is there none of that place, then they may be a dream, and
    /// that is told. A thing beside them stays what it was, and where a sense has them nothing is asked again.
    #[tokio::test]
    async fn who_came_by_a_look_alone_is_looked_for_twice() {
        let came = "changed: yes\nthing: moved, the grey mouse\nwho: came, somebody in a green coat\nseen: Somebody.";
        let nobody = "changed: no\nthing:\nwho:\nseen:";
        let empty = || View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}}),
            ..View::default()
        };
        let there = || View {
            people: 1,
            world: json!({"people": [{"face": {"n": 1}}], "here": {"someone": true}}),
            ..View::default()
        };
        for (again, newer, seen, who, asks) in [
            (came, true, false, true, 3),
            (nobody, true, false, false, 3),
            (
                "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.",
                true,
                false,
                false,
                3,
            ),
            ("nothing that can be read", true, false, false, 3),
            (came, false, false, false, 2),
            (came, true, true, true, 2),
        ] {
            let (model, mut describer) = describer(&["seen: A desk.", came, again]);
            describer.in_view(&empty());
            describer.turns(&empty(), 0);
            assert!(describer.show(&frame(0, 1), 0, 1));
            ended(&mut describer).await;
            describer.turns(&empty(), 20 * S);
            assert!(describer.show(&frame(20 * S, 2), 20 * S, 2));
            if newer {
                assert!(!describer.show(&frame(21 * S, 3), 21 * S, 3));
            }
            if seen {
                describer.turns(&there(), 21 * S);
            }
            // The head has turned on by the time the answer is there.
            if newer {
                let away = Frame {
                    pose: Some(Pose {
                        base_yaw: 0.9,
                        shoulder: 0.0,
                        elbow: 0.0,
                        head_roll: 0.0,
                        head_pitch: 0.2,
                    }),
                    ..frame(22 * S, 4)
                };
                assert!(!describer.show(&away, 22 * S, 4));
            }
            let Ended::Written { new, text, at_ms } = ended(&mut describer).await else {
                panic!("not written");
            };
            assert_eq!((text.as_str(), at_ms), ("Somebody.", 2));
            let new = new.unwrap();
            assert_eq!(new.borne_out(), (seen, who), "{again}");
            assert_eq!(new.told().contains("saw them both times"), who && !seen);
            assert_eq!(new.told().contains("may be wrong"), !who);
            let asked = model.asked.lock().unwrap();
            assert_eq!(asked.len(), asks, "{again}");
            assert!(asks < 3 || asked[1] != asked[2], "another picture");
        }
    }

    /// Somebody sits down at its desk, and no sense has noticed more than an arm. By a second picture that shows them there too they count, whether it calls them come or not; is that one missed, by the next
    /// look. They are news once, as it gets sure. Whoever is further back in the room isn't at its desk, whoever was there from the start hasn't sat down, and one picture alone may have dreamt of them.
    #[tokio::test]
    async fn whoever_sits_down_at_its_desk_is_news_once_if_only_by_an_arm() {
        const EMPTY: &str = "seen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        const CAME: &str = "changed: yes\nthing: no\nwho: came, an arm in a grey sleeve\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        const BOTH: &str = "changed: yes\nthing: no\nwho: left, somebody at the door; came, an arm in a grey sleeve\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        const BACK: &str = "changed: yes\nthing: no\nwho: came, somebody at the door\nseen: A desk.\nnear: no\nnext: they walk on\nhurt: not at all";
        const SITS: &str = "changed: yes\nthing: no\nwho: no\ndoing: they type\nseen: Somebody sits there.\nnear: yes\nnext: they type\nhurt: not at all";
        const SAME: &str = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        const GONE: &str = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        const UNREAD: &str = "I can't tell.";
        let view = |somebody: bool| View {
            nobody_here: !somebody,
            world: json!({"people": [], "here": {"someone": somebody}, "room": "busy"}),
            ..View::default()
        };
        // Each look at 0, 20, 40 s and so on; where `newer`, a picture comes while it is asked. By the seconds: when they are news, and what the world is told last.
        for (what, answers, newer, here, news, near) in [
            (
                "both say come",
                vec![EMPTY, CAME, CAME],
                true,
                false,
                vec![20],
                Some((21, true)),
            ),
            (
                "the second says there",
                vec![EMPTY, CAME, SITS, SAME],
                true,
                false,
                vec![20],
                Some((40, true)),
            ),
            (
                "the second has nothing new",
                vec![EMPTY, CAME, SAME, SAME],
                true,
                false,
                vec![20],
                Some((40, true)),
            ),
            (
                "the second says no",
                vec![EMPTY, CAME, EMPTY],
                true,
                false,
                vec![],
                None,
            ),
            (
                "the second can't be read",
                vec![EMPTY, CAME, UNREAD, SITS, SAME],
                true,
                false,
                vec![40],
                Some((60, true)),
            ),
            (
                "there is no second",
                vec![EMPTY, CAME, SAME, SAME],
                false,
                false,
                vec![40],
                Some((60, true)),
            ),
            (
                "further back",
                vec![EMPTY, BACK, BACK],
                true,
                false,
                vec![],
                None,
            ),
            (
                "there from the start",
                vec![SITS, SAME, SAME],
                false,
                false,
                vec![],
                Some((40, true)),
            ),
            (
                "gone, and back",
                vec![EMPTY, CAME, SAME, GONE, CAME, SAME],
                false,
                false,
                vec![40, 100],
                Some((100, true)),
            ),
            (
                "the senses have them",
                vec![EMPTY, CAME, SAME],
                false,
                true,
                vec![20],
                Some((40, true)),
            ),
            (
                "one goes at the back as they sit down",
                vec![EMPTY, BOTH, SAME],
                false,
                true,
                vec![20],
                Some((40, true)),
            ),
            (
                "the same, and no sense has anybody",
                vec![EMPTY, BOTH, SAME, SAME],
                true,
                false,
                vec![20],
                Some((40, true)),
            ),
            (
                "passed over once",
                vec![SITS, GONE, SITS, SAME],
                false,
                true,
                vec![],
                Some((60, true)),
            ),
        ] {
            let looks = answers.len() - usize::from(newer);
            let (_model, mut describer) = describer(&answers);
            describer.in_view(&view(here));
            let (mut had, mut anybody) = (Vec::new(), Vec::new());
            for n in 0..looks as u64 {
                let at_s = n * 20;
                describer.turns(&view(here), at_s * S);
                assert!(
                    describer.show(&frame(at_s * S, n as u8 + 1), at_s * S, at_s),
                    "{what}"
                );
                if newer && n == 1 {
                    assert!(!describer.show(&frame(21 * S, 99), 21 * S, 21));
                }
                if let Ended::Written { new: Some(new), .. } = ended(&mut describer).await {
                    anybody.push(new.anybody);
                }
                had.extend(describer.sits_down().map(|at_us| at_us / S));
                assert_eq!(describer.sits_down(), None);
            }
            assert_eq!(had, news, "{what}");
            let told = describer.near().map(|near| (near.at_us / S, near.somebody));
            assert_eq!(told, near, "{what}");
            // What is different on a desk where somebody sits didn't move by itself.
            assert!(what != "both say come" || anybody == [true], "{what}");
            // Its eyes shut, it knows nothing of that.
            describer.let_go();
            assert_eq!(describer.near(), None);
        }
    }

    /// Beside somebody who sits at the desk one more is dreamt of: that the desk isn't empty bears nobody out who came.
    #[tokio::test]
    async fn whoever_sits_there_bears_out_nobody_who_came() {
        let there = "seen: Somebody sits there.\nnear: yes\nnext: they type\nhurt: not at all";
        let same = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        let came = "changed: yes\nthing: no\nwho: came, somebody in white\nseen: Two.\nnear: yes\nnext: they type\nhurt: not at all";
        for (again, borne_out) in [(same, false), (came, true)] {
            let (_model, mut describer) = describer(&[there, same, came, again]);
            let empty = View {
                nobody_here: true,
                world: json!({"people": [], "here": {"someone": false}}),
                ..View::default()
            };
            describer.in_view(&empty);
            let mut news = Vec::new();
            for at_s in [0, 20, 40] {
                describer.turns(&empty, at_s * S);
                assert!(describer.show(&frame(at_s * S, at_s as u8 + 1), at_s * S, at_s));
                if at_s == 40 {
                    assert!(!describer.show(&frame(41 * S, 99), 41 * S, 41));
                }
                if let Ended::Written { new: Some(new), .. } = ended(&mut describer).await {
                    news.push(new.borne_out().1);
                }
                assert_eq!(describer.sits_down(), None);
            }
            assert_eq!(news, [borne_out], "{again}");
        }
    }

    /// The desk was seen empty from three sides. Somebody sits down, and the head goes from one to the next: they have sat down once. Have they been seen to go, whoever sits down then is new.
    #[tokio::test]
    async fn they_sit_down_once_and_not_for_each_way_the_head_stands() {
        const EMPTY: &str = "changed: no\nnear: no\nnext: nothing\nhurt: not at all";
        const DESK: &str = "seen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        const CAME: &str = "changed: yes\nthing: no\nwho: came, an arm\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        const SAME: &str = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        const GONE: &str = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        for somebody in [false, true] {
            let looks = [
                (0.0, DESK),
                (0.5, DESK),
                (1.0, DESK),
                (0.0, CAME),
                (0.0, SAME),
                (0.5, CAME),
                (0.5, SAME),
                (1.0, CAME),
                (1.0, SAME),
                (1.0, GONE),
                (0.5, GONE),
                (0.5, EMPTY),
                (0.5, CAME),
                (0.5, SAME),
            ];
            let answers: Vec<_> = looks.iter().map(|(_, says)| *says).collect();
            let (_model, mut describer) = describer(&answers);
            let view = View {
                nobody_here: !somebody,
                world: json!({"people": [], "here": {"someone": somebody}}),
                ..View::default()
            };
            describer.in_view(&view);
            let mut news = Vec::new();
            for (n, (yaw, _)) in looks.iter().enumerate() {
                let at_s = n as u64 * 20;
                describer.turns(&view, at_s * S);
                let picture = Frame {
                    pose: Some(Pose {
                        base_yaw: *yaw,
                        shoulder: 0.0,
                        elbow: 0.0,
                        head_roll: 0.0,
                        head_pitch: 0.2,
                    }),
                    ..frame(at_s * S, n as u8 + 1)
                };
                assert!(describer.show(&picture, at_s * S, at_s));
                ended(&mut describer).await;
                news.extend(describer.sits_down().map(|_| n));
            }
            // With the senses it is sure at the first look, and without at the second.
            assert_eq!(news, if somebody { [3, 12] } else { [4, 13] }, "{somebody}");
        }
    }

    /// Nothing moves at an empty desk, and nobody is asked of it: it has been seen empty all the same, by the picture. So whoever sits down there is new, though another had been seen from another side since anybody
    /// was asked (Mirror PM on #13331, 31 December). And whoever one look has there, and the next from another side, sits down once.
    #[tokio::test]
    async fn an_empty_desk_that_nobody_is_asked_of_is_seen_empty() {
        const DESK: &str = "seen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        const CAME: &str = "changed: yes\nthing: no\nwho: came, an arm\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        const SAME: &str = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        let empty = View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}}),
            ..View::default()
        };
        // Which side the head stands on, whether somebody sits there, and for how many seconds; by the seconds when they are news.
        for (what, stands, answers, news) in [
            (
                "another one, an hour later",
                vec![
                    (0.0, false, 20),
                    (0.5, false, 20),
                    (0.0, true, 30),
                    (0.5, false, 60),
                    (0.5, true, 40),
                ],
                vec![DESK, DESK, CAME, SAME, CAME, SAME],
                2,
            ),
            (
                "one look has them there, and the next from another side",
                vec![
                    (0.0, false, 20),
                    (0.5, false, 20),
                    (0.0, true, 1),
                    (0.5, true, 40),
                    (0.0, true, 40),
                ],
                vec![DESK, DESK, CAME, CAME, SAME, SAME],
                1,
            ),
        ] {
            let (_model, mut describer) = describer(&answers);
            describer.in_view(&empty);
            let (mut at_s, mut had) = (0, Vec::new());
            for (yaw, somebody, long_s) in stands {
                for _ in 0..long_s {
                    describer.turns(&empty, at_s * S);
                    let picture = Frame {
                        pose: Some(Pose {
                            base_yaw: yaw,
                            shoulder: 0.0,
                            elbow: 0.0,
                            head_roll: 0.0,
                            head_pitch: 0.2,
                        }),
                        ..desk(at_s * S, 0, somebody, None)
                    };
                    if describer.show(&picture, at_s * S, at_s) {
                        ended(&mut describer).await;
                    }
                    describer.taken();
                    had.extend(describer.sits_down().map(|at_us| at_us / S));
                    at_s += 1;
                }
            }
            assert_eq!(had.len(), news, "{what}: {had:?}");
        }
    }

    /// Somebody sits down, there is no second picture just then, and from then on they sit still: the place is asked of once more though it shows nothing else, and not a third time where that look has no
    /// word of them.
    #[tokio::test]
    async fn whoever_sits_still_at_once_is_asked_of_once_more() {
        const DESK: &str = "seen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        const CAME: &str = "changed: yes\nthing: no\nwho: came, an arm\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        for (says, news) in [
            (
                "changed: no\nnear: yes\nnext: they type\nhurt: not at all",
                vec![22],
            ),
            (
                "changed: no\nnear: no\nnext: nothing\nhurt: not at all",
                vec![],
            ),
            ("changed: no\nnext: they type\nhurt: not at all", vec![]),
        ] {
            let (model, mut describer) = describer(&[DESK, CAME, says]);
            let empty = View {
                nobody_here: true,
                world: json!({"people": [], "here": {"someone": false}}),
                ..View::default()
            };
            describer.in_view(&empty);
            let mut had = Vec::new();
            for at_s in 0..60 {
                describer.turns(&empty, at_s * S);
                if describer.show(&desk(at_s * S, 0, at_s >= 12, None), at_s * S, at_s) {
                    ended(&mut describer).await;
                }
                describer.taken();
                had.extend(describer.sits_down().map(|at_us| at_us / S));
            }
            assert_eq!(had, news, "{says}");
            assert_eq!(model.asked.lock().unwrap().len(), 3, "{says}");
        }
    }

    /// The head turns to a wall where nobody is: whoever sits at the desk does still, and only that desk can say otherwise.
    #[tokio::test]
    async fn a_look_at_a_wall_sends_nobody_away_from_the_desk() {
        let there = "seen: Somebody sits there.\nnear: yes\nnext: they type\nhurt: not at all";
        let wall = "seen: A wall.\nnear: no\nnext: nothing\nhurt: not at all";
        let gone = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        let (_model, mut describer) = describer(&[there, wall, gone]);
        let stands = |base_yaw: f64| Pose {
            base_yaw,
            shoulder: 0.0,
            elbow: 0.0,
            head_roll: 0.0,
            head_pitch: 0.2,
        };
        let mut told = Vec::new();
        for (at_s, yaw) in [(0, 0.0), (20, 0.9), (40, 0.0)] {
            let picture = Frame {
                pose: Some(stands(yaw)),
                ..frame(at_s * S, at_s as u8 + 1)
            };
            assert!(describer.show(&picture, at_s * S, at_s));
            ended(&mut describer).await;
            told.extend(describer.near().map(|near| (near.at_us / S, near.somebody)));
        }
        assert_eq!(told, [(0, true), (0, true), (40, false)]);
    }

    /// Whom its own look alone has here proves no later look right: a dream in an empty office would be somebody by being dreamt once. A voice or a face does.
    #[tokio::test]
    async fn whom_a_look_alone_has_here_is_no_proof_of_the_next() {
        let desk = "seen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        let came = "changed: yes\nthing: no\nwho: came, somebody\nseen: An arm.\nnear: yes\nnext: they type\nhurt: not at all";
        let nobody = "changed: no\nnear: no\nnext: nothing\nhurt: not at all";
        for (here, proved) in [
            (json!({"someone": true, "looked_us": 5}), false),
            (json!({"someone": true}), true),
        ] {
            let (_model, mut describer) = describer(&[desk, came, nobody]);
            let view = View {
                world: json!({"people": [], "here": here}),
                ..View::default()
            };
            describer.in_view(&view);
            for at_s in 0..=21 {
                describer.turns(&view, at_s * S);
                if [0, 20].contains(&at_s) {
                    assert!(describer.show(&frame(at_s * S, 1 + at_s as u8), at_s * S, 1 + at_s));
                    if at_s == 0 {
                        ended(&mut describer).await;
                    }
                }
            }
            describer.show(&frame(21 * S, 22), 21 * S, 22);
            let Ended::Written { new, .. } = ended(&mut describer).await else {
                panic!("not written");
            };
            assert_eq!(new.unwrap().anybody, proved);
        }
    }

    /// Whoever sits there for long: a look that finds nothing changed says so too, and it's by that look that they're there in the pictures after it, not by the first one.
    #[tokio::test]
    async fn who_sits_there_for_long_is_there_by_the_newest_look_that_said_so() {
        let there = "seen: An arm at the keys.\nnear: yes\nnext: they type\nhurt: not at all";
        let same = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        let silent = "changed: no\nnext: they type\nhurt: not at all";
        for (second, asked_s) in [(same, 660), (silent, 0)] {
            let (model, mut describer) = describer(&[there, second]);
            let somebody = View {
                world: json!({"people": [], "here": {"someone": true}}),
                ..View::default()
            };
            for at_s in [0, 1].into_iter().chain(660..690) {
                describer.turns(&somebody, at_s * S);
                let picture = desk(at_s * S, 0, at_s >= 660, None);
                if describer.show(&picture, at_s * S, at_s) {
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            assert_eq!(model.asked.lock().unwrap().len(), 2, "{second}");
            let near = describer.near().unwrap();
            assert!(near.somebody && near.at_us >= 670 * S, "{near:?}");
            assert_eq!(near.asked_us, Some(asked_s * S), "{second}");
        }
    }

    /// Nothing moves any more: who sits there still does, as of each picture that shows the same, and once a look has shown them a second time nobody has to bear it out.
    #[tokio::test]
    async fn who_sits_there_still_is_near_while_nothing_changes() {
        let there = "seen: An arm at the keys.\nnear: yes\nnext: they type\nhurt: not at all";
        let same = "changed: no\nnear: yes\nnext: they type\nhurt: not at all";
        let gone = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no\nnext: nothing\nhurt: not at all";
        let empty = View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}}),
            ..View::default()
        };
        let (model, mut describer) = describer(&[there, same, gone]);
        let mut told = Vec::new();
        for at_s in 0..50 {
            // No sense has noticed them.
            describer.turns(&empty, at_s * S);
            // A cup that is put down at 12 s, and something else at 40.
            let picture = desk(at_s * S, 0, at_s >= 12, (at_s >= 40).then_some(40));
            if describer.show(&picture, at_s * S, at_s) {
                ended(&mut describer).await;
            }
            describer.taken();
            let now = describer.near();
            // The model said so of an older one.
            assert!(
                now.is_none_or(|near| {
                    let asked_us = near.asked_us.unwrap_or(near.at_us);
                    asked_us <= near.at_us && [12, 40].contains(&(asked_us / S))
                }),
                "{now:?}"
            );
            let near = now.map(|near| (near.at_us / S, near.somebody));
            if told.last() != Some(&near) {
                told.push(near);
            }
        }
        assert_eq!(told[..2], [None, Some((12, true))], "{told:?}");
        // As of newer pictures nobody was asked of, and then they have gone.
        assert!(
            told.len() > 3 && told[2..told.len() - 1].iter().all(|near| near.unwrap().1),
            "{told:?}"
        );
        assert!(
            told.last()
                .unwrap()
                .is_some_and(|(at_s, near)| at_s >= 40 && !near),
            "{told:?}"
        );
        assert_eq!(model.asked.lock().unwrap().len(), 3);
    }

    /// The look says that a mouse moved and somebody came. In an empty room that begins no thought and is told as something that may be wrong; so it does as soon as somebody has been there
    /// in between, also where they have gone again. With one person at the desk all the while the mouse counts, and that somebody came doesn't until the eyes see another.
    #[tokio::test]
    async fn what_no_sense_bears_out_begins_no_thought() {
        let one = |n: u8| json!({"face": {"n": n}, "person": null, "visit": {"id": format!("v-{n}")}, "turned": "away"});
        let view = |people: &[u8], nobody_here| View {
            people: people.len() as u8,
            nobody_here,
            world: json!({"people": people.iter().map(|n| one(*n)).collect::<Vec<_>>()}),
            ..View::default()
        };
        let empty = || view(&[], true);
        let cases = [
            // Who is there before the older picture, in between, and as the newer one is taken.
            (
                [empty(), empty(), empty()],
                (false, false),
                "Nobody has been here",
            ),
            ([empty(), view(&[1], false), empty()], (true, true), "\""),
            (
                [view(&[1], false), view(&[1], false), view(&[1], false)],
                (true, false),
                "nobody come or go",
            ),
            // The same one with a new number, as they look down and up.
            (
                [view(&[1], false), view(&[1], false), view(&[2], false)],
                (true, false),
                "nobody come or go",
            ),
            (
                [
                    view(&[1], false),
                    view(&[1, 2], false),
                    view(&[1, 2], false),
                ],
                (true, true),
                "\"",
            ),
            // They looked down in between, or as the older picture was taken: no face, and somebody is here by the world's word.
            (
                [view(&[1], false), view(&[], false), view(&[1], false)],
                (true, false),
                "nobody come or go",
            ),
            (
                [view(&[], false), view(&[1], false), view(&[1], false)],
                (true, false),
                "nobody come or go",
            ),
        ];
        for (n, (there, borne_out, ends)) in cases.iter().enumerate() {
            let (_model, mut describer) = describer(&[
                "seen: A desk.",
                "changed: yes\nthing: moved, the grey mouse\nwho: came, somebody\nseen: A desk.",
            ]);
            let mut found = None;
            for at_s in 0..=20 {
                let view = &there[(at_s / 10) as usize];
                describer.in_view(view);
                describer.turns(view, at_s * S);
                if describer.show(&desk(at_s * S, 0, at_s >= 20, None), at_s * S, at_s * 1_000)
                    && let Ended::Written { new, .. } = ended(&mut describer).await
                {
                    found = new;
                }
                describer.taken();
            }
            let found = found.unwrap();
            assert_eq!(found.borne_out(), *borne_out, "{n}");
            assert!(found.told().contains(ends), "{n}: {}", found.told());
            assert_eq!(
                found.told().contains("may be wrong"),
                *borne_out != (true, true),
                "{n}"
            );
            let mut fresh = crate::stream::Fresh::default();
            fresh.saw(&found);
            assert_eq!(
                (fresh.finds, fresh.looked.len()),
                (borne_out.0 || borne_out.1, 1),
                "{n}"
            );
        }
    }

    /// An answer that can't be used is none: it is asked again, no sooner than before.
    #[tokio::test]
    async fn a_picture_it_got_no_answer_to_is_asked_of_again() {
        let (_model, mut describer) = describer(&["seen: A desk.", "I can't tell.", "changed: no"]);
        looks(&mut describer, 0..20, false, false).await;
        let cup = looks(&mut describer, 20..50, true, false).await;
        assert_eq!(cup, (vec![20, 30], vec![40]));
        // Nor does what it knew outlive the camera's yes.
        describer.let_go();
        assert!(describer.show(&desk(50 * S, 0, true, None), 50 * S, 50_000));
    }

    /// What is new goes to the stream alone, with how long lay between the two pictures; the whole description is the day's.
    /// Of the first picture nothing can be new, whatever is said.
    #[tokio::test]
    async fn what_is_new_is_told_apart_from_all_that_is_there() {
        let (_model, mut describer) = describer(&[
            "thing: new, a notebook\nseen: A notebook.",
            "changed: yes\nthing: new, a \"red\" box, left of the notebook\nseen: A notebook, a mug and a red box.",
            "changed: no\nthing: new, a box\nseen:",
            "changed: yes\nnew:\nseen: A notebook.",
        ]);
        assert!(describer.show(&frame(0, 1), 0, 1));
        assert_eq!(ended(&mut describer).await, written(1, "A notebook."));
        assert!(describer.show(&frame(23 * 60 * S, 2), 23 * 60 * S, 2));
        let Ended::Written { text, new, .. } = ended(&mut describer).await else {
            panic!("not written");
        };
        assert_eq!(text, "A notebook, a mug and a red box.");
        assert_eq!(
            new.unwrap().told(),
            "you looked where you had looked 23 min before, and this is different there now: \"new, a 'red' box, left of the notebook\""
        );
        assert!(describer.show(&frame(24 * 60 * S, 3), 24 * 60 * S, 3));
        assert_eq!(
            ended(&mut describer).await,
            Ended::Same { of_ms: 2, at_ms: 3 }
        );
        assert!(describer.show(&frame(25 * 60 * S, 4), 25 * 60 * S, 4));
        assert_eq!(ended(&mut describer).await, written(4, "A notebook."));
    }

    /// What is different is told whatever it is. A thing, who came or went, and how somebody sits now are kept apart by the model's own yes and no.
    #[tokio::test]
    async fn what_is_different_is_told_and_of_what_kind_it_is() {
        let (_model, mut describer) = describer(&[
            "seen: Somebody at a desk.",
            "changed: yes\nthing: no\nwho: no\ndoing: they lean back\nseen: Somebody.",
            "changed: yes\nthing: No.\nwho: came, somebody at the door\nseen: Two.",
            "changed: yes\n**thing:** new, a cup by the keyboard\n**who:** no\nseen: A cup.",
            "changed: yes\ndoing: they hold a cup\nseen: A desk.",
            "changed: yes\nthing: gone, a coat\nwho: left, somebody\nseen: A desk.",
        ]);
        let mut all = Vec::new();
        for n in 0..6 {
            let at_us = n * 60 * S;
            assert!(describer.show(&frame(at_us, n as u8), at_us, n));
            let Ended::Written { new, .. } = ended(&mut describer).await else {
                panic!("not written");
            };
            let mut fresh = crate::stream::Fresh::default();
            if let Some(new) = &new {
                fresh.saw(new);
            }
            let told = fresh.looked.pop().map(|(_, told)| told);
            assert_eq!(told.is_some(), n > 0);
            all.push((fresh.new, fresh.passed, new.map(|new| new.what)));
        }
        let what = |what: &str| Some(what.to_owned());
        assert_eq!(
            all,
            [
                (false, false, None),
                (false, false, what("they lean back")),
                (false, true, what("somebody has come: somebody at the door")),
                (true, false, what("new, a cup by the keyboard")),
                // It doesn't say, so it may be one.
                (true, false, what("they hold a cup")),
                (
                    false,
                    true,
                    what("gone, a coat; somebody has gone, and isn't here any more: somebody")
                ),
            ]
        );
    }

    /// Something is about to hurt somebody: that counts the first time a place shows it, in its first picture too and with nobody there by the senses. Goes on standing there, it is told and counts for nothing
    /// more, until a look has said no.
    #[tokio::test]
    async fn what_is_about_to_hurt_somebody_counts_the_first_time() {
        let (_model, mut describer) = describer(&[
            "next: they don't get up\nhurt: badly, somebody who lies on the floor\nseen: A floor.",
            "changed: yes\nthing: no\nwho: no\ndoing: no\nnext: they still lie there\nhurt: Badly: who lies there.\nseen: A floor.",
            "changed: yes\nthing: gone, a cup\nwho: no\nnext: nothing\nhurt: not at all\nseen: A floor.",
            "changed: yes\nthing: new, a pan\nwho: no\nnext: The pan slides off the stove.\nhurt: **badly**, a child, by hot oil\nseen: A pan.",
        ]);
        let mut all = Vec::new();
        for n in 0..4 {
            let at_us = n * 60 * S;
            assert!(describer.show(&frame(at_us, n as u8), at_us, n));
            let Ended::Written { new, .. } = ended(&mut describer).await else {
                panic!("not written");
            };
            let mut fresh = crate::stream::Fresh::default();
            if let Some(new) = &new {
                fresh.saw(new);
            }
            if let Some(hurt) = describer.sees_hurt() {
                fresh.hurts(&hurt);
            }
            assert!(describer.sees_hurt().is_none(), "once");
            let told = fresh.looked.pop().map(|(_, told)| told).unwrap_or_default();
            assert!(fresh.looked.is_empty(), "one line for one look");
            let behind = told.split_once("What may well happen there next: ");
            all.push((fresh.danger, behind.map(|(_, what)| what.to_owned())));
        }
        let what = |what: &str| Some(what.to_owned());
        assert_eq!(
            all,
            [
                (
                    true,
                    what(
                        "they don't get up. Somebody would be hurt by it badly: somebody who lies on the floor."
                    )
                ),
                (
                    false,
                    what(
                        "they still lie there. Somebody would be hurt by it badly: who lies there."
                    )
                ),
                (false, None),
                (
                    true,
                    what(
                        "The pan slides off the stove. Somebody would be hurt by it badly: a child, by hot oil."
                    )
                ),
            ]
        );
    }

    /// The look says that nothing has changed and that somebody is about to be hurt: the one before had overlooked it. It counts, once.
    #[tokio::test]
    async fn a_danger_it_had_overlooked_counts_where_nothing_has_changed() {
        let still = "changed: no\nnext: the curtain burns\nhurt: badly, who sits beside it";
        let (_model, mut describer) =
            describer(&["hurt: not at all\nseen: A candle.", still, still]);
        let mut all = Vec::new();
        for n in 0..3 {
            let at_us = n * 60 * S;
            assert!(describer.show(&frame(at_us, n as u8), at_us, n));
            ended(&mut describer).await;
            all.push(describer.sees_hurt().map(|hurt| (hurt.anew, hurt.told())));
        }
        let what = "What may well happen there next: the curtain burns. Somebody would be hurt by it badly: who sits beside it.".to_owned();
        assert_eq!(all, [None, Some((true, what.clone())), Some((false, what))]);
    }

    /// The curtain burns while nobody is here, and it's called out into the empty room. As somebody is back the place shows just the same, and is asked of all the same: they are told. With the fire out by then, or
    /// where they had been there all along, nothing is told once more.
    #[tokio::test]
    async fn a_danger_that_nobody_heard_of_is_told_as_somebody_is_back() {
        let burns = "next: the curtain burns\nhurt: badly, who sits beside it\nseen: A candle.";
        let out = "next: nothing\nhurt: not at all\nseen: A black curtain.";
        let view = |nobody_here: bool| View {
            people: u8::from(!nobody_here),
            nobody_here,
            world: json!({"people": if nobody_here { json!([]) } else { json!([{"visit": {"id": "v-1"}}]) }}),
            ..View::default()
        };
        for (was_nobody, later, told) in [
            (true, burns, Some(true)),
            (true, out, None),
            (false, burns, None),
        ] {
            let (_model, mut describer) = describer(&[burns, later]);
            let mut look = async |at_s: u64, nobody| {
                describer.in_view(&view(nobody));
                describer.turns(&view(nobody), at_s * S);
                // One that can be read: by it the lamp knows that the place shows the same.
                let same = Frame {
                    jpeg: crate::both::tests::office((0, 0), false, None),
                    ..frame(at_s * S, 0)
                };
                if describer.show(&same, at_s * S, at_s) {
                    ended(&mut describer).await;
                } else {
                    // That the place shows the same.
                    describer.taken();
                }
                describer.sees_hurt().map(|hurt| hurt.anew)
            };
            assert_eq!(look(0, was_nobody).await, Some(true));
            assert_eq!(look(60, was_nobody).await, None, "the same picture");
            assert_eq!(look(120, false).await, told, "{was_nobody} {later}");
            assert_eq!(look(180, false).await, None, "once");
        }
        // They have heard of it and are out for a moment. A cup is gone meanwhile, so the lamp has looked there once more: they aren't told anew.
        let still = "changed: yes\nthing: gone, a cup\nwho: no\nnext: the curtain burns\nhurt: badly, who sits beside it\nseen: A candle.";
        for (heard, told) in [(true, None), (false, Some(true))] {
            let (_model, mut describer) = describer(&[burns, still, burns]);
            let mut all = Vec::new();
            for (at_s, nobody, cup) in [(0, !heard, true), (60, true, false), (120, false, false)] {
                describer.in_view(&view(nobody));
                describer.turns(&view(nobody), at_s * S);
                let picture = Frame {
                    jpeg: crate::both::tests::office((0, 0), cup, None),
                    ..frame(at_s * S, 0)
                };
                if describer.show(&picture, at_s * S, at_s) {
                    ended(&mut describer).await;
                }
                all.push(describer.sees_hurt().map(|hurt| hurt.anew));
            }
            assert_eq!(all, [Some(true), Some(false), told], "heard: {heard}");
        }
    }

    /// What was called a danger is over once a look at that place finds none, and by nothing else: not by one that has failed, nor by one that says no more than that nothing has changed.
    #[tokio::test]
    async fn a_danger_is_over_once_its_place_shows_none() {
        let burns = "next: the curtain burns\nhurt: badly, who sits there\nseen: A candle.";
        let out = "changed: yes\nthing: gone, the candle\nwho: no\nnext: nothing\nhurt: not at all\nseen: A curtain.";
        let (_model, mut describer) = describer(&[
            burns,
            "no answer",
            "changed: no",
            "seen: A candle.",
            out,
            out,
        ]);
        let mut over = Vec::new();
        for n in 0..6 {
            assert!(describer.show(&frame(n * 60 * S, n as u8), n * 60 * S, n));
            ended(&mut describer).await;
            over.push(describer.sees_no_more());
        }
        let told = "What may well happen there next: the curtain burns. Somebody would be hurt by it badly: who sits there.";
        let none = Vec::<String>::new();
        let mut expected = vec![none; 6];
        expected[4] = vec![told.to_owned()];
        assert_eq!(over, expected);
    }

    /// A place with a danger in it hides no other one: whoever comes and whatever is new counts anew. That somebody there does something doesn't, or the candle beside them would be called out at every look.
    #[tokio::test]
    async fn a_place_with_a_danger_hides_no_other() {
        for (found, anew) in [
            ("thing: no\nwho: came, a child", true),
            ("thing: new, a pan\nwho: no", true),
            ("thing: gone, a cup\nwho: no", false),
            ("thing: no\nwho: no\ndoing: they type", false),
        ] {
            let second = format!(
                "changed: yes\n{found}\nnext: a fall\nhurt: badly, somebody\nseen: A room."
            );
            let first = "next: the curtain burns\nhurt: badly, who sits there\nseen: A candle.";
            let (_model, mut describer) = describer(&[first, second.leak()]);
            for n in 0..2 {
                assert!(describer.show(&frame(n * 60 * S, n as u8), n * 60 * S, n));
                ended(&mut describer).await;
                let hurt = describer.sees_hurt().unwrap();
                assert_eq!(hurt.anew, n == 0 || anew, "{found}");
            }
        }
    }

    /// Somebody comes whom no sense has noticed, or a thing beside a hand that moves: each is asked of once more. Not where somebody is about to be hurt: it's told by the first answer.
    #[tokio::test]
    async fn a_warning_waits_for_no_second_answer() {
        let empty = View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}}),
            ..View::default()
        };
        for (came, asks) in [
            (
                "changed: yes\nthing: no\nwho: came, a child\nnext: it looks out\nhurt: not at all\nseen: A child.",
                3,
            ),
            (
                "changed: yes\nthing: no\nwho: came, a child\nnext: it climbs on the sill\nhurt: badly, the child, by a fall\nseen: A child.",
                2,
            ),
        ] {
            let (model, mut describer) = describer(&["seen: A window.", came, came]);
            describer.in_view(&empty);
            describer.turns(&empty, 0);
            assert!(describer.show(&frame(0, 1), 0, 1));
            ended(&mut describer).await;
            describer.turns(&empty, 20 * S);
            assert!(describer.show(&frame(20 * S, 2), 20 * S, 2));
            assert!(!describer.show(&frame(21 * S, 3), 21 * S, 3));
            ended(&mut describer).await;
            assert_eq!(model.asked.lock().unwrap().len(), asks, "{came}");
            assert_eq!(describer.sees_hurt().is_some(), asks == 2, "{came}");
        }
    }

    /// Both questions ask for what is read of a danger, behind the description, as it was counted: before it the model found fewer. And also where nothing has changed.
    #[test]
    fn both_questions_ask_what_comes_next_and_whom_it_hurts() {
        for page in [PROMPT, AGAIN] {
            let at = |label: &str| page.find(label).unwrap();
            assert!(at("\nseen: ") < at("\nnext: ") && at("\nnext: ") < at("\nhurt: "));
            assert!(page.contains("badly, a little or not at all"));
        }
        assert!(AGAIN.contains("still say near, next and hurt"));
        let said = read(
            "seen: A sofa on fire.\nnext: The flames spread to the cushions.\nhurt: Badly, whoever is nearby, by the smoke",
        );
        assert_eq!(said.seen.as_deref(), Some("A sofa on fire."));
        assert_eq!(said.next, "The flames spread to the cushions.");
        assert_eq!(
            said.hurt.as_deref(),
            Some("whoever is nearby, by the smoke")
        );
        let still = read(
            "changed: no\nthing:\nwho:\ndoing:\nseen:\nnext: they go on typing\nhurt: not at all, nobody",
        );
        assert_eq!((still.changed, still.hurt), (Some(false), None));
        assert!(still.thing.unwrap_or_default().is_empty() && still.seen.is_none());
    }

    /// Only a line that begins with "badly" says that somebody is about to be hurt: no way to say no is one, and a little isn't either.
    #[test]
    fn only_badly_is_a_danger() {
        for (line, who) in [
            (
                "badly, a child on the sill, by the fall",
                Some("a child on the sill, by the fall"),
            ),
            ("Badly.", Some("")),
            ("a little, their finger", None),
            ("not at all", None),
            ("not badly", None),
            ("There is no danger.", None),
            ("yes, a cake with candles", None),
            ("", None),
        ] {
            let said = read(&format!("next: it goes on\nhurt: {line}\nseen: A desk."));
            assert_eq!(said.hurt.as_deref(), who, "{line}");
            assert_eq!(said.seen.as_deref(), Some("A desk."), "{line}");
        }
    }

    /// Only what is said in the question's own form is a thing or somebody, however else it says that there is none.
    #[test]
    fn a_line_in_another_form_is_no_thing_and_nobody() {
        for none in [
            "no",
            "No.",
            "",
            "none",
            "nothing",
            "nobody came or left",
            "n/a",
            "–",
            "not that I can see",
        ] {
            let said = read(&format!(
                "changed: yes\nthing: {none}\nwho: {none}\nseen: A desk."
            ));
            assert_eq!(
                (said.thing.as_deref(), said.who.as_str()),
                (Some(""), ""),
                "{none}"
            );
            assert!(said.seen.is_some());
        }
        let said =
            read("changed: yes\nthing: **Moved**, a cup\nwho: Left, somebody\nseen: A desk.");
        assert_eq!(
            (said.thing.as_deref(), said.who.as_str()),
            (Some("Moved**, a cup"), "Left, somebody")
        );
    }

    /// Since when it is there: since it last looked, also where that look found nothing new and wrote nothing down.
    #[tokio::test]
    async fn what_is_new_came_after_the_last_look_and_not_after_the_last_words() {
        let (model, mut describer) = describer(&[
            "seen: A desk.",
            "changed: no",
            "changed: no",
            "changed: yes\nthing: new, a parcel\nseen: A desk and a parcel.",
        ]);
        for (n, at_s) in [0, 10, 23 * 60].into_iter().enumerate() {
            assert!(describer.show(&frame(at_s * S, n as u8), at_s * S, at_s));
            ended(&mut describer).await;
        }
        let now = 23 * 60 * S + 10 * S;
        assert!(describer.show(&frame(now, 3), now, 4));
        let Ended::Written { new: Some(new), .. } = ended(&mut describer).await else {
            panic!("nothing new");
        };
        assert_eq!(new.within_us, 10 * S);
        // Beside the picture it wrote down all the same.
        assert!(model.asked.lock().unwrap()[3].contains(&frame(0, 0).data_url()));
    }

    /// A picture between two places it keeps is of both: it goes beside the one written last, where the parcel is already.
    #[tokio::test]
    async fn between_two_places_the_one_written_last_is_beside_it() {
        let (model, mut describer) =
            describer(&["seen: A desk.", "seen: A desk and a parcel.", "changed: no"]);
        // The most a turn may be, for one place, found by the measure itself.
        let at = |at_us, mark, base_yaw| Frame {
            pose: Some(Pose {
                base_yaw,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.2,
            }),
            ..frame(at_us, mark)
        };
        let still = at(0, 0, 0.0).pose;
        let most = (1..200)
            .map(|step| f64::from(step) * 0.002)
            .take_while(|yaw| same_place(still, at(0, 0, *yaw).pose))
            .last()
            .unwrap();
        for (n, yaw) in [0.0, 1.6 * most, 0.8 * most].into_iter().enumerate() {
            let at_us = n as u64 * 10 * S;
            assert!(describer.show(&at(at_us, n as u8, yaw), at_us, n as u64));
            ended(&mut describer).await;
        }
        let asked = model.asked.lock().unwrap();
        let shows = |at: usize, mark: u8| asked[at].contains(&frame(0, mark).data_url());
        assert!(!shows(1, 0), "another place");
        assert!(shows(2, 1) && !shows(2, 0));
    }

    /// It turns to the door and back to the desk: each is shown beside the last picture of its own place, a place it
    /// hasn't looked at before alone, and what it finds has its picture's time.
    #[tokio::test]
    async fn a_picture_is_told_beside_the_last_one_of_its_own_place() {
        let (model, mut describer) = describer(&[
            "seen: A desk.",
            "seen: A door.",
            "changed: yes\nthing: new, a box\nseen: A desk and a box.",
            "changed: no",
        ]);
        let at = |at_us, mark, base_yaw| Frame {
            pose: Some(Pose {
                base_yaw,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.2,
            }),
            ..frame(at_us, mark)
        };
        // The arm up and the head turned back down: one aim, and the camera elsewhere.
        let (low, mut up) = (at(0, 1, 0.0), at(0, 1, 0.0));
        let pose = up.pose.as_mut().unwrap();
        (pose.shoulder, pose.elbow) = (0.8, 0.8);
        assert!(same_place(low.pose, low.pose) && !same_place(low.pose, up.pose));
        assert!(describer.show(&at(0, 1, 0.0), 0, 1));
        assert_eq!(ended(&mut describer).await, written(1, "A desk."));
        assert!(describer.show(&at(10 * S, 2, 1.5), 10 * S, 2));
        assert_eq!(ended(&mut describer).await, written(2, "A door."));
        assert!(describer.show(&at(60 * S, 3, 0.01), 61 * S, 3));
        let Ended::Written { new: Some(new), .. } = ended(&mut describer).await else {
            panic!("nothing new");
        };
        assert_eq!((new.at_us, new.within_us), (60 * S, 60 * S));
        assert!(describer.show(&at(80 * S, 4, 1.5), 80 * S, 4));
        assert_eq!(
            ended(&mut describer).await,
            Ended::Same { of_ms: 2, at_ms: 4 }
        );
        let asked = model.asked.lock().unwrap();
        let shows = |at: usize, mark: u8| asked[at].contains(&frame(0, mark).data_url());
        assert!(shows(1, 2) && !shows(1, 1), "a new place is shown alone");
        assert!(shows(2, 1) && !shows(2, 2) && shows(2, 3));
        assert!(shows(3, 2) && !shows(3, 3) && shows(3, 4));
    }

    /// Who was in the older picture may leave, and join, and have another number; once somebody else is there in their place it is let go.
    #[tokio::test]
    async fn nobodys_picture_goes_out_beside_anothers() {
        let who = |people: serde_json::Value| View {
            people: people.as_array().unwrap().len() as u8,
            world: json!({ "people": people }),
            ..View::default()
        };
        let (one, known) = (
            json!([{"face": {"n": 4}, "person": null}]),
            json!([{"face": {"n": 4}, "person": "ana"}]),
        );
        let (model, mut describer) = describer(&["seen: A cup.", "changed: no", "seen: A cup."]);
        describer.in_view(&who(known));
        assert!(describer.show(&frame(0, 1), 0, 1));
        ended(&mut describer).await;
        for still in [
            one,
            json!([]),
            json!([{"face": {"n": 4}}, {"face": {"n": 5}}]),
            json!([{"face": {"n": 7}, "person": null}]),
            json!([{"face": {"n": 8}, "person": "ana"}]),
        ] {
            describer.in_view(&who(still));
        }
        assert!(describer.show(&frame(20 * S, 2), 20 * S, 2));
        ended(&mut describer).await;
        describer.in_view(&who(json!([{"face": {"n": 6}, "person": "ben"}])));
        assert!(describer.show(&frame(40 * S, 3), 40 * S, 3));
        ended(&mut describer).await;
        let asked = model.asked.lock().unwrap();
        let older: Vec<_> = (asked.iter())
            .map(|asked| asked.contains(&frame(0, 1).data_url()))
            .collect();
        assert_eq!(older, [true, true, false]);
    }

    /// A new number alone is nobody else, but where the eyes are sure that it's another face the picture goes, by whichever of the two they say it of (the laptop team on #13270).
    #[tokio::test]
    async fn a_picture_goes_where_the_eyes_are_sure_that_it_is_somebody_else() {
        let view = |people: &serde_json::Value, told: serde_json::Value| View {
            people: people.as_array().unwrap().len() as u8,
            world: json!({"people": people, "happened": {"entries": told}}),
            ..View::default()
        };
        let one = json!([{"face": {"n": 4}}]);
        let ana = json!([{"face": {"n": 4}, "person": "ana"}]);
        let other = json!([{"face": {"n": 7}}]);
        let both = json!([{"face": {"n": 4}}, {"face": {"n": 7}}]);
        let sure = || json!([{"face": {"n": 7}, "unlike": [2, 4]}]);
        for (what, was, now, told, kept) in [
            (
                "the eyes can't tell",
                &one,
                &other,
                json!([{"face": {"n": 7}}]),
                true,
            ),
            ("plainly another", &one, &other, sure(), false),
            ("a guest where ana sat", &ana, &other, sure(), false),
            (
                "told of the one before",
                &one,
                &other,
                json!([{"face": {"n": 4}, "unlike": [7]}]),
                false,
            ),
            (
                "told of somebody else",
                &one,
                &other,
                json!([{"face": {"n": 7}, "unlike": [2]}]),
                true,
            ),
            ("another joins the one", &one, &both, sure(), true),
        ] {
            let (_, mut describer) = describer(&["seen: A cup."]);
            describer.in_view(&view(was, json!([])));
            assert!(describer.show(&frame(0, 1), 0, 1));
            ended(&mut describer).await;
            assert_eq!(describer.places.len(), 1, "{what}");
            describer.in_view(&view(now, told));
            assert_eq!(!describer.places.is_empty(), kept, "{what}");
        }
    }

    /// The still picture that a find is asked of beside is older than the place's own: Ana was in it, then somebody without a name, and Ben sits there now. It goes as Ben comes,
    /// so the find is told as it is. So it is as somebody comes whom the eyes are sure not to be her, name or not.
    #[tokio::test]
    async fn nor_does_the_still_one() {
        for (third, sure, asks) in [
            (Some("ben"), false, 3),
            (None, true, 3),
            (None, false, 4),
            (Some("ana"), false, 4),
        ] {
            let (model, mut describer) = describer(&[
                "seen: A desk.",
                "changed: yes\nthing: no\nwho: no\nseen: An arm.",
                "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
                "changed: no",
            ]);
            let there = |n: u8, person: Option<&str>| {
                let mut view = View {
                    people: 1,
                    ..View::default()
                };
                view.world = json!({"people": [{"face": {"n": n}, "person": person}]});
                view
            };
            for at_s in 0..36 {
                describer.in_view(&match at_s {
                    0..=16 => there(1, Some("ana")),
                    17..=24 => there(2, None),
                    _ => {
                        let mut view = there(3, third);
                        view.world["happened"] = json!({"entries": [{"face": {"n": 3}, "unlike": if sure { vec![1] } else { vec![] }}]});
                        view
                    }
                });
                let arm = (18..23).contains(&at_s).then(|| 5 + at_s as usize % 2 * 9);
                let picture = desk(at_s * S, 0, at_s >= 23, arm);
                if describer.show(&picture, at_s * S, at_s * 1_000) {
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            let asked = model.asked.lock().unwrap();
            let ana = desk(0, 0, false, None).data_url();
            let hers = asked.iter().skip(2).filter(|asked| asked.contains(&ana));
            assert_eq!(
                (asked.len(), hers.count()),
                (asks, asks - 3),
                "{third:?} {sure}"
            );
        }
    }

    /// Nobody was here, and then somebody is: by a body without a face, before or after, nobody can say that it's the same one, so the older
    /// picture goes. One it knows again keeps it, and so does whoever was only out of the picture as the head was turned away.
    #[tokio::test]
    async fn who_sits_there_with_no_face_may_be_somebody_else() {
        let view = |people: serde_json::Value, body: bool, nobody_here: bool| View {
            people: people.as_array().unwrap().len() as u8,
            nobody_here,
            world: json!({"people": people, "signals": {"body": body.then_some(json!({"score": 0.8}))}}),
            ..View::default()
        };
        let back = || view(json!([]), true, false);
        let ana = |n: u64| view(json!([{"face": {"n": n}, "person": "ana"}]), true, false);
        let one = || view(json!([{"face": {"n": 4}, "person": null}]), true, false);
        let (nobody, away) = (view(json!([]), false, true), view(json!([]), false, false));
        for (what, was, between, now, kept) in [
            (
                "a back, and a back after nobody was here",
                back(),
                &nobody,
                back(),
                false,
            ),
            ("a back, and then a face", back(), &nobody, one(), false),
            ("a face, and then a back", one(), &nobody, back(), false),
            ("the head was turned away", back(), &away, back(), true),
            (
                "ana, and ana again by another number",
                ana(4),
                &nobody,
                ana(9),
                true,
            ),
            (
                "a faint body where the world has nobody",
                back(),
                &nobody,
                view(json!([]), true, true),
                true,
            ),
            (
                "nobody is there yet: what came is new",
                back(),
                &nobody,
                view(json!([]), false, true),
                true,
            ),
        ] {
            let (model, mut describer) = describer(&["seen: A cup.", "seen: A cup."]);
            describer.in_view(&was);
            assert!(describer.show(&frame(0, 1), 0, 1), "{what}");
            ended(&mut describer).await;
            describer.in_view(between);
            describer.in_view(&now);
            assert!(describer.show(&frame(20 * S, 2), 20 * S, 2), "{what}");
            ended(&mut describer).await;
            let asked = model.asked.lock().unwrap();
            assert_eq!(asked[1].contains(&frame(0, 1).data_url()), kept, "{what}");
        }
    }

    /// One at a time and no oftener than [`EVERY`]. The next is shown the picture last written
    /// down, not the last one looked at, each with its age, and is never told its old words.
    #[tokio::test]
    async fn a_picture_is_told_beside_the_one_last_written_down() {
        let (model, mut describer) = describer(&[
            "seen: A man types. A red mug on the left.",
            "changed: no\nseen:",
            "changed: yes\nseen: He left.",
        ]);
        assert!(describer.show(&frame(0, 1), 0, 7));
        assert!(
            !describer.show(&frame(8 * S, 9), 60 * S, 8),
            "one is under way"
        );
        assert_eq!(
            ended(&mut describer).await,
            written(7, "A man types. A red mug on the left.")
        );
        assert!(!describer.show(&frame(9 * S, 9), 9 * S, 9), "too soon");
        assert!(describer.show(&frame(10 * S, 2), 10 * S, 10));
        assert_eq!(
            ended(&mut describer).await,
            Ended::Same {
                of_ms: 7,
                at_ms: 10
            }
        );
        assert!(describer.show(&frame(20 * S, 3), 21 * S, 20));
        assert_eq!(ended(&mut describer).await, written(20, "He left."));
        let asked = model.asked.lock().unwrap();
        let shows = |at: usize, mark: u8| asked[at].contains(&frame(0, mark).data_url());
        assert!(shows(0, 1) && !asked[0].contains("older"));
        assert!(shows(1, 1) && shows(1, 2));
        assert!(shows(2, 1) && !shows(2, 2) && shows(2, 3));
        assert!(asked[2].contains("wrote down was taken 21 s ago, the one you see now 1 s ago"));
        assert!(asked.iter().all(|asked| !asked.contains("red mug")));
        let cost = describer.take_cost();
        assert_eq!(
            (cost.asked, cost.written, cost.same, cost.failed),
            (3, 2, 1, 0)
        );
        assert!(cost.longest_ms >= 40, "{cost:?}");
        assert_eq!(describer.take_cost(), Cost::default(), "counted once");
    }

    /// The model's working and its talk around an answer are no part of what it saw (the PM's
    /// 12:31 on #12831: three of a lamp's own answers).
    #[test]
    fn only_the_labelled_lines_are_read() {
        let said = |changed, seen: Option<&str>| Said {
            changed,
            seen: seen.map(str::to_owned),
            ..Said::default()
        };
        for (answer, want) in [
            (
                "Thinking Process: The user wants me to act as a small robot lamp",
                said(None, None),
            ),
            (
                "Of course. Here is a description of the scene.\n**Changed:** Yes.\n**Seen:** A \
                 mug: red.\n",
                said(Some(true), Some("A mug: red.")),
            ),
            (
                "Thinking Process:\nseen: a cat, or a coat?\nI look again.",
                said(None, None),
            ),
            (
                "seen: a cat, or a coat?\nIt is a coat.\nchanged: no\nseen:",
                said(Some(false), None),
            ),
            (
                "Okay, I've got it. The scene is the same.",
                said(None, None),
            ),
            ("changed: no\nseen:", said(Some(false), None)),
            (
                "changed: maybe\nseen: \"a cat\"",
                said(None, Some("\"a cat\"")),
            ),
            (
                "seen: what the picture shows\nseen: a desk",
                said(None, Some("a desk")),
            ),
        ] {
            assert_eq!(read(answer), want, "{answer}");
        }
    }

    /// With nothing before it, a picture can't be the same; a no beside words is still a no; and
    /// an answer with no line for it is a failure, never a description.
    #[tokio::test]
    async fn what_counts_when_the_lines_disagree() {
        let (_model, mut describer) = describer(&[
            "changed: no\nseen: A desk.",
            "changed: no\nseen: A desk, still.",
            "The scene is the same as my last description.",
            "seen: A cat.",
        ]);
        let mut all = Vec::new();
        for n in 0..4 {
            assert!(describer.show(&frame(n * 10 * S, 1), n * 10 * S, n));
            all.push(ended(&mut describer).await);
        }
        assert_eq!(all[0], written(0, "A desk."));
        assert_eq!(all[1], Ended::Same { of_ms: 0, at_ms: 1 });
        assert!(matches!(all[2], Ended::Failed(_)));
        assert_eq!(all[3], written(3, "A cat."));
    }

    /// A closed camera or a forget lets go of the one under way and of the picture last written
    /// down: the next is shown neither.
    #[tokio::test]
    async fn a_forget_leaves_nothing_of_what_was_seen() {
        let (model, mut describer) = describer(&[
            "seen: A letter.",
            "seen: The letter again.",
            "seen: A desk.",
        ]);
        describer.show(&frame(0, 1), 0, 1);
        ended(&mut describer).await;
        describer.show(&frame(10 * S, 2), 10 * S, 2);
        // Asked, and not answered yet.
        tokio::time::sleep(Duration::from_millis(10)).await;
        describer.let_go();
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(describer.taken(), None);
        assert!(describer.show(&frame(20 * S, 3), 20 * S, 3));
        assert_eq!(ended(&mut describer).await, written(3, "A desk."));
        let asked = model.asked.lock().unwrap();
        for old in [1, 2] {
            assert!(!asked[2].contains(&frame(0, old).data_url()));
        }
    }

    fn faces(turned: &[(&str, bool)]) -> View {
        let people = turned.iter().map(
            |(visit, facing)| json!({"track": visit, "visit": {"id": visit}, "facing": facing, "turned": if *facing { "to" } else { "away" }}),
        );
        View {
            world: json!({"people": people.collect::<Vec<_>>(), "here": {"someone": true}}),
            ..View::default()
        }
    }

    /// Where half of the place is another picture it's looked at at once, two seconds behind the last look. A cup waits for its time, and so does whoever only moves at the desk; and where the lamp's
    /// own head has rolled meanwhile, or its body doesn't say how it stands, everything does.
    #[tokio::test]
    async fn where_half_of_it_has_changed_it_looks_at_once() {
        let pose = |roll: f64| Pose {
            base_yaw: 0.0,
            shoulder: 0.0,
            elbow: 0.0,
            head_roll: roll,
            head_pitch: 0.2,
        };
        let stands = Some(pose(0.0));
        // `high`: how much of the picture burns, from its lower rim.
        let picture = |at_s: u64, high: usize, pose: Option<Pose>| Frame {
            pose,
            ..drawn(at_s * S, 0, move |_, y| {
                (high > 0 && y + high >= 120).then_some(235)
            })
        };
        for (what, later, pose, looks) in [
            ("nothing", vec![(4, 0), (11, 0)], stands, vec![0]),
            (
                "a cup's worth",
                vec![(4, 12), (9, 12), (11, 12)],
                stands,
                vec![0, 11],
            ),
            (
                "a third of it",
                vec![(4, 40), (9, 40), (11, 40)],
                stands,
                vec![0, 11],
            ),
            (
                "a flame",
                vec![(1, 90), (4, 90), (5, 90), (8, 90)],
                stands,
                vec![0, 4],
            ),
            (
                "which goes, and comes again",
                vec![(4, 90), (7, 0), (8, 90), (10, 90)],
                stands,
                vec![0, 4, 7, 10],
            ),
            (
                "its head has rolled",
                vec![(4, 90), (7, 90), (10, 90)],
                Some(pose(0.05)),
                vec![0, 10],
            ),
            (
                "nobody knows how it stands",
                vec![(4, 90), (7, 90), (10, 90)],
                None,
                vec![0, 10],
            ),
        ] {
            let (_model, mut describer) = describer(&["seen: A desk."; 9]);
            let mut looked = Vec::new();
            let first = pose.and(stands);
            for (at_s, high, pose) in std::iter::once((0, 0, first))
                .chain(later.into_iter().map(|(at_s, high)| (at_s, high, pose)))
            {
                if describer.show(&picture(at_s, high, pose), at_s * S, at_s) {
                    ended(&mut describer).await;
                    looked.push(at_s);
                }
            }
            assert_eq!(looked, looks, "{what}");
        }
    }

    /// Its own light makes another picture of a still room: in low light the ring breathes with what it feels, for minutes. Then it looks when it's time and not at once, and so it does behind a light that has
    /// gone on or a sign over it. In a light that stands a flame is looked at at once, whatever the light is.
    #[tokio::test]
    async fn its_own_light_is_nothing_new_in_the_room() {
        // Half of it lit by what is `more` than the light at rest, or by a flame.
        let picture = |at_s: u64, more: u8| Frame {
            pose: Some(Pose {
                base_yaw: 0.0,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.2,
            }),
            ..drawn(at_s * S, 0, |_, y| (y < 90).then_some(60 + more))
        };
        let view = |light: Value, sign: Value| View {
            world: json!({"self": {"light": light, "sign": sign}}),
            ..View::default()
        };
        let low = |pattern: Option<&str>| json!({"on": true, "colour": "warm", "level": 2, "pattern": pattern, "since_us": 7, "whose": "mood"});
        let (off, on) = (
            json!({"on": false, "colour": "warm", "level": 2}),
            low(None),
        );
        let (none, thinks) = (
            Value::Null,
            json!({"what": "thinks", "looks": {"moves": "round"}}),
        );
        let muted = json!({"what": "muted", "looks": {"moves": "still", "colour": "red"}});
        let breathes = low(Some("breathe"));
        for (what, was, now, looks) in [
            (
                "a light that stands",
                (&on, &none),
                (&on, &none),
                vec![0, 4],
            ),
            ("no light", (&off, &none), (&off, &none), vec![0, 4]),
            ("nobody says", (&none, &none), (&none, &none), vec![0, 4]),
            (
                "a sign that stands",
                (&on, &muted),
                (&on, &muted),
                vec![0, 4],
            ),
            (
                "it breathes",
                (&breathes, &none),
                (&breathes, &none),
                vec![0, 10],
            ),
            ("it goes on", (&off, &none), (&on, &none), vec![0, 10]),
            (
                "it begins to breathe",
                (&on, &none),
                (&breathes, &none),
                vec![0, 10],
            ),
            ("a sign comes", (&on, &none), (&on, &thinks), vec![0, 10]),
            (
                "a sign that goes round",
                (&on, &thinks),
                (&on, &thinks),
                vec![0, 10],
            ),
        ] {
            let (_model, mut describer) = describer(&["seen: A desk."; 9]);
            let mut looked = Vec::new();
            for (at_s, more, (light, sign)) in
                [(0, 0, was), (4, 90, now), (7, 90, now), (10, 90, now)]
            {
                describer.turns(&view(light.clone(), sign.clone()), at_s * S);
                if describer.show(&picture(at_s, more), at_s * S, at_s) {
                    ended(&mut describer).await;
                    looked.push(at_s);
                }
            }
            assert_eq!(looked, looks, "{what}");
        }
        // One that it chose, in which what it feels breathes; and somebody's own, in which nothing does.
        // And how often its light alone stood in the way is counted, with how often half of the picture was another.
        for (whose, felt, more, looks, lit) in [
            ("lamp", true, 90, vec![0, 10], (2, 2)),
            ("lamp", true, 0, vec![0], (2, 0)),
            ("lamp", false, 90, vec![0, 4], (0, 0)),
            ("person", true, 90, vec![0, 4], (0, 0)),
        ] {
            let felt = felt.then(|| json!({"kind": "content", "since_us": 1}));
            let world = json!({"self": {"light": {"on": true, "colour": "warm", "level": 2, "whose": whose}, "mood": {"felt": felt}}});
            let view = View {
                world,
                ..View::default()
            };
            let (_model, mut describer) = describer(&["seen: A desk."; 9]);
            let mut looked = Vec::new();
            for (at_s, more) in [(0, 0), (4, more), (7, more), (10, more)] {
                describer.turns(&view, at_s * S);
                if describer.show(&picture(at_s, more), at_s * S, at_s) {
                    ended(&mut describer).await;
                    looked.push(at_s);
                }
            }
            assert_eq!(looked, looks, "{whose}, feels: {felt:?}");
            let cost = describer.take_cost();
            assert_eq!((cost.lit, cost.lit_much), lit, "{whose}, {more}");
        }
    }

    /// Nothing in the picture is another than at the last look, but somebody looks at the lamp now, for a second: it looks once, at once, and not again while they go on looking.
    /// A glance across it asks nothing, nor does whoever has turned away before a picture came.
    #[tokio::test]
    async fn a_face_that_turns_to_it_is_looked_at_once() {
        const S: u64 = 1_000_000;
        let said = [
            "seen: Somebody types.",
            "changed: no",
            "changed: no",
            "changed: no",
        ];
        let (_, mut describer) = describer(&said);
        let mut asks = Vec::new();
        for tenth in 0..600_u64 {
            let now = S + tenth * S / 10;
            // They glance across it at 20 s, for half a second; look at it from 30 s to 40 s; and at 50 s once more, with another beside them for two seconds.
            let ana = (200..205).contains(&tenth) || (300..400).contains(&tenth) || tenth >= 500;
            let view = faces(&[("v-1", ana), ("v-2", (520..540).contains(&tenth))]);
            describer.in_view(&view);
            // For half a second the eyes can't tell which way they look: no new turn.
            let mut view = view;
            if (560..565).contains(&tenth) {
                view.world["people"][0]["turned"].take();
            }
            describer.turns(&view, now);
            let picture = desk(now, 0, false, None);
            if tenth % 10 == 0 && describer.show(&picture, now, now / 1_000) {
                asks.push((tenth / 10, describer.newly_asked().unwrap().2));
                ended(&mut describer).await;
            }
            describer.taken();
        }
        assert_eq!(asks, [(0, false), (31, true), (51, true), (53, true)]);
        assert_eq!(describer.take_cost().turned, 3);
    }

    /// They look at it for two seconds while another look is under way: the picture of that is asked of behind it, though they have turned away by then.
    #[tokio::test]
    async fn a_look_at_it_while_it_looks_elsewhere_is_kept() {
        const S: u64 = 1_000_000;
        let (_, mut describer) = describer(&["seen: Somebody types.", "changed: no"]);
        assert!(describer.show(&desk(S, 0, false, None), S, 1_000));
        describer.newly_asked();
        for (at_s, facing) in [(2, true), (3, true), (4, true), (5, false)] {
            describer.turns(&faces(&[("v-1", facing)]), at_s * S);
            let picture = desk(at_s * S, 0, false, None);
            assert!(!describer.show(&picture, at_s * S, at_s * 1_000), "{at_s}");
        }
        ended(&mut describer).await;
        assert!(describer.show(&desk(6 * S, 0, false, None), 6 * S, 6_000));
        let (_, pictures, turned) = describer.newly_asked().unwrap();
        assert_eq!((pictures, turned), (vec![S, 3 * S], true));
    }

    /// Whoever looked at it has gone by the time their picture is asked of, and somebody else sits there: it is kept as theirs, and never goes out beside the other's.
    #[tokio::test]
    async fn a_picture_kept_for_later_stays_whose_it_was() {
        const S: u64 = 1_000_000;
        let (_, mut describer) = describer(&["seen: A desk."; 3]);
        let of = |n: u64, name: &str, facing: bool| View {
            people: 1,
            world: json!({"people": [{"face": {"n": n}, "person": name, "visit": {"id": name}, "facing": facing, "turned": facing.then_some("to")}], "here": {"someone": true}}),
            ..View::default()
        };
        assert!(describer.show(&desk(S, 0, false, None), S, 1_000));
        for at_s in [2, 3] {
            let ana = of(4, "ana", true);
            describer.in_view(&ana);
            describer.turns(&ana, at_s * S);
            describer.show(&desk(at_s * S, 0, false, None), at_s * S, at_s * 1_000);
        }
        ended(&mut describer).await;
        let ben = of(5, "ben", false);
        describer.in_view(&ben);
        assert!(describer.show(&desk(4 * S, 0, false, None), 4 * S, 4_000));
        ended(&mut describer).await;
        describer.in_view(&ben);
        assert!(
            describer
                .places
                .iter()
                .all(|place| place.frame.at_us != 3 * S)
        );
    }

    /// The first look at a place has nothing to be held against, and says so as it is asked, once, and what it saw once it is written down. One that fails doesn't meet it anew. The next has a
    /// picture beside it.
    #[tokio::test]
    async fn a_place_is_met_once() {
        let answers = [
            "what?",
            "seen: A desk.",
            "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
        ];
        let (_, mut describer) = describer(&answers);
        let mut met = Vec::new();
        for (at_s, cup) in [(1, false), (20, false), (40, true)] {
            let at_us = at_s * 1_000_000;
            assert!(describer.show(&desk(at_us, 0, cup, None), at_us, at_s * 1_000));
            let meets = describer.meets_a_place().is_some();
            ended(&mut describer).await;
            met.push((meets, describer.met_a_place().is_some()));
        }
        assert_eq!(met, [(true, false), (false, true), (false, false)]);
    }

    /// Each look stands in the day's record, what it was asked of and what it said, whole: once each, and nothing of a picture but when it was taken.
    #[tokio::test]
    async fn each_look_stands_in_the_days_record() {
        const S: u64 = 1_000_000;
        let (hand, kept) = pai_ipc::day_record::DayRecord::for_test();
        let (model, mut describer) = describer(&["seen: A desk.", "changed: no"]);
        let stream = crate::stream::Stream::new(model.clone(), "opening".into())
            .marked("r1")
            .recorded(hand, "qwen");
        for (n, at_us) in [(1, S), (2, 40 * S)] {
            describer.show(&frame(at_us, n as u8), at_us, at_us / 1_000);
            let (ask, pictures, turned) = describer.newly_asked().unwrap();
            assert!(describer.newly_asked().is_none());
            describer.is_recorded(stream.look_asked(
                n,
                &ask,
                (pictures, turned),
                &View::default(),
                at_us,
            ));
            ended(&mut describer).await;
        }
        let rows: Vec<_> = kept.try_iter().collect();
        let of = |what: &str| {
            rows.iter()
                .filter(|row| row.what == what)
                .collect::<Vec<_>>()
        };
        let (asked, answered) = (of("asked"), of("answered"));
        assert_eq!((asked.len(), answered.len()), (2, 2), "{rows:?}");
        assert_eq!(asked[1].facts["pictures"], json!([S, 40 * S]));
        assert_eq!(
            (&asked[0].facts["cause"], &asked[0].facts["new"]),
            (&json!("look"), &json!("never seen"))
        );
        assert_eq!(answered[0].id, "r1-1-look");
        assert_eq!(answered[0].words["text"], "seen: A desk.");
        assert!(!json!(asked[1].words).to_string().contains("base64"));
    }

    /// A model that never answers is let go after [`WITHIN`], and the next picture is described.
    #[tokio::test]
    async fn a_model_that_hangs_is_let_go() {
        let (_model, mut describer) = describer(&[]);
        describer.within = Duration::from_millis(50);
        assert!(describer.show(&frame(0, 1), 0, 1));
        assert!(matches!(ended(&mut describer).await, Ended::Failed(_)));
        assert!(describer.show(&frame(30 * S, 1), 30 * S, 2));
    }
}
