//! Somebody calls the lamp while a radio plays, or while others talk. The line is open since before that and grows quiet for
//! nobody, so no pause ends the caller's words. What is known for certain is that somebody was speaking already as the name was
//! said. The better reader hears the line from its start ([`crate::since_name`]), and its words are told to the mind as they come.
//! The mind reads which of them are the caller's (`call/pause`), and the line is cut where they were said: what came before is a
//! line of its own, the caller's is over, and the rest belongs to a voice that goes on beside them (contract 0.331).
//! A voice that begins only after the call is known by the words: the mind's answer at a pause says so (contract 0.450).
use super::{Ear, Woke, monotonic_us};
use crate::{
    reading::Sound,
    since_name::Followed,
    somebody::{self, Of},
    words::{COVERED, Word},
};
use pai_msgs::{CallPause, Finished, NameHeard, NameInLine, WhoseVoice, address};
use std::time::Instant;

/// One time the lamp's name was heard in the open line.
pub(super) struct Called {
    /// Which hearing: a report of the same one is no other call ([`NameHeard::hearing`]).
    hearing: u64,
    pub(super) began_us: u64,
}

impl Called {
    /// Since when it can have been said: "Hey" comes before the name's first sign.
    pub(super) fn may_begin_us(&self) -> u64 {
        let first_us = match self.hearing {
            0 => self.began_us,
            first_us => first_us.min(self.began_us),
        };
        first_us.saturating_sub(NameHeard::SAID_BEFORE_US)
    }
}

/// Whose voice called the lamp and whose speaks since, as passing numbers (`voices/whose`): that two are plainly another's
/// is told to the mind beside the words, and decides nothing here.
#[derive(Default)]
pub(super) struct Voices {
    /// Where the call begins in the line's sound, in samples.
    from: usize,
    /// Where the name is, relative to the beginning of the whole recording: as it was heard, or else as it stands in the words. None
    /// where nobody has it.
    name_us: Option<u64>,
    /// It was heard. One that was only read gives way to it.
    heard: bool,
    /// Since when the piece sounds by which the caller is known, once that was asked.
    asked_us: Option<u64>,
    caller: Option<u64>,
    /// Whose the newest piece is that was told, and since when it sounds. Words go on while that is asked: it is nobody's
    /// voice in those after it.
    now: Option<(u64, u64)>,
}

/// How long a piece lasts that a voice is known by.
const PIECE_US: u64 = WhoseVoice::ASKED_SAMPLES as u64 * 1_000 / 16;

impl Voices {
    /// Whose the piece since `since_us` is. One of the call before this one says nothing of this one.
    pub(super) fn told(&mut self, of: Of, since_us: u64, voice: Option<u64>) {
        let Some(asked_us) = self.asked_us else {
            return;
        };
        match of {
            Of::Caller if since_us == asked_us => self.caller = voice,
            Of::Now if since_us >= asked_us + PIECE_US => {
                self.now = voice.map(|voice| (since_us, voice));
            }
            Of::Caller | Of::Now | Of::Line => {}
        }
    }

