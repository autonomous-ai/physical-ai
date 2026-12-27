//! Which of its remarks are about one thing. `pai-mind` judges for each wish to speak which earlier remark it is
//! about, and whether anybody took that one up, and says both on `mind/decision` (contract 0.456). By them the wishes
//! of one curiosity hang together: `os/docs/curiosity.md`.
//!
//! And the list of what it has been curious about today ([`Curiosities`]): what it asked, in the words that were really
//! said, what was heard right after, and what it found out. The step names a thing from that list or gives it a name; the
//! rest the program writes, so that having read a wish is no reason to have it again.
use pai_msgs::{MindCause, MindDecision};
use std::collections::VecDeque;

/// Its last remarks: each voice ask that carried one, and the wish it came from.
#[derive(Default)]
pub struct Remarks(VecDeque<(String, String)>);

/// A wish that is about an earlier one of its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Again {
    pub wish: String,
    /// The earlier wish, by its id; the ask of the voice where it was no wish of this start's.
    pub earlier: String,
    pub taken_up: Option<bool>,
    pub said: bool,
}

impl Remarks {
    /// As many as a day's hour has, at the most talkative it was seen.
    const KEPT: usize = 64;

    /// Takes a decision on a wish; what it is about, where that was judged.
    pub fn decided(&mut self, decision: &MindDecision) -> Option<Again> {
        if decision.cause != MindCause::Moment {
            return None;
        }
        let again = decision.about.as_ref().map(|about| {
            let earlier = self.0.iter().find(|(ask, _)| ask == about);
            Again {
                wish: decision.cause_id.clone(),
                earlier: earlier.map_or(about, |(_, wish)| wish).clone(),
                taken_up: decision.taken_up,
                said: decision.said,
            }
        });
        let says = decision.says.iter();
        self.0
            .extend(says.map(|ask| (ask.clone(), decision.cause_id.clone())));
        while self.0.len() > Self::KEPT {
            self.0.pop_front();
        }
        again
    }
}

impl std::fmt::Display for Again {
    /// Ids alone, for the journal: whose words they were stays with them.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let became = match self.taken_up {
            Some(true) => "which was taken up",
            Some(false) => "which was left open",
            None => "and nobody knows what became of that",
        };
        let said = if self.said { "said" } else { "not said" };
        write!(
            out,
            "{} is about the same thing as {}, {became}: {said}",
            self.wish, self.earlier
        )
    }
}

/// In a talk's args, and before what a step has learned: which of its curiosities that is about.
pub const ABOUT: &str = "about";

/// What it has asked or said of a thing.
#[derive(Debug, Clone)]
struct Asked {
    ask: String,
    at_us: u64,
    words: String,
    /// The first line heard after it that wasn't for somebody else.
    after: Option<(String, String)>,
}

#[derive(Debug, Default)]
struct Curiosity {
    name: String,
    asked: Option<Asked>,
    found: Option<String>,
}

/// What it has asked about today or found out. A thing it only looks at isn't here.
#[derive(Debug, Default)]
pub struct Curiosities {
    list: Vec<Curiosity>,
    /// Each wish to speak that named one, by its id, and the voice's ask that came of it.
    wishes: VecDeque<(String, String)>,
    asks: VecDeque<(String, String)>,
    /// What was said for an ask no decision has told of yet.
    loose: VecDeque<Asked>,
}

impl Curiosities {
    /// How many ids are kept until they are told of, and how many curiosities: memory.
    const KEPT: usize = 64;

    fn one(&mut self, name: &str) -> &mut Curiosity {
        let at = self.list.iter().position(|one| one.name == name);
        let at = at.unwrap_or_else(|| {
            if self.list.len() == Self::KEPT {
                self.list.remove(0);
            }
            self.list.push(Curiosity {
                name: name.to_owned(),
                ..Curiosity::default()
            });
            self.list.len() - 1
        });
        &mut self.list[at]
    }

    fn keep<T>(kept: &mut VecDeque<T>, one: T) {
        kept.push_back(one);
        while kept.len() > Self::KEPT {
            kept.pop_front();
        }
    }

