//! The one place for the questions that wait for somebody's answer. Two kinds of them ([`For`]):
//! what the lamp asks before it does it, as it can't be undone or a word may have been misheard
//! (forgetting everything about them, [`crate::forget_me`], contract 0.297, and a skill that asks first, as
//! folding up to turn itself off does, contract 0.320); and what their agent asks at its work ("Shall I
//! send it?", contract 0.312).
//!
//! - **A question of the lamp's own** is open once any of it was heard, until they answered
//!   it or the talk it was asked in is over ([`crate::Mind::talk_over`]): an hour later a yes is to something
//!   else. **An agent's** is open once they were asked it, for as long as its work waits, and is theirs
//!   alone to answer who gave the work ([`crate::owed::may_answer`]).
//! - **With more than one open** a line can answer the one they were asked last. The one before waits its
//!   turn: it stays open, and the talk is told so ([`waits`]).
//! - **What a line is to it** the model is asked by itself ([`to_judge`]), beside the answer to that line,
//!   which so waits for nothing but this one word.
//! - **Words that may mean harm** are no answer to anything, and wait for nothing: they aren't judged, and
//!   what the lamp asked before them is over (Reviewer 1 on #12964, 26 Dec).
//! - **A yes to half of it is none.** What can't be undone, and what an agent asks, is compared with what
//!   they were told of it, by a question of its own once they said yes ([`all_told`]): with anything left out
//!   nothing is done, and they are asked again (0 of 20 such yeses were caught before it, core-loop-m2 on
//!   #12964, 26 Dec).
//! - **With their yes** to its own question the mind makes the call that asked; the agent's question takes
//!   any answer, word for word. The talk goes on from what came of it.
//!   It is never asked for the yes itself: with an answer to give and a function to choose besides, it said
//!   "I'll remember you" and called nothing (10 of 20, Bench M2 on #12964, 26 Dec), and took "Will you
//!   still know my name?" for a yes (5 of 20, core-loop-m2).
//!
//! **What the talk waits for** stands here too ([`Waits`], contract 0.388): in a game it is somebody's turn,
//! or it has to know something for what they asked. Nothing is done with their answer but by the talk itself,
//! which has all that was said, so it is no question of the kinds above. The thinking hasn't: it broke into
//! 17 of 70 such moments, 13 of them as it was their turn (Brain Loop's count, 26 Dec), and is told now.
use crate::for_me::quoted;
use crate::model::{A_WORD, Ask, Call, Model, Piece};
use crate::{Sayer, ago, clock};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// What waits for their answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    /// The mind's own call, as the model made it: made with their yes, and `on_no` with their no, if
    /// anything is done with one.
    Call { call: Call, on_no: Option<Call> },
    /// The skill has already begun. It needs an answer to finish this run.
    Begun(Call),
    /// Their agent at work `id`, with its question `word` ([`pai_msgs::TaskWork::asks`]): any answer goes
    /// to it.
    Work { id: u64, word: u64 },
}

/// Somebody was asked something, and it isn't answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub of: For,
    /// What they were asked, as it goes on from "You asked somebody".
    pub whether: String,
    /// What will be done with their yes, whole: they have to have been told all of it. None where a yes to
    /// the question is enough.
    pub will: Option<String>,
    /// Whose answer it waits for.
    pub whose: Whose,
    /// It is over once the lamp has said anything else: for what can't be undone, so that a yes a while
    /// later, to somebody else, is none (Stage on #12964).
    pub while_last: bool,
    /// The line the question answered, or the talk it was said in. None of an agent's.
    pub line: String,
    pub at_us: u64,
    /// When they were first asked it: what they were told of it since then counts.
    pub first_us: u64,
    /// The skill version this question covered. A later proposal can concern other files.
    pub skill_files: Option<String>,
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
    /// The words delivered in chat or confirmed by the voice. Empty for
    /// questions that only the voice's own lines can attest to.
    pub question: String,
    /// Some words played, but a yes would be too soon. A refusal still counts.
    pub partial: bool,
}

/// Whose answer counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whose {
    Anybody,
    /// Memory's id of them.
    Person(String),
    /// The number of their face ([`crate::Sayer::face_n`]): somebody the lamp doesn't know yet.
    Face(u64),
    /// The number the ears gave their voice, where no face was seen ([`crate::Line::voice`]).
    Voice(u64),
}

impl Whose {
    /// What they said of what `line` brought, `person` being who said it by memory's id as it came. None
    /// when none of it is theirs.
    pub fn words(
        &self,
        line: &crate::Line,
        person: Option<&str>,
        world: Option<&Value>,
    ) -> Option<String> {
        // Of the lines answered beside it nobody says here whose voice they were.
        if let Self::Voice(n) = self {
            let theirs = line.known_by_voice() == Some(*n);
            return theirs.then(|| line.words.clone());
        }
        let said: Vec<String> = crate::by_speaker(line, world)
            .into_iter()
            .filter(|(by, _)| self.is(by, world))
            .map(|(_, words)| words)
            .collect();
        match self {
            // Out of view by now, they were known as the line came.
            Self::Person(id) if said.is_empty() && person == Some(id) => Some(match line.face {
                Some(_) => line.said().theirs().words(),
                // Whose the others are that no face was seen saying, nobody can tell.
                None => line.words.clone(),
            }),
            _ => (!said.is_empty()).then(|| said.join("\n")),
        }
    }

    fn is(&self, by: &Sayer, world: Option<&Value>) -> bool {
        // Nobody saw who said it: with one person there it was them.
        let alone = || {
            let people = world.and_then(|world| world["people"].as_array());
            people.is_some_and(|people| people.len() == 1)
        };
        match self {
            Self::Anybody => true,
            Self::Person(id) => by.person.as_ref() == Some(id),
            Self::Face(n) if by.face.is_none() => alone() && world_has(world, *n),
            Self::Face(n) => by.face_n == Some(*n),
            Self::Voice(_) => false,
        }
    }

    /// What was said behind their yes in `line` and takes it back, whomever it was said to: `heard` is what the ears
    /// brought since. [`Self::words`] has only theirs, so whoever reads those finds a yes.
    pub fn no_behind(
        &self,
        line: &crate::Line,
        heard: Vec<crate::EarlierLine>,
        world: Option<&Value>,
    ) -> Option<No> {
        let by = |one: &crate::EarlierLine| Sayer::seen(one.face.as_deref(), world);
        let mut lines = line.said().pieces;
        // Out of view by now, they said the newest: that is what was read for theirs.
        let at = lines.iter().rposition(|one| self.is(&by(one), world));
        let at = at.unwrap_or(lines.len().saturating_sub(1));
        let mut behind = lines.split_off(at + 1);
        let yes = lines.pop()?;
        for one in heard {
            let known = one.line == yes.line || behind.iter().any(|had| had.line == one.line);
            if one.start_us > yes.start_us && !known {
                behind.push(one);
            }
        }
        let theirs = by(&yes);
        let anothers = |one: &crate::EarlierLine| {
            by(one).is(&theirs, world) == Some(false)
                || (one.known_by_voice().zip(yes.known_by_voice()))
                    .is_some_and(|(one, two)| one != two)
        };
        let noes = behind
            .iter()
            .filter(|one| crate::repair::takes_back(&one.words));
        noes.map(|one| match anothers(one) {
            true => No::Anothers,
            false => No::MayBeTheirs,
        })
        .max()
    }
}

/// A no behind a yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum No {
    /// Of somebody known to be another: it makes them think again, once, and can't forbid it (the PM, 28 Dec).
    Anothers,
    /// Theirs, or nobody can tell.
    MayBeTheirs,
}

/// The questions whose yes a no has held back, until the next yes is taken.
#[derive(Default)]
pub(crate) struct HeldBack(std::sync::Mutex<std::collections::VecDeque<Question>>);

/// The agent's question, or the lamp's own and whom it asked.
type Question = (Option<(u64, u64)>, String, Whose);

impl HeldBack {
    /// Whether their yes to `asked` waits, as `no` was said behind it.
    pub fn holds(&self, asked: &Asked, no: Option<No>) -> bool {
        let of = match asked.of {
            For::Work { id, word } => (Some((id, word)), String::new(), asked.whose.clone()),
            _ => (None, asked.whether.clone(), asked.whose.clone()),
        };
        let Ok(mut held) = self.0.lock() else {
            return no.is_some();
        };
        let before = held.contains(&of);
        held.retain(|one| *one != of);
        let holds = no == Some(No::MayBeTheirs) || no == Some(No::Anothers) && !before;
        if holds {
            held.push_back(of);
            while held.len() > crate::LINES_KEPT {
                held.pop_front();
            }
        }
        holds
    }