    /// Whose the piece since `since_us` is, as it is known by now.
    pub(super) fn known_better(&mut self, since_us: u64, voice: Option<u64>) {
        if self.asked_us == Some(since_us) {
            self.caller = voice;
        } else if (self.now).is_some_and(|(now_us, _)| now_us == since_us) {
            self.now = voice.map(|voice| (since_us, voice));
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
    /// Answered: from this word on all of them are the caller's, who has finished. Others may be heard after that and not be
    /// understood.
    all_from: Option<usize>,
    /// What the reader has by now, where that came while this was asked and is other words: asked about with the answer.
    later: Option<Followed>,
}

/// How the reading of a call among others went, in counts and times. A line stood open for ten seconds in which nobody was asked whose
/// the words are (29 Dec), and nothing said which it was: a reader that sends nothing, one that is behind, or words taken back.
pub(super) struct Went {
    line: String,
    asked: usize,
    asked_at: Option<Instant>,
    /// Of the reader's newest result: when it came, how many words there are, how many of them reach the name, and how far it is
    /// behind the sound, in seconds.
    heard_at: Instant,
    words: usize,
    from_name: usize,
    behind: f64,
    /// Results since the mind was last asked.
    since: usize,
}

impl Went {
    pub(super) fn told(&self, unanswered: bool) -> String {
        let ago = |at: Instant| format!("{:.1} s before its end", at.elapsed().as_secs_f64());
        format!(
            "line {}, called among others: asked whose words {} times, last {}{}; {} results since, the newest {}, {} words, {} from the name on, {:.1} s behind the sound",
            self.line,
            self.asked,
            self.asked_at.map_or_else(|| "never".to_owned(), ago),
            if unanswered { ", no answer yet" } else { "" },
            self.since,
            ago(self.heard_at),
            self.words,
            self.from_name,
            self.behind,
        )
    }
}

fn said(words: &[Word]) -> String {
    let words: Vec<&str> = words.iter().map(|word| word.word.as_str()).collect();
    words.join(" ")
}

impl Ear {
    /// The lamp's name was `heard`, and told at `sent_us`.
    pub(super) fn named(&mut self, heard: NameHeard, sent_us: u64) {
        let (hearing, began_us) = (heard.hearing, heard.began_us(sent_us));
        let others_spoke = self.called_in_mid_sentence(heard.first_us(sent_us));
        // One said before this line began called in the line before it: a hearing is told again as it is over (contract
        // 0.342), and theirs may be cut out by then.
        if self.lines.start_us().is_none_or(|start| began_us <= start) {
            return;
        }
        match (self.calls.iter_mut()).find(|call| hearing != 0 && call.hearing == hearing) {
            Some(call) => call.began_us = began_us,
            None => self.calls.push(Called { hearing, began_us }),
        }
        self.another = false;
        // Known by the sound alone, so also of a line that stays here while the lamp sleeps.
        let since_us = heard
            .first_us(sent_us)
            .saturating_sub(NameHeard::SAID_BEFORE_US);
        self.turn.called(since_us);
        if self.opened_by_a_call() {
            // It was told after they had said more.
            let open = self.lines.open();
            self.more_said.retain(|line| Some(line.as_str()) != open);
        }
        // Each call is cut out in its turn, the first one first. Asleep the better reader isn't asked, and the room's has no word's time.
        // Read without it, the line is read anew from there: that is their place, for certain.
        let unheard = self.called && !self.voices.heard;
        if self.called && !unheard || self.services.asleep.stays_here() {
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
        // What was said before the name is what came before its first sign, not before the ear was sure of it.
        let first_us = heard.first_us(sent_us).saturating_sub(self.began_us);
        let first = address.is_some_and(|a| a.heard(first_us));
        // Somebody spoke before the name, whether or not a reader could write it: of half a minute in a language it wasn't told it had
        // no word, and whose words follow was never asked (Echo's room on #13038, 28 Dec).
        // Said once more, others may have spoken since: what the first call asked for is cut out before it.
        if beside
            || unheard
            || others_spoke
            || self.calls.len() > 1
            || address.is_some_and(|a| a.words_before_name())
            || !self.opened_by_a_call()
        {
            // From its "Hey" on.
            let call_us = (heard.first_us(sent_us)).saturating_sub(NameHeard::SAID_BEFORE_US);
            self.hears_whole(Some(self.calls[0].began_us), Some(call_us));
        } else if first
            && self.lines.open_by() == Some(pai_msgs::HeardBy::Parakeet)
            && let Some(service) = self.services.talk.clone()
        {
            // The room reader gives no word times. Listen from the call on for the first following words.
            let from = (began_us.saturating_sub(self.began_us) * 16 / 1_000) as usize;
            self.give(Sound::Following { from, service });
        }
    }

    /// Something like the lamp's name was heard, and others had spoken in the line before it. Their talk may never pause, so the mind is asked
    /// whose the words are from there on, as where the name was only read. It calls nobody: with no words of a caller's nothing is cut, and
    /// one that is surely heard takes its place. Among many voices it is surely heard in few calls, and nobody was asked in half of those
    /// whose line stood open (30 Dec, `tools/brain-counts/hear/after/why_the_ear_held.py`).
    pub(super) fn like_its_name(&mut self, heard: NameHeard, sent_us: u64) {
        let first_us = heard.first_us(sent_us);
        let call_us = first_us.saturating_sub(NameHeard::SAID_BEFORE_US);
        if self.called || self.services.asleep.stays_here() || !self.turn.others_before(call_us) {
            return;
        }
        self.hears_whole(Some(first_us), Some(call_us));
        self.voices.heard = false;
    }

    /// Its name, begun at `began_us`, in a sentence that went on as the lamp woke, a television's that never ends say: somebody
    /// speaks to it from there on. What came before is nobody's, and the rest is a line. Whether it was so.
    fn called_in_mid_sentence(&mut self, began_us: u64) -> bool {
        let Woke::MidSentence(since_us) = self.woke else {
            return false;
        };
        if began_us < since_us {
            return false;
        }
        let from_us = (began_us.saturating_sub(NameHeard::SAID_BEFORE_US)).max(since_us);
        let Some(theirs) = self.turn.another(from_us) else {
            // They called as it woke: nobody spoke before them, and all that is open is theirs. Somebody did, and their own
            // sound isn't read yet: the name is told once more as it is over.
            let Some(from_us) = (self.turn.from_us()).filter(|_| !self.turn.spoke_before(from_us))
            else {
                return false;
            };
            self.woke = Woke::No;
            (self.began_us, self.whose_asked, self.asked) = (from_us, false, None);
            self.began(from_us, self.turn.sound().to_vec());
            return true;
        };
        self.woke = Woke::No;
        (self.began_us, self.whose_asked, self.asked) = (theirs.at_us, false, None);
        self.began(theirs.at_us, theirs.sound);
        if let Some(since_us) = theirs.pauses_since_us {
            self.paused(since_us);
        }
        true
    }

    /// By the words at a pause, somebody else has spoken on after whoever called the lamp in this line (contract 0.450). The mind says
    /// so only of a line that is the lamp's: with no name heard in it too, as when it is only read. Then its place among the words counts.
    pub(super) fn others_follow(&mut self) {
        if !self.called && !self.services.asleep.stays_here() {
            self.hears_whole(self.calls.first().map(|call| call.began_us), None);
        }
    }

    /// The mind, which knows that others speak on, says of a pause before that that whoever called was done there: theirs is over at that
    /// pause, and the rest is the others'. Only of a line that opens with the call: where others spoke first it isn't known where theirs
    /// begins. Whether it was so.
    pub(super) fn ends_where_they_were_done(&mut self, done_us: u64) -> bool {
        let follow = self.follow_us.is_some_and(|follow_us| done_us < follow_us);
        if !follow || !self.opened_by_a_call() || !self.another(done_us, None) {
            return false;
        }
        if let Some(turn) = self.lines.beside(true, monotonic_us()) {
            self.say_turn(&turn);
        }
        // Called again behind that pause: whoever calls is waited for, as after a cut.
        if let Some(next_us) = self.calls.first().map(|call| call.began_us) {
            self.begins_better();
            if let Some(turn) = self.lines.beside(false, monotonic_us()) {
                self.say_turn(&turn);
            }
            self.hears_whole(Some(next_us), None);
        }
        true
    }

    /// The line's words are for somebody else after all. With no name heard in it nobody called: nothing is cut out of it.
    fn is_for_others(&mut self) {
        if self.called && !self.voices.heard {
            (self.called, self.broke_off, self.asked_whose) = (false, false, None);
        }
    }

    /// The call the mind is asked about: the one at `name_us`, `heard` there or read.
    fn asks_of(&mut self, name_us: u64, heard: bool) {
        let from_us = name_us.saturating_sub(NameHeard::SAID_BEFORE_US);
        let samples = from_us.saturating_sub(self.began_us) * 16 / 1_000;
        self.voices = Voices {
            from: usize::try_from(samples).unwrap_or(usize::MAX),
            name_us: Some(name_us.saturating_sub(self.began_us)),
            heard,
            ..Voices::default()
        };
    }

    /// Read the full line. Only the sample for comparing voices starts near the name, if one was heard. `call_us`: since when they call, if that is just now.
    fn hears_whole(&mut self, name_us: Option<u64>, call_us: Option<u64>) {
        (self.called, self.broke_off, self.asked_whose) = (true, false, None);
        match name_us {
            Some(name_us) => self.asks_of(name_us, true),
            None => self.voices = Voices::default(),
        }
        let call = call_us.map(|at_us| at_us.saturating_sub(self.began_us) * 16 / 1_000);
        self.give(Sound::Beside {
            call: call.and_then(|call| usize::try_from(call).ok()),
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
        let (of, from) = if self.voices.asked_us.is_some() {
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
            self.voices.asked_us.get_or_insert(from_us);
        }
    }

    fn at_us(&self, seconds: f64) -> u64 {
        self.began_us + (seconds.max(0.0) * 1e6) as u64
    }

    /// Which of `words` sounded between the two, from the first up to, not with, the second number; none if none did.
    fn words_in(&self, words: &[Word], from_us: u64, to_us: u64) -> Option<(u16, u16)> {
        let sounds = |word: &Word| self.at_us(word.from) < to_us && self.at_us(word.to) > from_us;
        let first = words.iter().position(sounds)?;
        let last = words.iter().rposition(sounds)?;
        u16::try_from(first).ok().zip(u16::try_from(last + 1).ok())
    }

    /// The same timed words go to the judge and are used to cut its answer out.
    pub(super) fn since_name(&mut self, followed: Followed) {
        self.reads_on(followed, true);
    }

    /// The same of a result that was noted already, when its turn to be asked about comes: `new` is false.
    fn reads_on(&mut self, Followed { words, listened }: Followed, new: bool) {
        // Taken back since.
        if !self.called {
            return;
        }
        if self.voices.name_us.is_none()
            && let Some(name) = words.iter().find(|word| address::has_name(&word.word))
        {
            self.asks_of(self.at_us(name.from), false);
        }
        if new {
            self.went(&words, listened);
        }
        // Nobody has a name in it, and none is made up: the mind can't say whose words are whose without one (4 of 20 right, 29 Dec).
        let Some(name_us) = self.voices.name_us else {
            return;
        };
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
        if self.others_unread(&words, listened) {
            return;
        }
        let judges = self.judges();
        let waits = (self.asked_whose.as_ref())
            .is_some_and(|asked| asked.judges.iter().any(|judge| judges.contains(judge)));
        let until_us = words.last().map_or(0, |last| self.at_us(last.to));
        if waits || judges.is_empty() {
            if let Some(asked) = self.asked_whose.as_mut().filter(|_| waits) {
                // Nothing may come after them, and nobody would ask.
                // Words that reach further: the question of them ends elsewhere, so no answer to this one is taken for it.
                let end = |words: &[Word]| words.last().map_or(0.0, |last| last.to);
                let more = end(&words) > end(&asked.words) && said(&words) != said(&asked.words);
                asked.later = more.then_some(Followed { words, listened });
            }
            return;
        }
        let at = name_us as f64 / 1_000_000.0;
        // The reader is behind the sound: until a word reaches the name, the last one there is somebody else's.
        let index = words.iter().position(|word| word.to >= at);
        let Some(word) = index.and_then(|index| u16::try_from(index).ok()) else {
            return;
        };
        let after = self.voices.now.and_then(|(since_us, voice)| {
            let of = self.words_in(&words, since_us, since_us + PIECE_US)?;
            Some((self.voices.other(Some(voice))?, of))
        });
        let name = NameInLine {
            word,
            before_other: self.voices.other(self.lines.first_voice()),
            after_other: after.map(|(other, _)| other),
            after_words: after.map(|(_, of)| of),
        };
        if let Some(line) = self.lines.since_name(until_us, &said(&words), name) {
            self.say_line(&line);
            if let Some(went) = &mut self.beside {
                (went.asked, went.asked_at, went.since) = (went.asked + 1, Some(Instant::now()), 0);
            }
            self.asked_whose = Some(Asked {
                until_us,
                words,
                judges,
                all_from: None,
                later: None,
            });
        }
    }

    /// Notes the reader's newest result, for the journal.
    fn went(&mut self, words: &[Word], listened: f64) {
        let Some(line) = self.lines.open() else {
            return;
        };
        let at = self.voices.name_us.unwrap_or_default() as f64 / 1_000_000.0;
        let before = self.beside.take().filter(|went| went.line == line);
        self.beside = Some(Went {
            line: line.to_owned(),
            asked: before.as_ref().map_or(0, |went| went.asked),
            asked_at: before.as_ref().and_then(|went| went.asked_at),
            heard_at: Instant::now(),
            words: words.len(),
            from_name: words.iter().filter(|word| word.to >= at).count(),
            behind: self.turn.sound().len() as f64 / 16_000.0 - listened,
            since: before.map_or(0, |went| went.since) + 1,
        });
    }

    /// Whether `answer` is about those words. Theirs are cut out, once others' follow.
    pub(super) fn whose_words(&mut self, answer: &CallPause) -> bool {
        // Said of a pause that is being asked about, it is no answer to that question: it ends it.
        if answer.to_others == Some(true) {
            self.is_for_others();
        }
        let asked = (self.asked_whose).take_if(|asked| asked.until_us == answer.until_us);
        let Some(mut asked) = asked else {
            return false;
        };
        let later = asked.later.take();
        let line = self.lines.open().map(str::to_owned);
        if let Some((from, to)) = answer.theirs {
            let (from, to) = (usize::from(from), usize::from(to));
            // The judge saw both sides of the call, even when neither voice was known.
            if from < to && to < asked.words.len() {
                self.cut(&asked.words, from, to);
            } else if from < to && to == asked.words.len() {
                self.asked_whose = Some(Asked {
                    all_from: Some(from),
                    ..asked
                });
            }
        } else if answer.finished == Finished::No
            && let Some(next_us) = self.calls.get(1).map(|call| call.began_us)
            && next_us < asked.until_us
        {
            // They called again, and by all those words the call before it asked for nothing whole.
            self.calls.remove(0);
            self.asks_of(next_us, true);
        }
        // A line that was cut is another one, and is read anew.
        if let Some(later) = later.filter(|_| self.lines.open() == line.as_deref()) {
            self.reads_on(later, false);
        }
        true
    }

    /// They have finished, and no word follows theirs: somebody who then speaks for longer than any word of the line took, with the reader
    /// listening, is somebody else whom it can't make out, in another language say. Theirs are cut out there, as before words that it
    /// can. Among such people a call stood open for as long as they talked (Echo's rooms on #13038, 28 Dec). Whoever goes on themselves
    /// has words, and is asked about anew. Whether there is nothing to ask now.
    fn others_unread(&mut self, words: &[Word], listened: f64) -> bool {
        let asked = self.asked_whose.as_ref();
        let Some(asked) = asked.filter(|asked| asked.all_from.is_some()) else {
            return false;
        };
        let until = asked.words.last().map_or(0.0, |last| last.to);
        let more = (words.last()).is_none_or(|word| word.to > until + COVERED);
        // A reader may write its last word anew, where it stands (Arena on #13038, 28 Dec).
        if more || said(words) != said(&asked.words) {
            self.asked_whose = None;
            return false;
        }
        let longest = (words.iter().map(|word| word.to - word.from)).fold(0.0, f64::max);
        let spoke_us = (self.turn).spoken_us(self.at_us(until), self.at_us(listened));
        if spoke_us > (longest * 1e6) as u64
            && let Some(asked) = self.asked_whose.take()
            && let Some(from) = asked.all_from
        {
            self.cut(&asked.words, from, asked.words.len());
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
        let heard = self.voices.heard;
        let first = from != 0 && begins.is_some_and(|at_us| self.another(at_us, None));
        if ends.is_some_and(|at_us| self.another(at_us, Some(theirs))) {
            if let Some(turn) = self.lines.beside(true, monotonic_us()) {
                self.say_turn(&turn);
            }
            // The next call was heard before this one was cut out. A name repeated within the caller's words went with them,
            // even if it was a hearing of its own.
            if let Some(next_us) = self.calls.first().map(|call| call.began_us) {
                self.begins_better();
                // Whoever calls is waited for: only what is left after the last of them goes on by itself.
                if let Some(turn) = self.lines.beside(false, monotonic_us()) {
                    self.say_turn(&turn);
                }
                self.hears_whole(Some(next_us), None);
            }
        } else if first {
            // Only the prefix was cut: still theirs alone, from its beginning on.
            self.hears_whole(heard.then_some(self.began_us), None);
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
        self.lines.cut_short();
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
