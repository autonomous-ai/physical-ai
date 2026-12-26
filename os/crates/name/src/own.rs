//! Whether a word a listener heard is one the lamp is saying itself: the
//! canceller leaves some of its voice in the microphone, and a story may have
//! "wait" in it, or the lamp's own name. For [`crate`]'s program and `pai-stop`,
//! each of which gives the words it listens for ([`Words`]).
//!
//! The voice says its words before they sound (`voice/said`, or
//! `voice/line` for a line said as written) and each piece of its sound
//! with when it plays (`voice/playout`). It also says where each sentence
//! lies in that sound (`voice/sentence`), and a word lies in its sentence
//! where its letters do. A line said as written, and a reply no sentence was
//! told of, have only the letters before the word, at the lamp's pace, which
//! is learnt from each such reply played to its end. `pai-speak` says both
//! at once, a piece's words and its place, by the samples that
//! `speaker/played` counts (`voice/saying`). A hearing that falls in
//! a word's time is taken as the lamp's own. What a person says in that same
//! moment is then left to its words, as with nobody listening for it.
use pai_bus::{Bus, Message, Subscriber, monotonic_us};
use pai_msgs::{
    Audio, LineSource, SaidLine, SpeakerPlayed, Speech, VoicePlayout, VoiceSaying, VoiceSentence,
};
use std::collections::VecDeque;
use std::time::Duration;

/// Where the words a listener listens for lie in a text, in letters.
pub type Words = fn(&str) -> Vec<(usize, usize)>;

/// Letters a second (spaces and marks included) before any reply has been
/// timed, and how far off the pace may be then and once one has.
pub const PACE: f64 = 15.0;
const UNSURE: f64 = 0.3;
const LEARNT: f64 = 0.15;
/// The paces a reply can teach: one outside was not timed whole.
const PACES: std::ops::RangeInclusive<f64> = 8.0..=25.0;
/// The shortest reply that teaches a pace, in letters.
const LEAST_TAUGHT: usize = 40;
/// How long before and after its word a hearing may come: the pace is even
/// only roughly (32 words in 6 s sentences by four voices lay up to 0.37 s
/// from their letters' share of it), and a score comes up to 0.46 s after its word, with the
/// sound's way to the loudspeaker and back.
const BEFORE_S: f64 = 0.3;
const AFTER_S: f64 = 0.9;
/// Sound this close to the piece before goes on from it, though a piece
/// between was missed.
const JOIN_US: u64 = 100_000;
/// The lamp's voice is gone from the microphone this long after its sound.
const TAIL_US: u64 = 900_000;
/// The replies and lines kept, and the letters of each.
const KEPT: usize = 4;
const MOST_LETTERS: usize = 16_384;

/// Whose words they are.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Of {
    /// The old voice's reply, by its request.
    Request(u64),
    /// An ask of `pai-speak`'s.
    Ask(String),
    /// A line said as written.
    Line,
}

/// One thing the lamp says.
struct Saying {
    of: Of,
    text: String,
    /// Its sound so far and when the last of it ends.
    sounded_us: u64,
    sounds_until_us: Option<u64>,
    /// Where its sentences lie in its sound, as far as they are told.
    sentences: Vec<VoiceSentence>,
}

impl Saying {
    /// Where a sentence of it lies, told again with its end.
    fn lies(&mut self, told: VoiceSentence) {
        self.sentences.retain(|had| had.at < told.at);
        if self.sentences.len() < MOST_LETTERS {
            self.sentences.push(told);
        }
    }

    /// When a word of it sounds, in seconds into its sound: from when, until when, and when its end
    /// is due. None for one of a sentence not told yet, which has no sound.
    fn sounds(&self, (from, to): (usize, usize), learnt: Option<f64>) -> Option<(f64, f64, f64)> {
        if self.sentences.is_empty() {
            let (pace, off) = learnt.map_or((PACE, UNSURE), |pace| (pace, LEARNT));
            return Some(at_a_pace((from, to), pace, off));
        }
        let sentence = self
            .sentences
            .iter()
            .rfind(|sentence| sentence.at as usize <= from)?;
        let (from, to) = (from - sentence.at as usize, to - sentence.at as usize);
        let (letters, begins_s) = (sentence.characters as usize, sentence.from_ms as f64 / 1e3);
        if from >= letters {
            return None;
        }
        let Some(to_ms) = sentence.to_ms else {
            // Its sound is still coming, so how long it takes isn't known.
            let (first_s, last_s, due_s) = at_a_pace((from, to), PACE, UNSURE);
            return Some((begins_s + first_s, begins_s + last_s, begins_s + due_s));
        };
        let lasts_s = to_ms as f64 / 1e3 - begins_s;
        let into_s = |letter: usize| begins_s + lasts_s * letter as f64 / letters as f64;
        Some((into_s(from), into_s(to), into_s(to)))
    }
}