    /// The wish `id` is about `name`. It isn't asked by that.
    pub fn wished(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if !name.is_empty() {
            Self::keep(&mut self.wishes, (id.to_owned(), name.to_owned()));
        }
    }

    pub fn decided(&mut self, decision: &MindDecision) {
        let of = |(id, _): &&(String, String)| *id == decision.cause_id;
        let Some((_, name)) = self.wishes.iter().find(of).cloned() else {
            return;
        };
        for ask in &decision.says {
            Self::keep(&mut self.asks, (ask.clone(), name.clone()));
            if let Some(at) = self.loose.iter().position(|said| said.ask == *ask)
                && let Some(said) = self.loose.remove(at)
            {
                self.one(&name).asked = Some(said);
            }
        }
    }

    /// Its voice said `words` for `ask`. That may come before the decision that names the ask.
    pub fn said(&mut self, ask: &str, at_us: u64, words: &str) {
        let said = Asked {
            ask: ask.to_owned(),
            at_us,
            words: words.to_owned(),
            after: None,
        };
        match self.asks.iter().find(|(of, _)| of == ask).cloned() {
            Some((_, name)) => self.one(&name).asked = Some(said),
            None => Self::keep(&mut self.loose, said),
        }
    }

    /// Nobody heard any of `ask`: it hasn't been asked.
    pub fn unheard(&mut self, ask: &str) {
        self.loose.retain(|said| said.ask != ask);
        for one in &mut self.list {
            one.asked.take_if(|said| said.ask == ask);
        }
        self.list
            .retain(|one| one.asked.is_some() || one.found.is_some());
    }

    /// Somebody said `words`, in `line`, at `at_us`.
    pub fn heard(&mut self, line: &str, at_us: u64, words: &str) {
        let asked = self.list.iter_mut().filter_map(|one| one.asked.as_mut());
        for said in asked.filter(|said| said.at_us < at_us && said.after.is_none()) {
            said.after = Some((line.to_owned(), words.to_owned()));
        }
    }

    /// `line` was for somebody else, so it came after nothing the lamp said.
    pub fn for_somebody_else(&mut self, line: &str) {
        for said in self.list.iter_mut().filter_map(|one| one.asked.as_mut()) {
            said.after.take_if(|(of, _)| of == line);
        }
    }

    /// What a step has learned, where it begins with the name of a curiosity, or of what its eyes are on.
    pub fn learned(&mut self, learning: &str, looks_at: Option<&str>) {
        let Some((name, found)) = learning.split_once(':') else {
            return;
        };
        let (name, found) = (name.trim(), found.trim());
        let known = looks_at == Some(name) || self.list.iter().any(|one| one.name == name);
        if known && !found.is_empty() {
            self.one(name).found = Some(found.to_owned());
        }
    }

