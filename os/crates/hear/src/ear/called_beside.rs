//! Somebody calls the lamp while a radio plays, or while others talk. The line is open since before that and grows quiet for
//! nobody, so no pause ends the caller's words. What is known for certain is that somebody was speaking already as the name was
//! said. From there on the better reader hears along ([`crate::since_name`]), and its words are told to the mind as they come.
//! The mind reads which of them are the caller's (`call/pause`), and the line is cut where they were said: what came before is a
//! line of its own, the caller's is over, and the rest belongs to a voice that goes on beside them (contract 0.331).
use super::{Ear, monotonic_us};
use crate::{
    reading::Sound,
    somebody::{self, Of},
    words::Word,
};
use pai_msgs::{CallPause, NameHeard, WhoseVoice};

/// Whose voice called the lamp and whose speaks since, as passing numbers (`voices/whose`): that two are plainly another's
/// is told to the mind beside the words, and decides nothing here.
#[derive(Default)]
pub(super) struct Voices {
    /// Where the call begins in the line's sound, in samples.
    from: usize,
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

    fn another(&self) -> bool {
        (self.caller.zip(self.now)).is_some_and(|(caller, now)| caller != now)
    }
}

/// What the mind is asked about.
pub(super) struct Asked {
    until_us: u64,
    /// All words from the name on until then.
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
    pub(super) fn named(&mut self, began_us: u64) {
        // Said twice, it is the same call: what is theirs began with the first. One said before this line began called in the
        // line before it: a hearing is told again as it is over (contract 0.342), and theirs may be cut out by then.
        if self.called || self.lines.start_us().is_none_or(|start| began_us <= start) {
            return;
        }
        let beside = self.lines.is_beside();
        if beside && let Some(turn) = self.lines.beside(false, monotonic_us()) {
            self.say_turn(&turn);
        }
        // The ordinary reader may already have heard other words, even
        // before its first settled transcript. Give the judge the part from
        // the name on. Never correct the opening of that earlier speech.
        let from_us = began_us.saturating_sub(NameHeard::SAID_BEFORE_US);
        let address = self
            .addresses
            .last()
            .filter(|(id, _)| self.lines.open() == Some(id.as_str()))
            .map(|(_, address)| address);
        let first = address.is_some_and(|a| a.heard(began_us.saturating_sub(self.began_us)));
        if beside || address.is_some_and(|a| a.words_before_name()) {
            self.hears_since(from_us);
        } else if first
            && self.lines.open_by() == Some(pai_msgs::HeardBy::Parakeet)
            && let Some(service) = self.services.talk.clone()
        {
            // The room reader gives no word times. Listen from the call on for the first following words.
            let from = (began_us.saturating_sub(self.began_us) * 16 / 1_000) as usize;
            self.give(Sound::Following { from, service });
        }
    }

    /// From `from_us` on, words may be the caller's.
    fn hears_since(&mut self, from_us: u64) {
        (self.called, self.asked_whose) = (true, None);
        let samples = from_us.saturating_sub(self.began_us) * 16 / 1_000;
        let from = usize::try_from(samples).unwrap_or(usize::MAX);
        self.voices = Voices {
            from,
            ..Voices::default()
        };
        self.give(Sound::Beside {
            from,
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

    /// Every word of the open line since the lamp's name. The mind is asked about them once it has said what it was asked before.
    pub(super) fn since_name(&mut self, words: Vec<Word>) {
        // Words of self-harm wait for nobody's judgement (contract 0.153).
        if pai_care::said_harm(&said(&words)) {
            self.cut(&words, 0, words.len());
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
        let another = self.voices.another();
        if let Some(line) = self.lines.since_name(until_us, &said(&words), another) {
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
            // The judge saw only the tail. It cannot tell whether the
            // question came before the name. Keep the opening with the
            // caller unless the earlier voice was positively different.
            let other = self
                .lines
                .first_voice()
                .zip(self.voices.caller)
                .is_some_and(|(before, caller)| before != caller);
            if to <= asked.words.len() && other {
                self.cut(&asked.words, from, to);
            } else if to < asked.words.len() && to > 0 && self.voices.another() {
                // A different speaker followed. Read the caller whole up to
                // that switch, including what they said before the name.
                let end = f64::midpoint(asked.words[to - 1].to, asked.words[to].from);
                if self.another(self.at_us(end), None)
                    && let Some(turn) = self.lines.beside(true, monotonic_us())
                {
                    self.say_turn(&turn);
                }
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
        let first = begins.is_some_and(|at_us| self.another(at_us, None));
        if ends.is_some_and(|at_us| self.another(at_us, Some(theirs))) {
            if let Some(turn) = self.lines.beside(true, monotonic_us()) {
                self.say_turn(&turn);
            }
        } else if first {
            // Still theirs alone, from its beginning on.
            self.hears_since(self.began_us);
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
