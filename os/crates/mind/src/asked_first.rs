//! What the lamp asks a person before it does it, as it can't be undone or a word may have been
//! misheard: forgetting everything about them ([`crate::forget_me`], contract 0.297), and a skill that
//! asks first, as folding up to turn itself off does (contract 0.320).
//!
//! - **The question** is open once it was said and any of it was heard, until they answered it or the talk
//!   it was asked in is over ([`crate::Mind::talk_over`]): an hour later a yes is to something else.
//! - **Whether a line answers it** the model is asked by itself ([`to_judge`]), beside the answer to that
//!   line, which so waits for nothing but this one word.
//! - **Words that may mean harm** are no answer to it, and wait for nothing: they aren't judged, and what
//!   was open before them is over (Reviewer 1 on #12964, 26 Dec).
//! - **With their yes** the mind makes the call that asked, and the answer goes on from what came of it.
//!   The talk is never asked for the yes: with an answer to give and a function to choose besides, it said
//!   "I'll remember you" and called nothing (10 of 20, Bench M2 on #12964, 26 Dec), and took "Will you
//!   still know my name?" for a yes (5 of 20, core-loop-m2).
use crate::model::{Ask, Call, Piece};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;

/// Somebody was asked for their yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The call that waits for it, as the model made it.
    pub call: Call,
    /// What is done with a no, if anything is.
    pub on_no: Option<Call>,
    /// What they were asked, as it goes on from "You asked somebody".
    pub whether: String,
    /// Whose yes it waits for.
    pub whose: Whose,
    /// It is over once the lamp has said anything else: for what can't be undone, so that a yes a while
    /// later, to somebody else, is none (Stage on #12964).
    pub while_last: bool,
    /// The line the question answered, or the talk it was said in.
    pub line: String,
    pub at_us: u64,
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
    /// The words it asked with.
    pub question: String,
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
    /// Whether they heard any of it, by `own`, the lamp's last lines. None since then, and the voice hasn't
    /// told of them yet.
    pub fn stands(&self, own: &[crate::Own], now_us: u64) -> bool {
        if self.while_last
            && let Some(last) = self.since(own, now_us).min_by_key(|own| own.ago)
        {
            return self.said_in(last);
        }
        let mut since = self.since(own, now_us).peekable();
        // The words of a talk of the lamp's own are only the voice's to tell of.
        (since.peek().is_none() && !self.question.is_empty()) || since.any(|own| self.said_in(own))
    }

    /// Whether `own` is of the answer or the talk that asked. A talk's lines are named by it and their
    /// number.
    fn said_in(&self, own: &crate::Own) -> bool {
        let part = |of: &String| {
            of.strip_prefix(self.line.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with("-s"))
        };
        own.of.iter().any(part)
    }

    /// What they heard the lamp say last, which their next words answer. None when nobody knows.
    fn heard(&self, own: &[crate::Own], now_us: u64) -> Option<String> {
        match self.since(own, now_us).next() {
            Some(_) => heard_last(own, self.ago(now_us)),
            None => Some(self.question.clone()),
        }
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

    fn ago(&self, now_us: u64) -> Duration {
        Duration::from_micros(now_us.saturating_sub(self.at_us))
    }
}

/// What a line was to the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Yes,
    No,
    /// Neither, or nobody could say: nothing is done, and it stays open.
    Other,
}

/// What somebody's next line is to the question that waits for them. A question of its own, with nothing
/// else to do, and it goes by the last they heard of the lamp: a yes to something it asked since is none to
/// this (core-loop-m2 on #12964, 26 Dec; Builder 2b's words, 0.312).
const WHAT_THEY_SAID: &str = include_str!("they_said.md");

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

/// The model's word for it, by the pieces of [`to_judge`].
pub async fn reply(pieces: mpsc::Receiver<Piece>) -> Reply {
    match crate::for_me::first_word_of(pieces).await {
        Ok(word) if word.eq_ignore_ascii_case("yes") => Reply::Yes,
        Ok(word) if word.eq_ignore_ascii_case("no") => Reply::No,
        Ok(_) => Reply::Other,
        Err(why) => {
            eprintln!("pai-mind: whether they said yes isn't known: {}", why.0);
            Reply::Other
        }
    }
}

