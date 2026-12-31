//! One talk (`voice/say`, `pai_msgs::TalkPiece`): its words as they are written, cut, made into sound
//! and heard.
//!
//! Its state alone, with no clock and no thread. Whoever holds it asks the service for what
//! [`Talk::to_ask`] gives, hands the sound back, and says [`Talk::way`]'s blocks on `speaker/play`.
use crate::{cut::Cut, own_sound, way::Way};
use pai_msgs::{
    AnswerEnd, Audio, PhrasesEnd, PlayedEnd, Ring, SpeakerPlayed, TalkPiece, VoicePhrase,
    VoiceSaying, WordMark,
};

/// Why a piece isn't taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// One before it never came.
    Missing,
    /// The talk has ended, or its last words have come.
    Over,
}

impl Refused {
    /// As the voice has always told it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Missing => "piece_missing",
            Self::Over => "cut",
        }
    }
}

/// How a talk went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub how: How,
    /// How many of its characters were heard, to the last whole word, spaces left out.
    pub heard: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// All of it was heard.
    Whole,
    /// It was stopped.
    Cut,
    /// Its writer went, its words couldn't be made into sound, or nobody played them.
    Failed,
}

/// A part of the words, asked of the service by itself.
#[derive(Debug, Default)]
struct Part {
    words: String,
    /// What has come of its sound and waits for the part before it.
    waits: Vec<i16>,
    /// How much of its sound came.
    samples: u64,
    /// How many samples of a first try were heard before its own begin: its sentence was begun once more.
    tried: u64,
    /// All of it did.
    over: bool,
    /// No more of it comes: the service broke off, and what had come is said.
    broke: bool,
    /// Where it lies was told: not, as it began, or with its end.
    told: Told,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Told {
    #[default]
    Nothing,
    Begun,
    Whole,
}

#[derive(Debug)]
pub struct Talk {
    /// The number its next piece has.
    next: u32,
    cut: Cut,
    parts: Vec<Part>,
    /// How many of the parts were asked for.
    asked: usize,
    /// The part whose sound goes to the speaker as it comes.
    sounds: usize,
    /// The marks of phrases not heard yet, in the order of their places.
    marks: Vec<WordMark>,
    /// Whether any phrase of it has a mark, in whichever piece it came.
    pub(crate) marked: bool,
    /// How each phrase is to be said, by its place.
    voices: Vec<(usize, String)>,
    /// How it is said from each place on, up to the next: a feeling, or none.
    feelings: Vec<(usize, Option<String>)>,
    /// Its last words have come, and whether its writer ended it whole.
    written: Option<bool>,
    pub(crate) unbroken: bool,
    stopped: bool,
    /// It rings before its words, still: where the ring may end.
    rings: Option<Vec<u64>>,
    /// How many characters had been heard as a sentence was begun once more.
    had: u32,
    /// The way of its sound to the speaker.
    pub way: Way,
}

impl Talk {
    /// `id`: what its sound is called at the speaker, `SpeakerPlay::of`.
    pub fn new(id: &str) -> Self {
        Self {
            next: 1,
            cut: Cut::default(),
            parts: Vec::new(),
            asked: 0,
            sounds: 0,
            marks: Vec::new(),
            marked: false,
            voices: Vec::new(),
            feelings: Vec::new(),
            written: None,
            unbroken: false,
            stopped: false,
            rings: None,
            had: 0,
            way: Way::new(id),
        }
    }

    /// Words with a ring before them, as the first part. They are made into sound while it rings.
    pub fn ringing(id: &str, ring: Ring) -> Self {
        let mut talk = Self::new(id);
        let rung = own_sound::ring(ring);
        talk.part(String::new());
        talk.asked = 1;
        talk.sound(0, &rung.samples);
        talk.way.pause();
        talk.rings = Some(rung.ends);
        if ring == Ring::Timer {
            talk.rang();
        }
        talk
    }

    /// The ring is heard: its words follow as soon as the telling that sounds now is over.
    pub fn rang(&mut self) {
        let Some(ends) = self.rings.take() else {
            return;
        };
        let sent = self.way.sent;
        if let Some(end) = ends.into_iter().find(|end| *end >= sent) {
            self.parts[0].samples = end;
            self.way.end_at(end);
        }
        self.sounded(0);
    }

    /// Whether it rings on until somebody is awake.
    pub fn rings_on(&self) -> bool {
        self.rings.is_some()
    }

    /// Once all of the ring is on its way to the speaker, its words follow.
    pub fn rings_out(&mut self) {
        if self.rings.is_some() && self.way.is_empty() {
            self.rang();
        }
    }

