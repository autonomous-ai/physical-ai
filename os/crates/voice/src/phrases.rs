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
use pai_msgs::{PhrasesEnd, VoicePhrase, VoiceSentence, WordMark};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
};

/// Samples of a spoken character ([`spoken`]), while its piece's sound is
/// still coming: 15 a second (measured: 15.5, from 13.8 to 17.2).
const CHARACTER_SAMPLES: u64 = pai_audio::RENDER_RATE as u64 / 15;

/// A piece of the answer, as it is sent to the speaker.
#[derive(Debug, Default)]
struct Piece {
    /// Its words; none for a wait sound.
    words: String,
    samples: u64,
    /// All of its sound has come.
    over: bool,
    /// Its place is told (`voice/sentence`), and whether with its end.
    told: Option<bool>,
}

impl Piece {
    /// How long its sound is, in samples. Still coming, it is as long as its
    /// words take, or as what has come of it, if that is more.
    fn lasts(&self) -> u64 {
        if self.over {
            self.samples
        } else {
            let words = spoken_whole(&self.words) * CHARACTER_SAMPLES;
            self.samples.max(words)
        }
    }
}

/// One answer's marks and pieces.
#[derive(Debug)]
struct Answer {
    request: u64,
    /// What its phrases are told under; none until one is marked, and then
    /// its end is told too.
    of: Option<String>,
    /// The marks not told yet, in the order of their places.
    marks: Vec<WordMark>,
    pieces: Vec<Piece>,
    /// The coordinator has had it as its reply.
    seen: bool,
    /// Some of it played, or a phrase of it was told.
    sounded: bool,
    /// The heard line it answers, if the route named it.
    line: Option<String>,
    /// The samples of it the speaker was last known to have.
    handed: u64,
}

/// How a talk's words ended (`voice/say` in pieces).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TalkEnd {
    pub how: PhrasesEnd,
    /// How many of its characters were played, to the last word before a cut,
    /// spaces left out.
    pub heard: u32,
}

/// A talk being said, by the heard line it answers, for the say that asked
/// it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    line: String,
    /// A turn of the voice is saying it.
    pub taken: bool,
    /// When some of it was first known to play.
    pub begun_us: Option<u64>,
    pub ended: Option<TalkEnd>,
}

#[derive(Debug, Default)]
struct Held {
    answer: Option<Answer>,
    /// The ends of answers a newer one took the place of, not told yet.
    gone: Vec<VoicePhrase>,
    /// The last answer told over: what still comes of it is nothing's.
    over: Option<u64>,
    /// The request answered last, the line it answers, and whether it has
    /// been the reply in hand.
    line: Option<(u64, String, bool)>,
    /// The talks the say door has open.
    talks: Vec<Talk>,
    /// The newest talks: a cut answer's line is told after its talk is
    /// closed.
    opened: VecDeque<Opened>,
}

/// A talk the say door opened.
#[derive(Debug)]
struct Opened {
    /// The heard line it answers, or a remark's own name.
    line: String,
    remark: bool,
    /// The ask that said it, if it is one.
    ask: Option<String>,
    /// Its asker took it back: nothing more of it is said.
    taken_back: bool,
}

impl Held {
    fn talk(&mut self, line: &str) -> Option<&mut Talk> {
        self.talks.iter_mut().find(|talk| talk.line == line)
    }

    fn remark(&self, line: &str) -> bool {
        self.opened
            .iter()
            .any(|talk| talk.remark && talk.line == line)
    }

    fn taken_back(&self, line: &str) -> bool {
        self.opened
            .iter()
            .any(|talk| talk.taken_back && talk.line == line)
    }

    fn talk_over(&mut self, line: Option<&str>, end: TalkEnd) {
        if let Some(talk) = line.and_then(|line| self.talk(line)) {
            talk.ended.get_or_insert(end);
        }
    }

    /// The talk that answers `line` was cut with nothing of it heard.
    fn unheard(&mut self, line: &str) {
        let how = PhrasesEnd::Cut;
        self.talk_over(Some(line), TalkEnd { how, heard: 0 });
    }

