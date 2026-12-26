//! The one place for the questions that wait for somebody's answer. Two kinds of them ([`For`]):
//! what the lamp asks before it does it, as it can't be undone or a word may have been misheard
//! (forgetting everything about them, [`crate::forget_me`], contract 0.297, and a skill that asks first, as
//! folding up to turn itself off does, contract 0.320); and what their agent asks at its work ("Shall I
//! send it?", contract 0.312).
//!
//! - **A question of the lamp's own** is open once it was said and any of it was heard, until they answered
//!   it or the talk it was asked in is over ([`crate::Mind::talk_over`]): an hour later a yes is to something
//!   else. **An agent's** is open once they were asked it, for as long as its work waits, and is theirs
//!   alone to answer who gave the work ([`crate::owed::answerer`]).
//! - **With more than one open** the model is asked of all of them at once, in the order they were asked
//!   ([`to_judge_each`]): "yes" is to the one they were asked last, "both" to each. Asked of each by itself it
//!   took a bare yes for the mail before it, 1 and 5 times in 15; at once 0 (Bench M2 on #12992, 27 Dec).
//!   What came of each is its own: whose yes counts, and whether they were told all of it. What isn't
//!   answered stays open, and the talk is told so ([`waits`]).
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
use crate::model::{Ask, Call, Model, Piece};
use crate::{Sayer, clock};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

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
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
}

