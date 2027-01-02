//! Moves, lights and feelings that wait for their phrase (the PM's 22:46 on #12464,
//! point 2): the talker marks a phrase and asks its move with `when`, and it
//! goes as the voice begins that phrase (`voice/phrase`). Pure: what came and
//! the time in, what to do out. A request waiting here holds no device, so
//! the lamp's other moves go on; its turn, and the holds, are weighed only as
//! it goes: a light or a feeling as its phrase sounds, a move [`MOVE_LEAD_US`] before.

use pai_msgs::{ActRequest, ActionKind};
use std::collections::VecDeque;

/// A phrase begun longer ago than this has passed: its move would land on
/// other words.
pub const LATE_US: u64 = 500_000;
/// How long before its phrase sounds a move is asked: about what the head and
/// the base take from the ask's goal to the first motion (200 ms, the median
/// of five sessions of the test lamp, 23 Dec: Builder 4 at 01:01 on #12464).
/// A phrase told later than this has its move at once. A light has no such
/// delay.
pub const MOVE_LEAD_US: u64 = 200_000;
/// A speech the voice says nothing more of for this long: its end was lost, or
/// its voice went away before it was over. One given up before its first word
/// ends with its ask ([`Phrases::speech_of_ask`]).
pub const SPEECH_WITHIN_US: u64 = 60_000_000;
/// The most requests waiting at once; the phrases and speeches remembered.
const WAITING_MOST: usize = 64;
const REMEMBERED: usize = 64;

/// What came of a waiting request.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// Its phrase begins, or is about to: its turn is weighed now.
    Goes(ActRequest),
    /// It goes no further, with its code for `act/turns`.
    Passed(ActRequest, &'static str),
}

#[derive(Debug, Default)]
pub struct Phrases {
    waiting: VecDeque<(ActRequest, u64)>,
    /// The newest phrases begun: the speech, its mark, and when it sounds.
    begun: VecDeque<(String, String, u64)>,
    /// What waited as its speech ended, to be told at the next look.
    over: Vec<ActRequest>,
    /// When the voice last began a phrase of each speech, as read here.
    heard: VecDeque<(String, u64)>,
    /// The newest talks given here: each one's ask, and the speech its phrases are of.
    talks: VecDeque<(String, String)>,
}

