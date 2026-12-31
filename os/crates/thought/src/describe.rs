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
//!
//! **While somebody is here such a picture waits, and goes along with the next look that has a reason,** all in one question, in their order (the PM on #13392, 1 January): of 307 looks
//! an hour with somebody there 204 found nothing, and each was asked by itself. What a reason is says [`Describer::has_a_reason`]; without one they go [`WAITS`] after the first of them.
use crate::another::{Grey, Pictures};
use crate::record::labelled;
use crate::stream::{Call, Frame, SAID_CHARS, View, Who, ago, for_how_long, with_pictures};
use pai_mind::model::{Ask, Model};
use pai_msgs::head_settle::Pose;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the model is asked of a picture alone (`deploy/robots/lamp/thought/describe.md`).
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/describe.md");
/// What it is asked of the picture last written down and the one of now.
pub const AGAIN: &str = include_str!("../../../deploy/robots/lamp/thought/describe-again.md");
/// The least time between two descriptions' starts.
pub const EVERY: Duration = Duration::from_secs(10);
/// What it is asked of the picture last written down and several taken since (`os/tools/brain-counts/looks/gathered.py`).
pub const SEVERAL: &str = include_str!("../../../deploy/robots/lamp/thought/describe-several.md");
/// The longest a picture waits for a reason.
pub const WAITS: Duration = Duration::from_secs(3 * EVERY.as_secs());
/// The least time between two that wait, so seven new ones are in a question at the most. At a quiet desk 42 of 46 moments are in a picture then, where a look each [`EVERY`] had 32: paper held up for two seconds
/// lay between two of them (`os/tools/brain-counts/looks/room/more_pictures.py`, Look-up on #13392, 1 January).
pub const APART: Duration = Duration::from_secs(EVERY.as_secs() / 2);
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

/// The most by which its joints read otherwise with the head where it was. A thing that is "moved" beside a picture taken from further off may be its own doing: of 68 thoughts begun by
/// such finds in an hour among people 33 had the head stand still, and among these were all three that somebody at the desk would have missed (Quiet on #13392, 1 January; set before the count).
const STOOD: f32 = 0.02;

/// Whether the head stood where it had stood. Of a body that doesn't say how it stands: yes.
fn stood(one: Option<Pose>, other: Option<Pose>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => one.moved(&other) <= STOOD,
        (None, None) => true,
        _ => false,
    }
}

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
    /// Whether that thing wasn't there before, by the look's own word: one that moved, is gone or is lit now it knew.
    pub first: bool,
    /// Whether its head stood in one place for both pictures: then it didn't move the thing itself by looking from elsewhere.
    pub stood: bool,
    /// Whether somebody came into the picture or went out of it.
    pub who: bool,
    /// Whether anybody has been here since the older picture was taken, by the world's word: with nobody there nothing is moved. An empty office at night had
    /// a find in 7 of 16 looks, a mouse that moved by itself among them, and each began a thought (the PM on #13270, 31 December).
    pub anybody: bool,
    /// Whether the eyes bear that out: more since then for one who came, fewer now for one who left, or another by name ([`Sight`]). By a picture alone nobody comes.
    pub others: bool,
    /// Whether they do so since the last look there too, also one that found nothing new: then what they saw was told by itself. Whoever came before that look and was told of then vouches for
    /// nobody who comes later: one of eight strangers stood untold for 64 s behind a neighbour who had sat down (Radio on #13392, 1 January).
    pub known: bool,
    /// Whether another picture, taken since, was said to show it too that somebody came ([`Describer::asks_who_came`]).
    pub twice: bool,
    /// Whether the look has somebody at its own desk, if only by an arm: also on one picture's word alone ([`Near::Maybe`]).
    pub near: bool,
    /// When the newer picture was taken.
    pub at_us: u64,
    /// Since it last looked there, also where that look found nothing new: longer ago it wasn't.
    pub within_us: u64,
    /// The newest forget known as it was asked.
    pub forgot_us: u64,
}

impl New {
    /// The same as the world's list has it: none for another entry.
    pub fn listed(told: &pai_msgs::Happened) -> Option<Self> {
        let find = told.found.as_ref()?;
        Some(Self {
            what: find.what.clone(),
            thing: find.thing,
            // The list says neither.
            first: false,
            stood: false,
            who: find.who,
            anybody: !find.nobody_between,
            others: !find.unseen,
            known: !find.unseen,
            twice: find.twice,
            // Not on the list: the thinking takes its own finds as it makes them, and only what one before it left behind comes from there.
            near: false,
            at_us: told.at_us,
            within_us: told.at_us.saturating_sub(told.since_us),
            forgot_us: 0,
        })
    }

