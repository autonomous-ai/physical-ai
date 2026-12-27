//! What it has brought up by itself, with what came of it: the thinking is told that with each moment, so that having
//! wondered once is no reason to ask again (`os/docs/curiosity.md`).
//!
//! The program writes it from facts alone. The words are those its voice really said (`voice/line`). Which of them are about
//! one thing `pai-mind` has judged for each wish to speak, and says so on `mind/decision` (contract 0.456). What they said is the
//! next line heard. The step writes nothing for it: asked for a name, it gave one bag three (Bench M2, 27 Dec).
use pai_msgs::{MindCause, MindDecision};
use std::collections::VecDeque;

/// A wish that is about an earlier one of its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Again {
    pub wish: String,
    /// The earlier wish, by its id; the ask of the voice where it was no wish of this start's.
    pub earlier: String,
    pub taken_up: Option<bool>,
    pub said: bool,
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

/// A voice ask of a wish that was said.
#[derive(Debug, Clone)]
struct Ask {
    id: String,
    wish: String,
    /// The first wish about the same thing.
    thing: String,
}

/// What its voice said for one ask.
#[derive(Debug, Clone)]
struct Spoken {
    ask: String,
    words: String,
    /// Of one cut short, how many of its characters were heard, spaces left out.
    heard: Option<u32>,
}

/// What its voice said for one wish.
#[derive(Debug, Clone)]
struct Remark {
    wish: String,
    thing: String,
    at_us: u64,
    /// By the voice's asks, in the order they were said.
    words: Vec<Spoken>,
    /// The next line heard, if it came before its next remark: its id, when, and its words.
    next: Option<(String, u64, String)>,
}

/// What it has brought up by itself, oldest first.
#[derive(Debug, Default)]
pub struct Curiosities {
    remarks: VecDeque<Remark>,
    asks: VecDeque<Ask>,
    /// What was said for an ask no decision has told of yet: the ask, when, and the words.
    loose: VecDeque<(String, u64, String)>,
}

impl Spoken {
    fn whole(ask: String, words: String) -> Self {
        Self {
            ask,
            words,
            heard: None,
        }
    }

    /// The words of it that were heard.
    fn heard(&self) -> &str {
        match self.heard {
            Some(heard) => pai_mind::held::parts(&self.words, heard, std::iter::empty()).0,
            None => &self.words,
        }
        .trim()
    }
}

impl Curiosities {
    /// How many remarks and ids are kept: memory. As many as an hour had, at the most talkative it was seen.
    const KEPT: usize = 64;

    fn keep<T>(kept: &mut VecDeque<T>, one: T) {
        kept.push_back(one);
        while kept.len() > Self::KEPT {
            kept.pop_front();
        }
    }

    /// Takes the decision on a wish; which earlier one it is about, where that was judged.
    pub fn decided(&mut self, decision: &MindDecision) -> Option<Again> {
        if decision.cause != MindCause::Moment {
            return None;
        }
        let wish = &decision.cause_id;
        let about = decision.about.as_ref();
        let earlier = about.and_then(|about| self.asks.iter().find(|ask| ask.id == *about));
        let thing = earlier.map_or(wish, |ask| &ask.thing).clone();
        let again = about.map(|about| Again {
            wish: wish.clone(),
            earlier: earlier.map_or(about, |ask| &ask.wish).clone(),
            taken_up: decision.taken_up,
            said: decision.said,
        });
        for id in &decision.says {
            let ask = Ask {
                id: id.clone(),
                wish: wish.clone(),
                thing: thing.clone(),
            };
            Self::keep(&mut self.asks, ask);
            if let Some(at) = self.loose.iter().position(|(of, ..)| of == id)
                && let Some((_, at_us, words)) = self.loose.remove(at)
            {
                self.said(id, at_us, &words);
            }
        }
        again
    }

    /// Its voice said `words` for `ask`. That may come before the decision that names the ask.
    pub fn said(&mut self, ask: &str, at_us: u64, words: &str) {
        let (id, words) = (ask.to_owned(), words.trim().to_owned());
        let Some(of) = self.asks.iter().find(|of| of.id == ask) else {
            return Self::keep(&mut self.loose, (id, at_us, words));
        };
        if let Some(one) = self.remarks.iter_mut().find(|one| one.wish == of.wish) {
            return one.words.push(Spoken::whole(id, words));
        }
        let remark = Remark {
            wish: of.wish.clone(),
            thing: of.thing.clone(),
            at_us,
            words: vec![Spoken::whole(id, words)],
            next: None,
        };
        Self::keep(&mut self.remarks, remark);
    }

