//! Which line may take back an answer that is under way (contract 0.506, `docs/an-owed-answer.md`): only one more of whoever
//! asked. An answer is owed to them. What somebody else says to the lamp meanwhile is answered behind it, and so is a line
//! of which nobody can tell whose it is: three short lines of other voices each took the answer to a call along, and whoever
//! had called heard nothing for 13 s (27 Dec, #13006).
//!
//! - Whose a line is, is known as two lines waiting beside each other are told ([`Same`]).
//! - Once they have heard some of it, only a line known to be another's leaves it alone, and none that calls the lamp by its
//!   name: whoever talks into a story is listened to. A line said over the lamp's own voice has no number, so it is
//!   "nobody can tell" nearly always (Mirror PM, 27 Dec).
//! - An answer that has run out once, with no moment to begin, gives way to whoever calls the lamp by its name, and both get
//!   one answer: told from its beginning just then, it kept somebody waiting 17.6 s after their own call (the lamp, 28 Dec,
//!   #13038). One that is only just ready stays. It gives way too where the name, or that it ran out, is known only with the
//!   verdict.
//! - Where one person is there and no second voice has been heard since they came, a line nobody can tell is theirs.
//! - Words that take something back ("No, don't!") do so if they may be theirs: nobody could undo what is done meanwhile.
//! - Words in need wait for nobody, whoever says them. A stop, a mute and a forget end every answer, as ever, in their own way.
//! - The voice is told as soon as the words are here (`call/pause`), before anybody has judged whom they were for, and once
//!   more before that is settled: another answer may be under way by then.
use crate::whose::Same;
use crate::{EarlierLine, Line, Mind};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Default)]
pub(crate) struct Behind {
    /// The lines answered now, the oldest first: none while no person is.
    answered: Mutex<Vec<EarlierLine>>,
    /// Newer lines, each with the line whose answer it leaves alone, the newest last.
    leaves: Mutex<VecDeque<(String, String)>>,
    voices: Mutex<Voices>,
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
    fn some_was_heard(&self, line: &str) -> bool {
        let unheard = matches!(self.senses.silent(), Some((of, None | Some(0))) if of == line);
        self.senses.voice_has(line) && !unheard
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
        if self.some_was_heard(&stays) && (unknown || calls()) {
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

/// The visit of whoever is there alone (contract 0.481).
fn alone(world: Option<&Value>) -> Option<String> {
    let [one] = world?["people"].as_array()?.as_slice() else {
        return None;
    };
    one["visit"]["id"].as_str().map(str::to_owned)
}
