//! When each marked phrase of the lamp's words plays (`voice/phrase`,
//! `docs/brain-v3-contract.md`). The second route sends the coordinator the
//! marks, each piece's words, and its sound as it comes
//! ([`Phrases::observe`]): it is a process of its own, so nothing kept here
//! reaches the one from the other. The coordinator says what the speaker
//! has. Between the two, a mark's place in the words becomes a time at the
//! speaker.
//!
//! The voice has no letter times from the speech service, so inside a piece a
//! mark's place is its share of what the piece takes to say ([`spoken`]). A
//! piece's first word is exact.
use crate::provider_worker::ProviderOutput;
use pai_msgs::{PhrasesEnd, VoicePhrase, WordMark};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// Samples of a spoken character ([`spoken`]), while its piece's sound is
/// still coming: 15 a second (measured: 15.5, from 13.8 to 17.2).
const CHARACTER_SAMPLES: u64 = pai_audio::RENDER_RATE as u64 / 15;

/// The longest an answer cut unheard may still be said in another line's
/// place (`kept_round::KEPT_FOR`).
const KEPT_FOR_US: u64 = 20_000_000;

/// A piece of the answer, as it is sent to the speaker.
#[derive(Debug, Default)]
struct Piece {
    /// Its words; none for a wait sound.
    words: String,
    samples: u64,
    /// All of its sound has come.
    over: bool,
}

/// One answer's marks and pieces.
#[derive(Debug)]
struct Answer {
    request: u64,
    /// What it is told under: the line it answers, from its start
    /// ([`Phrases::begin`]), else none until a phrase is marked. With one,
    /// its end is told too.
    of: Option<String>,
    /// Its `began` is not told yet.
    owes_began: bool,
    /// Its `began` is told.
    began: bool,
    /// The marks not told yet, in the order of their places.
    marks: Vec<WordMark>,
    pieces: Vec<Piece>,
    /// The coordinator has had it as its reply.
    seen: bool,
    /// Some of it played, or a phrase of it was told.
    sounded: bool,
    /// The route is done with it and sent no sound: nothing is left to say
    /// in another line's place.
    silent: bool,
}

#[derive(Debug, Default)]
struct Held {
    answer: Option<Answer>,
    /// The ends of answers a newer one took the place of, not told yet.
    gone: Vec<VoicePhrase>,
    /// The last answer told over: what still comes of it is nothing's.
    over: Option<u64>,
    /// The end of an answer cut before any of it was heard, and until when
    /// it is kept back: a line with no words says that answer in its own
    /// place (`kept_round`), under the same `of`, and then it was no end.
    kept: Option<(VoicePhrase, u64)>,
    /// The mind's own line a newer line cut, and its words not said whole.
    cut_line: Option<(u64, Vec<String>)>,
}

impl Held {
    /// `answer` was cut: its end, told now if any of it was heard.
    fn cut(&mut self, answer: Answer, now_us: u64) {
        let over = answer.sounded || answer.silent;
        if !over && answer.began {
            self.gone.extend(answer.holds(false, now_us));
        }
        for end in answer.ended(PhrasesEnd::Cut, now_us) {
            if over {
                self.gone.push(end);
            } else {
                let until_us = now_us.saturating_add(KEPT_FOR_US);
                let older = self.kept.replace((end, until_us));
                self.gone.extend(older.map(|(end, _)| end));
            }
        }
    }
}

/// The newest answer's phrases, the coordinator's.
#[derive(Debug, Default)]
pub struct Phrases {
    held: Mutex<Held>,
}

/// The process's one. The second worker has its own, which nothing fills:
/// what the coordinator keeps here is not there.
pub fn shared() -> Arc<Phrases> {
    static SHARED: OnceLock<Arc<Phrases>> = OnceLock::new();
    SHARED.get_or_init(Arc::default).clone()
}