/// Whose answer counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whose {
    Anybody,
    /// Memory's id of them.
    Person(String),
    /// The number of their face ([`crate::Sayer::face_n`]): somebody the lamp doesn't know yet.
    Face(u64),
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
        // Nobody saw who said it: with one person there it was them.
        let alone = || {
            let people = world.and_then(|world| world["people"].as_array());
            people.is_some_and(|people| people.len() == 1)
        };
        let theirs = |by: &crate::Sayer| match self {
            Self::Anybody => true,
            Self::Person(id) => by.person.as_ref() == Some(id),
            Self::Face(n) if by.face.is_none() => alone() && world_has(world, *n),
            Self::Face(n) => by.face_n == Some(*n),
        };
        let said: Vec<String> = crate::by_speaker(line, world)
            .into_iter()
            .filter(|(by, _)| theirs(by))
            .map(|(_, words)| words)
            .collect();
        match self {
            // Out of view by now, they were known as the line came.
            Self::Person(id) if said.is_empty() && person == Some(id) => Some(line.words.clone()),
            _ => (!said.is_empty()).then(|| said.join("\n")),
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
            first_us: word,
            said: true,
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
            // The talk's decision asked it, as [`Readbacks`] has it.
            For::Work { .. } => false,
        }
    }

    /// When they were last asked it, by `own`, the lamp's last lines: an agent asks some time before there is
    /// a turn to say it in, and `links` has which lines that was.
    pub(super) fn last_us(&self, own: &[crate::Own], now_us: u64, links: &Readbacks) -> u64 {
        let said = (own.iter())
            .filter(|own| own.lamps() && (self.asked_in(own) || links.asked_in(self, own)));
        let ago = said.map(|own| own.ago.as_micros()).min();
        let ago = ago.and_then(|ago| u64::try_from(ago).ok());
        ago.map_or(self.at_us, |ago| now_us.saturating_sub(ago))
    }

    /// Whether they heard any of it, by `own`, the lamp's last lines as the voice tells of them. Until it
    /// has, nobody was asked: the answer may still wait for its turn to be said.
    pub fn stands(&self, own: &[crate::Own], now_us: u64) -> bool {
        if self.while_last
            && let Some(last) = self.since(own, now_us).min_by_key(|own| own.ago)
        {
            return self.asked_in(last);
        }
        self.since(own, now_us).any(|own| self.asked_in(own))
    }

    /// What they heard the lamp say last, which their next words answer. None when nobody knows.
    fn heard(&self, own: &[crate::Own], now_us: u64) -> Option<String> {
        heard_last(own, self.ago(now_us))
    }

    /// All they were told since they were first asked it, as far as anybody knows that they heard it.
    pub fn told(&self, own: &[crate::Own], now_us: u64) -> String {
        let first = Duration::from_micros(now_us.saturating_sub(self.first_us));
        surely_heard(own, first)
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
#[derive(Clone, Default)]
pub(super) struct Readbacks {
    store: String,
    /// Of each question, by its work and its number, and whether that line was made to ask it.
    lines: BTreeMap<(u64, u64), BTreeMap<String, bool>>,
}

impl Readbacks {
    /// The decision `line` asks the question.
    pub fn asks(&mut self, task: u64, question: u64, line: &str) {
        let lines = self.lines.entry((task, question)).or_default();
        lines.insert(line.into(), true);
    }

    /// The answer to `line` may tell some of it.
    pub fn record(&mut self, task: u64, question: u64, line: &str) {
        let lines = self.lines.entry((task, question)).or_default();
        lines.entry(line.into()).or_default();
    }

    pub fn keep_open(&mut self, now: &pai_msgs::TasksProgress) {
        if self.store != now.store_id {
            self.lines.clear();
            self.store.clone_from(&now.store_id);
        }
        self.lines.retain(|&(id, word), _| {
            now.tasks
                .iter()
                .any(|work| work.id == id && work.asks == Some(word))
        });
    }

    /// Whether the lamp's line `own` is of a decision, or of an answer, that is linked to what was
    /// `asked`; and when it is, whether it was made to ask it.
    fn linked(&self, asked: &Asked, own: &crate::Own) -> Option<bool> {
        let For::Work { id, word } = asked.of else {
            return None;
        };
        let lines = self.lines.get(&(id, word))?;
        let of = own.of.iter().filter_map(|of| {
            // The voice names the pieces of a decision by it and their number.
            let piece = || {
                let (line, n) = of.rsplit_once("-s")?;
                n.parse::<u32>().ok().and_then(|_| lines.get(line))
            };
            lines.get(of).or_else(piece).copied()
        });
        of.max()
    }

    /// Whether the lamp's line `own` was made to ask what was `asked`.
    fn asked_in(&self, asked: &Asked, own: &crate::Own) -> bool {
        self.linked(asked, own) == Some(true)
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
        let first = Duration::from_micros(now_us.saturating_sub(asked.first_us));
        let mut parts = Vec::new();
        for part in said_since(own, first) {
            if !known(part) || self.linked(asked, part).is_none() {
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
    pub word: Word,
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
}

/// Whether it does, by the pieces of [`to_ask`]. With no answer to that nothing is brought to it.
pub async fn asks_them(pieces: mpsc::Receiver<Piece>) -> bool {
    let word = crate::for_me::first_word_of(pieces).await;
    word.is_ok_and(|word| word.eq_ignore_ascii_case("yes"))
}

/// Where the model's word for one question comes from.
pub enum Word {
    /// It was asked of this one alone ([`to_judge`]).
    Alone(mpsc::Receiver<Piece>),
    /// It was asked of several at once ([`to_judge_each`]), and this is the one at that place.
    Among(Arc<tokio::sync::Mutex<Each>>, usize),
}

/// The model's words for several questions, read by whoever comes first.
pub struct Each {
    pieces: Option<mpsc::Receiver<Piece>>,
    replies: Vec<Option<Reply>>,
}

impl Word {
    /// The places of `many` questions the model was asked of at once.
    pub fn among(pieces: mpsc::Receiver<Piece>, many: usize) -> Vec<Self> {
        let each = Arc::new(tokio::sync::Mutex::new(Each {
            pieces: Some(pieces),
            replies: vec![None; many],
        }));
        (0..many).map(|at| Self::Among(each.clone(), at)).collect()
    }

    /// What the model said of this one.
    pub async fn reply(self) -> Reply {
        let (each, at) = match self {
            Self::Alone(pieces) => return reply(pieces).await,
            Self::Among(each, at) => (each, at),
        };
        let mut each = each.lock().await;
        if let Some(pieces) = each.pieces.take() {
            match whole_of(pieces).await {
                Some(text) => read_each(&text, &mut each.replies),
                None => eprintln!("pai-mind: what they said to the questions isn't known"),
            }
        }
        each.replies[at].unwrap_or(Reply::Other)
    }
}

/// Reads the word that stands behind each question's number, "1 other 2 yes", into its place of `replies`.
/// One with none, or with two that differ, stays open: nothing is done on a guess.
fn read_each(text: &str, replies: &mut [Option<Reply>]) {
    let mut number = None;
    for word in text.split_whitespace() {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        if word.is_empty() {
            continue;
        }
        if let Ok(is) = word.parse::<usize>() {
            number = Some(is);
            continue;
        }
        let at = number.take().and_then(|number| number.checked_sub(1));
        let Some(place) = at.and_then(|at| replies.get_mut(at)) else {
            continue;
        };
        let said = reply_of(word);
        *place = Some(match *place {
            Some(before) if before != said => Reply::Other,
            _ => said,
        });
    }
}

fn reply_of(word: &str) -> Reply {
    match word.to_ascii_lowercase().as_str() {
        "yes" => Reply::Yes,
        "no" => Reply::No,
        "later" => Reply::Later,
        "conditional" => Reply::Conditional,
        "change" => Reply::Change,
        "answer" => Reply::Answer,
        _ => Reply::Other,
    }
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
    Some(Ask::line(WHAT_THEY_SAID, &told, Vec::new()))
}

/// The same of several questions at once, Bench M2's words (#12992, 27 Dec): what an answer can be is as for
/// one, but for "other".
const WHAT_THEY_SAID_TO_EACH: &str = include_str!("they_said_each.md");

/// Asks what `words` are to each of `asked`, which stand in the order they were asked. None as [`to_judge`]:
/// they answer what they heard last, whichever question it was.
pub fn to_judge_each(
    asked: &[&Asked],
    own: &[crate::Own],
    words: &str,
    now_us: u64,
) -> Option<Ask> {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let heard = asked.last()?.heard(own, now_us)?;
    let questions: String = (asked.iter().enumerate())
        .map(|(at, asked)| format!("\n{}. {}", at + 1, asked.whether))
        .collect();
    let kinds: Vec<&str> = (WHAT_THEY_SAID.lines())
        .filter(|line| line.starts_with("- ") && !line.starts_with("- other:"))
        .collect();
    let system = WHAT_THEY_SAID_TO_EACH.replace("{kinds}", &kinds.join("\n"));
    let told = format!(
        "The questions:{questions}\nThey last heard you say: \"{}\"\nThey said next: \"{}\"",
        quoted(&heard),
        quoted(words)
    );
    Some(Ask::line(&system, &told, Vec::new()))
}

/// The model's word for it, by the pieces of [`to_judge`].
pub async fn reply(pieces: mpsc::Receiver<Piece>) -> Reply {
    match crate::for_me::first_word_of(pieces).await {
        Ok(word) => reply_of(&word),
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
    Ask::line(HEARD_ALL, &given, Vec::new())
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
        Whose::Person(_) | Whose::Face(_) => {
            ", or you can't tell that it came from the one you asked, whose yes alone counts"
        }
    };
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}. A clear yes to that has it done \
         for you, and what came of it stands after their words. With nothing there, what they say now was \
         no yes{or_whose}, and that isn't done yet: they may ask you about it, want it otherwise, or let it go.{more})"
    )
}

/// Beside a line, of a question from before the one they were asked last.
pub fn waits(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    format!(
        "(For you to know, not to answer: {ago} you asked them {whether}, and then something else. A clear \
         yes to that first question has it done for you, and what came of it stands after their words. With \
         nothing there it isn't answered and nothing is done for it. Once the other is settled, ask it again.)"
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

/// What came of a skill's run (`began`), with what the person is asked now that it has begun.
pub fn ask_them(mut began: Value, whether: &str) -> Value {
    // One that waits for another act hasn't begun yet.
    let begun = match began["state"] == crate::outcomes::NOT_BEGUN {
        true => "It hasn't begun yet",
        false => {
            began["state"] = "started".into();
            "It has begun, and only that"
        }
    };
    began["next"] =
        format!("{begun}. Tell them so, and ask them shortly {whether}. Then wait.").into();
    began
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
        "{about} It begins at once, and you are told what to ask them. What they say to that is then done \
         for you."
    );
    function["function"]["description"] = about.into();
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
    /// The words it asked for it with.
    asked: String,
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
    /// How often all was let go: a question begun before that finds nothing any more.
    let_go: u64,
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

    /// Who is here now. While nobody is, or somebody else is known to be here without the one it waits for, it isn't
    /// told: it isn't their turn, and what the first one asked for is theirs to tell. It stands meanwhile: who went
    /// for a glass of water goes on with the game. After an empty room somebody known has to be seen again for it:
    /// a visitor nobody can tell from them isn't told what they asked for.
    pub fn look(&self, world: Option<&Value>) {
        let nobody = world.is_some_and(|world| world["here"]["someone"] == false);
        let Ok(mut open) = self.open.lock() else {
            return;
        };
        let open = &mut *open;
        let Some(wait) = &mut open.now else {
            return;
        };
        let people = world.and_then(|world| world["people"].as_array());
        let same: Vec<Option<bool>> = (people.into_iter().flatten())
            .map(|one| wait.from.is(&Sayer::in_view(one), world))
            .collect();
        let there = same.contains(&Some(true));
        wait.left = !there && (wait.left || nobody && wait.from.person.is_some());
        open.without_them = nobody || !there && (wait.left || same.contains(&Some(false)));
    }

    /// It waits for nobody any more: something was forgotten, or somebody is in need.
    pub fn let_go(&self) {
        if let Ok(mut open) = self.open.lock() {
            open.now = None;
            open.let_go += 1;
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
        let let_go = self.open.lock().map(|open| open.let_go).ok();
        async move {
            let _in_turn = self.in_turn.lock().await;
            let Some(Ok(before)) = let_go.map(|let_go| self.since(let_go)) else {
                return;
            };
            let now = waits_after(&*model, before, from, &they, &lamp).await;
            if let Ok(mut open) = self.open.lock()
                && Some(open.let_go) == let_go
            {
                // Whoever was answered was here: the one it waits for, unless they had left and another came.
                open.without_them = now.as_ref().is_some_and(|wait| wait.left);
                open.now = now;
            }
        }
    }

    /// What it waits for, when nothing was let go since `let_go`.
    fn since(&self, let_go: u64) -> Result<Option<Wait>, ()> {
        let open = self.open.lock().map_err(|_| ())?;
        (open.let_go == let_go).then(|| open.now.clone()).ok_or(())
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
            let word = crate::for_me::first_word_of(model.ask(Ask::line(OVER, &told, Vec::new())));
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
    let Some(what) = whole_of(model.ask(Ask::line(question, &told, Vec::new()))).await else {
        return before.filter(|_| on);
    };
    let what = what.strip_prefix(WAITING).unwrap_or(&what);
    let what = what.trim().trim_matches(['"', '.']).trim().to_owned();
    if what.is_empty() || what.to_ascii_lowercase().starts_with("nothing") {
        return None;
    }
    match before {
        // The same still, whatever was said in between, and by whom.
        Some(same) if on && same.told.what == what => Some(Wait { left, ..same }),
        before => {
            let since_us = clock::now_us().max(1);
            let told = pai_msgs::TalkWait { what, since_us };
            // The next thing in the same game goes on from how that one began, and is theirs who left it.
            let left = on && left;
            let (began, from) = match before.filter(|_| on) {
                Some(wait) if left => (wait.began, wait.from),
                Some(wait) => (wait.began, from),
                None => ((they, lamp.clone()), from),
            };
            // Too long for `talk/state`, it would keep all of that from being said.
            told.check().is_ok().then_some(Wait {
                told,
                asked: lamp,
                began,
                from,
                left,
            })
        }
    }
}

/// All that `pieces` write, on one line; none of an answer that failed.
async fn whole_of(mut pieces: mpsc::Receiver<Piece>) -> Option<String> {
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
        let asked = model.asked();
        assert_eq!((asked[1].system.as_str(), asked.len()), (OVER, 3));
        // What it was waiting for is told by the words it was asked with, not by those in between.
        assert!(
            asked[1]
                .words
                .starts_with("It began so:\nThey said: \"Think of an animal.\"\nLamp said: \"Got one!\"\n\nNow:\nSo it was")
        );
        said("A penguin?", "Yes! You got it!").await;
        assert_eq!(now(), None);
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
            first_us: now_us - 60_000_000,
            said: true,
        };
        let told =
            |own: &[crate::Own]| json!(to_judge(&asked, own, "Yes.", now_us).unwrap().messages);
        let before = own(90, "Good morning.", "m-1");
        let question = own(50, "Shall I turn off?", "l-1");
        let since = own(10, "Shall I dim the light?", "l-2");
        // The voice hasn't told of it yet: it may still wait to be said.
        assert!(!asked.stands(std::slice::from_ref(&before), now_us));
        assert!(to_judge(&asked, &[before], "Yes.", now_us).is_none());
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
        assert!(!for_good.stands(&[], now_us), "not told of yet");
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
            start_us: 1,
            early: false,
            voice: None,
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
    fn an_agents_question_is_as_new_as_the_line_that_said_it() {
        let now_us = 100_000_000;
        let asked = Asked::of_work(7, 40_000_000, Whose::Anybody);
        let mut links = Readbacks::default();
        links.asks(7, 40_000_000, "d-1");
        links.asks(17, 40_000_000, "d-11");
        assert_eq!(asked.last_us(&[], now_us, &links), 40_000_000);
        let lines = [
            own(30, "Shall I send it?", "d-1-s1"),
            own(9, "Shall I send that one?", "d-11-s1"),
            own(5, "It's to Ben.", "l-2"),
        ];
        assert_eq!(asked.last_us(&lines, now_us, &links), 70_000_000);
        // What an answer told of it since counts as told, and didn't ask it again.
        links.record(7, 40_000_000, "l-2");
        assert_eq!(asked.last_us(&lines, now_us, &links), 70_000_000);
        links.record(7, 40_000_000, "d-1");
        assert_eq!(asked.last_us(&lines, now_us, &links), 70_000_000);
        // With nothing the voice has told of, nobody knows what they heard.
        assert!(to_judge(&asked, &[], "Yes.", now_us).is_none());
    }

    /// All since they were first asked counts as told, and nothing they didn't hear, nor what the voice
    /// hasn't told of yet.
    #[test]
    fn what_they_were_told_is_all_since_they_were_first_asked() {
        let now_us = 100_000_000;
        let mut asked = Asked::of_work(7, now_us - 20_000_000, Whose::Anybody);
        asked.first_us = now_us - 60_000_000;
        let mut lines = vec![
            own(90, "Good morning.", "m-1"),
            own(50, "All you told me goes.", "l-1"),
        ];
        let told = |lines: &[crate::Own]| asked.told(lines, now_us);
        assert_eq!(told(&lines), "All you told me goes.");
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

    /// Of several questions each has the line with its number. One with none, or with two that differ, is
    /// left open, and so is all of an answer that never came.
    #[tokio::test]
    async fn each_question_has_the_word_with_its_number() {
        use Reply::{Answer, Conditional, Later, No, Other, Yes};
        for (says, was) in [
            (vec!["1 oth", "er\n2 y", "es"], [Other, Yes]),
            (vec!["1. Yes.\n2: no\n"], [Yes, No]),
            (vec!["- 2 answer\n- 1 yes"], [Yes, Answer]),
            (vec!["1 yes\n1 no\n2 yes"], [Other, Yes]),
            (vec!["yes\n2 yes\n3 yes\n0 yes"], [Other, Yes]),
            (vec!["1 later\n2"], [Later, Other]),
            (vec!["1 yes\n2 conditional"], [Yes, Conditional]),
            (vec![], [Other, Other]),
        ] {
            let model = crate::model::Scripted::new(vec![crate::model::Turn::says(&says)]);
            let pieces = crate::Model::ask(&*model, Ask::line("", "", Vec::new()));
            // Whoever comes first reads for both.
            let [first, second] = <[Word; 2]>::try_from(Word::among(pieces, 2)).ok().unwrap();
            let second = second.reply().await;
            assert_eq!([first.reply().await, second], was, "{says:?}");
        }
    }

    /// What an answer can be is told in one place: asked of several, only "other" has words of its own.
    #[test]
    fn several_questions_are_judged_by_the_words_for_one() {
        let now_us = 100_000_000;
        let mut mail = Asked::of_work(7, now_us - 60_000_000, Whose::Anybody);
        mail.whether = "\"Shall I send it?\"".into();
        let mut off = mail.clone();
        off.whether = "whether to turn yourself off".into();
        let heard = [own(10, "Shall I turn off?", "l-1")];
        let ask = to_judge_each(&[&mail, &off], &heard, "Yes, \"both\".", now_us).unwrap();
        let system = ask.messages[0]["content"].as_str().unwrap();
        for kind in [
            "- yes: ",
            "- no: ",
            "- change: ",
            "- answer: ",
            "- later: ",
            "- conditional: ",
            "- other: ",
        ] {
            assert_eq!(system.matches(kind).count(), 1, "{kind}");
        }
        assert!(!system.contains("{kinds}"));
        assert_eq!(
            ask.messages[1]["content"],
            "The questions:\n1. \"Shall I send it?\"\n2. whether to turn yourself off\n\
             They last heard you say: \"Shall I turn off?\"\nThey said next: \"Yes, 'both'.\""
        );
        assert!(to_judge_each(&[&mail, &off], &[], "Yes.", now_us).is_none());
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