/// When letters `from` to `to` sound at `pace` letters a second, which may be `off` by that share.
fn at_a_pace((from, to): (usize, usize), pace: f64, off: f64) -> (f64, f64, f64) {
    (
        from as f64 / (pace * (1.0 + off)),
        to as f64 / (pace * (1.0 - off)),
        to as f64 / pace,
    )
}

/// One of the lamp's own words, taken as the word heard: times into its
/// reply's sound, in seconds. For the journal, to show how wide the window
/// has to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    pub heard_s: f64,
    /// When the word ends, by its sentence's place or at the pace in use.
    pub due_s: f64,
    /// Whether that pace was learnt from a reply.
    pub learnt: bool,
    /// Whether the voice told where its sentence lies.
    pub placed: bool,
}

impl Due {
    fn off_s(&self) -> f64 {
        self.heard_s - self.due_s
    }
}

pub struct Own {
    words: Words,
    sayings: VecDeque<Saying>,
    pace: Option<f64>,
}

impl Own {
    pub fn new(words: Words) -> Self {
        Self {
            words,
            sayings: VecDeque::new(),
            pace: None,
        }
    }

    fn reply(&mut self, of: Of) -> &mut Saying {
        let at = self.sayings.iter().position(|saying| saying.of == of);
        let at = at.unwrap_or_else(|| {
            self.push(Saying {
                of,
                text: String::new(),
                sounded_us: 0,
                sounds_until_us: None,
                sentences: Vec::new(),
            });
            self.sayings.len() - 1
        });
        &mut self.sayings[at]
    }

    fn push(&mut self, saying: Saying) {
        while self.sayings.len() >= KEPT {
            self.sayings.pop_front();
        }
        self.sayings.push_back(saying);
    }

    /// A piece of a reply's text (`voice/said`), written before it sounds.
    pub fn said(&mut self, request: u64, text: &str) {
        let saying = self.reply(Of::Request(request));
        if saying.text.len() + text.len() <= MOST_LETTERS {
            saying.text.push_str(text);
        }
    }

    /// A line said as written begins to sound (`voice/line`).
    pub fn line(&mut self, text: &str, now_us: u64) {
        let lasts_us = text.chars().count() as f64 / (PACE * (1.0 - UNSURE)) * 1e6;
        self.push(Saying {
            of: Of::Line,
            text: text.chars().take(MOST_LETTERS).collect(),
            sounded_us: lasts_us as u64,
            sounds_until_us: Some(now_us + lasts_us as u64),
            sentences: Vec::new(),
        });
    }

    /// Where a sentence of a reply lies in its sound (`voice/sentence`), told
    /// again with its end once all of it has come.
    pub fn sentence(&mut self, told: VoiceSentence) {
        self.reply(Of::Request(told.request)).lies(told);
    }

    /// What `pai-speak` says and where it lies in its sound (`voice/saying`).
    pub fn says(&mut self, told: &VoiceSaying) {
        let ms = |samples: u64| samples * 1_000 / u64::from(Audio::SPEAKER_SAMPLE_RATE);
        let saying = self.reply(Of::Ask(told.of.clone()));
        let had = saying.text.chars().count();
        if had == told.at as usize && had + told.words.len() <= MOST_LETTERS {
            saying.text.push_str(&told.words);
        }
        saying.lies(VoiceSentence {
            request: 0,
            at: told.at,
            characters: told.words.chars().count() as u32,
            from_ms: ms(told.from),
            to_ms: told.to.map(ms),
        });
    }

    /// How much of an ask's sound was heard by when (`speaker/played`).
    pub fn heard(&mut self, of: &str, to: u64, end_us: u64) {
        let saying = self.reply(Of::Ask(of.to_owned()));
        saying.sounded_us = to * 1_000_000 / u64::from(Audio::SPEAKER_SAMPLE_RATE);
        saying.sounds_until_us = Some(end_us);
    }

    /// Whether these are the words of an ask whose place in its sound is told.
    fn is_told(&self, text: &str) -> bool {
        let mut asks = self
            .sayings
            .iter()
            .filter(|one| matches!(one.of, Of::Ask(_)));
        asks.any(|one| one.text.trim() == text.trim())
    }