/// How long `words` take to say, in characters: no spaces, no speech tag
/// (`[soft]`), and a pause for each comma and stop. The pauses are measured:
/// 36 two-part sentences in three of macOS's voices (23 Dec) put 32 phrases
/// within 0.2 s of where they start, the worst 0.34 s off; with none
/// counted, 26 and 0.52 s.
fn spoken(words: &str) -> u64 {
    let mut in_a_tag = false;
    let mut said = 0;
    for c in words.chars() {
        said += match c {
            '[' => {
                in_a_tag = true;
                0
            }
            ']' => {
                in_a_tag = false;
                0
            }
            _ if in_a_tag || c.is_whitespace() => 0,
            ',' | ';' | ':' => 5,
            '.' | '!' | '?' => 6,
            _ => 1,
        };
    }
    said
}

/// [`spoken`] of a whole piece, whose last stop has no pause after it.
fn spoken_whole(words: &str) -> u64 {
    let last = |c: char| c.is_whitespace() || ",;:.!?".contains(c);
    spoken(words.trim_end_matches(last)) + 1
}

/// The sentences of a said line not played whole after `handed` samples of
/// it: `words` are its pieces, `ends` where the sound of each one done ends
/// and `put` how much has come ([`Phrases::laid`]). The one it was cut in is
/// said from its start.
pub fn rest_of_line(words: &[String], ends: &[u64], put: u64, handed: u64) -> Vec<String> {
    let mut from = 0;
    let mut pieces = Vec::new();
    for (at, piece) in words.iter().enumerate() {
        let whole = spoken_whole(piece);
        let samples = match ends.get(at) {
            Some(end) => end.saturating_sub(from),
            // Not all here yet: as long as its words take, or as what has
            // come of it, if that is more.
            None => put.saturating_sub(from).max(whole * CHARACTER_SAMPLES),
        };
        from += samples;
        let (mut said, mut told) = (String::new(), 0);
        for sentence in sentences(piece) {
            said.push_str(sentence);
            let until = samples * spoken(&said).min(whole) / whole;
            pieces.push(crate::said_as_heard::Piece {
                words: Some(sentence.to_owned()),
                samples: until - told,
            });
            told = until;
        }
        // Rounding, or a stop with no letters, leaves its end to its last.
        if let Some(last) = pieces.last_mut() {
            last.samples += samples - told;
        }
    }
    crate::said_as_heard::unheard(&pieces, handed)
}

/// `words` cut after each stop that a space follows, every character kept.
fn sentences(words: &str) -> Vec<&str> {
    let mut all = Vec::new();
    let mut from = 0;
    let mut stopped = false;
    for (at, c) in words.char_indices() {
        if stopped && c.is_whitespace() {
            all.push(&words[from..at]);
            from = at;
        }
        stopped = matches!(c, '.' | '!' | '?');
    }
    all.push(&words[from..]);
    all
}

impl Answer {
    /// Where in the answer's sound, in samples, the phrase after its first
    /// `at` characters starts; none while that isn't known.
    fn place(&self, at: u32) -> Option<u64> {
        let (mut before, mut sound) = (at as usize, 0);
        for (index, piece) in self.pieces.iter().enumerate() {
            let characters = piece.words.chars().count();
            if before >= characters {
                before -= characters;
                sound += piece.samples;
                continue;
            }
            if piece.over && piece.samples == 0 {
                // It has no sound of its own: it starts with the next piece
                // of words that has some, and no wait sound is that.
                let mut later = self.pieces[index + 1..].iter();
                return later
                    .any(|piece| piece.samples > 0 && !piece.words.is_empty())
                    .then_some(sound);
            }
            let ahead: String = piece.words.chars().take(before).collect();
            let whole = spoken_whole(&piece.words);
            // Past its last word is its end: the next piece's start.
            let ahead = spoken(&ahead).min(whole);
            // Still coming, it is as long as its words take, or as what has
            // come of it, if that is more.
            let samples = if piece.over {
                piece.samples
            } else {
                piece.samples.max(whole * CHARACTER_SAMPLES)
            };
            let share = samples * ahead / whole;
            return (piece.over || share < piece.samples).then_some(sound + share);
        }
        None
    }