    /// Somebody had something forgotten. Which words were of it isn't told, so all go.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// As a moment tells it; empty while there is nothing.
    pub fn told(&self, now_us: u64) -> String {
        let quoted = |words: &str| {
            let words: String = words.chars().take(crate::stream::SAID_CHARS).collect();
            words.replace('"', "'").replace(['\n', '\r'], " ")
        };
        let mut text = String::new();
        for one in &self.list {
            text.push_str(&format!("  - {}:", one.name));
            if let Some(said) = &one.asked {
                let when = crate::stream::ago(now_us.saturating_sub(said.at_us));
                text.push_str(&format!(" {when} you said: \"{}\"", quoted(&said.words)));
                text.push_str(&match &said.after {
                    Some((_, words)) => {
                        format!(" Right after, they said: \"{}\"", quoted(words))
                    }
                    None => " Nobody has said anything since.".to_owned(),
                });
            }
            if let Some(found) = &one.found {
                text.push_str(&format!(" You found out: {}.", quoted(found)));
            }
            text.push('\n');
        }
        match text.is_empty() {
            true => text,
            false => format!("What you have been curious about today:\n{text}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn decided(wish: &str, more: &serde_json::Value) -> MindDecision {
        let mut told =
            json!({"id": format!("d-{wish}"), "cause": "moment", "cause_id": wish, "said": false});
        (told.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        let decision: MindDecision = serde_json::from_value(told).unwrap();
        decision.check().unwrap();
        decision
    }

    #[test]
    fn a_wish_finds_the_one_it_is_about() {
        let mut remarks = Remarks::default();
        let bag = json!({"said": true, "says": ["d-1-s1"]});
        assert_eq!(remarks.decided(&decided("s-1", &bag)), None);
        assert_eq!(remarks.decided(&decided("s-2", &json!({}))), None);
        let held = json!({"quiet": "asked_before", "about": "d-1-s1", "taken_up": false});
        let again = remarks.decided(&decided("s-3", &held)).unwrap();
        assert_eq!(
            again.to_string(),
            "s-3 is about the same thing as s-1, which was left open: not said"
        );
        // Of a start before this one: by the voice's ask.
        let old = json!({"about": "d-0-s1", "said": true, "says": ["d-4-s1"]});
        let again = remarks.decided(&decided("s-4", &old)).unwrap();
        assert_eq!((again.earlier.as_str(), again.taken_up), ("d-0-s1", None));
        // An answer to a line is no wish.
        let mut answer = decided("s-5", &json!({}));
        answer.cause = MindCause::Line;
        assert_eq!(remarks.decided(&answer), None);
    }

    fn says(wish: &str, ask: &str) -> MindDecision {
        decided(wish, &json!({"said": true, "says": [ask]}))
    }

    /// From the wish to what came after it, whichever of the voice and the decision is told first.
    #[test]
    fn what_it_asked_stands_with_what_they_said_right_after() {
        for voice_first in [true, false] {
            let mut list = Curiosities::default();
            list.wished("s-1-0", "the red bag");
            assert_eq!(list.told(9_000_000), "", "a wish is no question");
            let words = "What's in the red bag?";
            if voice_first {
                list.said("d-1-s1", 2_000_000, words);
            }
            list.decided(&says("s-1-0", "d-1-s1"));
            if !voice_first {
                list.said("d-1-s1", 2_000_000, words);
            }
            let asked = "What you have been curious about today:\n  - the red bag: 7 s ago you said: \"What's in the red bag?\"";
            assert_eq!(
                list.told(9_000_000),
                format!("{asked} Nobody has said anything since.\n")
            );
            // To somebody else, and then to the lamp.
            list.heard("l-1", 1_000_000, "Morning.");
            list.heard("l-2", 3_000_000, "Did you call her?");
            list.for_somebody_else("l-2");
            assert!(
                list.told(9_000_000)
                    .ends_with("Nobody has said anything since.\n")
            );
            list.heard("l-3", 4_000_000, "My lunch.");
            list.heard("l-4", 5_000_000, "What time is it?");
            assert_eq!(
                list.told(9_000_000),
                format!("{asked} Right after, they said: \"My lunch.\"\n")
            );
        }
    }

    #[test]
    fn what_nobody_heard_was_not_asked_and_what_was_forgotten_is_gone() {
        let mut list = Curiosities::default();
        list.wished("s-1-0", "the red bag");
        list.decided(&says("s-1-0", "d-1-s1"));
        list.said("d-1-s1", 2_000_000, "What's in it?");
        list.unheard("d-1-s1");
        assert_eq!(list.told(9_000_000), "");
        list.said("d-1-s1", 3_000_000, "What's in it?");
        assert!(!list.told(9_000_000).is_empty());
        list.forget();
        assert_eq!(list.told(9_000_000), "");
    }

    /// The box is opened, and nobody has said a word.
    #[test]
    fn what_it_saw_for_itself_closes_it() {
        let mut list = Curiosities::default();
        list.learned("the box: a model boat", None);
        assert_eq!(list.told(1), "", "of nothing it knows");
        list.learned("they want tea", Some("the box"));
        list.learned("the box: a model boat", Some("the box"));
        let told =
            "What you have been curious about today:\n  - the box: You found out: a model boat.\n";
        assert_eq!(list.told(1), told);
        list.learned("the box: it is empty now", None);
        assert!(list.told(1).ends_with("You found out: it is empty now.\n"));
    }
}