    /// One recording in place of words: its sound comes as the first part's.
    pub fn recording(id: &str) -> Self {
        let mut talk = Self::new(id);
        talk.part(String::new());
        talk.asked = 1;
        talk.written = Some(true);
        talk
    }

    /// More of its words. A piece that came before is taken again, its words said once.
    pub fn take(&mut self, piece: TalkPiece) -> Result<(), Refused> {
        if piece.n < self.next {
            return Ok(());
        }
        if self.written.is_some() || self.stopped || self.way.ended().is_some() {
            return Err(Refused::Over);
        }
        if piece.n > self.next {
            return Err(Refused::Missing);
        }
        self.unbroken |= piece.unbroken;
        self.next += 1;
        // Before the words they stand in, so that none of these goes out without its mark.
        self.marked |= !piece.marks.is_empty();
        for mark in piece.marks {
            match &mark.voice {
                voice if mark.holds => self.feelings.push((mark.at as usize, voice.clone())),
                Some(voice) => self.voices.push((mark.at as usize, voice.clone())),
                None => {}
            }
            let after = self.marks.partition_point(|kept| kept.at <= mark.at);
            self.marks.insert(after, mark);
        }
        for words in self.cut.words(&piece.text) {
            self.part(words);
        }
        // Whole for now, though no sentence ended: what it held for more is said, and more may follow.
        if piece.whole_so_far
            && piece.ended.is_none()
            && let Some(rest) = self.cut.rest()
        {
            self.part(rest);
        }
        if let Some(ended) = piece.ended {
            let whole = ended == AnswerEnd::Whole;
            // Half a sentence whose writer went isn't said.
            if let Some(rest) = self.cut.rest().filter(|_| whole) {
                self.part(rest);
            }
            self.written = Some(whole);
            self.sound_on();
        }
        Ok(())
    }

    fn part(&mut self, words: String) {
        self.parts.push(Part {
            words,
            ..Part::default()
        });
    }

    /// Its words as far as they are written.
    pub fn words(&self) -> String {
        self.parts.iter().map(|part| part.words.as_str()).collect()
    }

    /// The next part to be asked of the service: its number, and its words with how they are to be
    /// said, in brackets.
    pub fn to_ask(&mut self) -> Option<(usize, String)> {
        let nth = self.asked;
        // The part whose sound comes and the one after it: a service counts what it is asked at once.
        if self.stopped || nth > self.sounds + 1 {
            return None;
        }
        let part = self.parts.get(nth)?;
        let before: usize = self.parts[..nth]
            .iter()
            .map(|part| part.words.chars().count())
            .sum();
        let mut asked = String::with_capacity(part.words.len());
        // Each part is made into sound by itself, so each is told the feeling that lasts.
        let begins = (part.words.chars().position(|c| !c.is_whitespace())).map(|at| before + at);
        for (at, c) in part.words.chars().enumerate() {
            let here = before + at;
            let changes = self.feelings.iter().any(|(of, _)| *of == here);
            if changes || begins == Some(here) {
                let feeling = self.feelings.iter().rev().find(|(of, _)| *of <= here);
                if let Some((_, Some(voice))) = feeling {
                    asked.push_str(&format!("[{voice}] "));
                }
            }
            for (_, voice) in self.voices.iter().filter(|(of, _)| *of == here) {
                asked.push_str(&format!("[{voice}] "));
            }
            asked.push(c);
        }
        self.asked += 1;
        Some((nth, asked))
    }

    /// More of part `nth`'s sound.
    pub fn sound(&mut self, nth: usize, samples: &[i16]) {
        if let Some(part) = self.parts.get_mut(nth) {
            part.samples += samples.len() as u64;
            part.waits.extend(samples);
        }
        self.sound_on();
    }

    /// Part `nth` has all its sound.
    pub fn sounded(&mut self, nth: usize) {
        if let Some(part) = self.parts.get_mut(nth) {
            part.over = true;
        }
        self.sound_on();
    }

    /// Part `nth` can't be made into sound. What comes before it is still said, and then the talk has
    /// failed: a sentence left out would change what it says. What has come of the part that sounds is on its way to the speaker,
    /// so its words stay: how far they are heard is told as of any other.
    pub fn lost(&mut self, nth: usize) {
        let sounds = nth == self.sounds;
        let sounds = self
            .parts
            .get_mut(nth)
            .filter(|part| sounds && part.samples > 0);
        let kept = sounds.map(|part| part.broke = true).is_some();
        self.parts.truncate(nth + usize::from(kept));
        self.asked = self.asked.min(self.parts.len());
        self.written = Some(false);
        self.sound_on();
    }