    fn phrase(of: &str, mark: String, at_us: u64) -> VoicePhrase {
        VoicePhrase {
            of: of.to_owned(),
            began: None,
            mark: Some(mark),
            at_us,
            ended: None,
        }
    }

    /// Its start, if it owes one.
    fn began(&mut self, at_us: u64) -> Option<VoicePhrase> {
        if !std::mem::take(&mut self.owes_began) {
            return None;
        }
        self.began = true;
        self.holds(true, at_us)
    }

    /// That it has the voice, or has it no more though it may still be said.
    fn holds(&self, began: bool, at_us: u64) -> Option<VoicePhrase> {
        Some(VoicePhrase {
            of: self.of.clone()?,
            began: Some(began),
            mark: None,
            at_us,
            ended: None,
        })
    }

    /// Its end, if it is told under anything.
    fn ended(self, how: PhrasesEnd, at_us: u64) -> Vec<VoicePhrase> {
        let Some(of) = self.of else {
            return Vec::new();
        };
        // What was marked after the last word goes as the words end.
        let mut told: Vec<_> = self
            .marks
            .into_iter()
            .filter(|_| how == PhrasesEnd::Done)
            .map(|mark| Self::phrase(&of, mark.id, at_us))
            .collect();
        told.push(VoicePhrase {
            of,
            began: None,
            mark: None,
            at_us,
            ended: Some(how),
        });
        told
    }
}

/// What the speaker has of the reply in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    /// The samples of it handed to the speaker.
    pub handed: u64,
    /// When the last of them plays.
    pub until_us: u64,
}

impl Phrases {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A newer line cut the mind's own line `request`: `rest` is what was not
    /// said whole ([`rest_of_line`]).
    pub fn line_cut(&self, request: u64, rest: Vec<String>) {
        self.held().cut_line = (!rest.is_empty()).then_some((request, rest));
    }

    /// The rest of the mind's own line `request`, cut by a newer line.
    pub fn rest_of(&self, request: u64) -> Option<Vec<String>> {
        self.held()
            .cut_line
            .as_ref()
            .filter(|(of, _)| *of == request)
            .map(|(_, rest)| rest.clone())
    }

    /// `request`'s answer, begun here if it is a new one: the one before it,
    /// never told over, was cut.
    fn with(&self, request: u64, change: impl FnOnce(&mut Answer)) {
        let mut held = self.held();
        let newest = held.answer.as_ref().map(|answer| answer.request);
        if held.over == Some(request) || newest > Some(request) {
            return;
        }
        if held
            .answer
            .as_ref()
            .is_none_or(|answer| answer.request != request)
        {
            let new = Answer {
                request,
                of: None,
                owes_began: false,
                began: false,
                marks: Vec::new(),
                pieces: Vec::new(),
                seen: false,
                sounded: false,
                silent: false,
            };
            if let Some(before) = held.answer.replace(new).filter(|before| before.seen) {
                held.cut(before, pai_ipc::monotonic_us());
            }
        }
        if let Some(answer) = held.answer.as_mut() {
            change(answer);
        }
    }

    /// The answer held, if it is `request`'s: a late packet of another one
    /// begins none.
    fn on(&self, request: u64, change: impl FnOnce(&mut Answer)) {
        let mut held = self.held();
        let answer = held.answer.as_mut();
        if let Some(answer) = answer.filter(|answer| answer.request == request) {
            change(answer);
        }
    }