    /// The talk the lamp's own questions were asked in is over.
    pub fn talk_over(&self) {
        if let Ok(mut held) = self.0.lock() {
            held.retain(|(work, ..)| work.is_some());
        }
    }
}

fn world_has(world: Option<&Value>, n: u64) -> bool {
    let people = world.and_then(|world| world["people"].as_array());
    people.is_some_and(|people| people.iter().any(|one| one["face"]["n"] == n))
}

impl Asked {
    /// The question `word` of the agent at work `id`, which they were asked. Its number is the time the agent
    /// asked it.
    pub fn of_work(id: u64, word: u64, whose: Whose) -> Self {
        Self {
            of: For::Work { id, word },
            whether: String::new(),
            will: None,
            whose,
            while_last: false,
            line: String::new(),
            at_us: word,
            skill_files: None,
            first_us: word,
            said: true,
            partial: false,
            question: String::new(),
        }
    }

    /// The same, asked at `at_us` or after.
    pub fn from_us(self, at_us: u64) -> Self {
        let first_us = at_us;
        Self {
            at_us,
            first_us,
            ..self
        }
    }

    /// Repeated words may concern different things. In particular two versions
    /// of the same skill can ask for the same permissions.
    pub(crate) fn same_request(&self, other: &Asked) -> bool {
        self.whether == other.whether
            && self.whose == other.whose
            && self.skill_files == other.skill_files
            && std::mem::discriminant(&self.of) == std::mem::discriminant(&other.of)
            && match (self.call(), other.call()) {
                (Some(a), Some(b)) => a.name == b.name && a.args == b.args,
                _ => self.of == other.of,
            }
    }

    /// A chat message is its own receipt. For speech the newer occurrence
    /// takes the place of the older only once some of its words played.
    pub(crate) fn delivered(
        mut self,
        open: &mut Vec<Self>,
        receipt: Option<crate::aloud::Said>,
        words: &str,
    ) {
        let Some(heard) = receipt.and_then(|said| said.heard(words)) else {
            return;
        };
        self.partial = heard != words.trim();
        self.question = heard.to_owned();
        open.retain(|one| {
            if !self.same_request(one) {
                return true;
            }
            self.first_us = self.first_us.min(one.first_us);
            false
        });
        open.push(self);
    }

    /// The call that waits for their yes, if one does.
    pub fn call(&self) -> Option<&Call> {
        match &self.of {
            For::Call { call, .. } | For::Begun(call) => Some(call),
            For::Work { .. } => None,
        }
    }

    /// Whether the lamp's line `own` asks it.
    fn asked_in(&self, own: &crate::Own) -> bool {
        match self.of {
            // A talk of the lamp's own has its lines named by it and their number.
            For::Call { .. } | For::Begun(_) => (own.of.iter()).any(|of| {
                of.strip_prefix(self.line.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with("-s"))
            }),
            For::Work { id, word } => {
                let ask = format!("{id}-{word}-");
                own.of.iter().any(|of| {
                    of.strip_prefix("work-")
                        .and_then(|rest| rest.split_once('-'))
                        .is_some_and(|(_, occurrence)| occurrence.starts_with(&ask))
                })
            }
        }
    }

    /// When they were last asked it, by `own`, the lamp's last lines: an agent asks some time before there is
    /// a turn to say it in.
    pub(super) fn last_us(&self, own: &[crate::Own], now_us: u64, links: &Readbacks) -> u64 {
        let said = own
            .iter()
            .filter(|own| own.lamps() && !own.text.trim().is_empty() && links.belongs(self, own));
        let ago = said.map(|own| own.ago.as_micros()).min();
        let ago = ago.and_then(|ago| u64::try_from(ago).ok());
        ago.map_or(self.at_us, |ago| now_us.saturating_sub(ago))
    }

    pub fn interrupted(&self, own: &[crate::Own]) -> bool {
        !matches!(self.of, For::Work { .. })
            && own
                .iter()
                .any(|part| part.lamps() && part.cut && self.asked_in(part))
    }

    /// A cut with no known boundary is no evidence. An agent's separate readback
    /// tracks which parts of its request have been heard.
    pub fn stands(&self, own: &[crate::Own], now_us: u64) -> bool {
        if !matches!(self.of, For::Work { .. })
            && own
                .iter()
                .any(|part| part.lamps() && !known(part) && self.asked_in(part))
        {
            return false;
        }
        if self.while_last
            && let Some(last) = self.since(own, now_us).min_by_key(|own| own.ago)
        {
            return self.asked_in(last);
        }
        let mut since = self.since(own, now_us).peekable();
        // The words of a talk of the lamp's own are only the voice's to tell of.
        (since.peek().is_none() && !self.question.is_empty()) || since.any(|own| self.asked_in(own))
    }

    /// What they heard the lamp say last, which their next words answer. None when nobody knows.
    fn heard(&self, own: &[crate::Own], now_us: u64) -> Option<String> {
        match self.since(own, now_us).next() {
            Some(_) => heard_last(own, self.ago(now_us)),
            None => Some(self.question.clone()).filter(|asked| !asked.is_empty()),
        }
    }

    /// All they were told since they were first asked it, as far as anybody knows that they heard it.
    pub fn told(&self, own: &[crate::Own], now_us: u64) -> String {
        let first = Duration::from_micros(now_us.saturating_sub(self.first_us));
        let mut told = surely_heard(own, first);
        // A receipt for the words heard can precede the voice's line.
        if self.since(own, now_us).next().is_none() {
            told = format!("{told}\n{}", self.question);
        }
        told.trim().to_owned()
    }

    fn since<'a>(
        &self,
        own: &'a [crate::Own],
        now_us: u64,
    ) -> impl Iterator<Item = &'a crate::Own> {
        let ago = self.ago(now_us);
        own.iter()
            .filter(move |own| own.lamps() && own.ago < ago && !own.text.trim().is_empty())
    }

    pub fn ago(&self, now_us: u64) -> Duration {
        Duration::from_micros(now_us.saturating_sub(self.at_us))
    }
}

/// What a line was to the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Yes,
    /// A yes from before they were told all it is to: nothing is done with it, and they are asked again.
    TooSoon,
    /// A yes, and somebody said no behind it ([`Whose::no_behind`]).
    HeldBack,
    No,
    /// They put the question off.
    Later,
    /// They would agree only on their own terms.
    Conditional,
    /// They want it otherwise.
    Change,
    /// It wasn't one for a yes or a no, and they answered it.
    Answer,
    /// None of these or nobody could say: nothing is done, and it stays open.
    Other,
}

/// The voice names the decision's pieces and the line an answer was for.
/// A second telling can answer a clarification or an early yes. Keep their IDs for
/// the life of the question. The words and the cuts belong to the voice.
#[derive(Default)]
pub(super) struct Readbacks {
    store: String,
    lines: std::collections::BTreeMap<(u64, u64), std::collections::BTreeSet<String>>,
}

impl Readbacks {
    pub fn record(&mut self, task: u64, question: u64, line: &str) {
        self.lines
            .entry((task, question))
            .or_default()
            .insert(line.into());
    }

    pub fn keep_open(&mut self, now: &pai_msgs::TasksProgress) {
        if self.store != now.store_id {
            self.lines.clear();
            self.store.clone_from(&now.store_id);
        }
        self.lines.retain(|&(id, word), _| {
            now.tasks
                .iter()
                .any(|work| work.id == id && work.waits_with() == Some(word))
        });
    }

    /// Use the same voice pieces to choose which question was heard last
    /// and to check that the person heard all of that question.
    fn belongs(&self, asked: &Asked, part: &crate::Own) -> bool {
        if asked.asked_in(part) {
            return true;
        }
        let For::Work { id, word } = asked.of else {
            return false;
        };
        let lines = self.lines.get(&(id, word));
        let linked = |of: &String| {
            lines.is_some_and(|lines| {
                lines.contains(of)
                    || of
                        .rsplit_once("-s")
                        .is_some_and(|(line, n)| n.parse::<u32>().is_ok() && lines.contains(line))
            })
        };
        part.of.iter().any(linked)
    }

    /// Only parts of this question. Include a known prefix for the model, but
    /// the last fragment at a cut has no end to attest a whole address.
    pub fn heard(
        &self,
        asked: &Asked,
        own: &[crate::Own],
        now_us: u64,
        mut say: Vec<String>,
    ) -> (Vec<String>, String) {
        let For::Work { .. } = asked.of else {
            return (say, String::new());
        };
        let first = Duration::from_micros(now_us.saturating_sub(asked.first_us));
        let mut parts = Vec::new();
        for part in said_since(own, first) {
            if !known(part) || !self.belongs(asked, part) {
                continue;
            }
            let words = part.text.trim();
            let whole = if part.cut {
                words
                    .rsplit_once(char::is_whitespace)
                    .map_or("", |(before, _)| before)
            } else {
                words
            };
            for recipient in recipients(whole) {
                say.retain(|to| !to.eq_ignore_ascii_case(recipient));
            }
            parts.push(words);
        }
        (say, parts.join("\n"))
    }
}