    /// Whoever brings its words is gone: what has come is said, and then it is over, not whole. Half a
    /// sentence isn't said. Whether there was more to come.
    pub fn no_more(&mut self) -> bool {
        if self.written.is_some() || self.stopped || self.way.ended().is_some() {
            return false;
        }
        if let Some(last) = self.cut.last_sentence() {
            self.part(last);
        }
        self.written = Some(false);
        self.sound_on();
        true
    }

    /// Nothing more of it is said.
    pub fn stop(&mut self) {
        if self.way.ended().is_none() {
            self.stopped = true;
            self.way.stop();
        }
    }

    /// The sentence that is broken off where its sound has got to: the number of its first part, and the sample that begins
    /// at. None between two sentences, and of a recording.
    fn broken(&self) -> Option<(usize, u64)> {
        let (mut from, mut begins) = (0, None);
        for (n, part) in self.parts.iter().enumerate() {
            from += part.tried;
            if from >= self.way.sent {
                break;
            }
            // Its sentence would break off at the same place again, also where that began in a part before.
            if part.broke {
                return None;
            }
            // A ring before the words is no part of their sentence.
            if !part.words.trim().is_empty() {
                begins.get_or_insert((n, from));
            }
            from += part.samples;
            if !part.over {
                break;
            }
            if from <= self.way.sent && part.words.trim_end().ends_with(Cut::sentence_end) {
                begins = None;
            }
        }
        begins
    }

    /// Somebody spoke in the middle of a sentence, and it stood still: it begins that sentence once more, as people do. Once:
    /// beside two who go on talking it would never get past it.
    pub fn once_more(&mut self) {
        // It didn't come to a stop, so nothing is broken off.
        if self.way.sounds() || self.way.ended().is_some() {
            return;
        }
        let Some((first, from)) = self.broken() else {
            return;
        };
        if self.parts[first].tried > 0 {
            return;
        }
        self.had = self.characters_heard();
        let tried = self.way.once_more(from);
        if tried == 0 {
            return;
        }
        self.parts[first].tried += tried;
        // Each lies later in its sound now.
        for part in &mut self.parts[first..] {
            part.told = Told::Nothing;
        }
    }

    /// The next complete sentence we can still yield at. The service also
    /// cuts off a few opening words for a quick start. That isn't a sentence.
    pub(crate) fn next_sentence(&self) -> Option<u64> {
        let mut to = 0;
        for (n, part) in self.parts.iter().take(self.sounds).enumerate() {
            to += part.tried + part.samples;
            if to > 0
                && to >= self.way.sent
                && (self.written.is_none() || n + 1 < self.parts.len())
                && part.words.trim_end().ends_with(Cut::sentence_end)
            {
                return Some(to);
            }
        }
        None
    }

    /// What is whole up to here goes on to the speaker, one part after another.
    fn sound_on(&mut self) {
        while let Some(part) = self.parts.get_mut(self.sounds) {
            self.way.sound(&std::mem::take(&mut part.waits));
            if part.broke {
                break;
            }
            if !part.over {
                return;
            }
            self.sounds += 1;
            self.way.pause();
        }
        if self.written.is_some() {
            self.way.whole();
        }
    }

    /// What the ask `of` says and where it lies in its sound, as far as that is known and wasn't told:
    /// each part as its sound begins to come, and once more with its end.
    pub fn saying(&mut self, of: &str) -> Vec<VoiceSaying> {
        let (mut at, mut from) = (0, 0);
        let mut new = Vec::new();
        for part in &mut self.parts {
            let now = match (part.over, part.samples) {
                (_, 0) => Told::Nothing,
                (false, _) => Told::Begun,
                (true, _) => Told::Whole,
            };
            from += part.tried;
            let to = from + part.samples;
            if part.told != now && !part.words.trim().is_empty() {
                part.told = now;
                new.push(VoiceSaying {
                    private_read: false,
                    of: of.to_owned(),
                    at,
                    words: part.words.clone(),
                    from,
                    to: part.over.then_some(to),
                });
            }
            // Where the next one begins isn't known before this one has all its sound.
            if !part.over {
                break;
            }
            at += part.words.chars().count() as u32;
            from = to;
        }
        new
    }

    /// `speaker/played` came: the phrases that begin to sound with it, each with its time.
    pub fn played(&mut self, played: &SpeakerPlayed) -> Vec<(String, u64)> {
        let heard = self.way.heard();
        self.way.played(played);
        let from = self.broken().map_or(self.way.sent, |(_, from)| from);
        self.way.past(from);
        // Another's, or one read before.
        if self.way.heard() <= heard {
            return Vec::new();
        }
        let us = |samples: u64| samples * 1_000_000 / u64::from(Audio::SPEAKER_SAMPLE_RATE);
        let mut begin = Vec::new();
        while let Some(place) = self.marks.first().and_then(|mark| self.place(mark.at)) {
            let at_us = if place <= played.to {
                played.end_us.saturating_sub(us(played.to - place))
            } else {
                played.end_us + us(place - played.to)
            };
            if at_us > played.end_us + VoicePhrase::AHEAD_US {
                break;
            }
            begin.push((self.marks.remove(0).id, at_us));
        }
        begin
    }