    /// `ask` was cut short with `heard` of its characters heard. What nobody heard any of hasn't been said; what somebody
    /// talked into is over, and brought up all the same.
    pub fn cut(&mut self, ask: &str, heard: u32) {
        for one in &mut self.remarks {
            for of in one.words.iter_mut().filter(|of| of.ask == ask) {
                of.heard = Some(heard);
            }
            one.words.retain(|of| of.heard != Some(0));
        }
        self.remarks.retain(|one| !one.words.is_empty());
    }

    /// Somebody said `words`, in `line`, at `at_us`: what came next after its last remark till then.
    pub fn heard(&mut self, line: &str, at_us: u64, words: &str) {
        let last = (self.remarks.iter_mut())
            .filter(|one| one.at_us < at_us)
            .max_by_key(|one| one.at_us);
        if let Some(one) = last
            && one.next.is_none()
        {
            one.next = Some((line.to_owned(), at_us, words.to_owned()));
        }
    }

    /// `line` was for somebody else, so it came after nothing the lamp said.
    pub fn for_somebody_else(&mut self, line: &str) {
        for one in &mut self.remarks {
            one.next.take_if(|(of, ..)| of == line);
        }
    }

    /// Somebody had something forgotten. Which words were of it isn't told, so all go.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// As a moment tells it; empty while there is nothing. Of several about one thing, those that got a line and the newest.
    pub fn told(&self, now_us: u64) -> String {
        let quoted = |words: &str| {
            let words: String = words.chars().take(crate::stream::SAID_CHARS).collect();
            words.replace('"', "'").replace(['\n', '\r'], " ")
        };
        let ago = |at_us: u64| crate::stream::ago(now_us.saturating_sub(at_us));
        let newest_us = self.remarks.iter().map(|one| one.at_us).max();
        let mut things: Vec<Vec<&Remark>> = Vec::new();
        for one in &self.remarks {
            match things.iter_mut().find(|of| of[0].thing == one.thing) {
                Some(of) => of.push(one),
                None => things.push(vec![one]),
            }
        }
        let mut text = String::new();
        for of in &things {
            text.push_str("  -");
            if of.len() > 1 {
                let first = ago(of[0].at_us);
                text.push_str(&format!(" {} times, the first {first}.", of.len()));
            }
            for (n, one) in of.iter().enumerate() {
                if one.next.is_none() && n + 1 < of.len() {
                    continue;
                }
                let words: Vec<&str> = one.words.iter().map(Spoken::heard).collect();
                let words = quoted(&words.join(" "));
                text.push_str(&format!(" {} you said: \"{words}\"", ago(one.at_us)));
                if one.words.iter().any(|of| of.heard() != of.words) {
                    text.push_str(" (cut short there)");
                }
                text.push_str(&match &one.next {
                    Some((_, at_us, words)) => {
                        let later = crate::stream::ago(at_us.saturating_sub(one.at_us));
                        let later = later.trim_end_matches(" ago");
                        format!(" {later} later they said: \"{}\"", quoted(words))
                    }
                    None if newest_us == Some(one.at_us) => {
                        " They left it open: nobody has said anything since.".to_owned()
                    }
                    None => " They left it open.".to_owned(),
                });
            }
            text.push('\n');
        }
        match text.is_empty() {
            true => text,
            false => format!("What you have brought up by yourself:\n{text}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn decided(wish: &str, more: &serde_json::Value) -> MindDecision {
        let mut told =
            json!({"id": format!("d-{wish}"), "cause": "moment", "cause_id": wish, "said": false});
        (told.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
        let decision: MindDecision = serde_json::from_value(told).unwrap();
        decision.check().unwrap();
        decision
    }

    fn says(wish: &str, asks: &[&str]) -> MindDecision {
        decided(wish, &json!({"said": true, "says": asks}))
    }

    #[test]
    fn a_wish_finds_the_one_it_is_about() {
        let mut list = Curiosities::default();
        assert_eq!(list.decided(&says("s-1", &["d-1-s1"])), None);
        assert_eq!(list.decided(&decided("s-2", &json!({}))), None);
        let held = json!({"quiet": "asked_before", "about": "d-1-s1", "taken_up": false});
        let again = list.decided(&decided("s-3", &held)).unwrap();
        assert_eq!(
            again.to_string(),
            "s-3 is about the same thing as s-1, which was left open: not said"
        );
        // Of a start before this one: by the voice's ask.
        let old = json!({"about": "d-0-s1", "said": true, "says": ["d-4-s1"]});
        let again = list.decided(&decided("s-4", &old)).unwrap();
        assert_eq!((again.earlier.as_str(), again.taken_up), ("d-0-s1", None));
        // An answer to a line is no wish.
        let mut answer = says("s-5", &["d-5-s1"]);
        answer.cause = MindCause::Line;
        assert_eq!(list.decided(&answer), None);
        list.said("d-5-s1", S, "It's four.");
        assert_eq!(list.told(2 * S), "");
    }

    /// From the wish to what came after it, whichever of the voice and the decision is told first.
    #[test]
    fn what_it_said_stands_with_what_they_said_next() {
        for voice_first in [true, false] {
            let mut list = Curiosities::default();
            let voice = |list: &mut Curiosities| {
                list.said("d-1-s1", 2 * S, "Hey, that red bag.");
                list.said("d-1-s2", 3 * S, "What's in it?");
            };
            if voice_first {
                voice(&mut list);
            }
            list.decided(&says("s-1", &["d-1-s1", "d-1-s2"]));
            if !voice_first {
                assert_eq!(list.told(9 * S), "", "not said yet");
                voice(&mut list);
            }
            let asked = "What you have brought up by yourself:\n  - 7 s ago you said: \"Hey, that red bag. What's in it?\"";
            let open = format!("{asked} They left it open: nobody has said anything since.\n");
            assert_eq!(list.told(9 * S), open);
            // Before it, and to somebody else, and then to the lamp.
            list.heard("l-1", S, "Morning.");
            list.heard("l-2", 4 * S, "Did you call her?");
            list.for_somebody_else("l-2");
            assert_eq!(list.told(9 * S), open);
            list.heard("l-3", 5 * S, "I don't know either.");
            list.heard("l-4", 6 * S, "What time is it?");
            assert_eq!(
                list.told(9 * S),
                format!("{asked} 3 s later they said: \"I don't know either.\"\n")
            );
        }
    }

    /// The bag three times, a plant in between. What was said of the bag stands together, and a line is of the last remark only.
    #[test]
    fn remarks_about_one_thing_stand_together() {
        let mut list = Curiosities::default();
        list.decided(&says("s-1", &["d-1-s1"]));
        list.said("d-1-s1", 60 * S, "What's in the red bag?");
        list.heard("l-1", 64 * S, "My shoes.");
        list.decided(&says("s-2", &["d-2-s1"]));
        list.said("d-2-s1", 120 * S, "Your plant looks thirsty.");
        for (n, at) in [(3, 180), (4, 240)] {
            let (id, earlier) = (format!("d-{n}-s1"), format!("d-{}-s1", [1, 3][n - 3]));
            let more = json!({"said": true, "says": [id], "about": earlier});
            list.decided(&decided(&format!("s-{n}"), &more));
            list.said(&id, at * S, "That red bag again!");
        }
        assert_eq!(
            list.told(300 * S),
            "What you have brought up by yourself:\n  - 3 times, the first 4 min ago. 4 min ago you said: \"What's in the red bag?\" \
            4 s later they said: \"My shoes.\" 1 min ago you said: \"That red bag again!\" They left it open: nobody has said anything since.\n  \
            - 3 min ago you said: \"Your plant looks thirsty.\" They left it open.\n"
        );
    }

    #[test]
    fn what_nobody_heard_was_not_said_and_what_was_forgotten_is_gone() {
        let mut list = Curiosities::default();
        list.decided(&says("s-1", &["d-1-s1", "d-1-s2"]));
        list.said("d-1-s1", 2 * S, "That bag!");
        list.said("d-1-s2", 3 * S, "What's in it?");
        list.cut("d-1-s2", 0);
        assert!(list.told(9 * S).contains("you said: \"That bag!\" They"));
        list.cut("d-1-s1", 0);
        assert_eq!(list.told(9 * S), "");
        list.said("d-1-s1", 4 * S, "That bag!");
        assert!(!list.told(9 * S).is_empty());
        // Talked into: over, and brought up, by the words that were heard.
        list.cut("d-1-s1", 4);
        let told = list.told(9 * S);
        assert!(
            told.contains("you said: \"That\" (cut short there) They"),
            "{told}"
        );
        list.forget();
        assert_eq!(list.told(9 * S), "");
    }
}
