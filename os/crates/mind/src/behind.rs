//! Which line may take back an answer that is under way (contract 0.506, `docs/an-owed-answer.md`): only one more of whoever
//! asked. An answer is owed to them. What somebody else says to the lamp meanwhile is answered behind it, and so is a line
//! of which nobody can tell whose it is: three short lines of other voices each took the answer to a call along, and whoever
//! had called heard nothing for 13 s (27 Dec, #13006).
//!
//! - Whose a line is, is known as two lines waiting beside each other are told ([`Same`]).
//! - Once they have heard some of it, only a line known to be another's leaves it alone, and none that calls the lamp by its
//!   name: whoever talks into a story is listened to. A line said over the lamp's own voice has no number, so it is
//!   "nobody can tell" nearly always (Mirror PM, 27 Dec).
//! - A line that began before the answer's first words went to the voice was not said into it. Where nobody can tell whose that is, it
//!   leaves the answer alone however much of it was heard: "a hundred and eighty minutes" was cut at its first letter by what two others
//!   had been saying to each other all along, and nobody told the number again (the lamp, 30 Dec, #13270).
//! - An answer that has run out once, with no moment to begin, gives way to whoever calls the lamp by its name, and both get
//!   one answer: told from its beginning just then, it kept somebody waiting 17.6 s after their own call (the lamp, 28 Dec,
//!   #13038). One that is only just ready stays. It gives way too where the name, or that it ran out, is known only with the
//!   verdict.
//! - Where one person is there and no second voice has been heard since they came, a line nobody can tell is theirs.
//! - Where nobody can tell and no word of the answer was heard, the words are asked: "to walk on the moon" is the rest of "who was
//!   the first person", ended at a pause, and takes its answer along. That one was said once the whole had been heard, and the
//!   real one 7.6 s after the question (the lamp, 29 Dec, #13080). How soon it came says nothing: a neighbour begins as soon.
//! - Words that take something back ("No, don't!") do so if they may be theirs: nobody could undo what is done meanwhile.
//! - Words in need wait for nobody, whoever says them. A stop, a mute and a forget end every answer, as ever, in their own way.
//! - The voice is told as soon as the words are here (`call/pause`), before anybody has judged whom they were for, and once
//!   more before that is settled: another answer may be under way by then.
use crate::model::Model;
use crate::whose::Same;
use crate::{EarlierLine, Line, Mind};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct Behind {
    /// The lines answered now, the oldest first: none while no person is.
    answered: Mutex<Vec<EarlierLine>>,
    /// Newer lines, each with the line whose answer it leaves alone, the newest last.
    leaves: Mutex<VecDeque<(String, String)>>,
    voices: Mutex<Voices>,
    /// The line answered last, and when the first words of its answer went to the voice.
    first_words: Mutex<Option<(String, u64)>>,
    /// Newer lines of which nobody can tell whose they are, each asked whether it is the rest of the older one. The newest last.
    rests: Mutex<VecDeque<Rest>>,
}

/// Whether `newer` is the rest of the line `of`: none while that is being asked.
struct Rest {
    newer: String,
    words: String,
    of: String,
    is: Option<bool>,
}

/// The voices heard since whoever is there alone came.
#[derive(Default)]
struct Voices {
    visit: Option<String>,
    first: Option<u64>,
    another: bool,
}

/// While it lives, those lines are being answered.
pub(crate) struct Answers<'a>(&'a Behind);

impl Drop for Answers<'_> {
    fn drop(&mut self) {
        if let Ok(mut answered) = self.0.answered.lock() {
            answered.clear();
        }
    }
}