    /// Where in its sound, in samples, the phrase after its first `at` characters begins; none while
    /// that isn't known.
    fn place(&self, at: u32) -> Option<u64> {
        let (mut before, mut from) = (at as usize, 0);
        for part in &self.parts {
            let characters = part.words.chars().count();
            from += part.tried;
            if before < characters && part.samples > 0 {
                let ahead: String = part.words.chars().take(before).collect();
                let whole = takes_whole(&part.words);
                let place = part.lasts() * takes(&ahead).min(whole) / whole;
                return (part.over || place < part.samples).then_some(from + place);
            }
            // The place in what is still to come is known once this part has all its sound.
            if !part.over {
                return None;
            }
            before = before.saturating_sub(characters);
            from += part.samples;
        }
        None
    }

    /// How it went, once it is over.
    pub fn ended(&self) -> Option<End> {
        let whole = self.written == Some(true);
        let how = match self.way.ended()? {
            PlayedEnd::Whole if whole => How::Whole,
            PlayedEnd::Dropped if self.stopped => How::Cut,
            _ => How::Failed,
        };
        Some(End {
            how,
            heard: self.characters_heard(),
        })
    }

    /// The phrases whose place was after the last word, or, of a talk cut or failed, none: they are
    /// told as the words end.
    pub fn left(&mut self) -> (Vec<String>, PhrasesEnd) {
        let whole = self.ended().is_some_and(|end| end.how == How::Whole);
        let marks = std::mem::take(&mut self.marks);
        if whole {
            (
                marks.into_iter().map(|mark| mark.id).collect(),
                PhrasesEnd::Done,
            )
        } else {
            (Vec::new(), PhrasesEnd::Cut)
        }
    }

    /// How many of its characters were heard, to the last whole word, spaces left out.
    pub fn characters_heard(&self) -> u32 {
        let mut left = self.way.heard();
        // Silent parts keep their offsets, but nobody heard a prefix
        // until the speaker played something.
        if left == 0 {
            return 0;
        }
        let mut heard = 0;
        for part in &self.parts {
            left = left.saturating_sub(part.tried);
            let lasts = part.lasts();
            if part.over && left >= lasts {
                left -= lasts;
                heard += letters(&part.words);
                continue;
            }
            let whole = takes_whole(&part.words);
            // The last word that had sounded whole.
            let words = part.words.char_indices();
            let ends = words.filter(|(_, c)| c.is_whitespace()).map(|(at, _)| at);
            let to = ends
                .take_while(|&at| lasts * takes(&part.words[..at]).min(whole) / whole <= left)
                .last();
            heard += letters(&part.words[..to.unwrap_or(0)]);
            break;
        }
        // While a sentence is said once more, what was heard of it the first time still was.
        u32::try_from(heard).unwrap_or(u32::MAX).max(self.had)
    }
}

impl Part {
    /// How long its sound is, in samples. While it comes, as long as its words take, or as what has
    /// come of it if that is more.
    fn lasts(&self) -> u64 {
        if self.over {
            self.samples
        } else {
            self.samples.max(takes_whole(&self.words) * CHARACTER)
        }
    }
}

/// How long a spoken character takes, in samples: 15 a second (measured on the lamp's voices: 15.5,
/// from 13.8 to 17.2).
const CHARACTER: u64 = Audio::SPEAKER_SAMPLE_RATE as u64 / 15;

fn letters(words: &str) -> usize {
    words.chars().filter(|c| !c.is_whitespace()).count()
}

/// How long `words` take to say, in characters: no spaces, no directions in brackets, and a pause
/// after a comma and a stop. The service tells no times of letters; this put 32 of 36 phrases within
/// 0.2 s of where they begin (`pai-voice`'s `phrases::spoken`, whose measure it is).
fn takes(words: &str) -> u64 {
    let mut directions = false;
    words
        .chars()
        .map(|c| match c {
            '[' | ']' => {
                directions = c == '[';
                0
            }
            _ if directions || c.is_whitespace() => 0,
            ',' | ';' | ':' => 5,
            '.' | '!' | '?' => 6,
            _ => 1,
        })
        .sum()
}

/// [`takes`] of a whole part: its last stop has no pause after it.
fn takes_whole(words: &str) -> u64 {
    let last = |c: char| c.is_whitespace() || ",;:.!?".contains(c);
    takes(words.trim_end_matches(last)) + 1
}

#[cfg(test)]
mod tests;