/// Mailboxes are whole fields (the separators of pai-services' mail::address_ok),
/// independent of which recipients the agent gave. Keep signs in the local part.
fn recipients(words: &str) -> impl Iterator<Item = &str> {
    words
        .split(|c: char| !c.is_ascii_graphic() || "<>()[],;:\\\"".contains(c))
        .map(|field| field.trim_end_matches(['.', '?', '!']))
        .filter(|field| field.contains('@'))
}

/// The model was asked what a line is to a question.
pub struct Judging {
    pub pieces: mpsc::Receiver<Piece>,
    pub partial: bool,
    /// What of the question they have to have heard to the letter for a yes, and haven't
    /// ([`Readbacks::heard`]).
    pub missing: Vec<String>,
    /// What will be done with a yes, and what they were told of it.
    pub will: Option<(String, String)>,
    /// Of the last word of work that ended: whether it asks them anything ([`to_ask`]).
    pub asks: Option<mpsc::Receiver<Piece>>,
}

/// Whether an agent's last word asks them something. Most are reports: told as a question, "Your photos are
/// sorted" had "Thanks" for its answer, and 39 lines of 100 after such a job went to its agent (Reviewer 5 on
/// #12992, 26 Dec).
const ASKS_THEM: &str = include_str!("asks_them.md");

/// Asks whether the agent's last `word` needs an answer.
pub fn to_ask(word: &str) -> Ask {
    let word = word.trim().replace('"', "'");
    Ask::line(
        ASKS_THEM.trim_end(),
        &format!("It wrote: \"{word}\""),
        Vec::new(),
    )
    .of("whether the agent asks them", A_WORD)
}

/// Whether it does, by the pieces of [`to_ask`]. With no answer to that nothing is brought to it.
pub async fn asks_them(pieces: mpsc::Receiver<Piece>) -> bool {
    let word = crate::for_me::first_word_of(pieces).await;
    word.is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// What somebody's next line is to the question that waits for them. A question of its own, with nothing
/// else to do, and it goes by the last they heard of the lamp: a yes to something it asked since is none to
/// this (core-loop-m2 on #12964, 26 Dec; Builder 2b's words, 0.312).
pub(crate) const WHAT_THEY_SAID: &str = include_str!("they_said.md");

/// Asks what `words` are to what somebody was `asked`, who heard the lamp say `own` since. None when
/// nobody knows what they heard last: then nobody can say what a yes is to.
pub fn to_judge(asked: &Asked, own: &[crate::Own], words: &str, now_us: u64) -> Option<Ask> {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let heard = asked.heard(own, now_us)?;
    let told = format!(
        "The question: {}\nThey last heard you say: \"{}\"\nThey said next: \"{}\"",
        asked.whether,
        quoted(&heard),
        quoted(words)
    );
    Some(Ask::line(WHAT_THEY_SAID, &told, Vec::new()).of("what they said to a question", A_WORD))
}

/// The model's word for it, by the pieces of [`to_judge`].
pub async fn reply(pieces: mpsc::Receiver<Piece>) -> Reply {
    match crate::for_me::first_word_of(pieces).await {
        Ok(word) => match word.to_ascii_lowercase().as_str() {
            "yes" => Reply::Yes,
            "no" => Reply::No,
            "later" => Reply::Later,
            "conditional" => Reply::Conditional,
            "change" => Reply::Change,
            "answer" => Reply::Answer,
            _ => Reply::Other,
        },
        Err(why) => {
            eprintln!(
                "pai-mind: what they said to the question isn't known: {}",
                why.0
            );
            Reply::Other
        }
    }
}

/// Whether they were told all that will be done, once they said yes. A question of its own: asked together
/// with whether it was a yes, a yes to half a mail was taken each time (core-loop-m2's words and count).
const HEARD_ALL: &str = include_str!("heard_all.md");

/// Asks whether anything is in what `will` be done that they weren't `told`.
pub fn all_told(will: &str, told: &str) -> Ask {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let given = format!(
        "What will be done: \"{}\"\nWhat they were told: \"{}\"",
        quoted(will),
        quoted(told)
    );
    Ask::line(HEARD_ALL, &given, Vec::new()).of("whether they heard all", A_WORD)
}

/// What their yes is, by the pieces of [`all_told`]. With no answer to that nobody can say.
pub async fn yes_to_all(pieces: mpsc::Receiver<Piece>) -> Reply {
    match crate::for_me::first_word_of(pieces).await {
        Ok(word) if word.eq_ignore_ascii_case("no") => Reply::Yes,
        Ok(word) if word.eq_ignore_ascii_case("yes") => Reply::TooSoon,
        Ok(_) => Reply::Other,
        Err(why) => {
            eprintln!(
                "pai-mind: whether they were told all of it isn't known: {}",
                why.0
            );
            Reply::Other
        }
    }
}

/// The lamp's lines of its `own` that were `since` then and of which anything was heard, the newest last.
fn said_since(own: &[crate::Own], since: Duration) -> Vec<&crate::Own> {
    let mut said: Vec<_> = (own.iter())
        .filter(|own| own.lamps() && own.ago < since && !own.text.trim().is_empty())
        .collect();
    said.sort_by_key(|own| std::cmp::Reverse(own.ago));
    said
}

/// Whether how much of `own` was heard is known: cut short with nothing told of where, it isn't.
fn known(own: &crate::Own) -> bool {
    !own.cut || !own.unheard.is_empty()
}

/// The lamp's words they heard `since` then, by its lines `own`: none of a line nobody knows it of.
pub(crate) fn surely_heard(own: &[crate::Own], since: Duration) -> String {
    let said = said_since(own, since);
    let said = said.iter().filter(|own| known(own));
    let words: Vec<&str> = said.map(|own| own.text.trim()).collect();
    words.join("\n")
}

/// The last thing they heard the lamp say, by its lines `own`, if that was `since` then: all its lines
/// of the same answer or telling. With the last cut short and nothing told of where, nobody knows what
/// they heard last: none, never the one before it.
pub(crate) fn heard_last(own: &[crate::Own], since: Duration) -> Option<String> {
    let mut heard = said_since(own, since);
    let last = *heard.last().filter(|own| known(own))?;
    heard.retain(|own| *own == last || own.of.iter().any(|of| last.of.contains(of)));
    let words: Vec<&str> = heard.iter().map(|own| own.text.trim()).collect();
    Some(words.join(" "))
}

/// Beside a line, while the question is open. True whatever that line is: an answer made beside the
/// judging is said only when it was no yes.
pub fn note(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    let forget = |call: &Call| call.name == crate::forget_me::FORGET_ME;
    let more = match asked.call().is_some_and(forget) {
        true => crate::forget_me::MORE,
        false => "",
    };
    // A yes of somebody it can't tell is none to it, and may well be meant as one (Reviewer 6 on #12964).
    let or_whose = match asked.whose {
        Whose::Anybody => "",
        Whose::Person(_) | Whose::Face(_) | Whose::Voice(_) => {
            ", or you can't tell that it came from the one you asked, whose yes alone counts"
        }
    };
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}. A clear yes to that has it done \
         for you, and what came of it stands after their words. With nothing there, what they say now was \
         no yes{or_whose}, and that isn't done yet: they may ask you about it, want it otherwise, or let it go.{more})"
    )
}

/// Beside a line, of a question from before the one it can answer.
pub fn waits(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}, and then something else. That \
         first question isn't answered and nothing is done for it. What they say now isn't to that one. \
         Once the other is settled, ask it again.)"
    )
}

/// What the model is told of a skill's function that waits for a yes: to ask for it.
pub fn ask_first(whether: &str) -> Value {
    json!({"ok": false, "why": crate::tasks::ASK_FIRST,
        "next": format!("Nothing is done yet. If they asked something about it, answer that first. Ask \
                         them shortly {whether}. Then wait.")})
}

/// The same (`ask`), after a yes to less than all of it.
pub fn ask_again(mut ask: Value) -> Value {
    ask["their_yes"] =
        "They have just said yes, but you hadn't told them all of this yet. Nothing is done \
                        with that yes. Tell them what you had left out, and ask them again."
            .into();
    ask
}