    /// A piece of a reply's sound, when it plays (`voice/playout`).
    pub fn sounds(&mut self, request: u64, start_us: u64, end_us: u64) {
        let saying = self.reply(Of::Request(request));
        let from_us = match saying.sounds_until_us {
            Some(until) if start_us < until + JOIN_US => until,
            _ => start_us,
        };
        if end_us > from_us {
            saying.sounded_us += end_us - from_us;
            saying.sounds_until_us = Some(end_us);
        }
    }

    /// A reply played to its end (`voice/line`, not cut): how long its
    /// letters took is the lamp's pace.
    pub fn played(&mut self, request: u64) {
        let Some(saying) = self
            .sayings
            .iter()
            .find(|saying| saying.of == Of::Request(request))
        else {
            return;
        };
        let letters = saying.text.chars().count();
        if letters < LEAST_TAUGHT || saying.sounded_us == 0 {
            return;
        }
        let pace = letters as f64 * 1e6 / saying.sounded_us as f64;
        if PACES.contains(&pace) {
            self.pace = Some(self.pace.map_or(pace, |had| (had + pace) / 2.0));
        }
    }

    /// The pace learnt from its replies, in letters a second.
    pub fn pace(&self) -> Option<f64> {
        self.pace
    }

    /// When the last of the lamp's sound told of so far ends.
    pub fn sounds_until_us(&self) -> Option<u64> {
        self.sayings
            .iter()
            .filter_map(|saying| saying.sounds_until_us)
            .max()
    }

    /// Whether a word heard at `now_us` is one of the lamp's own.
    pub fn is_saying(&self, now_us: u64) -> bool {
        self.word_at(now_us).is_some()
    }

    /// Which of the lamp's own words a word heard at `now_us` may be: the
    /// one due nearest to then, if any is.
    pub fn word_at(&self, now_us: u64) -> Option<Due> {
        let words = self.sayings.iter().flat_map(|saying| {
            let until_us = saying
                .sounds_until_us
                .filter(|until_us| now_us <= until_us + TAIL_US);
            // How much of it has sounded by now: what is said ahead is not
            // yet, and in the tail the time goes on.
            let in_s = until_us
                .map(|until_us| (saying.sounded_us as f64 - until_us as f64 + now_us as f64) / 1e6);
            in_s.into_iter().flat_map(move |heard_s| {
                (self.words)(&saying.text)
                    .into_iter()
                    .filter_map(move |word| {
                        let (first_s, last_s, due_s) = saying.sounds(word, self.pace)?;
                        let around = first_s - BEFORE_S..=last_s + AFTER_S;
                        around.contains(&heard_s).then_some(Due {
                            heard_s,
                            due_s,
                            learnt: self.pace.is_some(),
                            placed: !saying.sentences.is_empty(),
                        })
                    })
            })
        });
        words.min_by(|one, other| one.off_s().abs().total_cmp(&other.off_s().abs()))
    }
}

/// The words of `text`, in small letters, each with where it begins and ends.
pub fn words_in(text: &str) -> Vec<(usize, usize, String)> {
    let mut words: Vec<(usize, usize, String)> = Vec::new();
    let mut open = false;
    for (at, letter) in text.chars().enumerate() {
        if !letter.is_alphanumeric() {
            open = false;
            continue;
        }
        if !open {
            words.push((at, at, String::new()));
            open = true;
        }
        if let Some((_, to, word)) = words.last_mut() {
            *to = at + 1;
            word.extend(letter.to_lowercase());
        }
    }
    words
}

/// Where the name's model may hear a call in the lamp's own words: "Hey Lamp",
/// "Hi Lamp", "Hello Lamp" and "Lamp ơi" (`docs/name.md`), never a plain "lamp".
pub fn its_name(text: &str) -> Vec<(usize, usize)> {
    let words = words_in(text);
    let calls = words.windows(2).filter(|pair| {
        matches!(
            (pair[0].2.as_str(), pair[1].2.as_str()),
            ("hey" | "hi" | "hello", "lamp") | ("lamp", "ơi")
        )
    });
    calls.map(|pair| (pair[0].0, pair[1].1)).collect()
}

/// The voice's topics about what the lamp says, read into [`Own`].
pub struct Voice {
    said: Subscriber,
    sentences: Subscriber,
    playout: Subscriber,
    sayings: Subscriber,
    played: Subscriber,
    lines: Subscriber,
    pub own: Own,
}

/// The most messages taken from one topic at a time.
const MOST_AT_ONCE: usize = 256;

/// Gives `feed` what is waiting on a topic, without waiting.
pub fn take(subscriber: &mut Subscriber, mut feed: impl FnMut(&Message)) {
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => feed(&message),
            _ => break,
        }
    }
}