    /// `answer` was cut: its end, told now.
    fn cut(&mut self, answer: Answer, now_us: u64) {
        if answer.sounded {
            let end = answer.talk_end(PhrasesEnd::Cut);
            self.talk_over(answer.line.as_deref(), end);
        } else if let Some(line) = answer.line.clone() {
            self.unheard(&line);
        }
        self.gone.extend(answer.ended(PhrasesEnd::Cut, now_us));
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
    /// How much of it was heard, as it ended.
    fn talk_end(&self, how: PhrasesEnd) -> TalkEnd {
        let pieces: Vec<_> = self
            .pieces
            .iter()
            .map(|piece| crate::said_as_heard::Piece {
                words: Some(piece.words.clone()),
                samples: match how {
                    PhrasesEnd::Done => piece.samples,
                    PhrasesEnd::Cut => piece.lasts(),
                },
            })
            .collect();
        let played = match how {
            PhrasesEnd::Done => u64::MAX,
            PhrasesEnd::Cut => self.handed,
        };
        let heard = crate::said_as_heard::heard_to_the_cut(&pieces, played);
        TalkEnd {
            how,
            heard: u32::try_from(heard).unwrap_or(u32::MAX),
        }
    }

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
            let samples = piece.lasts();
            let share = samples * ahead / whole;
            return (piece.over || share < piece.samples).then_some(sound + share);
        }
        None
    }

    fn phrase(of: &str, mark: String, at_us: u64) -> VoicePhrase {
        VoicePhrase {
            of: of.to_owned(),
            mark: Some(mark),
            at_us,
            ended: None,
        }
    }

    /// Its end, if any of it was marked.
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
            let line = held.line.as_ref();
            let line = line.filter(|(of, _, _)| *of == request);
            let new = Answer {
                line: line.map(|(_, line, _)| line.clone()),
                handed: 0,
                request,
                of: None,
                marks: Vec::new(),
                pieces: Vec::new(),
                seen: false,
                sounded: false,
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
            ProviderOutput::Answering { request, of } if pai_msgs::is_id(of) => {
                let mut held = self.held();
                held.line = Some((*request, of.clone(), false));
                // One cut unheard is said after all.
                held.kept_talk.take_if(|(line, _)| line == of);
                if let Some(talk) = held.talk(of) {
                    talk.taken = true;
                }
                if let Some(answer) = held.answer.as_mut()
                    && answer.request == *request
                {
                    answer.line = Some(of.clone());
                }
            }
            _ => {}
        }
    }

    /// The line the reply in hand (`reply`) answers, if it answers one
    /// (`voice/now`). An answer cut unheard and said after all in another
    /// line's place names its own line again, for the request that says it.
    pub fn answering(&self, reply: Option<u64>) -> Option<String> {
        let mut held = self.held();
        // Over or cut: request numbers begin again after a mute, so what is
        // over is let go.
        let over = held
            .line
            .take_if(|(request, _, seen)| *seen && reply != Some(*request));
        // Over with no word of it here: cut before its first, if it isn't
        // told already.
        if let Some((_, line, _)) = over {
            held.unheard(&line);
        }
        let (request, of, seen) = held.line.as_mut()?;
        *seen = reply == Some(*request);
        let answering = seen.then(|| of.clone())?;
        (!held.remark(&answering)).then_some(answering)
    }

    /// The say door opened the talk that answers `line`, as the
    /// ask `ask` if it is one. A `remark` answers none: `line` is its own
    /// name.
    pub fn talk_opened(&self, line: &str, remark: bool, ask: Option<&str>) {
        let mut held = self.held();
        held.opened.retain(|talk| talk.line != line);
        held.opened.push_back(Opened {
            line: line.to_owned(),
            remark,
            ask: ask.map(str::to_owned),
            taken_back: false,
        });
        if held.opened.len() > crate::say::MOST_WAITING {
            held.opened.pop_front();
        }
        held.talks.retain(|talk| talk.line != line);
        // Its turn may have begun to wait for it already.
        let taken = held.line.as_ref().is_some_and(|(_, of, _)| of == line);
        held.talks.push(Talk {
            line: line.to_owned(),
            taken,
            ..Talk::default()
        });
    }

    /// The ask whose talk answers `line`, for its `voice/line`: the say door
    /// tells that ask's one outcome.
    pub fn ask_of(&self, line: &str) -> Option<String> {
        let held = self.held();
        let opened = held.opened.iter().find(|talk| talk.line == line)?;
        opened.ask.clone()
    }

    /// Its asker takes back the talk that answers `line`, also one written whole: the turn that says
    /// it is cut ([`Self::asker_stopped`]).
    pub fn take_back(&self, line: &str) {
        let mut held = self.held();
        if let Some(talk) = held.opened.iter_mut().find(|talk| talk.line == line) {
            talk.taken_back = true;
        }
    }

    /// Whether what the turn `request` says is a talk its asker took back.
    pub fn asker_stopped(&self, request: u64) -> bool {
        let held = self.held();
        let said = held.line.as_ref().filter(|(by, _, _)| *by == request);
        said.is_some_and(|(_, line, _)| held.taken_back(line))
    }

    /// Whether `line` is the name of a remark, which no line was heard for.
    pub fn is_remark(&self, line: &str) -> bool {
        self.held().remark(line)
    }

    /// Where the talk that answers `line` is; none when it isn't open.
    pub fn talk(&self, line: &str) -> Option<Talk> {
        self.held().talk(line).cloned()
    }

    pub fn talk_closed(&self, line: &str) {
        self.held().talks.retain(|talk| talk.line != line);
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

    /// What is told now: the phrases of the reply in hand (`reply`) that
    /// start within [`VoicePhrase::AHEAD_US`], and the end of an answer that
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
        let Some(answer) = held
            .answer
            .as_mut()
            .filter(|answer| reply == Some(answer.request))
        else {
            return told;
        };
        answer.seen = true;
        answer.sounded |= playing.is_some();
        answer.handed = playing.map_or(answer.handed, |playing| playing.handed);
        let begun = answer.sounded.then(|| answer.line.clone()).flatten();
        if let Some(talk) = begun.and_then(|line| held.talk(&line)) {
            talk.begun_us.get_or_insert(now_us);
        }
        let Some(answer) = held.answer.as_mut() else {
            return told;
        };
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

    /// What is told now of where the sentences of the reply in hand (`reply`) lie in its sound: each
    /// as its sound begins to come, and with its end once all of it has. Of none before the reply is
    /// heard, as until then it may be let go unsaid.
    pub fn sentences(&self, reply: Option<u64>) -> Vec<VoiceSentence> {
        let mut held = self.held();
        let answer = held.answer.as_mut();
        let Some(answer) = answer.filter(|answer| answer.sounded && reply == Some(answer.request))
        else {
            return Vec::new();
        };
        let ms = |samples: u64| samples * 1_000 / u64::from(pai_audio::RENDER_RATE);
        let mut told = Vec::new();
        let (mut at, mut from) = (0, 0);
        for piece in &mut answer.pieces {
            let to = from + piece.samples;
            let characters = piece.words.chars().count() as u32;
            let news = piece.told.is_none_or(|whole| piece.over && !whole);
            if news && ms(to) > ms(from) && !piece.words.trim().is_empty() {
                piece.told = Some(piece.over);
                told.push(VoiceSentence {
                    request: answer.request,
                    at,
                    characters,
                    from_ms: ms(from),
                    to_ms: piece.over.then(|| ms(to)),
                });
            }
            // Where the next one begins is known once this one has all its sound.
            if !piece.over {
                break;
            }
            at += characters;
            from = to;
        }
        told
    }

    /// `request`'s reply has come to its end.
    pub fn ended(&self, request: u64, how: PhrasesEnd, now_us: u64) -> Vec<VoicePhrase> {
        let mut held = self.held();
        let ended = held.answer.take_if(|answer| answer.request == request);
        ended.map_or_else(Vec::new, |answer| {
            held.over = Some(request);
            let end = answer.talk_end(how);
            held.talk_over(answer.line.as_deref(), end);
            answer.ended(how, now_us)
        })
    }
}

#[cfg(test)]
mod tests;