/// Only the completed first step opens a question. An accepted, queued,
/// interrupted or unconfirmed run cannot collect a yes for a later fold.
pub fn ask_them(result: &mut Value, whether: &str) -> bool {
    if result["ok"] == true && result["state"] == "done" {
        result["next"] = format!(
            "Your arm is folded. Tell them so, and ask them shortly {whether}. Then wait. Keep power connected."
        ).into();
        return true;
    }
    result["next"] = match result["why"].as_str() {
        Some("body_unavailable_warned" | "not_confirmed_warned") =>
            "The skill already said it couldn't fold, asked them to keep their hands clear and warned that the arm could drop if power is lost. No question. If that was all, write only [quiet].",
        _ => "No confirmed fold. Keep power connected. Tell them to keep their hands clear because your arm could drop if you lose power. Do not ask about turning off or claim readiness.",
    }.into();
    false
}

/// The same (`ask`), after a yes with somebody's no behind it.
pub fn ask_after_a_no(mut ask: Value) -> Value {
    ask["their_yes"] = "They have just said yes, but right behind it somebody said no. Nothing is done with that yes. \
                        Tell them that somebody said no, and ask them again."
        .into();
    ask
}

/// What the model is told when it calls once more what their answer has let happen in this very
/// answer: what `came` of it then, which may be that it failed. With none yet, both calls are of one round.
pub fn once_only(came: Option<&Value>) -> Value {
    let Some(came) = came else {
        let mut told = crate::acts::not_taken("called_twice");
        told["next"] = "It is done once: what came of it stands with your other call.".into();
        return told;
    };
    let mut told = came.clone();
    told["again"] =
        "You called this already after their answer, and it isn't done a second time. This is \
                     what came of it."
            .into();
    told
}

/// The same function, as the model is given it: told that it asks them.
pub fn declared(mut function: Value) -> Value {
    let about = function["function"]["description"]
        .as_str()
        .unwrap_or_default();
    let about = format!(
        "{about} It begins at once. Wait for confirmation before asking anything. What they say to that is then done \
         for you."
    );
    function["function"]["description"] = about.into();
    function["function"]["parameters"]["properties"]["cancel"] = serde_json::json!({
        "type":"boolean",
        "description":"Only true if they take it back while you are folding, for example 'never mind'."
    });
    function
}

/// Whether what it waited for is over, by what was said since (`over`, `on`).
const OVER: &str = include_str!("waits_over.md");
/// What it waits for after an answer, with nothing open before it.
const NEW: &str = include_str!("waits_new.md");
/// The same with something open, which hasn't ended.
const STILL: &str = include_str!("waits_still.md");
/// How what it waits for goes on, as the model is asked for it and the thinking is told it.
const WAITING: &str = "You are waiting for";

