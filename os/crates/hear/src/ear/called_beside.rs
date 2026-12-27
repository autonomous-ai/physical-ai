//! Somebody calls the lamp while a radio plays, or while others talk. The line is open since before that and grows quiet for
//! nobody, so no pause ends the caller's words. What is known for certain is that somebody was speaking already as the name was
//! said. The better reader hears the line from its start ([`crate::since_name`]), and its words are told to the mind as they come.
//! The mind reads which of them are the caller's (`call/pause`), and the line is cut where they were said: what came before is a
//! line of its own, the caller's is over, and the rest belongs to a voice that goes on beside them (contract 0.331).
use super::{Ear, monotonic_us};
use crate::{
    reading::Sound,
    somebody::{self, Of},
    words::Word,
};
use pai_msgs::{CallPause, NameHeard, NameInLine, WhoseVoice};

/// Whose voice called the lamp and whose speaks since, as passing numbers (`voices/whose`): that two are plainly another's
/// is told to the mind beside the words, and decides nothing here.
#[derive(Default)]
pub(super) struct Voices {
    /// Where the call begins in the line's sound, in samples.
    from: usize,
    /// Detector time, relative to the beginning of the whole recording.
    name_us: u64,
    /// Further reports of this hearing belong to this call. A different hearing may be in
    /// the sound that remains after the mind finds the end of the caller's words.
    hearing: u64,
    later: Vec<(u64, u64)>,
    asked: bool,
    caller: Option<u64>,
    now: Option<u64>,
}

impl Voices {
    pub(super) fn told(&mut self, of: Of, voice: Option<u64>) {
        match of {
            Of::Caller => self.caller = voice,
            Of::Now => self.now = voice,
            Of::Line => {}
        }
    }

    fn other(&self, voice: Option<u64>) -> Option<bool> {
        self.caller
            .zip(voice)
            .map(|(caller, other)| caller != other)
    }
}

/// What the mind is asked about.
pub(super) struct Asked {
    until_us: u64,
    /// All words in the line until then.
    words: Vec<Word>,
    /// Which judges were there to read it.
    judges: Vec<String>,
}

fn said(words: &[Word]) -> String {
    let words: Vec<&str> = words.iter().map(|word| word.word.as_str()).collect();
    words.join(" ")
}

impl Ear {
    /// The lamp's name was heard to begin at `began_us`.
    pub(super) fn named(&mut self, hearing: u64, began_us: u64) {
        if self.lines.start_us().is_none_or(|start| began_us <= start) {
            return;
        }
        if self.called {
            // One report per hearing, in sound time. Older writers (id zero) report just once.
            let voices = &mut self.voices;
            if hearing == 0
                || (hearing != voices.hearing && !voices.later.iter().any(|&(id, _)| id == hearing))
            {
                voices.later.push((hearing, began_us));
            }
            return;
        }
        let beside = self.lines.is_beside();
        if beside && let Some(turn) = self.lines.beside(false, monotonic_us()) {
            self.say_turn(&turn);
        }
        // The ordinary reader may already have heard other words, even
        // before its first settled transcript. Give the judge the whole line
        // including those earlier words. Never correct the opening of that earlier speech.
        let address = self
            .addresses
            .last()
            .filter(|(id, _)| self.lines.open() == Some(id.as_str()))
            .map(|(_, address)| address);
        let first = address.is_some_and(|a| a.heard(began_us.saturating_sub(self.began_us)));
        if beside || address.is_some_and(|a| a.words_before_name()) {
            self.hears_whole(hearing, began_us);
        } else if first
            && self.lines.open_by() == Some(pai_msgs::HeardBy::Parakeet)
            && let Some(service) = self.services.talk.clone()
        {
            // The room reader gives no word times. Listen from the call on for the first following words.
            let from = (began_us.saturating_sub(self.began_us) * 16 / 1_000) as usize;
            self.give(Sound::Following { from, service });
        }
    }

    /// Read the full line. Only the sample for comparing voices starts near the name.
    fn hears_whole(&mut self, hearing: u64, name_us: u64) {
        let from_us = name_us.saturating_sub(NameHeard::SAID_BEFORE_US);
        (self.called, self.asked_whose) = (true, None);
        let samples = from_us.saturating_sub(self.began_us) * 16 / 1_000;
        let from = usize::try_from(samples).unwrap_or(usize::MAX);
        self.voices = Voices {
            from,
            hearing,
            name_us: name_us.saturating_sub(self.began_us),
            ..Voices::default()
        };
        self.give(Sound::Beside {
            from: 0,
            service: (self.services.talk.as_ref())
                .unwrap_or(&self.services.live)
                .clone(),
        });
    }