impl Phrases {
    /// A request with `when`, at `now_us`. None: it waits. The same id again
    /// while it waits changes nothing.
    pub fn wait(&mut self, request: &ActRequest, now_us: u64) -> Option<&'static str> {
        if self.waiting.iter().any(|(kept, _)| kept.id == request.id) {
            return Some("seen");
        }
        if self.waiting.len() >= WAITING_MOST {
            return Some("too_many");
        }
        self.waiting.push_back((request.clone(), now_us));
        None
    }

    /// The voice begins the phrase `mark` of `of`; it sounds at `at_us`,
    /// which may be a moment ahead.
    pub fn begins(&mut self, of: &str, mark: &str, at_us: u64) {
        self.heard.retain(|(speech, _)| speech != of);
        remember(&mut self.heard, (of.to_owned(), at_us));
        self.begun
            .retain(|(speech, name, _)| (speech.as_str(), name.as_str()) != (of, mark));
        remember(&mut self.begun, (of.to_owned(), mark.to_owned(), at_us));
    }

    /// The speech `of` is over, and what waits for a phrase of it goes no
    /// further. One asked from now on is for another answer to the same line
    /// (the talker writes it again after a cut, and the voice says it), so it
    /// waits for that one's phrase. Said to its end, a phrase already begun
    /// still has its move, the last one above all ("Like this!", then the
    /// wiggle). `cut`, nothing more of it goes, a phrase announced and not yet
    /// sounded included.
    pub fn ends(&mut self, of: &str, cut: bool) {
        if cut {
            self.begun.retain(|(speech, _, _)| speech != of);
        }
        let begun = |mark: &str| {
            self.begun
                .iter()
                .any(|(speech, name, _)| speech == of && name == mark)
        };
        for (request, since_us) in std::mem::take(&mut self.waiting) {
            let when = request.phrase();
            if when.is_some_and(|when| when.of == of && !begun(&when.mark)) {
                self.over.push(request);
            } else {
                self.waiting.push_back((request, since_us));
            }
        }
    }

    /// The talk asked as `ask` says the speech `of`.
    pub fn says(&mut self, ask: &str, of: &str) {
        remember(&mut self.talks, (ask.to_owned(), of.to_owned()));
    }

    /// The speech that ends with the voice's ask `ask`: the line its talk answers, or its own. None
    /// for a talk whose line a newer one answers since: what waits is that one's.
    pub fn speech_of_ask(&self, ask: &str) -> Option<String> {
        let Some((_, of)) = self.talks.iter().find(|(talk, _)| talk == ask) else {
            return Some(ask.to_owned());
        };
        let newest = self.talks.iter().rfind(|(_, speech)| speech == of);
        newest
            .is_some_and(|(talk, _)| talk == ask)
            .then(|| of.clone())
    }

    /// What goes, and what goes no further, at `now_us`, in the order asked.
    pub fn poll(&mut self, now_us: u64) -> Vec<Out> {
        let passed = |request| Out::Passed(request, "speech_over");
        let mut out: Vec<Out> = self.over.drain(..).map(passed).collect();
        for (request, since_us) in std::mem::take(&mut self.waiting) {
            let Some(when) = request.phrase() else {
                out.push(Out::Goes(request));
                continue;
            };
            let begun = self
                .begun
                .iter()
                .find(|(of, mark, _)| *of == when.of && *mark == when.mark)
                .map(|(_, _, at_us)| *at_us);
            if let Some(at_us) = begun {
                let lead_us = match request.action.kind {
                    ActionKind::Act | ActionKind::Body => MOVE_LEAD_US,
                    _ => 0,
                };
                if now_us.saturating_add(lead_us) < at_us {
                    self.waiting.push_back((request, since_us));
                } else if now_us.saturating_sub(at_us) <= LATE_US {
                    out.push(Out::Goes(request));
                } else {
                    out.push(Out::Passed(request, "phrase_passed"));
                }
            } else if now_us.saturating_sub(self.last_heard(&when.of).max(since_us))
                >= SPEECH_WITHIN_US
            {
                out.push(Out::Passed(request, "no_speech"));
            } else {
                self.waiting.push_back((request, since_us));
            }
        }
        out
    }

    fn last_heard(&self, of: &str) -> u64 {
        self.heard
            .iter()
            .find(|(speech, _)| speech == of)
            .map_or(0, |(_, at_us)| *at_us)
    }

    /// The act `id`, which its asker `from` takes back, if it still waits.
    pub fn withdraw(&mut self, id: &str, from: pai_msgs::ActFrom) -> Option<ActRequest> {
        let its = |(request, _): &(ActRequest, u64)| request.id == id && request.from == from;
        let at = self.waiting.iter().position(its)?;
        self.waiting.remove(at).map(|(request, _)| request)
    }

    /// What still waits and `ends`, let go at once (a person's stop).
    pub fn let_go(&mut self, ends: impl Fn(&ActRequest) -> bool) -> Vec<ActRequest> {
        let (gone, stay) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition::<VecDeque<_>, _>(|(request, _)| ends(request));
        self.waiting = stay;
        gone.into_iter().map(|(request, _)| request).collect()
    }
}