/// What the talk waits for from somebody. After each answer said whole the model is asked, beside
/// everything else, so nobody waits for it. A game stays on over something else asked in between: that it is
/// over is a question of its own, as asked in one the game went with the first "what time is it?".
#[derive(Default)]
pub struct Waits {
    /// The model is asked: by the program ([`Self::begin`]), not by a mind of a test's.
    on: std::sync::atomic::AtomicBool,
    open: std::sync::Mutex<Open>,
    /// Its answers in their order: each question goes on from what the one before it found.
    in_turn: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
struct Wait {
    told: pai_msgs::TalkWait,
    /// What they said, and the words it asked for it with then.
    said: String,
    asked: String,
    /// When they last said something to the lamp and it was still open after that.
    last_us: u64,
    /// What was said to each other as it began, theirs and the lamp's. By the last words alone "Is it a
    /// bird?", "Yes!" was the game won: "think of an animal and I'll guess it" says what isn't found yet.
    began: (String, String),
    /// Whom it waits for: who said the line it answered so.
    from: Sayer,
    /// They are known, and nobody was here since they were last seen: whoever comes then may be anybody.
    left: bool,
}

#[derive(Default)]
struct Open {
    now: Option<Wait>,
    /// Nobody is here, or somebody else without the one it waits for ([`Waits::look`]).
    without_them: bool,
    /// How often all was let go: a question begun before that is closed, at the model too, and finds nothing any more.
    let_go: watch::Sender<u64>,
}

impl Waits {
    pub fn begin(&self) {
        self.on.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn asks(&self) -> bool {
        self.on.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn waits(&self) -> bool {
        (self.open.lock()).is_ok_and(|open| open.now.is_some())
    }

    /// What it waits for, as it is told.
    pub fn now(&self) -> Option<pai_msgs::TalkWait> {
        let open = self.open.lock().ok()?;
        let told = open.now.as_ref().filter(|_| !open.without_them);
        told.map(|wait| wait.told.clone())
    }

    /// The same with the lines it came of, as a question about it is told them: none while it isn't told either.
    pub(crate) fn open_since(&self, now_us: u64) -> Option<String> {
        let open = self.open.lock().ok()?;
        let wait = open.now.as_ref().filter(|_| !open.without_them)?;
        let since = ago(Duration::from_micros(now_us.saturating_sub(wait.last_us)));
        let (said, asked) = (quoted(&wait.said), quoted(&wait.asked));
        let (what, long) = (&wait.told.what, since.trim_end_matches(" ago"));
        Some(format!(
            "- {since}, they said: {said}\n- {since}, you said: {asked}\nThe lamp still waits for {what}, for {long} now."
        ))
    }

    /// Who is here now. While nobody is, or somebody else is known to be here without the one it waits for, it isn't
    /// told: it isn't their turn, and what the first one asked for is theirs to tell. It stands meanwhile: who went
    /// for a glass of water goes on with the game. After an empty room somebody known has to be seen again for it:
    /// a visitor nobody can tell from them isn't told what they asked for. Of somebody unknown nobody could ever say that
    /// they are back, so with an empty room it is over: whoever sat down 48 minutes later was waited for (Reviewer 1 on
    /// #13470, 2 Jan).
    pub fn look(&self, world: Option<&Value>) {
        let nobody = world.is_some_and(|world| world["here"]["someone"] == false);
        let Ok(mut open) = self.open.lock() else {
            return;
        };
        let open = &mut *open;
        let people = || {
            let people = world.and_then(|world| world["people"].as_array());
            people.into_iter().flatten().map(Sayer::in_view)
        };
        // Known only once they had spoken: from then on they can be seen to be back.
        if let Some(wait) = (open.now.as_mut()).filter(|wait| wait.from.person.is_none())
            && let Some(known) =
                people().find(|one| one.person.is_some() && wait.from.is(one, world) == Some(true))
        {
            wait.from.person = known.person;
        }
        if nobody && (open.now.as_ref()).is_some_and(|wait| wait.from.person.is_none()) {
            open.now = None;
        }
        let Some(wait) = &mut open.now else {
            return;
        };
        let same: Vec<Option<bool>> = (people()).map(|one| wait.from.is(&one, world)).collect();
        let there = same.contains(&Some(true));
        wait.left = !there && (wait.left || nobody);
        open.without_them = nobody || !there && (wait.left || same.contains(&Some(false)));
    }

    /// It waits for nobody any more: something was forgotten, or somebody is in need.
    pub fn let_go(&self) {
        if let Ok(mut open) = self.open.lock() {
            open.now = None;
            open.let_go.send_modify(|times| *times += 1);
        }
    }

    /// `from` said `they`, and the lamp answered `lamp`, whole. What was let go since this was called
    /// stays so, also where the question had to wait for the one before it.
    pub fn answered(
        self: Arc<Self>,
        model: Arc<dyn Model>,
        from: Sayer,
        they: String,
        lamp: String,
    ) -> impl Future<Output = ()> + Send {
        let let_go = self.open.lock().map(|open| open.let_go.subscribe()).ok();
        async move {
            let Some(mut let_go) = let_go else {
                return;
            };
            // As it stood when this was called: seen, and not yet changed.
            let ended = let_go.clone();
            let asked = async {
                let _in_turn = self.in_turn.lock().await;
                let Ok(before) = self.open.lock().map(|open| open.now.clone()) else {
                    return;
                };
                let now = waits_after(&*model, before, from, &they, &lamp).await;
                if let Ok(mut open) = self.open.lock()
                    && ended.has_changed().is_ok_and(|changed| !changed)
                {
                    // Whoever was answered was here: the one it waits for, unless they had left and another came.
                    open.without_them = now.as_ref().is_some_and(|wait| wait.left);
                    open.now = now;
                }
            };
            tokio::select! {
                biased;
                _ = let_go.changed() => {}
                () = asked => {}
            }
        }
    }
}

/// What it waits for after `from` said `they` and it `lamp`, with what it waited for `before`: that still, when nobody
/// can say.
async fn waits_after(
    model: &dyn Model,
    before: Option<Wait>,
    from: Sayer,
    they: &str,
    lamp: &str,
) -> Option<Wait> {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let (they, lamp) = (quoted(they), quoted(lamp));
    // Somebody nobody can tell from the one who left: it stays that one's.
    let left =
        (before.as_ref()).is_some_and(|wait| wait.left && wait.from.is(&from, None) != Some(true));
    let said = format!("They said: \"{they}\"\nYou said: \"{lamp}\"");
    let on = match &before {
        None => false,
        Some(Wait {
            told, asked, began, ..
        }) => {
            let opened = format!(
                "It began so:\nThey said: \"{}\"\nLamp said: \"{}\"\n\nNow:\n",
                began.0, began.1
            );
            let last = match *asked == began.1 {
                true => String::new(),
                false => format!("Lamp said: \"{asked}\"\n"),
            };
            let told = format!(
                "{opened}{last}So it was waiting for {}.\nThey said: \"{they}\"\nLamp said: \"{lamp}\"",
                told.what
            );
            let over =
                Ask::line(OVER, &told, Vec::new()).of("whether what it waits for is over", A_WORD);
            let word = crate::for_me::first_word_of(model.ask(over));
            let Ok(word) = word.await else {
                return before;
            };
            !word.eq_ignore_ascii_case("over")
        }
    };
    let (question, told) = match &before {
        None => (NEW, said),
        Some(Wait { told, began, .. }) if on => (
            STILL,
            format!(
                "It began so:\nThey said: \"{}\"\nYou said: \"{}\"\n\n{WAITING} {}.\n{said}",
                began.0, began.1, told.what
            ),
        ),
        Some(wait) => {
            let was = &wait.told.what;
            (
                NEW,
                format!("You were waiting for {was}, and that is over now.\n{said}"),
            )
        }
    };
    // Too long for `talk/state`, it is none in any case.
    let ask = Ask::line(question, &told, Vec::new()).of("what it waits for", 200);
    let Some(what) = whole_of(model.ask(ask)).await else {
        return before.filter(|_| on);
    };
    let what = what.strip_prefix(WAITING).unwrap_or(&what);
    let what = what.trim().trim_matches(['"', '.']).trim().to_owned();
    if what.is_empty() || what.to_ascii_lowercase().starts_with("nothing") {
        return None;
    }
    match before {
        // The same still, whatever was said in between, and by whom.
        Some(same) if on && same.told.what == what => Some(Wait {
            left,
            last_us: clock::now_us().max(1),
            ..same
        }),
        before => {
            let since_us = clock::now_us().max(1);
            let told = pai_msgs::TalkWait { what, since_us };
            // The next thing in the same game goes on from how that one began, and is theirs who left it.
            let left = on && left;
            let said = they.clone();
            let (began, from) = match before.filter(|_| on) {
                Some(wait) if left => (wait.began, wait.from),
                // A guess whose face wasn't seen is no sign that it is somebody else's turn by now.
                Some(wait) if wait.from.person.is_some() && wait.from.is(&from, None).is_none() => {
                    (wait.began, wait.from)
                }
                Some(wait) => (wait.began, from),
                None => ((they, lamp.clone()), from),
            };
            // Too long for `talk/state`, it would keep all of that from being said.
            told.check().is_ok().then_some(Wait {
                told,
                said,
                asked: lamp,
                last_us: since_us,
                began,
                from,
                left,
            })
        }
    }
}

/// All that `pieces` write, on one line; none of an answer that failed.
pub(crate) async fn whole_of(mut pieces: mpsc::Receiver<Piece>) -> Option<String> {
    let mut text = String::new();
    while let Some(piece) = pieces.recv().await {
        match piece {
            Piece::Text(more) => text.push_str(&more),
            Piece::Done => return Some(text.split_whitespace().collect::<Vec<_>>().join(" ")),
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game stays on over something else asked in between, and ends when the model says so; what was
    /// let go meanwhile stays so, also for a question that still had to wait for its turn.
    #[tokio::test]
    async fn what_the_talk_waits_for_stays_until_it_is_over_or_let_go() {
        use crate::model::{Scripted, Turn};
        let model = Scripted::new(
            [
                "You are waiting for their first guess.",
                "on",
                "their first guess",
                "over",
                "nothing",
                "their guess",
            ]
            .map(|word| Turn::says(&[word]))
            .into(),
        );
        let waits = Arc::new(Waits::default());
        let said = |they: &str, lamp: &str| {
            let (they, lamp) = (they.to_owned(), lamp.to_owned());
            (waits.clone()).answered(model.clone(), Sayer::default(), they, lamp)
        };
        let now = || waits.now();
        said("Think of an animal.", "Got one!").await;
        let first = now().unwrap();
        assert_eq!(first.what, "their first guess");
        said("What time is it?", "Ten past four.").await;
        assert_eq!(now(), Some(first), "since then, not since the time");
        // Asked about it, one is told the lines it came of, and for how long nobody has said anything.
        let open = |later_s: u64| waits.open_since(clock::now_us() + later_s * 1_000_000);
        let told = open(600).unwrap();
        assert!(told.starts_with(
            "- 10 min ago, they said: \"Think of an animal.\"\n- 10 min ago, you said: \"Got one!\"\n"
        ));
        assert!(told.ends_with("The lamp still waits for their first guess, for 10 min now."));
        let asked = model.asked();
        assert_eq!((asked[1].system.as_str(), asked.len()), (OVER, 3));
        // What it was waiting for is told by the words it was asked with, not by those in between.
        assert!(
            asked[1]
                .words
                .starts_with("It began so:\nThey said: \"Think of an animal.\"\nLamp said: \"Got one!\"\n\nNow:\nSo it was")
        );
        said("A penguin?", "Yes! You got it!").await;
        assert_eq!((now(), open(0)), (None, None));
        // Both answers were given before the forget, and neither question was asked yet.
        let (one, two) = (said("Another!", "Okay!"), said("Come on!", "Got one!"));
        waits.let_go();
        one.await;
        two.await;
        assert_eq!((now(), model.asked().len()), (None, 5));
        said("Again!", "Okay, go!").await;
        let before = now();
        assert!(before.is_some());
        // The model can't be asked, and says nothing of whether it is over: it stands.
        said("Hm?", "Go on!").await;
        assert_eq!(now(), before);
    }

    /// Ana's yes, and what is said behind it, answered with it or only heard. A word that takes it back holds it, whoever says
    /// it and to whom; one known to be another's only once.
    #[test]
    fn a_no_behind_a_yes_is_found_whomever_it_was_said_to() {
        let ana = "p-1a2b3c4d5e6f7a8b";
        let one = |n: u64, person: Value| json!({"person": person, "face": {"n": n, "ids": [format!("f{n}")]}});
        let world = json!({"people": [one(1, ana.into()), one(2, Value::Null)]});
        let said = |id: u64, words: &str, face: Option<&str>, voice: Option<u64>| crate::Line {
            face: face.map(str::to_owned),
            voice,
            // The voice 9 is only likely.
            sure: voice.map(|voice| if voice == 9 { 98 } else { 99 }),
            start_us: id,
            ..crate::tests::line(&format!("l-{id}"), words)
        };
        let yes = |id| said(id, "Yes, send it.", Some("f1"), Some(7));
        let no = |face, voice| said(2, "No, don't!", face, voice);
        let (theirs, anothers) = (Some(No::MayBeTheirs), Some(No::Anothers));
        for (what, lines, found) in [
            (
                "nobody can tell whose",
                vec![yes(1), no(None, None)],
                theirs,
            ),
            ("her voice", vec![yes(1), no(None, Some(7))], theirs),
            (
                "seen, to her friend",
                vec![yes(1), no(Some("f1"), None)],
                theirs,
            ),
            ("another voice", vec![yes(1), no(None, Some(8))], anothers),
            (
                "another voice, by a guess",
                vec![yes(1), no(None, Some(9))],
                theirs,
            ),
            ("another face", vec![yes(1), no(Some("f2"), None)], anothers),
            ("before her yes", vec![no(None, None), yes(3)], None),
            ("a yes again", vec![yes(1), no(None, None), yes(3)], None),
            (
                "nothing taken back",
                vec![yes(1), said(2, "The kettle is on.", None, None)],
                None,
            ),
            (
                "and more behind it",
                vec![yes(1), no(None, None), said(3, "Look, a bird.", None, None)],
                theirs,
            ),
        ] {
            let whose = Whose::Person(ana.into());
            // Heard, and not among what is answered: said to somebody else, or not settled yet.
            let last_yes = lines.iter().rposition(|one| one.words.starts_with("Yes"));
            let answered = lines[last_yes.unwrap()].clone();
            let heard: Vec<_> = lines.iter().map(crate::EarlierLine::of).collect();
            let behind = whose.no_behind(&answered, heard, Some(&world));
            assert_eq!(behind, found, "{what}, heard");
            let empty = json!({"people": []});
            let gone = whose.no_behind(
                &answered,
                vec![crate::EarlierLine::of(&no(None, None))],
                Some(&empty),
            );
            assert_eq!(
                gone.is_some(),
                answered.start_us < 2,
                "{what}, she is out of view"
            );
            // Her own later word is among those that are read, unless she says it to her friend.
            if what == "seen, to her friend" {
                continue;
            }
            let mut lines = lines;
            let mut line = lines.pop().unwrap();
            line.earlier = lines.iter().map(crate::EarlierLine::of).collect();
            let behind = whose.no_behind(&line, Vec::new(), Some(&world));
            assert_eq!(behind, found, "{what}, answered with it");
        }
    }

    /// A friend's no makes them think again and can't forbid it; their own holds as often as it is said. The next question
    /// begins without it.
    #[test]
    fn anothers_no_holds_a_yes_back_once() {
        let asked = |word| Asked {
            of: For::Work { id: 7, word },
            whether: String::new(),
            will: None,
            whose: Whose::Person("p-1a2b3c4d5e6f7a8b".into()),
            while_last: false,
            line: "l-1".into(),
            at_us: 1,
            first_us: 1,
            skill_files: None,
            said: true,
            question: String::new(),
            partial: false,
        };
        let held = HeldBack::default();
        for (word, no, holds) in [
            (5, Some(No::Anothers), true),
            (5, Some(No::Anothers), false),
            // Taken: a later one to the same is new again.
            (5, Some(No::Anothers), true),
            (6, Some(No::Anothers), true),
            (6, Some(No::MayBeTheirs), true),
            (6, Some(No::MayBeTheirs), true),
            (6, Some(No::Anothers), false),
            (8, None, false),
        ] {
            assert_eq!(held.holds(&asked(word), no), holds, "{word} {no:?}");
        }
    }

    /// Something is forgotten while the model is asked: the question is closed there, and finds nothing.
    #[tokio::test]
    async fn a_question_under_way_is_closed_as_all_is_let_go() {
        struct Asked(std::sync::Mutex<Option<mpsc::Sender<Piece>>>);
        impl Model for Asked {
            fn ask(&self, _ask: Ask) -> mpsc::Receiver<Piece> {
                let (tx, rx) = mpsc::channel(1);
                *self.0.lock().unwrap() = Some(tx);
                rx
            }
        }
        let model = Arc::new(Asked(std::sync::Mutex::default()));
        let waits = Arc::new(Waits::default());
        let (they, lamp) = ("Think of an animal.".into(), "Got one!".into());
        let asking = (waits.clone()).answered(model.clone(), Sayer::default(), they, lamp);
        let asking = tokio::spawn(asking);
        let within = Duration::from_secs(10);
        let asked = async {
            loop {
                if let Some(asked) = model.0.lock().unwrap().take() {
                    break asked;
                }
                tokio::task::yield_now().await;
            }
        };
        let asked = tokio::time::timeout(within, asked).await.unwrap();
        assert!(!asked.is_closed());
        waits.let_go();
        tokio::time::timeout(within, asked.closed()).await.unwrap();
        asking.await.unwrap();
        assert_eq!(waits.now(), None);
    }

    /// Ana's game isn't Ben's: with him alone there it isn't told, and it goes on once Ana is back.
    /// Whom nobody can tell apart is taken for the same.
    #[tokio::test]
    async fn what_it_waits_for_is_told_only_beside_the_one_it_waits_for() {
        use crate::model::{Scripted, Turn};
        let says = ["their next guess", "on", "a guess from them"];
        let model = Scripted::new(says.iter().map(|says| Turn::says(&[says])).collect());
        let (ana, ben) = ("p-1a2b3c4d5e6f7a8b", "p-2b3c4d5e6f7a8b1a");
        let one = |n: u64, person: Option<&str>| json!({"face": {"n": n}, "person": person});
        let from = Sayer::in_view(&one(1, Some(ana)));
        let waits = Arc::new(Waits::default());
        (waits.clone())
            .answered(
                model.clone(),
                from,
                "Think of a number.".into(),
                "Got one!".into(),
            )
            .await;
        let told = |people: Value| {
            waits.look(Some(&json!({"people": people})));
            waits.now().is_some()
        };
        assert!(told(json!([one(1, Some(ana))])));
        assert!(
            !told(json!([one(2, Some(ben))])),
            "Ben is there, and she isn't"
        );
        assert!(told(json!([one(2, Some(ben)), one(3, Some(ana))])), "both");
        assert!(told(json!([one(4, None)])), "nobody can tell");
        assert!(told(json!([])));
        waits.look(Some(&json!({"here": {"someone": false}, "people": []})));
        assert_eq!(waits.now(), None, "nobody is here");
        assert!(!told(json!([one(5, None)])), "it may be anybody");
        assert!(!told(json!([])), "and a voice alone too");
        // Whoever came asks something and is answered: the game goes on, and it is still hers.
        let visitor = Sayer::in_view(&one(5, None));
        (waits.clone())
            .answered(model, visitor, "What time is it?".into(), "Ten.".into())
            .await;
        assert_eq!(waits.now(), None, "nor once they were answered");
        assert!(!told(json!([one(5, None)])), "and after that");
        assert!(told(json!([one(5, Some(ana))])), "and she is back");
    }

    /// Somebody unknown, by a face or by a voice alone, and the room is empty: whoever comes next was never asked. While
    /// somebody is there it stands, also with no face to be seen.
    #[tokio::test]
    async fn what_somebody_unknown_was_asked_is_over_with_an_empty_room() {
        use crate::model::{Scripted, Turn};
        let face = json!({"face": {"n": 1}, "person": null});
        for from in [Sayer::in_view(&face), Sayer::default()] {
            let says = ["their next guess", "their first guess"];
            let model = Scripted::new(says.iter().map(|says| Turn::says(&[says])).collect());
            let waits = Arc::new(Waits::default());
            let asked = |from: Sayer| {
                let (they, lamp) = ("Think of a number.".into(), "Got one!".into());
                (waits.clone()).answered(model.clone(), from, they, lamp)
            };
            let here = |someone: bool, people: Value| {
                waits.look(Some(
                    &json!({"here": {"someone": someone}, "people": people}),
                ));
                waits.now().is_some()
            };
            asked(from.clone()).await;
            assert!(here(true, json!([])), "a voice beside it");
            assert!(!here(false, json!([])));
            assert!(!here(true, json!([{"face": {"n": 2}, "person": null}])));
            assert!(!waits.waits(), "and the next one begins with nothing open");
            asked(from).await;
            assert_eq!(model.asked()[1].system, NEW);
            assert!(!model.asked()[1].words.contains("waiting for"));
            assert!(here(true, json!([])));
        }
    }

    /// Ana is known only once she has asked for the game, or makes her next guess with her face turned away: it is hers all the
    /// same, and goes on once she is seen again after an empty room. A guess of somebody else's makes it theirs.
    #[tokio::test]
    async fn a_game_is_a_known_ones_also_when_one_guess_had_no_name() {
        use crate::model::{Scripted, Turn};
        let (ana, ben) = ("p-1a2b3c4d5e6f7a8b", "p-2a2b3c4d5e6f7a8b");
        let one = |n: u64, person: Value| json!({"face": {"n": n}, "person": person});
        let by = |n: u64, person: Value| Sayer::in_view(&one(n, person));
        for (what, first, seen, next, back, told) in [
            (
                "named later",
                by(1, Value::Null),
                one(1, ana.into()),
                None,
                one(3, ana.into()),
                true,
            ),
            (
                "a guess unseen",
                by(1, ana.into()),
                one(1, ana.into()),
                Some(Sayer::default()),
                one(3, ana.into()),
                true,
            ),
            (
                "a guess of Ben's",
                by(1, ana.into()),
                one(1, ana.into()),
                Some(by(2, ben.into())),
                one(3, ben.into()),
                true,
            ),
            (
                "and no longer Ana's",
                by(1, ana.into()),
                one(1, ana.into()),
                Some(by(2, ben.into())),
                one(3, ana.into()),
                false,
            ),
            (
                "another than Ana",
                by(1, ana.into()),
                one(1, ana.into()),
                Some(Sayer::default()),
                one(3, Value::Null),
                false,
            ),
        ] {
            let says = ["their first guess", "on", "their second guess"];
            let model = Scripted::new(says.iter().map(|says| Turn::says(&[says])).collect());
            let waits = Arc::new(Waits::default());
            let look = |someone: bool, people: Value| {
                waits.look(Some(
                    &json!({"here": {"someone": someone}, "people": people}),
                ));
                waits.now().is_some()
            };
            let said = |from: Sayer, they: &str| {
                let (they, lamp) = (they.to_owned(), "Go on!".to_owned());
                (waits.clone()).answered(model.clone(), from, they, lamp)
            };
            said(first, "Think of a number.").await;
            assert!(look(true, json!([seen])), "{what}");
            if let Some(next) = next {
                said(next, "Seven?").await;
            }
            assert!(!look(false, json!([])), "{what}: nobody is here");
            assert_eq!(look(true, json!([back])), told, "{what}");
        }
    }

    #[test]
    fn a_repeat_replaces_a_heard_question_only_when_it_plays() {
        use crate::aloud::Said;
        let first = crate::photo::asked(4, "a");
        let words = "May I remember you?";
        let mut open = Vec::new();
        first.clone().delivered(&mut open, Some(Said::Whole), words);
        let heard = open.clone();
        let later = crate::photo::asked(4, "b");
        for receipt in [
            None,
            Some(Said::Nothing),
            Some(Said::Unheard),
            Some(Said::Cut(Some(0))),
        ] {
            later.clone().delivered(&mut open, receipt, words);
            assert_eq!(open, heard);
        }
        later.delivered(&mut open, Some(Said::Cut(Some(5))), words);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].first_us, first.first_us);
        assert_eq!(open[0].line, "b");
        assert!(open[0].partial);
    }

    #[test]
    fn a_skill_question_keeps_its_own_files_even_when_the_next_one_has_the_same_words() {
        let ask = |digest: &str, line: &str| {
            let needs =
                serde_json::from_value(json!({"stands":"waiting","sha256":digest.repeat(32),
                "may":["uses the camera"]}))
                .unwrap();
            crate::skill_yes::asked("photo-booth", &needs, "ana", line)
        };
        let old = ask("ab", "d-1");
        let new = ask("cd", "d-2");
        assert!(!old.same_request(&new));
        assert!(old.same_request(&ask("ab", "d-3")));
        assert_eq!(old.skill_files, Some("ab".repeat(32)));
        assert_eq!(new.skill_files, Some("cd".repeat(32)));
    }

    fn own(ago: u64, text: &str, of: &str) -> crate::Own {
        crate::Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            unheard: String::new(),
        }
    }

    /// Only the last they heard is what they answer: the parts of one telling are one, a line nobody
    /// heard a word of is passed over, and one said since the question is another.
    #[test]
    fn what_they_heard_last_is_one_telling_of_the_lamps() {
        let own = |ago: u64, text: &str, of: &str| crate::Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            unheard: String::new(),
        };
        let since = Duration::from_secs(60);
        let mut lines = vec![
            own(90, "Good morning.", "m-1"),
            own(20, "It's to Ben.", "w-1"),
            own(18, "Shall I send it?", "w-1"),
        ];
        let last = |lines: &[crate::Own]| heard_last(lines, since);
        assert_eq!(last(&lines[..1]), None, "from before it was asked");
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        lines.push(own(5, "", "l-2"));
        lines[3].unheard = "Shall I dim the light?".to_owned();
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        lines.push(own(4, "Shall I dim the light?", "l-2"));
        assert_eq!(last(&lines).unwrap(), "Shall I dim the light?");
        let sure = |lines: &[crate::Own]| surely_heard(lines, since);
        assert!(sure(&lines).ends_with("Shall I dim the light?"));
        // Cut short with nothing told of where: not known, and never the question before it.
        lines[4].cut = true;
        assert_eq!(last(&lines), None);
        assert_eq!(sure(&lines), "It's to Ben.\nShall I send it?");
        // What was cut before it and said after all is told with it.
        lines.truncate(3);
        lines[1].cut = true;
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I send it?");
        // Told where, it is what they heard of it.
        (lines[2].cut, lines[2].text) = (true, "Shall I".to_owned());
        lines[2].unheard = "send it?".to_owned();
        assert_eq!(last(&lines).unwrap(), "It's to Ben. Shall I");
        // Cut, and said again whole: they heard the question.
        let mut again = vec![own(5, "Shall I dim the light?", "l-2")];
        again[0].cut = true;
        again.push(own(2, "Shall I dim it?", "l-2"));
        assert!(last(&again).unwrap().ends_with("Shall I dim it?"));
    }