impl Mind {
    /// `line`, with those answered beside it, is being answered from here on. One at a time ([`Mind::aloud_turn`]).
    pub(crate) fn answers_to(&self, line: &Line) -> Answers<'_> {
        if !line.is_note()
            && let Ok(mut answered) = self.behind.answered.lock()
        {
            answered.clone_from(&line.earlier);
            answered.push(EarlierLine::of(line));
        }
        Answers(&self.behind)
    }

    /// Whether anybody has heard some of the answer to `line`, by the voice's word: all of one it has, but for one that
    /// stands still before its first word.
    pub(crate) fn some_was_heard(&self, line: &str) -> bool {
        let unheard = matches!(self.senses.silent(), Some((of, None | Some(0))) if of == line);
        self.senses.voice_has(line) && !unheard
    }

    /// The first words of the answer to `line` go to the voice now.
    pub(crate) fn first_words_go(&self, line: &str) {
        if let Ok(mut first) = self.behind.first_words.lock() {
            *first = Some((line.to_owned(), crate::clock::now_us()));
        }
    }

    /// Whether `newer` may have been said into the answer to `line`: some of it was heard, and `newer` didn't begin before its first
    /// words went to the voice.
    fn said_into(&self, newer: &Line, line: &str) -> bool {
        let before = (self.behind.first_words.lock()).is_ok_and(|first| {
            (first.as_ref()).is_some_and(|(of, at_us)| of == line && newer.start_us < *at_us)
        });
        !before && self.some_was_heard(line)
    }

    pub(crate) fn answers_somebody(&self) -> bool {
        (self.behind.answered.lock()).is_ok_and(|answered| !answered.is_empty())
    }

    /// The line whose answer is under way and stays as `line` comes: none where there is no such answer, or `line` takes it
    /// along.
    pub(crate) fn leaves(&self, line: &Line, world: Option<&Value>) -> Option<String> {
        let answered = self.behind.answered.lock().ok()?.clone();
        let stays = answered.last()?.line.clone();
        // By its words, or as the judge confirmed it since: "Hey Lynn" was its name.
        let calls = || crate::call::opening(&line.words).names || self.is_named(&line.line);
        // It has run out once with nobody hearing a word, and begins again: whoever calls by name would wait for all of it.
        // Asked first, as either may be known only after the voice was told: that one waits for no verdict then, and this
        // one takes the answer back itself.
        if self.waits_for_its_moment()
            && !line.is_note()
            && answered.iter().all(|one| one.line != line.line)
            && calls()
        {
            if let Ok(mut leaves) = self.behind.leaves.lock() {
                leaves.retain(|(newer, _)| *newer != line.line);
            }
            return None;
        }
        // Its rest, by its words, where still nobody can tell whose it is. This too may be known only after the voice was told.
        let theirs = answered.last().map(|one| Same::of(one, line, world));
        if theirs == Some(Same::Unknown)
            && self.is_the_rest(line, &stays)
            && !self.said_into(line, &stays)
        {
            if let Ok(mut leaves) = self.behind.leaves.lock() {
                leaves.retain(|(newer, _)| *newer != line.line);
            }
            eprintln!(
                "pai-mind: line {}: the rest of {stays} by its words, both get one answer",
                line.line
            );
            return None;
        }
        // What the voice was told stands for as long as that answer does.
        if self.has_left(&line.line, &stays) {
            return Some(stays);
        }
        if line.is_note() || line.care || answered.iter().any(|one| one.line == line.line) {
            return None;
        }
        let mut unknown = false;
        for one in &answered {
            match Same::of(one, line, world) {
                Same::Seen(true) | Same::Heard(true) => return None,
                Same::Seen(false) | Same::Heard(false) => {}
                Same::Unknown => unknown = true,
            }
        }
        if unknown && self.only_one_is_there(world) {
            return None;
        }
        // A deed not done can be asked for again, one done can't be taken back.
        if unknown && crate::repair::takes_back(&line.words) {
            return None;
        }
        if unknown && self.said_into(line, &stays) || calls() && self.some_was_heard(&stays) {
            return None;
        }
        if let Ok(mut leaves) = self.behind.leaves.lock() {
            leaves.retain(|(newer, _)| *newer != line.line);
            leaves.push_back((line.line.clone(), stays.clone()));
            while leaves.len() > crate::LINES_KEPT {
                leaves.pop_front();
            }
        }
        eprintln!(
            "pai-mind: line {}: the answer to {stays} stays, and this one is answered behind it",
            line.line
        );
        Some(stays)
    }

    /// Begins to ask whether `line`, as it stands at a pause or at its end, is the rest of the one whose answer it would leave alone only as
    /// nobody can tell whose it is.
    pub(crate) fn ask_if_it_is_the_rest(
        self: &Arc<Self>,
        line: &Line,
        world: Option<&Value>,
        (model, runtime): (Arc<dyn Model>, &tokio::runtime::Handle),
    ) {
        let first = (self.behind.answered.lock().ok()).and_then(|all| all.last().cloned());
        let Some(first) = first.filter(|first| {
            !matches!(Same::of(first, line, world), Same::Seen(_) | Same::Heard(_))
                && first.line != line.line
                && !line.is_note()
                && !line.care
                && !crate::call::opening(&line.words).names
                && !crate::repair::takes_back(&line.words)
                && !self.has_left(&line.line, &first.line)
                && !self.said_into(line, &first.line)
                && !self.only_one_is_there(world)
        }) else {
            return;
        };
        if let Ok(mut rests) = self.behind.rests.lock() {
            // With the same words as at its pause it is known by its end.
            if (rests.iter()).any(|rest| {
                (&rest.newer, &rest.of) == (&line.line, &first.line)
                    && same_words(&rest.words, &line.words)
            }) {
                return;
            }
            rests.retain(|rest| rest.newer != line.line);
            rests.push_back(Rest {
                newer: line.line.clone(),
                words: line.words.clone(),
                of: first.line.clone(),
                is: None,
            });
            while rests.len() > crate::LINES_KEPT {
                rests.pop_front();
            }
        }
        let (mind, newer, words) = (Arc::clone(self), line.line.clone(), line.words.clone());
        runtime.spawn(async move {
            let is = crate::for_me::goes_on(&*model, &first.words, &words).await;
            if let Ok(mut rests) = mind.behind.rests.lock()
                && let Some(rest) =
                    (rests.iter_mut()).rfind(|rest| rest.newer == newer && rest.words == words)
            {
                rest.is = Some(is);
            }
        });
    }

    /// Whether `line` is known to be the rest of `of`, by the words it has now.
    fn is_the_rest(&self, line: &Line, of: &str) -> bool {
        (self.behind.rests.lock()).is_ok_and(|rests| {
            (rests.iter())
                .filter(|rest| rest.newer == line.line && rest.of == of)
                .any(|rest| rest.is == Some(true) && same_words(&rest.words, &line.words))
        })
    }

    /// Whether it is still being asked if the line `newer` is the rest of another.
    pub(crate) fn may_be_a_rest(&self, newer: &str) -> bool {
        (self.behind.rests.lock())
            .is_ok_and(|rests| (rests.iter()).any(|one| one.newer == newer && one.is.is_none()))
    }

    /// Whether the line `newer` leaves the answer to `line` alone, as far as that is known.
    pub(crate) fn has_left(&self, newer: &str, line: &str) -> bool {
        self.behind
            .leaves
            .lock()
            .is_ok_and(|leaves| (leaves.iter()).any(|(one, stays)| one == newer && stays == line))
    }

    /// `line` as it was heard, by its id.
    pub(crate) fn line_heard(&self, line: &str) -> Option<pai_msgs::HearingLine> {
        let sound = self.senses.heard_sound(line);
        sound.or_else(|| self.senses.heard_line(line))
    }

    /// The voice of a line that is over, where the ears could give it a number.
    pub(crate) fn a_voice(&self, voice: Option<u64>, world: Option<&Value>) {
        let visit = alone(world);
        let Ok(mut voices) = self.behind.voices.lock() else {
            return;
        };
        if voices.visit != visit {
            *voices = Voices {
                visit,
                ..Voices::default()
            };
        }
        if let Some(voice) = voice {
            voices.another |= *voices.first.get_or_insert(voice) != voice;
        }
    }

    fn only_one_is_there(&self, world: Option<&Value>) -> bool {
        let visit = alone(world);
        visit.is_some()
            && (self.behind.voices.lock())
                .is_ok_and(|voices| voices.visit != visit || !voices.another)
    }
}

/// Whether both are the same words: a line's end puts other marks and capitals than its pause.
fn same_words(one: &str, other: &str) -> bool {
    let bare = |words: &str| -> Vec<String> {
        let words = words.split_whitespace().map(|word| {
            let letters = word.chars().filter(|c| c.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect()
        });
        words.filter(|word: &String| !word.is_empty()).collect()
    };
    bare(one) == bare(other)
}

/// The visit of whoever is there alone (contract 0.481).
fn alone(world: Option<&Value>) -> Option<String> {
    let [one] = world?["people"].as_array()?.as_slice() else {
        return None;
    };
    one["visit"]["id"].as_str().map(str::to_owned)
}