    /// For the world's list, as facts: what is said of them in words is whoever's who tells it on. None where it has no words.
    pub fn found(&self) -> Option<pai_msgs::LookFound> {
        let mut what = self.what.trim().to_owned();
        what.truncate(what.floor_char_boundary(pai_msgs::ThoughtStep::TEXT_MOST));
        let found = pai_msgs::LookFound {
            at_us: self.at_us,
            since_us: self.at_us.saturating_sub(self.within_us),
            find: pai_msgs::HappenedFind {
                what,
                thing: self.thing,
                who: self.who,
                nobody_between: !self.anybody,
                unseen: self.who && !self.others,
                twice: self.who && self.twice,
            },
            forgot_us: Some(self.forgot_us),
        };
        found.check().is_ok().then_some(found)
    }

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
        // To its end, as the world's list has it: what somebody holds and does and how their face is stands behind the thing and who came, and is longer than what somebody says.
        let what: String = (self.what.chars())
            .take(pai_msgs::ThoughtStep::TEXT_MOST)
            .map(|c| match c {
                '"' => '\'',
                '\n' | '\r' => ' ',
                c => c,
            })
            .collect();
        format!(
            "you looked where you had looked {} before, and this is different there now: \"{what}\"{doubt}",
            for_how_long(self.within_us)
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
    /// Asked of the model, each with its newest picture.
    pub asked: u32,
    /// Pictures that had waited and went along with one of these.
    pub along: u32,
    pub written: u32,
    pub same: u32,
    pub failed: u32,
    /// Of those asked, pictures of which the body didn't say how the lamp stood: taken as all of one place.
    pub unplaced: u32,
    /// Of those asked, pictures of a place it kept none of, so nothing was compared.
    pub new_place: u32,
    /// Of those asked, looks at a face that had turned to it ([`Describer::turns`]).
    pub turned: u32,
    /// Of those asked, a thing asked of again beside a still picture ([`Describer::once_more`]).
    pub once_more: u32,
    /// Not asked, once in [`EVERY`]: the place showed nothing else than when it was last asked.
    pub unasked: u32,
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

    /// Whether each of the things it tells of `several` pictures is new, and whether any is: there each stands behind a ";" with its own label (`describe-several.md`).
    fn news(&self, several: bool) -> (bool, bool) {
        if !several {
            return (self.names_new(), self.names_new());
        }
        let things = self.thing.as_deref().unwrap_or_default();
        let mut each = things.split(';').map(str::trim);
        (each.clone().all(is_new), each.any(is_new))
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
            "near" => said.near = yes_or_no(rest),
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

/// Reads the answer to several pictures (`describe-several.md`), `seconds` those of each behind the oldest: first a line for each, then `thing:`, `who:` and `seen:`. Whether anything is different isn't asked:
/// asked first, 43 of 50 began with a no and left half of it empty (the PM on #13392, 1 January). It is, where a line says anything but "same" or "nobody", or a thing or somebody is different.
fn read_several(answer: &str, seconds: &[u64]) -> Said {
    let mut each = vec![None; seconds.len()];
    let (mut thing, mut who, mut seen) = (None, None, None);
    for line in answer.lines().map(str::trim) {
        if let Some((from, until, does)) = of_a_second(line) {
            for (at, said) in seconds.iter().zip(&mut each) {
                if (from..=until).contains(at) && said.is_none() {
                    *said = Some(does);
                }
            }
            continue;
        }
        let Some((label, rest)) = labelled(line) else {
            continue;
        };
        match label.as_str() {
            "thing" => thing = Some(each_in_its_form(rest, &["new", "gone", "moved", "changed"])),
            "who" => who = Some(each_in_its_form(rest, &["came", "left"])),
            "seen" => seen = Some(rest).filter(|rest| says_something(rest)),
            _ => {}
        }
    }
    // Without these two it isn't the answer that was asked for, and the pictures wait on.
    let (Some(thing), Some(who)) = (thing, who) else {
        return Said::default();
    };
    let lines = || each.iter().flatten();
    // Numbered otherwise than it was asked, "picture 1:" or "5 s" for 605: that says nothing of what they do, and isn't "nothing was different" (Look-up on #13392, 1 January).
    if lines().next().is_none() {
        return Said::default();
    }
    let changed = lines().any(|does| !is_same(does) && !is_nobody(does))
        || !thing.is_empty()
        || !who.is_empty();
    let doing = match changed && lines().any(|does| !is_same(does)) {
        true => what_they_did(seconds, &each),
        false => String::new(),
    };
    // It says what is there only where a thing or somebody is different; else what they did is what the day has of it.
    let seen = seen.unwrap_or(match (doing.as_str(), thing.as_str()) {
        ("", "") => &who,
        ("", thing) => thing,
        (doing, _) => doing,
    });
    Said {
        changed: Some(changed),
        seen: changed.then(|| seen.to_owned()),
        thing: Some(thing),
        near: None,
        who,
        doing,
    }
}

/// "15 s: writes", and "20 to 25 s: writes" as well: from which second until which, and what stands behind them.
fn of_a_second(line: &str) -> Option<(u64, u64, &str)> {
    let line = line.trim_start_matches(['-', '*', ' ']);
    let (at, rest) = line.split_once(':')?;
    let at = at.trim_end_matches(['*', ' ']).strip_suffix('s')?;
    let mut numbers = at.split(|c: char| !c.is_ascii_digit());
    let only = |c: char| c.is_ascii_digit() || " -–s".contains(c);
    if !at.replace("to", " ").chars().all(only) {
        return None;
    }
    let from = numbers.find_map(|number| number.parse().ok())?;
    let until = numbers.rev().find_map(|number| number.parse().ok());
    let rest = rest.trim_matches(['*', ' ']);
    Some((from, until.unwrap_or(from), rest))
}

/// Each part behind a ";" that begins with one of `begins`, without the second before it: how the older question has them, and all that reads a find.
fn each_in_its_form(text: &str, begins: &[&str]) -> String {
    let each = text.split(';').map(str::trim);
    let each = each.map(|one| of_a_second(one).map_or(one, |(.., rest)| rest));
    // What goes on behind a ";" of its own stays with the part before it.
    let mut all: Vec<String> = Vec::new();
    for one in each.filter(|one| !one.is_empty()) {
        match in_its_form(one, begins) {
            form if !form.is_empty() => all.push(form),
            _ => {
                if let Some(last) = all.last_mut() {
                    last.push_str(", ");
                    last.push_str(one);
                }
            }
        }
    }
    all.join("; ")
}

/// Only where nothing else stands on the line: "same, but smiles now" says that they smile (Reviewer 4 on #13392, 1 January).
fn is_same(does: &str) -> bool {
    is_one_of(does, &["", "same", "the same", "same as before"])
}

fn is_nobody(does: &str) -> bool {
    is_one_of(does, &["nobody", "nobody there", "nobody is there"])
}

fn is_one_of(text: &str, all: &[&str]) -> bool {
    let text = text.trim_end_matches(['.', ' ']);
    all.iter().any(|one| text.eq_ignore_ascii_case(one))
}

fn says_something(text: &str) -> bool {
    !is_one_of(text, &["", "no", "none"])
}

/// What they did in the pictures, those that show the same as one stretch, by seconds from the first of them: "over 30 s, 0 to 10 s: writes; 15 s: smiles broadly".
fn what_they_did(seconds: &[u64], each: &[Option<&str>]) -> String {
    let mut stretches: Vec<(u64, u64, &str)> = Vec::new();
    for (at, does) in seconds.iter().zip(each) {
        // One without a line is a hole, and no more of what was before it.
        let Some(does) = does.map(|does| does.trim_end_matches('.')) else {
            continue;
        };
        match stretches.last_mut() {
            Some((_, until, last)) if is_same(does) || last.eq_ignore_ascii_case(does) => {
                *until = *at;
            }
            _ if is_same(does) => stretches.push((*at, *at, "as before")),
            _ => stretches.push((*at, *at, does)),
        }
    }
    let first = seconds.first().copied().unwrap_or_default();
    let long = seconds.last().map_or(0, |last| last - first);
    let told: Vec<_> = (stretches.iter())
        .map(|(from, until, does)| match (from - first, until - first) {
            (from, until) if from == until => format!("{from} s: {does}"),
            (from, until) => format!("{from} to {until} s: {does}"),
        })
        .collect();
    format!("over {long} s, {}", told.join("; "))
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

/// Whether the look's own line for a thing says that it wasn't there before.
pub fn is_new(thing: &str) -> bool {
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

/// What they did from `older`, the one last written down, through each of `waited` to `newest`. Each with its second, and each lies on the newest, as the two of [`asks_beside`] do.
fn asks_of_several(older: &Frame, waited: &[Waiting], newest: &Frame) -> Ask {
    let all: Vec<&Frame> = std::iter::once(older)
        .chain(waited.iter().map(|one| &one.frame))
        .chain([newest])
        .collect();
    let pictures: Vec<&[u8]> = all.iter().map(|frame| frame.jpeg.as_slice()).collect();
    let poses: Vec<_> = all.iter().map(|frame| frame.pose).collect();
    let urls: Vec<String> = match crate::both::cut_all(&pictures, &poses) {
        Some(cut) => (cut.iter())
            .map(|jpeg| crate::stream::jpeg_url(jpeg))
            .collect(),
        None => all.iter().map(|frame| frame.data_url()).collect(),
    };
    let urls: Vec<&str> = urls.iter().map(String::as_str).collect();
    let seconds = seconds_of(older.at_us, waited, newest.at_us);
    let (now, between) = seconds.split_last().unwrap_or((&0, &[]));
    let between: Vec<_> = between.iter().map(|at| format!("{at} s")).collect();
    // To the letter as it was counted (`gathered.py --lines`).
    let told = format!(
        "{} pictures of the same place, in the order they were taken: 0 s, the one you last wrote down; {}; and {now} s, the one you see now.",
        all.len(),
        between.join(", ")
    );
    asks(SEVERAL, with_pictures(&told, &urls))
}

/// How many seconds behind the older picture each of `waited` was taken, and the newest: no two have the same one.
fn seconds_of(older_us: u64, waited: &[Waiting], newest_us: u64) -> Vec<u64> {
    let mut last = 0;
    (waited.iter().map(|one| one.frame.at_us))
        .chain([newest_us])
        .map(|at_us| {
            last = (last + 1).max((at_us.saturating_sub(older_us) + 500_000) / 1_000_000);
            last
        })
        .collect()
}

/// A picture of a place that showed something else, and waits for a look with a reason.
struct Waiting {
    frame: Frame,
    at_ms: u64,
    grey: Option<Grey>,
    who: Who,
    somebody: bool,
    /// As [`Place::left`], [`Place::sight`] and [`Place::lit`].
    left: bool,
    sight: Option<Sight>,
    lit: Shines,
    boxes: Vec<[f32; 4]>,
    moving: bool,
}

/// Pictures that have waited and go by themselves: the head has gone on, or whoever is in them gave way to somebody else, and no picture of one goes beside one of another.
struct Leaving {
    older: Frame,
    beside: Beside,
    waits: Vec<Waiting>,
    /// Somebody else is there now: what is said of these is told, and no picture of them is kept to hold another against.
    gave_way: bool,
}

struct Running {
    /// The pictures that had waited and went along, kept until there is an answer: of a question that fails they wait on.
    waited: Vec<Waiting>,
    /// Whether they went without a newer one, and [`Leaving::gave_way`].
    by_itself: bool,
    gave_way: bool,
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
    /// As [`Place::sight`].
    sight: Option<Sight>,
    /// As [`Place::lit`] and [`Place::boxes`].
    lit: Shines,
    boxes: Vec<[f32; 4]>,
    /// The one last written down of the same place, if it was shown that beside it.
    beside: Option<Beside>,
    /// Whether anything moved as it was taken, and when it was asked of.
    moving: bool,
    asked_us: u64,
    /// As [`New::forgot_us`].
    forgot_us: u64,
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
    /// How the lamp stood at that one, and the light of its own that was on it: for the day's record alone ([`Describer::what_differs`]).
    stood: Option<Pose>,
    lit: Shines,
    /// Where somebody was in the picture last asked of there.
    boxes: Vec<[f32; 4]>,
    who: Who,
    /// Whether anybody was in it at all, also by their body alone, whom `who` doesn't know.
    somebody: bool,
    /// They have left since: nobody was here.
    left: bool,
    /// When the last picture of it was taken that showed this or nothing else.
    looked_us: u64,
    /// Who was there as its picture was taken, and since. None where the world wasn't known all the while.
    sight: Option<Sight>,
    /// The same as that last picture was taken, of `looked_us`.
    since: Option<Sight>,
    near: Near,
    /// When the newest picture was taken of which the model itself said anything of that, here.
    near_us: u64,
    /// Whether anything moved as its picture was taken: then a hand may have been before what lies there.
    moving: bool,
    /// The one written down before in which nothing moved, and who was in it, if something did in this one. Not just any such picture: what the model hasn't
    /// been asked of may show a thing that nobody has been told of.
    still: Option<Still>,
    /// What it has shown since that nobody has been asked of, in their order.
    waits: Vec<Waiting>,
}

impl Place {
    /// Whether a picture of it may no more go beside one of whoever is there now, `back` once somebody is ([`Describer::in_view`]).
    fn gives_way(&self, who: &Who, back: bool) -> bool {
        let own = (&self.who, self.left);
        let waits = self.waits.iter().map(|one| (&one.who, one.left));
        std::iter::once(own).chain(waits).any(|(whose, left)| {
            left && back && !whose.is_there_again(who) || whose.gave_way_to(who)
        })
    }

    /// What waits of it, to be asked of by itself.
    fn leaves(&mut self, gave_way: bool) -> Option<Leaving> {
        let waits = std::mem::take(&mut self.waits);
        let newest_us = waits.last()?.frame.at_us;
        Some(Leaving {
            older: self.frame.clone(),
            beside: self.beside(newest_us),
            waits,
            gave_way,
        })
    }

    fn beside(&self, newest_us: u64) -> Beside {
        Beside {
            of_us: self.frame.at_us,
            of_ms: self.at_ms,
            within_us: newest_us.saturating_sub(self.looked_us),
        }
    }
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
    /// Two pictures both had somebody come, whom no sense knows of. The second follows the first within a second, so it may be somebody who only passes: whether they
    /// stay the place says as it comes to rest with them in it.
    Came,
    Somebody,
}

impl Near {
    /// What the next look `says` of it: somebody there is sure where a sense bears it out, or the look before had them too.
    fn then(self, says: bool, sure: bool) -> Self {
        match self {
            _ if !says => Self::Nobody,
            Self::Maybe { .. } | Self::Came | Self::Somebody => Self::Somebody,
            _ if sure => Self::Somebody,
            Self::Nobody => Self::Maybe { was_empty: true },
            Self::Unknown => Self::Maybe { was_empty: false },
        }
    }

    /// Whether the desk had been seen empty before.
    fn was_empty(self) -> bool {
        matches!(self, Self::Nobody | Self::Maybe { was_empty: true })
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

/// Before what it saw, and beside its room: it took a fourth of that, just where nobody was there.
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
pub struct Sight {
    then: Seen,
    /// More were in view at once since then than there had been; or anybody, once the room had been empty in between.
    more: bool,
    /// Somebody by a name that nobody had then, where each of them had one.
    another: bool,
}

/// Whether that cell of the small picture, by its row and its column, lies at least in part within those edges ([`crate::beside::boxes`]).
fn is_in((row, column): (usize, usize), [left, top, wide, high]: [f32; 4]) -> bool {
    use crate::another::{CELL, HIGH, WIDE};
    let within = |at: usize, all: usize, from: f32, long: f32| {
        let cells = (all / CELL) as f32;
        let (from, to) = (from * cells, (from + long) * cells);
        from < (at + 1) as f32 && at as f32 <= to
    };
    within(row, HIGH, top, high) && within(column, WIDE, left, wide)
}

/// Whether the two show the same: not where one of them can't be read.
fn same_view(one: Option<&Grey>, other: Option<&Grey>) -> bool {
    one.zip(other)
        .is_some_and(|(one, other)| one.differs(other) == 0)
}

fn has_left(who: &str) -> bool {
    first_word(who).is_some_and(|word| word.eq_ignore_ascii_case("left"))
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
        self.another
            || match has_left(who) {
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
    /// Whether what changes while somebody is here waits for a look with a reason ([`Self::gathers`]).
    gathers: bool,
    /// The light of its own as the world last told it.
    shines: Shines,
    /// Somebody has asked it to do something once something else happens, and that waits ([`crate::once`]).
    is_waited_for: bool,
    /// Where the eyes last had somebody while somebody is here, and how the head stood then ([`Self::people_are_at`]).
    boxes: Vec<[f32; 4]>,
    boxes_at: Option<Pose>,
    /// The newest forget the lamp's programs know of.
    forgot_us: u64,
    /// What was another in it than at the last look there ([`Self::what_differs`]).
    differed: Vec<String>,
    /// The look that has just ended, for the room ([`Self::looked_at`]).
    looked: Option<pai_msgs::LookAt>,
    /// The look just asked has no older picture of its place beside it: when its picture was taken, and how the lamp stood ([`Self::meets_a_place`]); and the same once it is written down.
    meets: Option<(u64, Option<Pose>)>,
    met: Option<(u64, Option<Pose>)>,
    /// Whether somebody is at its own desk, by the newest look that could tell ([`Self::near`]).
    near: Option<pai_msgs::NearBy>,
    /// When the picture was taken by which it is sure that somebody has sat down there ([`Self::sits_down`]).
    sat_down: Option<u64>,
    /// Places that were met and aren't written down yet, and who was there: a look that fails keeps no picture, and the next one would meet them anew.
    unwritten: Vec<(Option<Pose>, Who, bool)>,
    /// The places it has written down, the last one written last.
    places: Vec<Place>,
    /// When a picture last began to wait, and what goes by itself next.
    waits_us: Option<u64>,
    leaving: VecDeque<Leaving>,
    /// [`WITHIN`], shorter in a test.
    within: Duration,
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
            gathers: false,
            shines: Shines::default(),
            boxes: Vec::new(),
            boxes_at: None,
            forgot_us: 0,
            differed: Vec::new(),
            meets: None,
            met: None,
            looked: None,
            near: None,
            sat_down: None,
            unwritten: Vec::new(),
            places: Vec::new(),
            waits_us: None,
            is_waited_for: false,
            leaving: VecDeque::new(),
            within: WITHIN,
        }
    }

    /// Who is in view now. A picture of somebody who gave way to somebody else is let go: nobody's goes out beside another's, and a new number of a face
    /// is somebody else. While nobody is there they stay: what came meanwhile is new when it looks there. Whoever comes then may be somebody
    /// else, and by a body alone nobody can say, before or after: only one it knows again keeps their picture. That nobody was *here* counts,
    /// not that the picture was empty, as it is while the head is turned away.
    pub fn in_view(&mut self, view: &View) {
        let (who, somebody) = (Who::of(&view.world), view.sees_somebody());
        // By the world's own word too: in an empty room a faint body comes and goes, 663 of a day's 814 with nobody here in the minute behind
        // it, and by each of those every picture would go (Reviewer 1 on #13122, 29 Dec).
        let back = somebody && !view.nobody_here;
        let nobody = view.nobody_here && !somebody;
        if view.nobody_here {
            self.boxes.clear();
        }
        for place in &mut self.places {
            place.left |= place.somebody && nobody;
            for one in &mut place.waits {
                one.left |= one.somebody && nobody;
            }
        }
        // What had waited there is asked of all the same, by itself: nobody's picture goes out beside another's.
        self.lets_go_of(|place| place.gives_way(&who, back));
        // The still one is older than that, and goes by whoever was in it. Where nobody is, each goes: whether its people have left the place's own picture doesn't say, which
        // may have been taken as they went (Reviewer 5 on #13270, 30 December).
        for place in &mut self.places {
            let gone = place.left || view.nobody_here && !somebody;
            (place.still).take_if(|still| gone || still.who.gave_way_to(&who));
        }
        (self.unwritten).retain(|(_, who, somebody)| !who.has_gone(*somebody, view));
        // Whoever is back is there as before, and may leave anew.
        for place in &mut self.places {
            place.left &= !back;
            for one in &mut place.waits {
                one.left &= !back;
            }
        }
        (self.who, self.somebody) = (who, somebody);
    }

    /// Whether what changes while somebody is here waits, and goes along with the next look that has a reason. Only while nothing was said that no thought has been told: where people talked, the looks that gathered lost what
    /// each look by itself has, and at a quiet desk they lost nothing (tests-9674 on #13392, 2 January). Once something is said, what waits goes with the next look, and from then on each goes by itself.
    pub fn gathers(&mut self, gathers: bool) {
        self.gathers = gathers;
        if gathers {
            self.wished_us = None;
        }
    }

    /// Who is turned to it at `now_us`. Somebody who looks at the lamp for [`TURNED`] is looked at, once for each time they turn: the eyes can't tell a smile, nor a glance at the
    /// lamp from one at the screen behind it, and the picture is hardly another one by it. As a thought once in a stay it lost 8 of 11 who looked or smiled at it within 5 s (the
    /// product owner on #13196, 30 December: "less, but don't lose anything").
    ///
    /// Whether a look is wished for by that just now.
    pub fn turns(&mut self, view: &View, now_us: u64) -> bool {
        self.forgot_us = view.forgot_us();
        self.shines = Shines::of(&view.world);
        let senses = Senses::look(self.senses.take(), view, now_us);
        let kept = (self.places.iter_mut()).flat_map(|place| {
            let waits = place.waits.iter_mut().map(|one| &mut one.sight);
            [&mut place.sight, &mut place.since]
                .into_iter()
                .chain(waits)
        });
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
        if self.running.is_none() && seen {
            self.came_to_rest(frame);
        }
        if self.running.is_some() {
            return false;
        }
        if due {
            self.goes_by_itself(frame, now_us);
            if let Some(leaving) = self.leaving.pop_front() {
                // The look at whoever has turned to it comes behind that one.
                if turned {
                    self.wished_us = None;
                    self.held = Some(Held {
                        frame: frame.clone(),
                        at_ms,
                        who,
                        somebody,
                    });
                }
                return self.asks_by_themselves(leaving, now_us);
            }
        }
        if !turned && !self.has_a_reason(frame, seen, due, now_us, at_ms) {
            return false;
        }
        let last_us = self.began_us;
        let grey = Grey::of(&frame.jpeg);
        // A picture between two places is of both: the one written last knows the most.
        let last =
            (self.places.iter_mut().rev()).find(|place| same_place(place.frame.pose, frame.pose));
        let (ask, beside, waited) = match last {
            Some(last) => {
                let mut waited = std::mem::take(&mut last.waits);
                // Between two looks that go by themselves nobody sees what comes and goes: where no such look was missed, the newest alone is asked of, by the page that tells more of it. One was missed where any
                // of them came 10 s behind the last look or later: that one would have been looked at (Reviewers 4 and 6 on #13392, 2 January: something held up in silence, put down again, and then they speak).
                let every = EVERY.as_micros() as u64;
                let missed = (waited.first())
                    .is_some_and(|first| frame.at_us.saturating_sub(first.frame.at_us) >= every)
                    || (waited.last()).is_some_and(|newest| {
                        let at_us = newest.frame.at_us;
                        last_us.is_none_or(|last| at_us.saturating_sub(last) >= every)
                    });
                if !self.gathers && !missed {
                    waited.clear();
                }
                // One that shows what this one does says nothing more.
                waited.pop_if(|one| same_view(one.grey.as_ref(), grey.as_ref()));
                let ask = match waited.is_empty() {
                    true => asks_beside("The one you last wrote down", &last.frame, frame, now_us),
                    false => asks_of_several(&last.frame, &waited, frame),
                };
                (ask, Some(last.beside(frame.at_us)), waited)
            }
            None => {
                let now = with_pictures("What you see now:", &[&frame.data_url()]);
                (asks(PROMPT, now), None, Vec::new())
            }
        };
        self.is_asking(&ask, beside, &waited, frame.at_us, turned);
        self.differed = match turned {
            true => Vec::new(),
            false => self.what_differs(frame),
        };
        if turned {
            self.wished_us = None;
        }
        self.running = Some(Running {
            waited,
            by_itself: false,
            gave_way: false,
            about: None,
            call: Call::start(&self.model, ask, self.within),
            frame: frame.clone(),
            at_ms,
            asked: Instant::now(),
            grey,
            who,
            somebody,
            sight: self.senses.as_ref().map(|senses| Sight::of(&senses.now)),
            lit: self.shines.clone(),
            boxes: self.boxes.clone(),
            beside,
            // One that was kept for later isn't the newest: nobody knows it to be still.
            moving: held.is_some() || !self.views.is_still(),
            asked_us: now_us,
            forgot_us: self.forgot_us,
            first: None,
            again: false,
            coming: None,
        });
        self.cost.turned += u32::from(turned);
        self.cost.unplaced += u32::from(frame.pose.is_none());
        self.cost.new_place += u32::from(beside.is_none());
        if beside.is_none()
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
        true
    }

    /// When the newest picture of the look under way was taken: what had waited and goes by itself is older than the one just shown.
    pub fn asks_of(&self) -> Option<u64> {
        self.running.as_ref().map(|running| running.frame.at_us)
    }

    /// Whether `frame` is asked of now, `seen` among those that are told apart and `due` after the last look. A place without an older picture is, and so is one that shows something else
    /// while nobody is here by the senses, or while the world isn't known: nothing else tells of whoever shows an arm alone. With somebody here it is, and all that waits with it,
    /// - once more are in view than at the last look there, or another by name ([`Sight`]): whoever only looks down and up again is no reason;
    /// - once something different lies still where nobody is, whatever moves elsewhere ([`Self::stands_beside_them`]): the cup stands and the hand is gone, which is when somebody would look (Brain Loop on #13392). What had waited until
    ///   then goes along, where waiting for a rest alone lost it;
    /// - while something waits that somebody asked for, by what comes or happens ([`Self::is_waited_for`]): they wait for the eyes, and were told half a minute late (Bus on #13392, 1 January);
    /// - [`WAITS`] after the first that waits: nothing is left unseen.
    ///
    /// How somebody looks who turns to it another question sees ([`Self::turns`]), and what a thought looks at it is shown itself. What they hold out waits as any other picture. That somebody has gone
    /// the eyes tell as they go: what they left behind is seen with the next.
    fn has_a_reason(
        &mut self,
        frame: &Frame,
        seen: bool,
        due: bool,
        now_us: u64,
        at_ms: u64,
    ) -> bool {
        let here = (self.senses.as_ref()).is_some_and(|senses| senses.now.here > 0);
        let apart = |last_us: Option<u64>| {
            last_us.is_none_or(|last| now_us.saturating_sub(last) >= APART.as_micros() as u64)
        };
        let next = apart(self.waits_us);
        // One may begin to wait before the next look may go.
        let may = due || self.gathers && here && apart(self.began_us);
        let last = self.place_of(frame.pose);
        let waits = last.is_some_and(|place| !place.waits.is_empty());
        if !waits && (!may || self.is_known(frame, seen, now_us, at_ms)) {
            return false;
        }
        let Some(place) = self.place_of(frame.pose) else {
            return due;
        };
        let came = (place.since.as_ref()).is_none_or(|since| since.more || since.another);
        let waited = (place.waits.first()).is_some_and(|first| {
            now_us.saturating_sub(first.frame.at_us) >= WAITS.as_micros() as u64
        });
        if !self.gathers || !here || came || waited || self.is_waited_for {
            return due && seen;
        }
        // One it can't look at yet waits on, or it would be lost where something else comes before it can.
        if due && self.stands_beside_them(place) {
            return seen;
        }
        let newest = self.views.newest();
        let as_last = (place.waits.last()).is_some_and(|one| same_view(one.grey.as_ref(), newest));
        if !seen || !next || as_last {
            return false;
        }
        let waiting = Waiting {
            frame: Frame {
                large: None,
                ..frame.clone()
            },
            at_ms,
            grey: newest.cloned(),
            who: self.who.clone(),
            somebody: self.somebody,
            left: false,
            sight: self.senses.as_ref().map(|senses| Sight::of(&senses.now)),
            lit: self.shines.clone(),
            boxes: self.boxes.clone(),
            moving: !self.views.is_still(),
        };
        let mut places = self.places.iter_mut().rev();
        if let Some(place) = places.find(|place| same_place(place.frame.pose, frame.pose)) {
            place.waits.push(waiting);
            self.waits_us = Some(now_us);
        }
        false
    }

    /// Whether something waits that somebody asked it to do once something else happens.
    pub fn waits_for_something(&mut self, is_so: bool) {
        self.is_waited_for = is_so;
    }

    /// Where the eyes have somebody in the newest picture ([`crate::beside::boxes`]), taken as the head stood at `pose`. Whoever looks down hasn't gone: where the eyes have nobody while somebody is here, they are
    /// where they were last had, or each moment without a face would be a look (at a quiet desk 216 an hour for 104 with half of the time without one: Look-up on #13392, 1 January). Not once the
    /// head has turned, nor once nobody is here ([`Self::in_view`]).
    pub fn people_are_at(&mut self, boxes: Vec<[f32; 4]>, pose: Option<Pose>) {
        if !boxes.is_empty() || !same_place(self.boxes_at, pose) {
            (self.boxes, self.boxes_at) = (boxes, pose);
        }
    }

    /// Whether the newest picture shows something else than the last one asked of there that has lain still, where nobody is in either of them. By the place alone: somebody who goes on moving beside the
    /// cup they have put down would keep it waiting else, and it was seen some 26 s later, not 2 to 5 (Look-up on #13392, 1 January). Somebody who only holds still for a moment is no thing that stands there: at
    /// a quiet desk they did 216 times an hour, and each was a look (Look-up on #13392, 1 January). Where they sat before counts as theirs too: what shows behind somebody who leans aside is no news.
    /// Of whom the eyes have neither a face nor a body no place is known, and then all of it counts; so it does where a picture can't be read.
    fn stands_beside_them(&self, place: &Place) -> bool {
        let Some((answered, newest)) = place.answered.as_ref().zip(self.views.newest()) else {
            return self.views.is_still();
        };
        let is_theirs = |cell: &(usize, usize)| {
            let mut all = self.boxes.iter().chain(&place.boxes);
            all.any(|edges| is_in(*cell, *edges))
        };
        let others = newest.others(answered);
        (others.iter()).any(|cell| !is_theirs(cell) && self.views.has_lain(*cell))
    }

    /// A picture between two places is of both: the one written last knows the most.
    fn place_of(&self, pose: Option<Pose>) -> Option<&Place> {
        (self.places.iter().rev()).find(|place| same_place(place.frame.pose, pose))
    }

    /// What has waited for [`WAITS`] of a place its head has turned away from goes without a newer one.
    fn goes_by_itself(&mut self, frame: &Frame, now_us: u64) {
        let waited = |place: &Place| {
            let first = place.waits.first();
            first.is_some_and(|one| {
                now_us.saturating_sub(one.frame.at_us) >= WAITS.as_micros() as u64
            })
        };
        let away = |place: &&mut Place| waited(place) && !same_place(place.frame.pose, frame.pose);
        let leaving = (self.places.iter_mut()).filter(away);
        (self.leaving).extend(leaving.filter_map(|place| place.leaves(false)));
    }

    /// Lets go of these places; what waited there is asked of by itself.
    fn lets_go_of(&mut self, which: impl Fn(&Place) -> bool) {
        for mut place in std::mem::take(&mut self.places) {
            match which(&place) {
                true => self.leaving.extend(place.leaves(true)),
                false => self.places.push(place),
            }
        }
    }

    fn asks_by_themselves(&mut self, leaving: Leaving, now_us: u64) -> bool {
        let Leaving {
            older,
            beside,
            mut waits,
            gave_way,
        } = leaving;
        let Some(newest) = waits.pop() else {
            return false;
        };
        let ask = match waits.is_empty() {
            true => asks_beside("The one you last wrote down", &older, &newest.frame, now_us),
            false => asks_of_several(&older, &waits, &newest.frame),
        };
        self.is_asking(&ask, Some(beside), &waits, newest.frame.at_us, false);
        self.differed = Vec::new();
        self.running = Some(Running {
            waited: waits,
            by_itself: true,
            gave_way,
            about: None,
            call: Call::start(&self.model, ask, self.within),
            frame: newest.frame,
            at_ms: newest.at_ms,
            asked: Instant::now(),
            grey: newest.grey,
            who: newest.who,
            somebody: newest.somebody,
            sight: newest.sight,
            lit: newest.lit,
            boxes: newest.boxes,
            beside: Some(beside),
            moving: newest.moving,
            asked_us: now_us,
            forgot_us: self.forgot_us,
            first: None,
            again: false,
            coming: None,
        });
        self.began_us = Some(now_us);
        true
    }

    /// For the day's record and the journal.
    fn is_asking(
        &mut self,
        ask: &Ask,
        beside: Option<Beside>,
        waited: &[Waiting],
        newest_us: u64,
        turned: bool,
    ) {
        let pictures = (beside.iter().map(|beside| beside.of_us))
            .chain(waited.iter().map(|one| one.frame.at_us))
            .chain([newest_us])
            .collect();
        self.asked = Some((ask.clone(), pictures, turned));
        self.cost.asked += 1;
        self.cost.along += waited.len() as u32;
    }

    /// Whoever came by two pictures is there as nothing moves any more and the place shows what it did then. Who only passes is another picture by then, and is asked of as the
    /// next look is due. By each picture and not by that look: whoever had sat down waited 12 s for their hello (core-loop-m2 on #13392, 1 January).
    fn came_to_rest(&mut self, frame: &Frame) {
        let Some(newest) = self.views.newest().filter(|_| self.views.is_still()) else {
            return;
        };
        let place = (self.places.iter_mut().rev())
            .find(|place| same_place(place.frame.pose, frame.pose))
            .filter(|place| place.near == Near::Came && frame.at_us > place.near_us);
        let Some(place) = place else { return };
        let as_then = (place.answered.as_ref()).is_some_and(|then| newest.differs(then) == 0);
        if as_then {
            (place.near, place.near_us) = (Near::Somebody, frame.at_us);
            self.near = Some(pai_msgs::NearBy {
                at_us: frame.at_us,
                somebody: true,
                asked_us: None,
            });
        }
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
        if newest.differs(answered) > 0 {
            return false;
        }
        place.looked_us = frame.at_us;
        place.since = self.senses.as_ref().map(|senses| Sight::of(&senses.now));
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
                    somebody: true,
                    // Nobody was asked of this one: the model's word is older, and not as old as the picture that is kept, which a "changed: no" leaves in
                    // its place. By that one whoever sat there quietly for ten minutes had gone, and came anew with the next look (Mirror PM on #13331).
                    asked_us: Some(place.near_us.min(frame.at_us)),
                });
            }
            self.unasked = Some(Ended::Same {
                of_ms: place.at_ms,
                at_ms,
            });
        }
        true
    }

    /// What makes the newest picture another than the one last asked of at that place, for the day's record alone, so that a "changed: no" can be laid to its cause: how many of 100 cells and which, by row
    /// and column, which of them lie still, how the two were laid on each other and by how much the whole is brighter, whether the lamp's own light was another, or moves, and whether its head has rolled. Numbers of the picture, and nothing of what is in it.
    fn what_differs(&self, frame: &Frame) -> Vec<String> {
        let mut places = self.places.iter().rev();
        let place = places.find(|place| same_place(place.frame.pose, frame.pose));
        let both =
            place.and_then(|place| Some((place, self.views.newest()?, place.answered.as_ref()?)));
        let Some((place, newest, answered)) = both else {
            return Vec::new();
        };
        let others = newest.others(answered);
        let named = |cells: &[(usize, usize)]| {
            let cells = cells.iter().map(|(row, column)| format!("{row},{column}"));
            cells.collect::<Vec<_>>().join(" ")
        };
        let (right, down, brighter) = newest.beside(answered);
        let mut told = vec![
            format!("differs {}", newest.differs(answered)),
            format!("cells {}", named(&others)),
            format!("still {}", named(&self.views.lie_still(&others))),
            format!("laid {right},{down}"),
            format!("brighter {brighter}"),
        ];
        let lit = !self.shines.is_as(&place.lit);
        let stood = place.stood.and(frame.pose).is_some();
        let rolled = stood && crate::both::has_rolled(place.stood, frame.pose);
        told.extend(lit.then(|| "own light".to_owned()));
        told.extend(rolled.then(|| "head rolled".to_owned()));
        told
    }

    /// The look it has just asked its model for, once, for the day's record: with a thought only when it is needed, the looks are what else says what
    /// really happened (the PM on #13196, 30 December).
    pub fn newly_asked(&mut self) -> Option<(Ask, Vec<u64>, bool)> {
        self.asked.take()
    }

    /// Why that look was asked: what was another in its picture.
    pub fn differed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.differed)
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
        let names = said.changed != Some(false)
            && said.seen.is_some()
            && said.thing.as_deref().is_some_and(|thing| !thing.is_empty());
        // Of several pictures it may say that one came and went again: the still one and the newest alone show nothing of that.
        let several = !running.waited.is_empty()
            && said
                .thing
                .as_deref()
                .is_some_and(|thing| thing.contains(';'));
        let beside = (running.beside).filter(|_| names && !running.again && !several);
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
        let doubted = said.changed != Some(false) && said.seen.is_some() && came(&said.who);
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
        let answer = answer.map(|answer| {
            let several = (self.running.as_ref()).filter(|running| {
                !running.waited.is_empty() && running.first.is_none() && running.coming.is_none()
            });
            match several.and_then(|running| Some((running, running.beside?))) {
                Some((running, older)) => {
                    let seconds = seconds_of(older.of_us, &running.waited, running.frame.at_us);
                    read_several(&answer, &seconds)
                }
                None => read(&answer),
            }
        });
        let answer = match self.running.as_mut()?.first.take() {
            Some((first, told)) => Ok(first.with(answer.ok(), told)),
            None => answer,
        };
        // Somebody else is there by now, or its place has gone since with whoever was in it: what it found is told, and none of its pictures is held against a later one.
        let gave_way = {
            let running = self.running.as_ref()?;
            running.gave_way
                || running.beside.is_some_and(|beside| {
                    let mut places = self.places.iter();
                    places.all(|place| place.frame.at_us != beside.of_us)
                })
        };
        let near_now = self.near;
        let pose = self.running.as_ref()?.frame.pose;
        let was = self.place_of(pose).filter(|_| !gave_way);
        let was_near = was.map_or(Near::Unknown, |place| place.near);
        let was_near_us = was.map(|place| place.near_us);
        // Whether the other picture has somebody at its own desk, and when that was taken.
        let mut again_near = None;
        let mut again_us = None;
        let (answer, twice) = match (self.running.as_mut()?.coming.take(), answer) {
            (Some((said, newer_us)), again) => {
                again_us = Some(newer_us);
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
            waited,
            by_itself,
            frame,
            at_ms,
            asked,
            grey,
            who,
            somebody,
            sight,
            lit,
            boxes,
            beside,
            moving,
            forgot_us,
            ..
        } = self.running.take()?;
        let took = asked.elapsed();
        // One look after the other, and the newer has the last word. That a sense has somebody here bears out a look alone, where no other picture was asked of.
        let says_near = answer.as_ref().ok().and_then(|said| said.near);
        let since_us = beside.map_or(frame.at_us, |beside| beside.of_us);
        let first = says_near.map(|near| (frame.at_us, near));
        let sure = again_near.is_none() && self.anybody_since(since_us);
        let near = (first.into_iter().chain(again_near))
            .fold(was_near, |near, (_, says)| near.then(says, sure));
        let newest = again_near.or(first);
        let near_us = newest.map(|(at_us, _)| at_us).or(was_near_us);
        let near_us = near_us.unwrap_or(frame.at_us);
        let had = matches!(was_near, Near::Maybe { .. } | Near::Somebody);
        if let Some((at_us, _)) = newest {
            match near {
                Near::Somebody => {
                    self.near = Some(pai_msgs::NearBy {
                        at_us,
                        somebody: true,
                        asked_us: None,
                    });
                }
                // Not of a wall it has turned to meanwhile: whoever sits at the desk is there still.
                Near::Nobody if had => {
                    self.near = Some(pai_msgs::NearBy {
                        at_us,
                        somebody: false,
                        asked_us: None,
                    });
                }
                _ => {}
            }
        }
        // Once it is sure, whichever look that is: the one that had them come may have been a single picture's word. Was somebody here all along by the senses, only one who came is new: a look that
        // passes them over once doesn't have them sit down again.
        let came_there = answer.as_ref().is_ok_and(|said| came(&said.who));
        let sits_down = near == Near::Somebody
            && was_near.was_empty()
            && (came_there || !self.anybody_since(since_us));
        self.sat_down = sits_down.then_some(frame.at_us);
        // What else that look has found isn't borne out by it: only by who is there by a look's own word, or was before.
        let by_word = near == Near::Somebody;
        let maybe = matches!(near, Near::Maybe { .. });
        let (near, near_us) = match answer.as_ref() {
            Ok(said) if newest.is_none() => {
                let both_us = again_us.filter(|_| twice);
                self.there_by_two(said, (near, near_us), both_us, frame.at_us)
            }
            _ => (near, near_us),
        };
        let looked = answer.as_ref().ok().map(|said| {
            let mut thing = said.thing.as_deref().unwrap_or_default().trim().to_owned();
            thing.truncate(thing.floor_char_boundary(pai_msgs::ThoughtStep::TEXT_MOST));
            pai_msgs::LookAt {
                at_us: frame.at_us,
                since_us: beside.map(|beside| beside.of_us),
                pose: frame.pose,
                // A no is a no, and a picture alone has nothing to be another than.
                thing: Some(thing).filter(|thing| {
                    !thing.is_empty() && said.changed != Some(false) && beside.is_some()
                }),
                forgot_us: Some(forgot_us),
            }
        });
        let several = !waited.is_empty();
        // Not one is lost with a question that has no answer: they wait on, before those that have come since. But those of somebody who has given way: there is no place they belong to any more.
        let unread = answer.as_ref().map_or(true, |said| {
            said.changed != Some(false) && said.seen.is_none()
        });
        let place = (self.places.iter_mut())
            .find(|place| beside.is_some_and(|beside| place.frame.at_us == beside.of_us));
        if let Some(place) = place.filter(|_| unread && !gave_way) {
            // Its newest too where no later one was to come: the head has gone on.
            let newest = by_itself.then(|| Waiting {
                frame: frame.clone(),
                at_ms,
                grey: grey.clone(),
                who: who.clone(),
                somebody,
                left: false,
                sight: sight.clone(),
                lit: lit.clone(),
                boxes: boxes.clone(),
                moving,
            });
            place.waits.splice(0..0, waited.into_iter().chain(newest));
        }
        let kept = gave_way.then(|| std::mem::take(&mut self.places));
        let ended = match (answer, beside) {
            (Err(why), _) => Ended::Failed(why),
            // A no is a no, whatever stands beside it; a picture alone has nothing to be the same as.
            (
                Ok(Said {
                    changed: Some(false),
                    ..
                }),
                Some(Beside { of_us, of_ms, .. }),
            ) => {
                if let Some(place) = (self.places.iter_mut()).find(|one| one.frame.at_us == of_us) {
                    place.looked_us = frame.at_us;
                    place.since = sight;
                    place.answered = grey;
                    (place.stood, place.lit, place.boxes) = (frame.pose, lit, boxes);
                    (place.near, place.near_us) = (near, near_us);
                }
                Ended::Same { of_ms, at_ms }
            }
            (Ok(mut said), _) if said.seen.is_some() => {
                let at_us = frame.at_us;
                // Before the older one is let go.
                // Or by the looks themselves: what is different on a desk where somebody sits, if only by an arm, didn't move by itself.
                let anybody =
                    by_word || beside.is_none_or(|beside| self.anybody_since(beside.of_us));
                let others = sits_down
                    || beside.is_none_or(|beside| self.bears_out(&said.who, beside.of_us));
                // Whoever left is waited for by nobody: that they're gone the eyes said as they went.
                let older = beside.and_then(|beside| {
                    let mut places = self.places.iter();
                    places.find(|place| place.frame.at_us == beside.of_us)
                });
                let stood = older.is_some_and(|older| stood(older.frame.pose, frame.pose));
                let known = others
                    && (has_left(&said.who)
                        || beside.is_some_and(|beside| self.knows_since(&said.who, beside.of_us)));
                self.met = beside.is_none().then_some((at_us, frame.pose));
                self.unwritten
                    .retain(|(pose, ..)| !same_place(*pose, frame.pose));
                let was = self
                    .places
                    .iter()
                    .rposition(|place| same_place(place.frame.pose, frame.pose));
                let was = was.map(|at| self.places.remove(at));
                // One beside it that the picture is of as well goes, and what waited there by itself.
                self.lets_go_of(|place| same_place(place.frame.pose, frame.pose));
                // What is told as gone or changed may still stand in the older one, and its coming back would be nothing new.
                let (all_new, any_new) = said.news(several);
                let as_it_was = said.thing.as_deref() == Some("") || all_new;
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
                    still.told |= all_new;
                    Some(still)
                });
                self.places.push(Place {
                    waits: Vec::new(),
                    frame: Frame {
                        large: None,
                        ..frame
                    },
                    moving,
                    still,
                    at_ms,
                    answered: grey,
                    boxes,
                    stood: pose,
                    lit,
                    who,
                    somebody,
                    left: false,
                    looked_us: at_us,
                    since: sight.clone(),
                    sight,
                    near,
                    near_us,
                });
                if self.places.len() > MOST_PLACES {
                    let oldest_us = self.places[0].frame.at_us;
                    self.lets_go_of(|place| place.frame.at_us == oldest_us);
                }
                Ended::Written {
                    at_ms,
                    text: said.seen.take().unwrap_or_default(),
                    new: said.different().zip(beside).map(|(what, beside)| New {
                        what,
                        // Where it doesn't say, there may be one.
                        thing: said.thing.as_deref() != Some(""),
                        first: any_new,
                        stood,
                        who: !said.who.is_empty(),
                        anybody,
                        others,
                        known,
                        twice,
                        near: by_word || maybe,
                        at_us,
                        within_us: beside.within_us,
                        forgot_us,
                    }),
                }
            }
            (Ok(_), _) => Ended::Failed("no line that says what is seen".to_owned()),
        };
        if let Some(kept) = kept {
            (self.places, self.near, self.sat_down) = (kept, near_now, None);
        }
        self.looked = looked.filter(|_| !matches!(ended, Ended::Failed(_)));
        match ended {
            Ended::Written { .. } => self.cost.written += 1,
            Ended::Same { .. } => self.cost.same += 1,
            Ended::Failed(_) => self.cost.failed += 1,
        }
        self.cost.longest_ms = self.cost.longest_ms.max(took.as_millis() as u64);
        Some(ended)
    }

    /// Where no look says who is at the desk, two pictures that both have somebody come, whom no sense knows of, and the place at rest with them in it say that
    /// somebody is there: else the thinking thought about them while the world said that nobody was here, and nobody said hello to whoever showed an arm alone. By the
    /// two pictures alone whoever walked past got one too (core-loop-m2 on #13392, 1 January).
    /// They are there for as long as nothing changes, and gone as a look says that they left. That they sit at the lamp's own desk is
    /// not said by it, so [`Self::sits_down`] doesn't come of it.
    fn there_by_two(
        &mut self,
        said: &Said,
        was: (Near, u64),
        both_us: Option<u64>,
        at_us: u64,
    ) -> (Near, u64) {
        let left = has_left(&said.who) && !came(&said.who);
        let (near, near_us, seen_us) = match (was.0, both_us) {
            // Somebody is there already: one more who comes is no new word of them.
            (Near::Somebody, Some(_)) => return was,
            (_, Some(both_us)) => return (Near::Came, both_us),
            (Near::Came, None) if left => return (Near::Nobody, at_us),
            (Near::Came, None) if said.changed == Some(false) => (Near::Somebody, at_us, at_us),
            (Near::Somebody, None) if left => (Near::Nobody, at_us, at_us),
            // They are there still, by the word there was of them: that nothing has changed is none, or a coat would be somebody for hours.
            (Near::Somebody, None) if said.changed == Some(false) => (Near::Somebody, was.1, at_us),
            _ => return was,
        };
        self.near = Some(pai_msgs::NearBy {
            at_us: seen_us,
            somebody: near == Near::Somebody,
            asked_us: Some(near_us).filter(|asked| *asked != seen_us),
        });
        (near, near_us)
    }

    /// Where the look that has just ended looked, and the thing it found another there, once: for the room (contract 0.601). None of one that failed.
    pub fn looked_at(&mut self) -> Option<pai_msgs::LookAt> {
        self.looked.take().filter(|look| look.check().is_ok())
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
            (place.sight, place.since) = (None, None);
            for one in &mut place.waits {
                one.sight = None;
            }
        }
        if let Some(running) = &mut self.running {
            running.sight = None;
        }
    }

    /// What a look at `at_us` saw where it had no older picture, as the stream is told it: with nobody there by its senses a person in it may be none. Of 25 pictures of an empty office at
    /// night 18 had one, in white, in orange and in dark within a minute (the PM on #13270, 31 December).
    pub fn saw_there(&self, at_us: u64, text: &str) -> String {
        let text: String = text.chars().take(SAID_CHARS).collect();
        match self.anybody_since(at_us) {
            true => text,
            false => format!("{NOBODY_THERE}{text}"),
        }
    }

    /// Whether anybody has been here since `at_us`. Where it hasn't known all the while: yes.
    pub fn anybody_since(&self, at_us: u64) -> bool {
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

    /// The same since the last look at that place, whatever it found. Where the world wasn't known all the while: no.
    fn knows_since(&self, who: &str, of_us: u64) -> bool {
        let place = self.places.iter().find(|place| place.frame.at_us == of_us);
        let since = place.and_then(|place| place.since.as_ref());
        let known = since.zip(self.senses.as_ref());
        known.is_some_and(|(since, senses)| since.bears_out(who, &senses.now))
    }

    /// For a replay, which has no pictures: who is there now, as a look is taken; what the eyes see from then on; and whether that bears out `who`. Where it isn't said which of the two, either.
    pub fn sight(&self) -> Option<Sight> {
        self.senses.as_ref().map(|senses| Sight::of(&senses.now))
    }

    pub fn sees(&self, sight: &mut Option<Sight>) {
        if let (Some(sight), Some(senses)) = (sight, &self.senses) {
            sight.sees(&senses.now);
        }
    }

    pub fn bears_out_by(&self, sight: &Sight, who: &str) -> bool {
        let said = |word: &str| first_word(who).is_some_and(|one| one.eq_ignore_ascii_case(word));
        self.senses.as_ref().is_none_or(|senses| {
            let is = |who: &str| sight.bears_out(who, &senses.now);
            (!said("left") && is("came")) || (!said("came") && is("left"))
        })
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
        self.leaving.clear();
        self.waits_us = None;
        self.views.forget();
        self.boxes.clear();
        self.unasked = None;
        self.turned.clear();
        self.wished_us = None;
        self.held = None;
        self.newest = None;
        (self.meets, self.met) = (None, None);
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

    /// What the world is told of a find is always one that it takes: cut at a letter's end, with the facts and no sentence made of them.
    #[test]
    fn a_find_is_told_the_world_as_facts() {
        let new = |what: &str, who: bool| New {
            what: what.into(),
            thing: !who,
            first: false,
            stood: false,
            who,
            anybody: false,
            others: false,
            known: false,
            twice: true,
            near: false,
            at_us: 70,
            within_us: 20,
            forgot_us: 5,
        };
        let cup = new("gone, the cup", false).found().unwrap();
        assert_eq!((cup.at_us, cup.since_us, cup.forgot_us), (70, 50, Some(5)));
        assert!(cup.find.thing && cup.find.nobody_between && !cup.find.unseen && !cup.find.twice);
        let somebody = new("came, somebody", true).found().unwrap().find;
        assert!(somebody.who && somebody.unseen && somebody.twice && !somebody.thing);
        let long = new(&"một cái cốc đỏ ".repeat(80), false).found().unwrap();
        assert!((470..=480).contains(&long.find.what.len()));
        assert!(new(" ", false).found().is_none());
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

    /// The room hears of each look that has its answer, once: of the first at a place, which has nothing beside it, and of one that found nothing too. Not of one that failed.
    #[tokio::test]
    async fn the_room_is_told_where_each_look_looked() {
        let (_model, mut describer) = describer(&[
            "thing: new, a desk\nseen: A desk.",
            "changed: yes\nthing: new, a cup, at the left\nwho: no\nseen: A cup.",
            "changed: no\nthing: gone, the cup",
            "I can't tell.",
        ]);
        let mut told = Vec::new();
        for at_s in [10, 20, 30, 40] {
            let hand = (at_s >= 30).then_some(at_s as usize);
            let picture = desk(at_s * S, 0, at_s >= 20, hand);
            assert!(describer.show(&picture, at_s * S, at_s * 1_000), "{at_s}");
            ended(&mut describer).await;
            let look = describer.looked_at();
            assert!(describer.looked_at().is_none());
            told.extend(look.map(|look| {
                let since = look.since_us.map(|since| since / S);
                (look.at_us / S, since, look.thing)
            }));
        }
        let cup = Some("new, a cup, at the left".to_owned());
        assert_eq!(
            told,
            [(10, None, None), (20, Some(10), cup), (30, Some(20), None)]
        );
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

    /// Ana sits in the still picture. She is made out in none of those taken as she goes, the head turns away and the room is empty. Hers doesn't go out beside a guest's, nor
    /// beside anybody's once the room was empty; beside her own it does.
    #[tokio::test]
    async fn nor_does_a_still_one_outlive_an_empty_room() {
        for (empty, back, asks) in [
            (true, None, 3),
            (true, Some("ana"), 3),
            (false, None, 3),
            (false, Some("ana"), 4),
        ] {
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
            let next = View {
                people: 1,
                world: json!({"people": [{"face": {"n": 2}, "person": back}]}),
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
                    _ => &next,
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
            assert_eq!(
                (asked.len(), hers.count()),
                (asks, asks - 3),
                "{empty} {back:?}"
            );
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

    /// A look at a new place is asked for no more than a thought is told of it: asked for "fully" it wrote on past that nine times in ten, and 39 of 270 things stood there (31 December).
    #[test]
    fn a_first_look_is_asked_for_what_fits() {
        let words = PROMPT.split("in at most ").nth(1).unwrap();
        let words: usize = words.split(' ').next().unwrap().parse().unwrap();
        assert!(words * 6 <= SAID_CHARS, "{words} words");
    }

    /// What a look says of a thing, of who came and of what they do is told whole, and the end of it too.
    #[tokio::test]
    async fn what_they_do_is_told_to_its_end() {
        let doing = "holds a small cardboard box up before the lamp with the left hand, turns it slowly and points at one of its sides with a pen, \
                     looks from the box to somebody at the left, who leans over to them, smiles broadly with raised eyebrows and nods twice, \
                     then puts the pen behind an ear";
        let answer = format!(
            "changed: yes\nthing: new, a cardboard box in the middle of the desk\nwho: came, somebody in a light shirt\ndoing: {doing}\nseen: Two people."
        );
        let (_model, mut describer) = describer(&["seen: A desk.", answer.leak()]);
        assert!(describer.show(&frame(0, 1), 0, 0));
        ended(&mut describer).await;
        assert!(describer.show(&frame(10 * S, 2), 10 * S, 10_000));
        let Ended::Written { new: Some(new), .. } = ended(&mut describer).await else {
            panic!("nothing told");
        };
        assert!(
            new.what.len() > SAID_CHARS,
            "longer than a line somebody says"
        );
        assert!(new.told().contains(&format!("{doing}\"")), "{}", new.told());
        assert!(new.found().unwrap().find.what.ends_with("behind an ear"));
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
        let (long, told) = ("x".repeat(SAID_CHARS + 9), "x".repeat(SAID_CHARS));
        assert_eq!(
            describer.saw_there(20 * S, &long),
            format!("{NOBODY_THERE}{told}")
        );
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
        const EMPTY: &str = "seen: A desk.\nnear: no";
        const CAME: &str =
            "changed: yes\nthing: no\nwho: came, an arm in a grey sleeve\nseen: An arm.\nnear: yes";
        const BOTH: &str = "changed: yes\nthing: no\nwho: left, somebody at the door; came, an arm in a grey sleeve\nseen: An arm.\nnear: yes";
        const BACK: &str =
            "changed: yes\nthing: no\nwho: came, somebody at the door\nseen: A desk.\nnear: no";
        const SITS: &str = "changed: yes\nthing: no\nwho: no\ndoing: they type\nseen: Somebody sits there.\nnear: yes";
        const SAME: &str = "changed: no\nnear: yes";
        const GONE: &str = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no";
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

    /// No look is asked who is at the desk. Two pictures that both have somebody come, whom no sense knows of, say it to the world all the same, once a look says that nothing has changed since;
    /// one alone doesn't. They stay while nothing changes there, and are gone as a look says so. That somebody sat down at its own desk no look has said.
    #[tokio::test]
    async fn who_came_by_two_pictures_is_there_for_the_world_too() {
        const EMPTY: &str = "seen: A desk.";
        const CAME: &str =
            "changed: yes\nthing: no\nwho: came, an arm in a grey sleeve\nseen: An arm.";
        const CUP: &str = "changed: yes\nthing: new, a cup\nwho: no\nseen: An arm and a cup.";
        const SAME: &str = "changed: no";
        const LEFT: &str = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.";
        for (what, answers, newer, here, near) in [
            (
                "both, and no more",
                vec![EMPTY, CAME, CAME],
                true,
                false,
                None,
            ),
            (
                "they stay",
                vec![EMPTY, CAME, CAME, SAME],
                true,
                false,
                Some((40, true)),
            ),
            (
                "they pass",
                vec![EMPTY, CAME, CAME, LEFT, SAME],
                true,
                false,
                None,
            ),
            (
                "the second doesn't",
                vec![EMPTY, CAME, SAME, SAME],
                true,
                false,
                None,
            ),
            ("no second", vec![EMPTY, CAME, SAME], false, false, None),
            ("the eyes know", vec![EMPTY, CAME, SAME], true, true, None),
            // What else is new there says nothing of them.
            (
                "a cup",
                vec![EMPTY, CAME, CAME, CUP, SAME],
                true,
                false,
                Some((60, true)),
            ),
            (
                "they leave",
                vec![EMPTY, CAME, CAME, SAME, LEFT, SAME],
                true,
                false,
                Some((60, false)),
            ),
        ] {
            let looks = answers.len() - usize::from(newer && !here);
            let (_model, mut describer) = describer(&answers);
            let view = |people: usize| {
                let people: Vec<_> = (0..people)
                    .map(|n| json!({"track": format!("f{n}")}))
                    .collect();
                View {
                    nobody_here: people.is_empty(),
                    people: people.len() as u8,
                    world: json!({"people": people, "here": {"someone": !people.is_empty()}, "room": "quiet"}),
                    ..View::default()
                }
            };
            describer.in_view(&view(0));
            for n in 0..looks as u64 {
                let (at_s, now) = (n * 20, view(usize::from(here && n > 0)));
                describer.in_view(&now);
                describer.turns(&now, at_s * S);
                assert!(
                    describer.show(&frame(at_s * S, n as u8 + 1), at_s * S, at_s),
                    "{what}"
                );
                if newer && n == 1 {
                    assert!(!describer.show(&frame(21 * S, 99), 21 * S, 21));
                }
                ended(&mut describer).await;
                assert_eq!(describer.sits_down(), None, "{what}");
            }
            let told = describer.near().map(|near| (near.at_us / S, near.somebody));
            assert_eq!(told, near, "{what}");
            describer.let_go();
            assert_eq!(describer.near(), None);
        }
    }

    /// The same by pictures a second apart: an arm that comes and lies there is somebody as nothing moves any more, and nobody is asked for that. Whoever walks past is in
    /// both pictures too, and is never there for the world.
    #[tokio::test]
    async fn who_only_walks_past_is_not_there_for_the_world() {
        const EMPTY: &str = "seen: A desk.";
        const CAME: &str = "changed: yes\nthing: no\nwho: came, somebody\nseen: Somebody.";
        const LEFT: &str = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.";
        let nobody = View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}, "room": "quiet"}),
            ..View::default()
        };
        for stays in [true, false] {
            let answers = [EMPTY, CAME, CAME, LEFT, "changed: no", "changed: no"];
            let (model, mut describer) = describer(&answers);
            describer.in_view(&nobody);
            let mut told = Vec::new();
            for at_s in 0..45 {
                describer.turns(&nobody, at_s * S);
                let them = match at_s {
                    0..=11 => None,
                    _ if stays => Some(40),
                    12..=14 => Some(20 + 35 * (at_s as usize - 12)),
                    _ => None,
                };
                let asked = describer.show(&desk(at_s * S, 0, false, them), at_s * S, at_s);
                // The second picture comes while the first is asked of.
                if asked && at_s != 12 || at_s == 13 {
                    ended(&mut describer).await;
                }
                describer.taken();
                told.extend(describer.near().map(|near| (near.at_us / S, near.somebody)));
            }
            assert_eq!(!told.is_empty(), stays, "{told:?}");
            // As soon as nothing has moved for a while, and not only as the next look is due, at 22.
            assert!(told.first().is_none_or(|(at_s, _)| *at_s <= 17), "{told:?}");
            assert!(
                told.iter().all(|(at_s, near)| *at_s > 13 && *near),
                "{told:?}"
            );
            assert_eq!(model.asked.lock().unwrap().len() > 3, !stays);
        }
    }

    /// Beside somebody who sits at the desk one more is dreamt of: that the desk isn't empty bears nobody out who came.
    #[tokio::test]
    async fn whoever_sits_there_bears_out_nobody_who_came() {
        let there = "seen: Somebody sits there.\nnear: yes";
        let same = "changed: no\nnear: yes";
        let came = "changed: yes\nthing: no\nwho: came, somebody in white\nseen: Two.\nnear: yes";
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

    /// A neighbour sits down, seen by the eyes, and the next look says "no". Whoever comes behind that look is somebody the eyes don't know of, though there's one more in view than in the older
    /// picture; without a look in between it's the neighbour.
    #[tokio::test]
    async fn who_came_before_the_last_look_vouches_for_nobody_later() {
        let there = "seen: Somebody sits there.\nnear: yes";
        let same = "changed: no\nnear: yes";
        let came = "changed: yes\nthing: no\nwho: came, somebody in white\nseen: Three.\nnear: yes";
        let sees = |visits: u8| View {
            people: visits,
            world: json!({"people": [], "here": {"someone": true}}),
            ..View::default()
        };
        let left = "changed: yes\nthing: no\nwho: left, somebody in white\nseen: One.\nnear: yes";
        for (looks, (first, then), known) in [
            (vec![there, same, came], (1, 2), false),
            (vec![there, came], (1, 2), true),
            (vec![there, same, left], (2, 1), true),
        ] {
            let (_model, mut describer) = describer(&looks);
            describer.in_view(&sees(first));
            let mut news = Vec::new();
            for (n, at_s) in (0..looks.len()).zip([0, 20, 40]) {
                let there = if n == 0 { first } else { then };
                describer.turns(&sees(there), at_s * S);
                assert!(describer.show(&frame(at_s * S, at_s as u8 + 1), at_s * S, at_s));
                if let Ended::Written { new: Some(new), .. } = ended(&mut describer).await {
                    news.push((new.others, new.known));
                }
            }
            assert_eq!(news, [(true, known)]);
        }
    }

    /// The cup stands elsewhere: by a head that stood still somebody moved it, and by one that has turned a little it may be the head.
    #[tokio::test]
    async fn a_find_says_whether_its_head_stood_still() {
        let moved = "changed: yes\nthing: moved, a cup\nwho: no\nseen: A desk and a cup.";
        // Some 1 and 3 of 100 of the picture's width: both are the same place.
        for (yaw, still) in [(0.03, true), (0.07, false)] {
            let (_model, mut describer) = describer(&["seen: A desk and a cup.", moved]);
            for (at_s, base_yaw) in [(0, 0.0), (20, yaw)] {
                let pose = Pose {
                    base_yaw,
                    shoulder: 0.0,
                    elbow: 0.0,
                    head_roll: 0.0,
                    head_pitch: 0.2,
                };
                let picture = Frame {
                    pose: Some(pose),
                    ..frame(at_s * S, at_s as u8 + 1)
                };
                assert!(describer.show(&picture, at_s * S, at_s));
                let ended = ended(&mut describer).await;
                let Ended::Written { new, .. } = ended else {
                    panic!("{ended:?}");
                };
                assert_eq!(new.map(|new| new.stood), (at_s > 0).then_some(still));
            }
        }
    }

    /// The head turns to a wall where nobody is: whoever sits at the desk does still, and only that desk can say otherwise.
    #[tokio::test]
    async fn a_look_at_a_wall_sends_nobody_away_from_the_desk() {
        let there = "seen: Somebody sits there.\nnear: yes";
        let wall = "seen: A wall.\nnear: no";
        let gone = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no";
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
        let desk = "seen: A desk.\nnear: no";
        let came = "changed: yes\nthing: no\nwho: came, somebody\nseen: An arm.\nnear: yes";
        let nobody = "changed: no\nnear: no";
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
        let there = "seen: An arm at the keys.\nnear: yes";
        let same = "changed: no\nnear: yes";
        let silent = "changed: no";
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
        let there = "seen: An arm at the keys.\nnear: yes";
        let same = "changed: no\nnear: yes";
        let gone = "changed: yes\nthing: no\nwho: left, somebody\nseen: A desk.\nnear: no";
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
            let near = describer.near().map(|near| (near.at_us / S, near.somebody));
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
        let one = |n: u8| json!({"face": {"n": n}, "person": (n > 2).then_some("ana"), "visit": {"id": format!("v-{n}")}, "turned": "away"});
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
            // The same one by name with a new number, as they look down and up.
            (
                [view(&[3], false), view(&[3], false), view(&[4], false)],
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
                (fresh.finds || fresh.things, fresh.looked.len()),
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

    /// Who was in the older picture may leave, and join; once somebody else is there in their place it is let go.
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
        describer.in_view(&who(one));
        assert!(describer.show(&frame(0, 1), 0, 1));
        ended(&mut describer).await;
        for still in [
            known,
            json!([]),
            json!([{"face": {"n": 4}}, {"face": {"n": 5}}]),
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

    /// A new number of a face is somebody else: the eyes may not know them again, and then nobody can say that it's the same one. Only a name says it.
    #[tokio::test]
    async fn a_picture_goes_with_a_new_number_of_a_face() {
        for (was, now, kept) in [
            (
                json!([{"face": {"n": 4}}]),
                json!([{"face": {"n": 7}}]),
                false,
            ),
            (
                json!([{"face": {"n": 4}, "person": "ana"}]),
                json!([{"face": {"n": 7}}]),
                false,
            ),
            (
                json!([{"face": {"n": 4}, "person": "ana"}]),
                json!([{"face": {"n": 7}, "person": "ana"}]),
                true,
            ),
            (
                json!([{"face": {"n": 4}}]),
                json!([{"face": {"n": 4}}, {"face": {"n": 7}}]),
                true,
            ),
        ] {
            let view = |people: &serde_json::Value| View {
                people: people.as_array().unwrap().len() as u8,
                world: json!({ "people": people }),
                ..View::default()
            };
            let (_, mut describer) = describer(&["seen: A cup."]);
            describer.in_view(&view(&was));
            assert!(describer.show(&frame(0, 1), 0, 1));
            ended(&mut describer).await;
            describer.in_view(&view(&now));
            assert_eq!(!describer.places.is_empty(), kept, "{was} {now}");
        }
    }

    /// The still picture that a find is asked of beside is older than the place's own: Ana was in it alone, then somebody joined her, and they sit there without her now. The place's
    /// own picture has them both and stays; hers goes, so the find is told as it is.
    #[tokio::test]
    async fn nor_does_the_still_one() {
        for (left, asks) in [(true, 3), (false, 4)] {
            let (model, mut describer) = describer(&[
                "seen: A desk.",
                "changed: yes\nthing: no\nwho: no\nseen: An arm.",
                "changed: yes\nthing: new, a cup\nwho: no\nseen: A cup.",
                "changed: no",
            ]);
            let (ana, guest) = (
                json!({"face": {"n": 1}, "person": "ana"}),
                json!({"face": {"n": 2}, "person": null}),
            );
            for at_s in 0..36 {
                let people = match at_s {
                    0..=16 => vec![&ana],
                    25.. if left => vec![&guest],
                    _ => vec![&ana, &guest],
                };
                describer.in_view(&View {
                    people: people.len() as u8,
                    world: json!({ "people": people }),
                    ..View::default()
                });
                assert!(at_s < 1 || !describer.places.is_empty());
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
            assert_eq!((asked.len(), hers.count()), (asks, asks - 3), "{left}");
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
            // A cup is put down in between.
            describer.show(&desk(at_us, 0, n == 2, None), at_us, at_us / 1_000);
            let (ask, pictures, turned) = describer.newly_asked().unwrap();
            assert!(describer.newly_asked().is_none());
            let differed = describer.differed();
            describer.is_recorded(stream.look_asked(
                n,
                &ask,
                (pictures, turned),
                &differed,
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
        // The first had nothing to be another than.
        assert_eq!(asked[0].facts["events"], json!([]));
        let events: Vec<&str> = (asked[1].facts["events"].as_array().unwrap().iter())
            .filter_map(Value::as_str)
            .collect();
        // The cup, and nothing beside it.
        let cup = [
            "differs 3",
            "cells 9,2 9,3 10,2 10,3",
            // It came with this very picture, so nobody can tell yet that it stays.
            "still ",
            "laid 0,0",
            "brighter 1",
        ];
        assert_eq!(events, cup);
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

    /// One that gathers ([`Describer::gathers`]).
    fn gatherer(answers: &[&'static str]) -> (Arc<Says>, Describer) {
        let (model, mut describer) = describer(answers);
        describer.gathers(true);
        (model, describer)
    }

    /// The world with somebody here, `many` of them in view.
    fn here(many: u8) -> View {
        let person =
            |n: u8| json!({"visit": {"id": format!("v{n}")}, "face": {"n": n}, "turned": "away"});
        View {
            people: many,
            world: json!({"here": {"someone": true}, "people": (0..many).map(person).collect::<Vec<_>>()}),
            ..View::default()
        }
    }

    /// What a question shows besides its words: how many pictures, and which page it goes by.
    fn shown(asked: &str) -> (usize, bool) {
        (
            asked.matches("data:image/jpeg").count(),
            asked.contains("You get several pictures"),
        )
    }

    /// The desk at `at_s` with `cups` on it, and behind them a hand that is elsewhere each second while it `moves`.
    fn busy(at_s: u64, cups: usize, moves: bool) -> Frame {
        // So far from one second to the next that none of it lies anywhere for two.
        let hand = 10 + (at_s as usize * 37) % 100;
        drawn(at_s * S, 0, |x, y| {
            let cup = |n: usize| (10 + n * 30..28 + n * 30).contains(&x);
            if moves && (hand..hand + 25).contains(&x) && (76..88).contains(&y) {
                return Some(40);
            }
            ((88..110).contains(&y) && (0..cups).any(cup)).then_some(240)
        })
    }

    /// That desk with somebody at it, looked at each second. Which seconds it asked at.
    async fn sits_by(
        describer: &mut Describer,
        seconds: std::ops::Range<u64>,
        cups: impl Fn(u64) -> usize,
        moves: std::ops::Range<u64>,
        view: impl Fn(u64) -> View,
    ) -> Vec<u64> {
        let mut asked = Vec::new();
        for at_s in seconds {
            let now = view(at_s);
            describer.in_view(&now);
            describer.turns(&now, at_s * S);
            let picture = busy(at_s, cups(at_s), moves.contains(&at_s));
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                ended(describer).await;
            }
            describer.taken();
        }
        asked
    }

    const NO: &str = "changed: no";
    const CUP: &str =
        "changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: A desk and a cup.";

    /// The same of several pictures.
    const CUPS: &str =
        "12 s: moves a hand\n17 s: same\nthing: 22 s: new, a cup\nwho: no\nseen: A desk and a cup.";

    /// While somebody is here and moves, what changes waits and goes along in one question, in its order; with no other reason half a minute after the first.
    #[tokio::test]
    async fn what_changes_while_somebody_is_here_goes_along_in_one_look() {
        let (model, mut describer) = gatherer(&["seen: A desk.", CUPS, NO]);
        let asked = sits_by(&mut describer, 0..52, |_| 0, 12..60, |_| here(1)).await;
        assert_eq!(
            asked,
            [0, 42],
            "the first look, and 30 s after the first that waits"
        );
        let questions = model.asked.lock().unwrap().clone();
        assert_eq!(shown(&questions[1]), (8, true));
        assert!(
            questions[1].contains(
                "8 pictures of the same place, in the order they were taken: 0 s, the one you last wrote down; 12 s, 17 s, 22 s, 27 s, 32 s, 37 s; and 42 s, the one you see now."
            ),
            "{}",
            &questions[1][..400]
        );
        assert_eq!(describer.take_cost().along, 6);
    }

    /// The cup stands: it looks, though a hand goes on moving behind it, and what waited goes along. So it does where nothing moves.
    #[tokio::test]
    async fn once_a_thing_stands_what_has_waited_goes() {
        for (moves, asked_at, pictures) in [(12..60, 23, (5, true)), (0..0, 23, (2, false))] {
            let (model, mut describer) =
                gatherer(&["seen: A desk.", if pictures.1 { CUPS } else { CUP }, NO]);
            let cups = |at_s: u64| usize::from(at_s >= 20);
            let asked = sits_by(&mut describer, 0..33, cups, moves, |_| here(1)).await;
            assert_eq!(asked, [0, asked_at]);
            assert_eq!(shown(&model.asked.lock().unwrap()[1]), pictures);
        }
    }

    /// The same desk with nobody here: each change is asked of by itself, as before.
    #[tokio::test]
    async fn with_nobody_here_nothing_waits() {
        let (model, mut describer) = gatherer(&["seen: A desk.", CUP, CUP, CUP, CUP, CUP]);
        let nobody = |_| View {
            nobody_here: true,
            ..here(0)
        };
        let cups = |at_s: u64| (at_s.clamp(10, 40) / 10 - 1) as usize;
        let asked = sits_by(&mut describer, 0..60, cups, 0..0, nobody).await;
        assert_eq!(asked, [0, 20, 30, 40]);
        let questions = model.asked.lock().unwrap();
        assert!(questions[1..].iter().all(|one| shown(one) == (2, false)));
    }

    /// Of several pictures each thing has its own label: one that is new counts wherever it stands, and only where all are the older picture is from before them.
    #[test]
    fn of_several_things_each_is_read_by_its_own_label() {
        for (thing, alone, several) in [
            ("new, a cup", (true, true), (true, true)),
            ("moved, a mouse; new, a cup", (false, false), (false, true)),
            ("new, a cup; gone, the cup", (true, true), (false, true)),
            ("new, a cup; new, a pen", (true, true), (true, true)),
            ("no", (false, false), (false, false)),
        ] {
            let said = read(&format!(
                "changed: yes\nthing: {thing}\nwho: no\ndoing: no\nseen: A desk."
            ));
            assert_eq!(
                (said.news(false), said.news(true)),
                (alone, several),
                "{thing}"
            );
        }
    }

    /// A line for each picture, then what is different. What shows the same is one stretch, and where only what they do is another the day has that.
    #[test]
    fn of_several_pictures_each_has_its_line() {
        let seconds = [95, 100, 105, 110, 115];
        let told = |answer: &str| {
            let said = read_several(answer, &seconds);
            (said.changed, said.doing, said.thing, said.who, said.seen)
        };
        let some = |text: &str| Some(text.to_owned());
        let does = "over 20 s, 0 to 5 s: writes; 10 s: smiles broadly; 20 s: holds up a pen";
        assert_eq!(
            told(
                "95 s: writes.\n- 100 s: same\n**105 s:** smiles broadly\n115 s: holds up a pen\nthing: no\nwho: no\nseen: no"
            ),
            (
                Some(true),
                does.to_owned(),
                some(""),
                String::new(),
                some(does)
            ),
            "and no line for one is a hole"
        );
        assert_eq!(
            told(
                "95 to 105 s: same\n110 s: Same as before.\n115 s: nobody\nthing: No.\nwho: no\nseen: no"
            ),
            (Some(false), String::new(), some(""), String::new(), None)
        );
        assert_eq!(
            told(
                "95 s: same\n100 s: nobody\nthing: 100 s: gone, the red cup; 105 s: moved, a pen; to the left\nwho: 100 s: left, somebody in grey\nseen: An empty desk."
            ),
            (
                Some(true),
                "over 20 s, 0 s: as before; 5 s: nobody".to_owned(),
                some("gone, the red cup; moved, a pen, to the left"),
                "left, somebody in grey".to_owned(),
                some("An empty desk.")
            )
        );
        let (changed, doing, ..) = told(
            "95 s: Same.\n100 s: same, but smiles now\n105 s: same\n110 s: nobody new, they write\nthing: no\nwho: no\nseen: no",
        );
        assert_eq!(
            (changed, doing.as_str()),
            (
                Some(true),
                "over 20 s, 0 s: as before; 5 to 10 s: same, but smiles now; 15 s: nobody new, they write"
            ),
            "what goes on behind the word is told"
        );
        assert_eq!(
            told("95 s: writes\nseen: A desk."),
            (None, String::new(), None, String::new(), None),
            "cut short or another answer: it is asked again"
        );
        for other in ["5 s: writes\n10 s: smiles broadly", "Picture 1: writes", ""] {
            assert_eq!(
                told(&format!("{other}\nthing: no\nwho: no\nseen: no")),
                (None, String::new(), None, String::new(), None),
                "no line of any picture of these: {other}"
            );
        }
    }

    /// What they did in all seven is told whole, the newest too.
    #[tokio::test]
    async fn what_they_did_is_told_to_its_end() {
        let does = "bends over the paper and writes with the left hand";
        let lines: Vec<_> = (0..7)
            .map(|n| format!("{} s: {does}, {n}", 12 + 5 * n))
            .collect();
        let answer = format!("{}\nthing: no\nwho: no\nseen: no", lines.join("\n"));
        let (_model, mut describer) = gatherer(&["seen: A desk.", answer.leak()]);
        let mut asked = Vec::new();
        for at_s in 0..=42 {
            let now = here(1);
            describer.in_view(&now);
            describer.turns(&now, at_s * S);
            if describer.show(&busy(at_s, 0, at_s >= 12), at_s * S, at_s * 1_000) {
                asked.push(ended(&mut describer).await);
            }
            describer.taken();
        }
        let Some(Ended::Written { new: Some(new), .. }) = asked.pop() else {
            panic!("nothing told");
        };
        assert!(!new.thing && !new.who, "it begins no thought");
        assert!(
            new.told().contains(&format!("30 s: {does}, 6\"")),
            "{}",
            new.told()
        );
    }

    /// Something is said while pictures wait: they go with the next look, however short a while ago the first of them came, and from then on each look goes by itself with the newest alone. Once it is told they gather again.
    #[tokio::test]
    async fn while_something_is_said_each_look_goes_by_itself() {
        for said_s in [16, 20, 28] {
            let answers = ["seen: A desk.", CUPS, "changed: no", "changed: no"];
            let (model, mut describer) = gatherer(&answers);
            let who = |_: u64| here(1);
            let asked = sits_by(&mut describer, 0..said_s, |_| 0, 12..90, who).await;
            assert_eq!(asked, [0]);
            describer.gathers(false);
            let end_s = said_s + 25;
            let asked = sits_by(&mut describer, said_s..end_s, |_| 0, 12..90, who).await;
            assert_eq!(asked, [said_s, said_s + 10, said_s + 20]);
            describer.gathers(true);
            // Only till the next look may go: where their hand was at the last one the desk is bare and still now, and that is a reason.
            let asked = sits_by(&mut describer, end_s..end_s + 5, |_| 0, 12..90, who).await;
            assert_eq!(asked, [0; 0]);
            let waits = |place: &Place| !place.waits.is_empty();
            assert!(describer.places.iter().any(waits), "they wait again");
            let all = model.asked.lock().unwrap();
            let pictures: Vec<_> = all.iter().map(|one| shown(one).0).collect();
            assert!(pictures[1] > 2, "{said_s} s: {pictures:?}");
            assert_eq!(pictures[2..], [2, 2], "{said_s} s");
        }
    }

    /// They shift, hold a thing up for three seconds, and speak once it is down again. It is in the question, though what waited first was from before another look might have gone.
    #[tokio::test]
    async fn a_thing_held_up_before_they_speak_is_looked_at() {
        let (model, mut describer) = gatherer(&["seen: A desk.", CUPS]);
        let who = |_: u64| here(1);
        let cups = |at_s: u64| usize::from((9..12).contains(&at_s));
        let asked = sits_by(&mut describer, 0..14, cups, 6..8, who).await;
        assert_eq!(asked, [0]);
        describer.gathers(false);
        let asked = sits_by(&mut describer, 14..16, cups, 6..8, who).await;
        assert_eq!(asked, [14]);
        assert!(model.asked.lock().unwrap()[1].contains(&busy(11, 1, false).data_url()));
    }

    /// In a talk a thought takes what was said several times a minute, and for a moment nothing is untold. A picture that began to wait in such a gap, less than 10 s behind the last look, no look by itself would have had: the next
    /// one has the newest alone, and the page that tells more.
    #[tokio::test]
    async fn a_short_gap_in_a_talk_changes_no_look() {
        let no = "changed: no";
        let (model, mut describer) = describer(&["seen: A desk.", no, no, no, no]);
        let who = |_: u64| here(1);
        let asked = sits_by(&mut describer, 0..23, |_| 0, 12..90, who).await;
        assert_eq!(asked, [0, 12, 22]);
        describer.gathers(true);
        let asked = sits_by(&mut describer, 23..32, |_| 0, 12..90, who).await;
        assert_eq!(asked, [0; 0]);
        let waits = |place: &Place| !place.waits.is_empty();
        assert!(describer.places.iter().any(waits), "one waits in the gap");
        describer.gathers(false);
        let asked = sits_by(&mut describer, 32..45, |_| 0, 12..90, who).await;
        assert_eq!(asked, [32, 42]);
        let all = model.asked.lock().unwrap();
        assert!(all[1..].iter().all(|one| shown(one) == (2, false)));
    }

    /// While it gathers no look is asked for a head that turns; a look that was wished for before is let go.
    #[tokio::test]
    async fn while_it_gathers_a_turned_head_has_no_look_of_its_own() {
        for (gathers, asked) in [(true, false), (false, true)] {
            let (_model, mut describer) = describer(&["seen: A desk.", "changed: no"]);
            describer.in_view(&faces(&[("v1", false)]));
            describer.turns(&faces(&[("v1", false)]), 0);
            assert!(describer.show(&frame(0, 1), 0, 1));
            ended(&mut describer).await;
            describer.turns(&faces(&[("v1", true)]), 3 * S);
            assert!(
                describer.turns(&faces(&[("v1", true)]), 4 * S),
                "how they look is asked"
            );
            describer.gathers(gathers);
            assert_eq!(describer.show(&frame(4 * S, 1), 4 * S, 4_000), asked);
        }
    }

    /// Somebody comes: the look goes at once, and what waited with it.
    #[tokio::test]
    async fn whoever_comes_takes_along_what_waits() {
        let (model, mut describer) = gatherer(&["seen: A desk.", CUPS]);
        let who = |at_s: u64| here(if at_s < 24 { 1 } else { 2 });
        let asked = sits_by(&mut describer, 0..34, |_| 0, 12..50, who).await;
        assert_eq!(asked, [0, 24]);
        assert_eq!(shown(&model.asked.lock().unwrap()[1]), (5, true));
    }

    /// Somebody who moves and then holds still has nothing looked at where they are, nor where they just were; a cup beside them has as it stands. Of whom the eyes have no place all counts.
    #[tokio::test]
    async fn somebody_who_holds_still_is_no_thing_that_stands_there() {
        // They lean from one side to the other at 20, and hold still; the cup stands at the left.
        let them = |at_s: u64| if at_s < 20 { 90 } else { 120 };
        let their = |at_s: u64| vec![[them(at_s) as f32 / 160.0, 0.6, 25.0 / 160.0, 0.4]];
        for (cup, known, asked_at) in [(false, true, 50), (true, true, 23), (false, false, 23)] {
            let (_model, mut describer) = gatherer(&["seen: Somebody.", CUP]);
            let mut asked = Vec::new();
            for at_s in 0..60 {
                let view = here(1);
                describer.in_view(&view);
                describer.turns(&view, at_s * S);
                describer.people_are_at(if known { their(at_s) } else { Vec::new() }, None);
                let picture = desk(at_s * S, 0, cup && at_s >= 20, Some(them(at_s)));
                if describer.show(&picture, at_s * S, at_s * 1_000) {
                    asked.push(at_s);
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            assert_eq!(asked, [0, asked_at], "a cup: {cup}, known where: {known}");
        }
    }

    /// What they asked it to wait for may come right before them, where nothing is a reason by itself: then it looks as soon as the picture is another one, and once nothing waits any more, no longer.
    #[tokio::test]
    async fn what_somebody_waits_for_is_looked_for_at_once() {
        for (waits, asked_at) in [(false, 50), (true, 20)] {
            let (_model, mut describer) = gatherer(&["seen: Somebody.", CUP]);
            describer.waits_for_something(waits);
            let mut asked = Vec::new();
            for at_s in 0..60 {
                let view = here(1);
                describer.in_view(&view);
                describer.turns(&view, at_s * S);
                // All of the picture is theirs.
                describer.people_are_at(vec![[0.0, 0.0, 1.0, 1.0]], None);
                let picture = desk(at_s * S, 0, at_s >= 20, Some(90));
                if describer.show(&picture, at_s * S, at_s * 1_000) {
                    asked.push(at_s);
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            assert_eq!(asked, [0, asked_at], "something waits: {waits}");
        }
    }

    /// Somebody looks down, and the eyes have neither their face nor their body any more: they are where they were, and only something beside them is a reason.
    #[tokio::test]
    async fn who_looks_down_is_still_where_they_were() {
        let them = |at_s: u64| if at_s < 20 { 90 } else { 100 };
        for (cup, asked_at) in [(false, 50), (true, 23)] {
            let (_model, mut describer) = gatherer(&["seen: Somebody.", CUP]);
            let mut asked = Vec::new();
            for at_s in 0..60 {
                let view = here(1);
                describer.in_view(&view);
                describer.turns(&view, at_s * S);
                // They were had for a moment before they moved, and in neither picture that is asked of.
                let boxes = if (5..10).contains(&at_s) {
                    vec![[0.5, 0.6, 0.3, 0.4]]
                } else {
                    Vec::new()
                };
                describer.people_are_at(boxes, None);
                let picture = desk(at_s * S, 0, cup && at_s >= 20, Some(them(at_s)));
                if describer.show(&picture, at_s * S, at_s * 1_000) {
                    asked.push(at_s);
                    ended(&mut describer).await;
                }
                describer.taken();
            }
            assert_eq!(asked, [0, asked_at], "a cup: {cup}");
        }
    }

    /// Where somebody was is kept only while they are here, for the way the head stood, and never behind a shut camera or a forget.
    #[test]
    fn where_somebody_was_goes_with_them() {
        let stands = |base_yaw: f64| {
            Some(Pose {
                base_yaw,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.0,
            })
        };
        let had = || {
            let (_model, mut describer) = gatherer(&[]);
            describer.in_view(&here(1));
            describer.people_are_at(vec![[0.5, 0.6, 0.3, 0.4]], stands(0.0));
            describer.people_are_at(Vec::new(), stands(0.0));
            assert_eq!(describer.boxes.len(), 1, "they only look down");
            describer
        };
        let mut describer = had();
        describer.in_view(&View {
            nobody_here: true,
            ..View::default()
        });
        assert!(describer.boxes.is_empty(), "gone");
        let mut describer = had();
        describer.people_are_at(Vec::new(), stands(1.0));
        assert!(describer.boxes.is_empty(), "the head has turned");
        let mut describer = had();
        describer.let_go();
        assert!(describer.boxes.is_empty(), "forgotten");
    }

    /// An arm comes to lie at the desk while the eyes have somebody else: that is no more in view, and yet it is asked of as soon as it lies still, and not half a minute later.
    #[tokio::test]
    async fn an_arm_at_the_desk_beside_somebody_else_is_looked_at() {
        let arm = "changed: yes\nthing: no\nwho: came, an arm in a grey sleeve\ndoing: no\nseen: An arm at the keys.";
        let (_model, mut describer) = gatherer(&["seen: A desk.", arm]);
        let mut asked = Vec::new();
        for at_s in 0..40 {
            let view = here(1);
            describer.in_view(&view);
            describer.turns(&view, at_s * S);
            let picture = desk(at_s * S, 0, false, (at_s >= 20).then_some(40));
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                let Ended::Written { new, .. } = ended(&mut describer).await else {
                    panic!("not written");
                };
                assert_eq!(new.is_some_and(|new| new.who), at_s > 0);
            }
            describer.taken();
        }
        assert_eq!(asked, [0, 23]);
    }

    /// A thing that came and went between two looks is told, though the newest picture shows nothing of it; and the day's page of the desk is of that one.
    #[tokio::test]
    async fn what_came_and_went_is_told() {
        let both = "20 s: same\n25 s: same\n50 s: same\nthing: 20 s: new, a cup; 25 s: gone, the cup\nwho: no\nseen: A desk.";
        let (model, mut describer) = gatherer(&["seen: A desk.", both]);
        let cups = |at_s: u64| usize::from((20..22).contains(&at_s));
        let mut asked = sits_by(&mut describer, 0..50, cups, 20..28, |_| here(1)).await;
        if describer.show(&busy(50, 0, false), 50 * S, 50_000) {
            asked.push(50);
        }
        assert_eq!(asked, [0, 50], "nothing stands there now");
        let Ended::Written { new: Some(new), .. } = ended(&mut describer).await else {
            panic!("it found nothing");
        };
        assert_eq!(new.what, "new, a cup; gone, the cup");
        assert_eq!(
            new.within_us,
            31 * S,
            "since it last knew the desk to be as it was"
        );
        assert_eq!(
            shown(&model.asked.lock().unwrap()[1]).0,
            4,
            "the cup beside the hand and the hand alone, and the desk as it is now only once"
        );
    }

    /// Whoever is known by name gives way to somebody else: what waited of the first goes by itself, and no picture of one beside one of the other.
    #[tokio::test]
    async fn what_waits_of_somebody_who_gave_way_goes_by_itself() {
        let (model, mut describer) = gatherer(&["seen: A desk.", CUPS, "seen: A desk.", NO]);
        let named = |who: &str| {
            let mut view = here(1);
            view.world["people"][0]["person"] = json!(who);
            view.world["people"][0]["face"]["n"] = json!(who.len());
            view
        };
        let cups = |at_s: u64| usize::from(at_s >= 25);
        let who = |at_s: u64| named(if at_s < 25 { "p1" } else { "person-2" });
        let asked = sits_by(&mut describer, 0..45, cups, 12..45, who).await;
        assert_eq!(asked, [0, 25, 35]);
        let questions = model.asked.lock().unwrap();
        assert_eq!(
            shown(&questions[1]),
            (4, true),
            "the older and the three that had waited"
        );
        assert_eq!(
            shown(&questions[2]),
            (1, false),
            "the other's desk is a place it meets"
        );
        let theirs = busy(35, 1, true);
        assert!(questions[2].contains(&theirs.data_url()));
    }

    /// The head has turned to another place: what waits of the first goes without a newer picture, and isn't held against the other place.
    #[tokio::test]
    async fn what_waits_of_a_place_it_has_left_goes_by_itself() {
        let (model, mut describer) = gatherer(&["seen: A desk.", "seen: A door.", CUP]);
        let pose = |yaw: f64| Pose {
            base_yaw: yaw,
            shoulder: 0.9,
            elbow: 0.8,
            head_roll: 0.0,
            head_pitch: -0.4,
        };
        let mut asked = Vec::new();
        for at_s in 0..70 {
            let view = here(1);
            describer.in_view(&view);
            describer.turns(&view, at_s * S);
            let mut picture = desk(at_s * S, 0, at_s >= 20, None);
            picture.pose = Some(pose(if at_s < 22 { 0.0 } else { 1.0 }));
            if describer.show(&picture, at_s * S, at_s * 1_000) {
                asked.push(at_s);
                ended(&mut describer).await;
            }
            describer.taken();
        }
        assert_eq!(asked, [0, 22, 50]);
        assert_eq!(shown(&model.asked.lock().unwrap()[2]), (2, false));
    }

    /// A question that fails loses none of them: they go along with the next.
    #[tokio::test]
    async fn what_waited_outlives_a_question_without_an_answer() {
        let (model, mut describer) = gatherer(&["seen: A desk.", "nothing of use", CUPS]);
        let asked = sits_by(&mut describer, 0..60, |_| 0, 12..60, |_| here(1)).await;
        assert_eq!(asked, [0, 42, 52]);
        let questions = model.asked.lock().unwrap();
        assert_eq!(shown(&questions[1]), (8, true));
        assert_eq!(shown(&questions[2]), (8, true));
    }

    /// With the camera shut none of them is left.
    #[tokio::test]
    async fn a_shut_camera_ends_what_waits() {
        let (model, mut describer) = gatherer(&["seen: A desk.", "seen: A desk and a cup."]);
        let cups = |_| 0;
        assert_eq!(
            sits_by(&mut describer, 0..30, cups, 12..60, |_| here(1)).await,
            [0]
        );
        describer.let_go();
        assert_eq!(
            sits_by(&mut describer, 30..40, cups, 12..60, |_| here(1)).await,
            [30]
        );
        assert_eq!(shown(&model.asked.lock().unwrap()[1]), (1, false));
    }
}