    /// A yes is judged by the last they heard, and by nothing when nobody knows what that was.
    #[test]
    fn a_yes_is_judged_by_the_last_they_heard() {
        let now_us = 100_000_000;
        let asked = Asked {
            of: For::Call {
                call: Call {
                    id: "c-1".into(),
                    name: "prepare_to_unplug".into(),
                    args: json!({}),
                },
                on_no: None,
            },
            whether: "whether to turn yourself off".into(),
            will: None,
            whose: Whose::Anybody,
            while_last: false,
            line: "l-1".into(),
            at_us: now_us - 60_000_000,
            skill_files: None,
            first_us: now_us - 60_000_000,
            said: true,
            partial: false,
            question: "Shall I turn off?".into(),
        };
        let told =
            |own: &[crate::Own]| json!(to_judge(&asked, own, "Yes.", now_us).unwrap().messages);
        let before = own(90, "Good morning.", "m-1");
        let question = own(50, "Shall I turn off?", "l-1");
        let since = own(10, "Shall I dim the light?", "l-2");
        // A complete receipt already arrived, the line hasn't.
        let mut part = own(50, "Shall I", "l-1");
        part.cut = true;
        assert!(!asked.stands(std::slice::from_ref(&part), now_us));
        part.unheard = "turn off?".into();
        assert!(asked.stands(std::slice::from_ref(&part), now_us));
        let judged = told(&[part]).to_string();
        assert!(judged.contains("Shall I") && !judged.contains("Shall I turn off?"));
        assert!(asked.stands(std::slice::from_ref(&before), now_us));
        assert!(told(&[before]).to_string().contains("Shall I turn off?"));
        let mut both = [question, since];
        assert!(asked.stands(&both, now_us));
        let judged = told(&both).to_string();
        assert!(judged.contains("dim the light") && !judged.contains("Shall I turn off?"));
        assert!(judged.contains("whether to turn yourself off"));
        assert!(!asked.stands(&both[1..], now_us), "nobody heard it");
        // For good: over once the lamp said something else.
        let for_good = Asked {
            while_last: true,
            ..asked.clone()
        };
        assert!(for_good.stands(&both[..1], now_us) && !for_good.stands(&both, now_us));
        assert!(for_good.stands(&[], now_us), "not told of yet");
        both[1].cut = true;
        assert!(to_judge(&asked, &both, "Yes.", now_us).is_none());
        // Where one person's yes alone counts, it is told that it may not know whose this was.
        let theirs = Asked {
            whose: Whose::Person("ana".into()),
            ..asked.clone()
        };
        let whose = "whose yes alone counts";
        assert!(note(&theirs, now_us).contains(whose) && !note(&asked, now_us).contains(whose));
        // Said in a talk of its own, only the voice says that it was heard, and names it by the talk.
        let asked = Asked {
            question: String::new(),
            line: "d-7".into(),
            ..asked
        };
        assert!(!asked.stands(&[], now_us));
        assert!(asked.stands(&[own(5, "Shall I remember you?", "d-7-s2")], now_us));
        assert!(!asked.stands(&[own(5, "Shall I dim the light?", "d-71-s1")], now_us));
    }