    /// What the route sent, in the order it sent it: a mark, a piece's words
    /// just before its sound, the sound, and the end of the piece.
    pub fn observe(&self, output: &ProviderOutput) {
        match output {
            ProviderOutput::Answering { request, of } => self.begin(*request, of),
            ProviderOutput::Marked { request, of, mark } => self.mark(*request, of, mark.clone()),
            ProviderOutput::Transcript {
                request: Some(request),
                text,
                finished: false,
            } => self.piece(*request, Some(text)),
            // Its words are over, sent after its last sound.
            ProviderOutput::Transcript {
                request: Some(request),
                finished: true,
                ..
            } => self.piece_over(*request),
            ProviderOutput::Audio {
                request,
                spoken,
                samples,
                ..
            } => {
                // A wait sound, or a word of the lamp's own before the
                // answer, comes with no words before it.
                let mut wordless = false;
                self.with(*request, |answer| {
                    wordless = answer
                        .pieces
                        .last()
                        .is_none_or(|piece| !spoken && !piece.words.is_empty());
                });
                if wordless {
                    self.piece(*request, None);
                }
                self.samples(*request, samples.len());
            }
            ProviderOutput::PieceOver { request } => self.piece_over(*request),
            ProviderOutput::TurnComplete { request, .. }
            | ProviderOutput::TurnFailed { request, .. } => self.on(*request, |answer| {
                answer.silent = answer.pieces.iter().all(|piece| piece.samples == 0);
            }),
            _ => {}
        }
    }

    /// The voice takes on `request`'s answer to the line `of`: told as it
    /// becomes the reply in hand ([`Self::tick`]), and its end after it.
    pub fn begin(&self, request: u64, of: &str) {
        if !pai_msgs::is_id(of) {
            return;
        }
        self.with(request, |answer| {
            if answer.of.is_none() {
                answer.of = Some(of.to_owned());
                answer.owes_began = true;
            }
        });
        let mut held = self.held();
        let Held {
            answer, kept, gone, ..
        } = &mut *held;
        if answer.as_ref().map(|answer| answer.request) != Some(request) {
            return;
        }
        // An answer cut unheard goes on here, and its cut was no end; or
        // another is said now, and that one never will be.
        gone.extend(kept.take().map(|(end, _)| end).filter(|end| end.of != of));
    }

    /// A phrase of `request`'s answer is marked: it is told under `of`.
    pub fn mark(&self, request: u64, of: &str, mark: WordMark) {
        if mark.check().is_err() || !pai_msgs::is_id(of) {
            return;
        }
        self.with(request, |answer| {
            if answer.marks.len() >= WordMark::MOST {
                return;
            }
            answer.of.get_or_insert_with(|| of.to_owned());
            let after = answer.marks.partition_point(|kept| kept.at <= mark.at);
            answer.marks.insert(after, mark);
        });
        // An answer cut unheard goes on here: its cut was no end. After the
        // answer begins, which may be what cut it.
        self.held().kept.take_if(|(end, _)| end.of == of);
    }

    /// A piece of it goes to the speaker: its words, none for a wait sound.
    /// One before it that could not be started is said with it, as one piece
    /// (#4338), so it is one here too.
    pub fn piece(&self, request: u64, words: Option<&str>) {
        self.with(request, |answer| {
            if let Some(last) = answer.pieces.last_mut() {
                last.over = true;
            }
            let mut said = String::new();
            if let Some(words) = words {
                answer.pieces.retain(|piece| {
                    let unsaid = piece.samples == 0;
                    if unsaid {
                        said.push_str(&piece.words);
                    }
                    !unsaid
                });
                said.push_str(words);
            }
            answer.pieces.push(Piece {
                words: said,
                ..Piece::default()
            });
        });
    }

    /// `samples` more of its newest piece's sound.
    pub fn samples(&self, request: u64, samples: usize) {
        self.on(request, |answer| {
            if let Some(piece) = answer.pieces.last_mut() {
                piece.samples += samples as u64;
            }
        });
    }