/// The last thing they heard the lamp say, by its lines `own`, if that was `since` then: all its lines
/// of the same answer or telling. None when the last of them was cut short with nothing told of where: then
/// nobody knows what they heard last, and nothing said before it takes its place (Reviewer 6 on #12964). A
/// part cut before that was said again in the next (Builder 2b).
pub(crate) fn heard_last(own: &[crate::Own], since: Duration) -> Option<String> {
    let mut heard: Vec<_> = (own.iter())
        .filter(|own| own.lamps() && own.ago < since && !own.text.trim().is_empty())
        .collect();
    heard.sort_by_key(|own| std::cmp::Reverse(own.ago));
    let last = *heard.last()?;
    heard.retain(|own| *own == last || own.of.iter().any(|of| last.of.contains(of)));
    if last.cut && last.unheard.is_empty() {
        return None;
    }
    let words: Vec<&str> = heard.iter().map(|own| own.text.trim()).collect();
    Some(words.join(" "))
}

/// Beside a line, while the question is open. True whatever that line is: an answer made beside the
/// judging is said only when it was no yes.
pub fn note(asked: &Asked, now_us: u64) -> String {
    let (ago, whether) = (crate::ago(asked.ago(now_us)), &asked.whether);
    let more = match asked.call.name == crate::forget_me::FORGET_ME {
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

/// What the model is told of a skill's function that waits for a yes: to ask for it.
pub fn ask_first(whether: &str) -> Value {
    json!({"ok": false, "why": crate::tasks::ASK_FIRST,
        "next": format!("Nothing is done yet. If they asked something about it, answer that first. Ask \
                         them shortly {whether}. Then wait.")})
}

/// What came of a skill's run (`began`), with what the person is asked now that it has begun.
pub fn ask_them(mut began: Value, whether: &str) -> Value {
    began["state"] = "started".into();
    began["next"] = format!(
        "It has begun, and only that. Tell them so, and ask them shortly {whether}. Then wait."
    )
    .into();
    began
}

/// What the model is told when it calls once more what was just done with their yes.
pub fn done_already() -> Value {
    json!({"ok": true, "now": "Done already, with their yes: once is enough."})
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

#[cfg(test)]
mod tests {
    use super::*;

    fn own(ago: u64, text: &str, of: &str) -> crate::Own {
        crate::Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of.to_owned()],
            misnamed: false,
            unheard: String::new(),
        }
    }

    /// Only the last they heard is what they answer: the parts of one telling are one, a line nobody
    /// heard a word of is passed over, and one said since the question is another.
    #[test]
    fn what_they_heard_last_is_one_telling_of_the_lamps() {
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
        // Cut, and nobody told where: the one before it isn't what they heard last.
        lines[4].cut = true;
        assert_eq!(last(&lines), None);
        lines[4].unheard = "the light?".to_owned();
        assert!(last(&lines).is_some());
        // Cut, and said again whole: they heard the question.
        lines[4].unheard.clear();
        lines.push(own(2, "Shall I dim it?", "l-2"));
        assert!(last(&lines).unwrap().ends_with("Shall I dim it?"));
    }

    /// A yes is judged by the last they heard, and by nothing when nobody knows what that was.
    #[test]
    fn a_yes_is_judged_by_the_last_they_heard() {
        let now_us = 100_000_000;
        let asked = Asked {
            call: Call {
                id: "c-1".into(),
                name: "prepare_to_unplug".into(),
                args: json!({}),
            },
            on_no: None,
            whether: "whether to turn yourself off".into(),
            whose: Whose::Anybody,
            while_last: false,
            line: "l-1".into(),
            at_us: now_us - 60_000_000,
            said: true,
            question: "Shall I turn off?".into(),
        };
        let told =
            |own: &[crate::Own]| json!(to_judge(&asked, own, "Yes.", now_us).unwrap().messages);
        let before = own(90, "Good morning.", "m-1");
        let question = own(50, "Shall I turn off?", "l-1");
        let since = own(10, "Shall I dim the light?", "l-2");
        // The voice hasn't told of it yet.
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
    }

    #[tokio::test]
    async fn anything_but_a_yes_or_a_no_leaves_it_open() {
        for (says, was) in [
            (vec!["yes"], Reply::Yes),
            (vec!["No", "."], Reply::No),
            (vec!["change"], Reply::Other),
            (vec!["answer"], Reply::Other),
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