fn remember<T>(kept: &mut VecDeque<T>, new: T) {
    kept.push_back(new);
    while kept.len() > REMEMBERED {
        kept.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn marked(id: &str, of: &str, mark: &str) -> ActRequest {
        serde_json::from_value(json!({"id": id, "at_us": 1, "cause": of, "from": "talk",
            "action": {"kind": "body", "what": "nod"}, "when": {"of": of, "mark": mark}}))
        .unwrap()
    }

    fn told(out: &[Out]) -> Vec<(&str, &str)> {
        out.iter()
            .map(|out| match out {
                Out::Goes(request) => (request.id.as_str(), "goes"),
                Out::Passed(request, why) => (request.id.as_str(), *why),
            })
            .collect()
    }

    /// Each goes for its own phrase and once: a move early by what the motors
    /// take to start, never as its phrase is announced; a light as it sounds.
    #[test]
    fn a_marked_move_goes_in_time_for_its_phrase() {
        let mut phrases = Phrases::default();
        assert_eq!(phrases.wait(&marked("a1", "l-7", "m1"), 0), None);
        assert_eq!(phrases.wait(&marked("a2", "l-7", "m2"), 0), None);
        assert_eq!(phrases.wait(&marked("a1", "l-7", "m1"), 1), Some("seen"));
        assert!(phrases.poll(10).is_empty());
        phrases.begins("l-7", "m1", 250_000);
        let mut light = marked("c1", "l-7", "m1");
        light.action.kind = ActionKind::Light;
        assert_eq!(phrases.wait(&light, 20), None);
        let goes_us = 250_000 - MOVE_LEAD_US;
        assert!(phrases.poll(goes_us - 1).is_empty());
        assert_eq!(told(&phrases.poll(goes_us)), [("a1", "goes")]);
        assert!(phrases.poll(249_999).is_empty());
        assert_eq!(told(&phrases.poll(250_000)), [("c1", "goes")]);
        assert!(phrases.poll(260_000).is_empty());
        // Another speech's mark of the same name is not its own.
        phrases.begins("l-8", "m2", 300_000);
        assert!(phrases.poll(300_000).is_empty());
        phrases.begins("l-7", "m2", 900_000);
        assert_eq!(told(&phrases.poll(910_000)), [("a2", "goes")]);
    }

    /// A mark at the very end: its phrase and the speech's end come together,
    /// and its move still goes, as does one asked a moment later.
    #[test]
    fn a_mark_at_the_very_end_still_has_its_move() {
        let mut phrases = Phrases::default();
        phrases.wait(&marked("a1", "l-7", "m1"), 0);
        phrases.wait(&marked("a2", "l-7", "m2"), 0);
        phrases.begins("l-7", "m2", 100);
        phrases.ends("l-7", false);
        assert_eq!(
            told(&phrases.poll(100)),
            [("a1", "speech_over"), ("a2", "goes")]
        );
    }

    /// A speech cut drops what still waits, a phrase announced and not yet
    /// sounded included. Another speech's still wait.
    #[test]
    fn a_speech_that_is_over_takes_its_waiting_moves_with_it() {
        let mut phrases = Phrases::default();
        phrases.wait(&marked("a1", "l-7", "m1"), 0);
        phrases.wait(&marked("a2", "l-7", "m2"), 0);
        phrases.wait(&marked("b1", "l-8", "m1"), 0);
        phrases.begins("l-7", "m1", 250_000);
        phrases.ends("l-7", true);
        assert_eq!(
            told(&phrases.poll(250_000)),
            [("a1", "speech_over"), ("a2", "speech_over")]
        );
        assert!(phrases.poll(260_000).is_empty());
        assert_eq!(phrases.let_go(|_| false).len(), 0);
        assert_eq!(phrases.let_go(|_| true).len(), 1);
    }

    /// An answer cut, and another written to the same line two seconds later:
    /// its marks have the same names, and its moves go with its own words (the
    /// test lamp, 25 Dec: every move of such an answer was dropped as it was
    /// asked). The first answer's don't come back, and the second's end takes
    /// what still waits.
    #[test]
    fn a_second_answer_to_the_same_line_has_its_own_moves() {
        const S: u64 = 1_000_000;
        let mut phrases = Phrases::default();
        for (id, mark) in [("a1", "m1"), ("a2", "m2"), ("a3", "m3")] {
            assert_eq!(phrases.wait(&marked(id, "l-7", mark), 0), None);
        }
        phrases.begins("l-7", "m1", S);
        assert_eq!(told(&phrases.poll(S)), [("a1", "goes")]);
        phrases.ends("l-7", true);
        assert_eq!(
            told(&phrases.poll(2 * S)),
            [("a2", "speech_over"), ("a3", "speech_over")]
        );
        for (id, mark) in [("b1", "m1"), ("b2", "m2"), ("b3", "m3")] {
            assert_eq!(phrases.wait(&marked(id, "l-7", mark), 4 * S), None);
        }
        assert!(phrases.poll(4 * S).is_empty());
        phrases.begins("l-7", "m1", 5 * S);
        assert_eq!(told(&phrases.poll(5 * S)), [("b1", "goes")]);
        phrases.begins("l-7", "m2", 7 * S);
        assert_eq!(told(&phrases.poll(7 * S)), [("b2", "goes")]);
        phrases.ends("l-7", false);
        assert_eq!(told(&phrases.poll(8 * S)), [("b3", "speech_over")]);
    }

    /// A feeling goes with its word as a light does, by a name of its own answer (contract 0.517). A second answer to the
    /// same line doesn't take the first one's word, and what was asked too late for a cut answer isn't let go by the
    /// second one's (Rooms A, 28 Dec). One cut before its word never goes.
    #[test]
    fn a_feeling_goes_with_the_word_of_its_own_answer() {
        const S: u64 = 1_000_000;
        let feels = |answer: &str| {
            let mark = format!("{answer}-f1");
            let mut request = marked(&mark, "l-7", &mark);
            request.action.kind = ActionKind::Feel;
            request.action.what = "sad".into();
            request.check().unwrap();
            request
        };
        let mut phrases = Phrases::default();
        phrases.wait(&feels("a"), 0);
        phrases.begins("l-7", "a-f1", S);
        assert!(phrases.poll(S - 1).is_empty());
        assert_eq!(told(&phrases.poll(S)), [("a-f1", "goes")]);
        phrases.ends("l-7", false);
        phrases.wait(&feels("b"), S + S / 10);
        assert!(phrases.poll(S + S / 10).is_empty());
        phrases.begins("l-7", "b-f1", 3 * S);
        assert_eq!(told(&phrases.poll(3 * S)), [("b-f1", "goes")]);

        let mut phrases = Phrases::default();
        phrases.wait(&feels("a"), 0);
        phrases.ends("l-7", true);
        assert_eq!(told(&phrases.poll(S)), [("a-f1", "speech_over")]);
        phrases.wait(&feels("late"), S);
        phrases.begins("l-7", "b-f1", 2 * S);
        assert!(phrases.poll(2 * S).is_empty());
    }

    /// The two topics keep no order between them: a move asked just after its
    /// phrase began still goes, one asked well after is let go, and so is one
    /// whose speech never comes.
    #[test]
    fn a_late_request_goes_only_while_its_phrase_is_fresh() {
        let mut phrases = Phrases::default();
        phrases.begins("l-7", "m1", 1_000_000);
        phrases.wait(&marked("a1", "l-7", "m1"), 1_000_000 + LATE_US);
        assert_eq!(told(&phrases.poll(1_000_000 + LATE_US)), [("a1", "goes")]);
        phrases.wait(&marked("a2", "l-7", "m1"), 1_000_001 + LATE_US);
        assert_eq!(
            told(&phrases.poll(1_000_001 + LATE_US)),
            [("a2", "phrase_passed")]
        );
        phrases.wait(&marked("a3", "l-9", "m1"), 5);
        assert!(phrases.poll(4 + SPEECH_WITHIN_US).is_empty());
        assert_eq!(
            told(&phrases.poll(5 + SPEECH_WITHIN_US)),
            [("a3", "no_speech")]
        );
    }

    /// In a long speech the wait counts from its last phrase, so a late mark
    /// still plays; and a voice that goes away mid-speech leaves nothing
    /// waiting for good.
    #[test]
    fn the_wait_counts_from_the_speechs_last_phrase() {
        let mut phrases = Phrases::default();
        phrases.wait(&marked("a1", "l-7", "m9"), 0);
        phrases.begins("l-7", "m1", 50_000_000);
        assert!(phrases.poll(SPEECH_WITHIN_US + 1).is_empty());
        assert!(phrases.poll(49_999_999 + SPEECH_WITHIN_US).is_empty());
        assert_eq!(
            told(&phrases.poll(50_000_000 + SPEECH_WITHIN_US)),
            [("a1", "no_speech")]
        );
    }

    /// What waits is bounded.
    #[test]
    fn no_more_than_the_most_wait() {
        let mut phrases = Phrases::default();
        for n in 0..WAITING_MOST {
            assert_eq!(
                phrases.wait(&marked(&format!("a{n}"), "l-7", "m1"), 0),
                None
            );
        }
        assert_eq!(phrases.wait(&marked("x", "l-7", "m1"), 0), Some("too_many"));
    }
}