    /// Only the words of whoever was asked are looked at.
    #[test]
    fn only_theirs_are_an_answer() {
        const LAN: u64 = 4;
        let line = |face: Option<&str>, words: &str, earlier| crate::Line {
            face: face.map(str::to_owned),
            earlier,
            ..crate::tests::line("l-1", words)
        };
        let one = |id: &str, n: u64| json!({"track": id, "face": {"n": n, "ids": [id]}});
        let alone = json!({"people": [one("f4", LAN)]});
        let both = json!({"people": [one("f4", LAN), one("f5", 5)]});
        let other = json!({"people": [one("f5", 5)]});
        // Asked by their voice, out of view: that voice answers, and no other, nor one without a number or with a face.
        for (voice, face, theirs) in [
            (Some(7), None, true),
            (Some(8), None, false),
            (None, None, false),
            (Some(7), Some("f4"), false),
        ] {
            let line = crate::Line {
                voice,
                sure: Some(99),
                face: face.map(str::to_owned),
                ..crate::tests::line("l-1", "tom@example.test")
            };
            let said = Whose::Voice(7).words(&line, None, None);
            assert_eq!(said.as_deref(), theirs.then_some("tom@example.test"));
            // Less than sure, or with nobody knowing how sure, it is nobody's yes: somebody new often has the number of whoever is
            // most like them.
            for sure in [Some(98), None] {
                let guess = crate::Line {
                    sure,
                    ..line.clone()
                };
                assert_eq!(Whose::Voice(7).words(&guess, None, None), None);
            }
        }
        let of = |line: &crate::Line, world| Whose::Face(LAN).words(line, None, Some(world));
        let before = crate::EarlierLine {
            line: "l-0".into(),
            words: "Yes, remember her.".into(),
            who: None,
            face: Some("f5".into()),
            called: pai_msgs::Called {
                open: true,
                why: None,
            },
            ended_us: None,
            start_us: 1,
            early: false,
            voice: None,
            sure: None,
        };
        let mine = line(Some("f4"), "No.", vec![before]);
        assert_eq!(of(&mine, &both).as_deref(), Some("No."));
        assert_eq!(of(&line(Some("f5"), "Yes!", vec![]), &both), None);
        assert_eq!(of(&line(None, "Yes!", vec![]), &both), None);
        assert_eq!(of(&line(None, "Yes!", vec![]), &other), None);
        assert_eq!(
            of(&line(None, "Yes!", vec![]), &alone).as_deref(),
            Some("Yes!")
        );
        let anybody = Whose::Anybody.words(&mine, None, Some(&both));
        assert_eq!(anybody.as_deref(), Some("Yes, remember her.\nNo."));
        let ana = Whose::Person("ana".into());
        assert_eq!(ana.words(&mine, Some("ana"), None).as_deref(), Some("No."));
        assert_eq!(ana.words(&mine, Some("ben"), None), None);

        // A forget is by memory's id. Each known person gets their own reply,
        // even when the last speaker is the other one.
        let (ana, ben) = ("p-00000000000000a1", "p-00000000000000b2");
        let mut known = both;
        known["people"][0]["person"] = json!(ana);
        known["people"][1]["person"] = json!(ben);
        let reply = |id: &str| Whose::Person(id.into()).words(&mine, Some(ana), Some(&known));
        assert_eq!(reply(ana).as_deref(), Some("No."));
        assert_eq!(reply(ben).as_deref(), Some("Yes, remember her."));
    }