impl Voice {
    /// For the program `reader`, which listens for `words`.
    pub fn on(bus: &Bus, reader: &str, words: Words) -> std::io::Result<Self> {
        Ok(Self {
            said: bus.subscribe_typed("voice/said", reader, Speech::TYPE)?,
            sentences: bus.subscribe_typed(VoiceSentence::TOPIC, reader, VoiceSentence::TYPE)?,
            playout: bus.subscribe_typed(VoicePlayout::TOPIC, reader, VoicePlayout::TYPE)?,
            sayings: bus.subscribe_typed(VoiceSaying::TOPIC, reader, VoiceSaying::TYPE)?,
            played: bus.subscribe_typed(SpeakerPlayed::TOPIC, reader, SpeakerPlayed::TYPE)?,
            lines: bus.subscribe_typed(SaidLine::TOPIC, reader, SaidLine::TYPE)?,
            own: Own::new(words),
        })
    }

    /// Takes in what the voice has said since.
    pub fn read(&mut self) {
        let own = &mut self.own;
        take(&mut self.said, |message| {
            if let Ok(Speech {
                request: Some(request),
                text,
                ..
            }) = message.parse()
            {
                own.said(request, &text);
            }
        });
        take(&mut self.sentences, |message| {
            if let Ok(sentence) = message.parse::<VoiceSentence>()
                && sentence.check().is_ok()
            {
                own.sentence(sentence);
            }
        });
        take(&mut self.playout, |message| {
            if let Ok(piece) = message.parse::<VoicePlayout>()
                && piece.check().is_ok()
            {
                own.sounds(piece.request, piece.start_us, piece.end_us);
            }
        });
        // The words before their sound, so none sounds that isn't known.
        take(&mut self.sayings, |message| {
            if let Ok(saying) = message.parse::<VoiceSaying>()
                && saying.check().is_ok()
            {
                own.says(&saying);
            }
        });
        take(&mut self.played, |message| {
            if let Ok(SpeakerPlayed {
                of: Some(of),
                from,
                to,
                end_us,
                ..
            }) = message.parse()
                && to > from
            {
                own.heard(&of, to, end_us);
            }
        });
        // After its sound: a reply's line comes once it has played.
        take(&mut self.lines, |message| {
            if let Ok(line) = message.parse::<SaidLine>() {
                match (line.source, line.request) {
                    (LineSource::Reply, Some(request)) if !line.cut => own.played(request),
                    (LineSource::Reply, _) => {}
                    _ if own.is_told(&line.text) => {}
                    _ => own.line(&line.text, monotonic_us()),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_in_its_own_words_is_found_where_it_stands_and_a_plain_lamp_is_not() {
        assert_eq!(
            its_name("I'm Lamp. Say \"Hey, Lamp\" or \"Lamp ơi\"."),
            [(15, 24), (30, 37)]
        );
        assert!(its_name("The lamps, a lamp, and hey, the lamplight.").is_empty());
    }

    fn saying(at: u32, words: &str, from_s: f64, to_s: Option<f64>) -> VoiceSaying {
        let samples = |s: f64| (s * f64::from(Audio::SPEAKER_SAMPLE_RATE)) as u64;
        VoiceSaying {
            of: "say-1".to_owned(),
            at,
            words: words.to_owned(),
            from: samples(from_s),
            to: to_s.map(samples),
        }
    }

    /// `pai-speak` tells each word's place in its sound. A silence in the middle of it, as while
    /// somebody hums, moves nothing: what counts is how much was heard.
    #[test]
    fn its_name_in_a_talk_of_pai_speaks_is_its_own_where_it_sounds_and_nowhere_else() {
        const S: u64 = 1_000_000;
        let rate = u64::from(Audio::SPEAKER_SAMPLE_RATE);
        let mut own = Own::new(its_name);
        let first = "Once there was an owl who lived in an old barn. ";
        own.says(&saying(0, first, 0.0, None));
        own.says(&saying(0, first, 0.0, Some(4.0)));
        let second = "Hey Lamp, it said.";
        own.says(&saying(first.len() as u32, second, 4.0, Some(6.0)));
        own.heard("say-1", 2 * rate, 102 * S);
        assert!(!own.is_saying(102 * S), "a call in its first sentence");
        // Ten seconds of silence, and on from there.
        own.heard("say-1", 5 * rate, 115 * S);
        assert!(own.is_saying(115 * S));
        own.heard("say-1", 6 * rate, 116 * S);
        assert!(!own.is_saying(116 * S + 700_000));
        // A line said as written is told on `voice/line` too: once is enough.
        assert!(own.is_told(&format!("{first}{second}")));
        assert!(!own.is_told("Good morning."));
    }
}