    /// Asks whose voice called, by the first of their words, and from then on whose the newest sound is. Not of sound the
    /// lamp itself is in.
    fn asks_who_speaks(&mut self) {
        let length = WhoseVoice::ASKED_SAMPLES;
        let sound = self.turn.sound();
        let (of, from) = if self.voices.asked {
            (Of::Now, sound.len().saturating_sub(length))
        } else {
            (Of::Caller, self.voices.from)
        };
        // Nothing of the first piece is in the newest.
        let after = of == Of::Caller || from >= self.voices.from.saturating_add(length);
        let piece = sound.get(from..).and_then(|sound| sound.get(..length));
        let from_us = self.began_us + (from as u64).saturating_mul(1_000) / 16;
        let alone = self.lamp_us <= from_us;
        if let Some(piece) = piece.filter(|_| after && alone)
            && let Some(line) = self.lines.open()
        {
            self.whose.ask(somebody::Asked {
                line: line.to_owned(),
                of,
                since_us: from_us,
                sound: piece.to_vec(),
            });
            self.voices.asked = true;
        }
    }

    fn at_us(&self, seconds: f64) -> u64 {
        self.began_us + (seconds.max(0.0) * 1e6) as u64
    }

    /// The same timed words go to the judge and are used to cut its answer out.
    pub(super) fn since_name(&mut self, words: Vec<Word>) {
        let from = self.voices.from as f64 / 16_000.0;
        let Some(first) = words.iter().position(|word| word.to > from) else {
            return;
        };
        // Words of self-harm from the call on still wait for nobody (contract 0.153).
        if pai_care::said_harm(&said(&words[first..])) {
            self.cut(&words, first, words.len());
            return;
        }
        self.asks_who_speaks();
        let judges = self.judges();
        let waits = (self.asked_whose.as_ref())
            .is_some_and(|asked| asked.judges.iter().any(|judge| judges.contains(judge)));
        let until_us = words.last().map_or(0, |last| self.at_us(last.to));
        if waits || judges.is_empty() {
            return;
        }
        let at = self.voices.name_us as f64 / 1_000_000.0;
        let index = words
            .iter()
            .position(|word| word.to >= at)
            .unwrap_or(words.len() - 1);
        let Ok(word) = u16::try_from(index) else {
            return;
        };
        let name = NameInLine {
            word,
            before_other: self.voices.other(self.lines.first_voice()),
            after_other: self.voices.other(self.voices.now),
        };
        if let Some(line) = self.lines.since_name(until_us, &said(&words), name) {
            self.say_line(&line);
            self.asked_whose = Some(Asked {
                until_us,
                words,
                judges,
            });
        }
    }

    /// Whether `answer` is about those words. Theirs are cut out, once others' follow.
    pub(super) fn whose_words(&mut self, answer: &CallPause) -> bool {
        let asked = (self.asked_whose).take_if(|asked| asked.until_us == answer.until_us);
        let Some(asked) = asked else {
            return false;
        };
        if let Some((from, to)) = answer.theirs {
            let (from, to) = (usize::from(from), usize::from(to));
            // The judge saw both sides of the call, even when neither voice was known.
            if from < to && to <= asked.words.len() {
                self.cut(&asked.words, from, to);
            }
        }
        true
    }

    /// The caller said `words` from the one at `from` up to the one at `to`. Until somebody has spoken after them, only what
    /// came before is cut off.
    fn cut(&mut self, words: &[Word], from: usize, to: usize) {
        // In the middle between two words, or at the outermost one's edge.
        let at = |n: usize| {
            let before = n.checked_sub(1).and_then(|n| words.get(n));
            let next = words.get(n).map(|next| next.from);
            let before = before.map(|before| before.to).or(next);
            before.map(|before| self.at_us(f64::midpoint(before, next.unwrap_or(before))))
        };
        let (begins, ends) = (at(from), at(to));
        let theirs = said(&words[from..to]);
        // What came before was heard by the room's reader together with theirs.
        let first = from != 0 && begins.is_some_and(|at_us| self.another(at_us, None));
        if ends.is_some_and(|at_us| self.another(at_us, Some(theirs))) {
            if let Some(turn) = self.lines.beside(true, monotonic_us()) {
                self.say_turn(&turn);
            }
            // Only the remaining sound can start another call. A repeated name within the
            // caller's words went with them, even if it was a separate hearing.
            for (id, at) in std::mem::take(&mut self.voices.later) {
                if at > self.began_us {
                    self.begins_better();
                    self.named(id, at);
                }
            }
        } else if first {
            // Only the prefix was cut. Keep later names until the caller's end is known.
            let later = std::mem::take(&mut self.voices.later);
            self.hears_whole(self.voices.hearing, self.began_us);
            self.voices.later = later;
        }
    }

    /// Somebody else spoke from `at_us` on in the open line: it was over there, with these `words`, and theirs begins. False
    /// if nobody spoke before then, or since.
    fn another(&mut self, at_us: u64, words: Option<String>) -> bool {
        let Some(another) = self.turn.another(at_us) else {
            return false;
        };
        self.give(Sound::Another {
            spoke: another.spoke,
            words,
        });
        if let Some(turn) = self.lines.ended(another.spoke_us, monotonic_us()) {
            self.say_turn(&turn);
        }
        (self.began_us, self.whose_asked, self.asked) = (another.at_us, false, None);
        self.began(another.at_us, another.sound);
        if let Some(since_us) = another.pauses_since_us {
            self.paused(since_us);
        }
        true
    }
}