    #[test]
    fn a_read_back_belongs_to_one_question_and_only_the_delivered_parts_count() {
        let mut links = Readbacks::default();
        links.record(7, 5, "d-1");
        links.record(7, 6, "d-10");
        links.record(8, 5, "d-2");
        let asked = Asked::of_work(7, 5, Whose::Anybody);
        let required = vec!["ana@example.test".to_owned(), "ben@example.test".to_owned()];
        let mut cut = own(4, "To ana@example.test and ben@example.test", "d-1-s1");
        cut.cut = true;
        cut.unheard = ".vn. Send it?".into();
        let mut lines = vec![
            own(12, "To ben@example.test", "d-1-s1"),
            own(8, "To ben@example.test", "d-2-s1"),
            own(6, "To ben@example.test", "d-10-s1"),
            cut,
        ];
        let read = |links: &Readbacks, lines: &[crate::Own]| {
            links.heard(&asked, lines, 10_000_000, required.clone())
        };
        let (missing, said) = read(&links, &lines);
        assert_eq!(missing, ["ben@example.test"]);
        assert_eq!(said, lines[3].text);
        lines[3].unheard.clear();
        assert_eq!(read(&links, &lines).0, required);
        lines[3].unheard = ".vn".into();
        // A follow-up answer to an early yes, in the voice's own words.
        lines.push(own(1, "Also to ben@example.test.", "l-1"));
        assert_eq!(read(&links, &lines).0, ["ben@example.test"]);
        links.record(7, 5, "l-1");
        assert!(read(&links, &lines).0.is_empty());
    }

    /// An address is heard whole or not at all, whatever sign it begins with, and however it is quoted.
    #[test]
    fn an_address_is_heard_as_it_stands() {
        let missing =
            |one: &str, heard: &str| !recipients(heard).any(|who| who.eq_ignore_ascii_case(one));
        for one in ["_ana@example.test", "+ana@example.test", "ana@example.test"] {
            for heard in [
                format!("It goes to {one}. Shall I send it?"),
                format!("To {}? Shall I?", one.to_uppercase()),
                format!("To \"{one}\" and '{one}', *{one}*, <{one}>"),
            ] {
                assert!(!missing(one, &heard), "{one} in {heard}");
            }
            for heard in [
                "To big.X.",
                "To X.vn.",
                "To bigX.",
                "To X-two.",
                "To big_X.",
                "To Ana.",
            ] {
                assert!(missing(one, &heard.replace('X', one)), "{one} in {heard}");
            }
        }
        assert!(missing("_ana@example.test", "To ana@example.test."));
        assert!(missing("ana@example.test", "To _ana@example.test."));
    }

    /// The last they were asked, by when it was said: an agent's question may have waited for its turn.
    #[test]
    fn two_questions_on_one_tick_follow_the_voices_order() {
        let a = Asked::of_work(7, 1, Whose::Anybody);
        let b = Asked::of_work(8, 1, Whose::Anybody);
        let mut links = Readbacks::default();
        links.record(7, 1, "d-a");
        links.record(8, 1, "d-b");
        let lines = [
            own(8, "Send to Ben?", "d-a-s1"),
            own(2, "Send to Amy?", "d-b-s1"),
        ];
        let last = |ask: &Asked, heard: &[crate::Own]| ask.last_us(heard, 20_000_000, &links);
        assert!(last(&a, &lines[..1]) > last(&b, &lines[..1]));
        assert!(last(&a, &lines) < last(&b, &lines));
    }

    #[test]
    fn an_agents_question_is_as_new_as_the_line_that_said_it() {
        let now_us = 100_000_000;
        let asked = Asked::of_work(7, 40_000_000, Whose::Anybody);
        assert_eq!(
            asked.last_us(&[], now_us, &Readbacks::default()),
            40_000_000
        );
        let lines = [
            own(30, "Shall I send it?", "work-01234567-7-40000000-41000000"),
            own(
                9,
                "Shall I send that one?",
                "work-01234567-17-40000000-91000000",
            ),
            own(5, "It's to Ben.", "l-2"),
        ];
        assert_eq!(
            asked.last_us(&lines, now_us, &Readbacks::default()),
            70_000_000
        );
        // With nothing the voice has told of, nobody knows what they heard.
        assert!(to_judge(&asked, &[], "Yes.", now_us).is_none());
    }

    /// All since they were first asked counts as told, and nothing they didn't hear. The question itself does
    /// before the voice has told of it.
    #[test]
    fn what_they_were_told_is_all_since_they_were_first_asked() {
        let now_us = 100_000_000;
        let mut asked = Asked::of_work(7, now_us - 20_000_000, Whose::Anybody);
        asked.first_us = now_us - 60_000_000;
        asked.question = "And your timers. Shall I?".into();
        let mut lines = vec![
            own(90, "Good morning.", "m-1"),
            own(50, "All you told me goes.", "l-1"),
        ];
        let told = |lines: &[crate::Own]| asked.told(lines, now_us);
        assert_eq!(
            told(&lines),
            "All you told me goes.\nAnd your timers. Shall I?"
        );
        lines.push(own(5, "And your timers.", "l-2"));
        assert_eq!(told(&lines), "All you told me goes.\nAnd your timers.");
        // Cut with nothing told of where.
        lines[2].cut = true;
        assert_eq!(told(&lines), "All you told me goes.");
        let given = all_told("Your \"timers\" go.", &told(&lines)).messages;
        let given = json!(given).to_string();
        assert!(given.contains("Your 'timers' go."), "{given}");
        assert!(given.contains("All you told me goes."), "{given}");
    }

    /// Only a clear word that nothing was left out makes it a yes.
    #[tokio::test]
    async fn a_yes_counts_once_nothing_was_left_out() {
        for (says, was) in [
            (vec!["No", "."], Reply::Yes),
            (vec!["yes"], Reply::TooSoon),
            (vec!["hm"], Reply::Other),
            (vec![], Reply::Other),
        ] {
            let model = crate::model::Scripted::new(vec![crate::model::Turn::says(&says)]);
            let ask = all_told("It goes.", "It goes.");
            assert_eq!(
                yes_to_all(crate::Model::ask(&*model, ask)).await,
                was,
                "{says:?}"
            );
        }
    }

    #[tokio::test]
    async fn what_is_none_of_the_words_leaves_it_open() {
        for (says, was) in [
            (vec!["yes"], Reply::Yes),
            (vec!["No", "."], Reply::No),
            (vec!["Change"], Reply::Change),
            (vec!["answer"], Reply::Answer),
            (vec!["later"], Reply::Later),
            (vec!["Conditional", "."], Reply::Conditional),
            (vec!["other"], Reply::Other),
            (vec![], Reply::Other),
        ] {
            let model = crate::model::Scripted::new(vec![crate::model::Turn::says(&says)]);
            let ask = Ask::line(WHAT_THEY_SAID, "", Vec::new());
            assert_eq!(
                reply(crate::Model::ask(&*model, ask)).await,
                was,
                "{says:?}"
            );
        }
    }
}