    /// Its newest piece's sound has all come.
    pub fn piece_over(&self, request: u64) {
        self.on(request, |answer| {
            if let Some(piece) = answer.pieces.last_mut() {
                piece.over = true;
            }
        });
    }

    /// An exact line is `request`'s reply: its marks, told under `of`, and
    /// its words by the pieces its sound comes in ([`Self::laid`]).
    pub fn line(&self, request: u64, of: &str, marks: &[WordMark], words: Vec<String>) {
        for mark in marks {
            self.mark(request, of, mark.clone());
        }
        self.on(request, |answer| {
            // Nothing says it later in another's place: a cut is told at once.
            answer.sounded = true;
            answer.pieces = words
                .into_iter()
                .map(|words| Piece {
                    words,
                    ..Piece::default()
                })
                .collect();
        });
    }

    /// Whether `request`'s answer is held, or was.
    pub fn has(&self, request: u64) -> bool {
        let held = self.held();
        let answer = held.answer.as_ref().map(|answer| answer.request);
        answer == Some(request) || held.over == Some(request)
    }

    /// Where in an exact line's sound each of its pieces done so far ends,
    /// and how much of its sound has come.
    pub fn laid(&self, request: u64, ends: &[u64], put: u64) {
        self.on(request, |answer| {
            let mut from = 0;
            for (at, piece) in answer.pieces.iter_mut().enumerate() {
                let end = ends.get(at).copied().unwrap_or(put);
                piece.samples = end.saturating_sub(from);
                piece.over = at < ends.len();
                from = from.max(end);
            }
        });
    }

    /// What is told now: that the reply in hand (`reply`) began, its phrases
    /// that start within [`VoicePhrase::AHEAD_US`], and the end of an answer that
    /// is no reply's any more. `playing` is none while nothing plays, or
    /// while the speaker holds back for a person.
    pub fn tick(
        &self,
        reply: Option<u64>,
        playing: Option<Playing>,
        now_us: u64,
    ) -> Vec<VoicePhrase> {
        let mut held = self.held();
        if let Some(cut) = held
            .answer
            .take_if(|answer| answer.seen && reply != Some(answer.request))
        {
            held.over = Some(cut.request);
            held.cut(cut, now_us);
        }
        let mut told = std::mem::take(&mut held.gone);
        let let_go = held.kept.take_if(|(_, until_us)| now_us >= *until_us);
        told.extend(let_go.map(|(end, _)| end));
        let Some(answer) = held
            .answer
            .as_mut()
            .filter(|answer| reply == Some(answer.request))
        else {
            return told;
        };
        answer.seen = true;
        answer.sounded |= playing.is_some();
        told.extend(answer.began(now_us));
        let (Some(of), Some(playing)) = (answer.of.clone(), playing) else {
            return told;
        };
        let us = |samples: u64| samples * 1_000_000 / u64::from(pai_audio::RENDER_RATE);
        while let Some(place) = answer.marks.first().and_then(|mark| answer.place(mark.at)) {
            let at_us = if place <= playing.handed {
                playing.until_us.saturating_sub(us(playing.handed - place))
            } else {
                playing.until_us.max(now_us) + us(place - playing.handed)
            };
            if at_us > now_us.saturating_add(VoicePhrase::AHEAD_US) {
                break;
            }
            told.push(Answer::phrase(&of, answer.marks.remove(0).id, at_us));
        }
        told
    }

    /// `request`'s reply has come to its end.
    pub fn ended(&self, request: u64, how: PhrasesEnd, now_us: u64) -> Vec<VoicePhrase> {
        let mut held = self.held();
        let ended = held.answer.take_if(|answer| answer.request == request);
        ended.map_or_else(Vec::new, |mut answer| {
            held.over = Some(request);
            let mut told: Vec<_> = answer.began(now_us).into_iter().collect();
            told.extend(answer.ended(how, now_us));
            told
        })
    }
}

#[cfg(test)]
mod tests;
