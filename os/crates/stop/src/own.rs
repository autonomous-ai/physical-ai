//! Whether a stop word heard is one the lamp is saying itself: the
//! canceller leaves some of its voice in the microphone, and a story may
//! have "wait" in it.
//!
//! The voice says its words before they sound (`voice/said`, or
//! `voice/line` for a line said as written) and each piece of its sound
//! with when it plays (`voice/playout`). So where a word lies in the text
//! says about when it sounds: the words before it at the lamp's pace, which
//! is learnt from each reply played to its end. A hearing that falls in
//! that time is taken as the lamp's own. A person's stop in the same moment
//! is then left to its words, as it is with no `pai-stop`.
use std::collections::VecDeque;

/// Letters a second (spaces and marks included) before any reply has been
/// timed, and how far off the pace may be then and once one has.
const PACE: f64 = 15.0;
const UNSURE: f64 = 0.3;
const LEARNT: f64 = 0.15;
/// The paces a reply can teach: one outside was not timed whole.
const PACES: std::ops::RangeInclusive<f64> = 8.0..=25.0;
/// The shortest reply that teaches a pace, in letters.
const LEAST_TAUGHT: usize = 40;
/// How long before and after its word a hearing may come: the pace is even
/// only roughly, and a score comes up to 0.46 s after its word, with the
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

/// One thing the lamp says.
struct Saying {
    /// The reply's request; none for a line said as written.
    request: Option<u64>,
    text: String,
    /// Its sound so far and when the last of it ends.
    sounded_us: u64,
    sounds_until_us: Option<u64>,
}

/// One of the lamp's own words, taken as the word heard: times into its
/// reply's sound, in seconds. For the journal, to show how wide the window
/// has to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    pub heard_s: f64,
    /// When the word ends, at the pace in use.
    pub due_s: f64,
    /// Whether that pace was learnt from a reply.
    pub learnt: bool,
}

impl Due {
    fn off_s(&self) -> f64 {
        self.heard_s - self.due_s
    }
}

pub struct Own {
    sayings: VecDeque<Saying>,
    pace: Option<f64>,
}

impl Default for Own {
    fn default() -> Self {
        Self::new()
    }
}

impl Own {
    pub fn new() -> Self {
        Self {
            sayings: VecDeque::new(),
            pace: None,
        }
    }

    fn reply(&mut self, request: u64) -> &mut Saying {
        let at = self
            .sayings
            .iter()
            .position(|saying| saying.request == Some(request));
        let at = at.unwrap_or_else(|| {
            self.push(Saying {
                request: Some(request),
                text: String::new(),
                sounded_us: 0,
                sounds_until_us: None,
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
        let saying = self.reply(request);
        if saying.text.len() + text.len() <= MOST_LETTERS {
            saying.text.push_str(text);
        }
    }

    /// A line said as written begins to sound (`voice/line`).
    pub fn line(&mut self, text: &str, now_us: u64) {
        let lasts_us = text.chars().count() as f64 / (PACE * (1.0 - UNSURE)) * 1e6;
        self.push(Saying {
            request: None,
            text: text.chars().take(MOST_LETTERS).collect(),
            sounded_us: lasts_us as u64,
            sounds_until_us: Some(now_us + lasts_us as u64),
        });
    }

    /// A piece of a reply's sound, when it plays (`voice/playout`).
    pub fn sounds(&mut self, request: u64, start_us: u64, end_us: u64) {
        let saying = self.reply(request);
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
            .find(|saying| saying.request == Some(request))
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
        let learnt = self.pace.is_some();
        let (pace, off) = self.pace.map_or((PACE, UNSURE), |pace| (pace, LEARNT));
        let words = self.sayings.iter().flat_map(|saying| {
            let until_us = saying
                .sounds_until_us
                .filter(|until_us| now_us <= until_us + TAIL_US);
            // How much of it has sounded by now: what is said ahead is not
            // yet, and in the tail the time goes on.
            let in_s = until_us
                .map(|until_us| (saying.sounded_us as f64 - until_us as f64 + now_us as f64) / 1e6);
            in_s.into_iter().flat_map(move |heard_s| {
                stop_words(&saying.text).filter_map(move |(from, to)| {
                    let first_s = from as f64 / (pace * (1.0 + off)) - BEFORE_S;
                    let last_s = to as f64 / (pace * (1.0 - off)) + AFTER_S;
                    (first_s..=last_s).contains(&heard_s).then_some(Due {
                        heard_s,
                        due_s: to as f64 / pace,
                        learnt,
                    })
                })
            })
        });
        words.min_by(|one, other| one.off_s().abs().total_cmp(&other.off_s().abs()))
    }
}

/// Where each word the model may take for a stop lies in `text`, in
/// letters: the words themselves, those that hold them ("stopped",
/// "waiting"), and "sounds like", its commonest mistake in a sentence
/// (`docs/stop-word.md`, "Near misses").
fn stop_words(text: &str) -> impl Iterator<Item = (usize, usize)> {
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
    (0..words.len()).filter_map(move |at| {
        let (from, to, word) = &words[at];
        if word.starts_with("stop") || word.starts_with("wait") {
            return Some((*from, *to));
        }
        let (_, to, next) = words.get(at + 1)?;
        matches!(
            (word.as_str(), next.as_str()),
            ("hold", "on") | ("sounds", "like")
        )
        .then_some((*from, *to))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    /// 60 letters, 4 s at the pace taken before any is learnt.
    const FILL: &str = "The little boat went slowly down the river to the old mill. ";

    /// Sound from `from_us`, `seconds` of it, in the voice's 20 ms pieces.
    fn play(own: &mut Own, request: u64, from_us: u64, seconds: u64) {
        for piece in 0..seconds * 50 {
            let start = from_us + piece * 20_000;
            own.sounds(request, start, start + 20_000);
        }
    }

    #[test]
    fn its_own_wait_is_its_own_only_about_when_it_sounds() {
        let mut own = Own::new();
        // Written at once, well before it sounds; "Wait" is at 8 s.
        own.said(7, &FILL.repeat(2));
        own.said(7, "Wait, said the fox. ");
        own.said(7, &FILL.repeat(4));
        assert!(!own.is_saying(100 * S), "nothing has sounded");
        play(&mut own, 7, 100 * S, 25);
        assert!(
            !own.is_saying(102 * S),
            "a person's stop early in the story"
        );
        assert!(own.is_saying(108 * S), "its own");
        assert!(!own.is_saying(115 * S), "a person's stop after it");
        assert!(!own.is_saying(200 * S));
    }

    #[test]
    fn the_pace_learnt_narrows_it() {
        let mut own = Own::new();
        // 240 letters in 20 s: 12 a second.
        own.said(1, &FILL.repeat(4));
        play(&mut own, 1, 10 * S, 20);
        own.played(1);
        assert_eq!(own.pace.map(f64::round), Some(12.0));
        own.said(2, &FILL.repeat(2));
        own.said(2, "Stop! ");
        own.said(2, &FILL.repeat(2));
        play(&mut own, 2, 100 * S, 22);
        assert!(own.is_saying(110 * S + S / 2), "the word, at 10 s");
        assert!(!own.is_saying(107 * S));
        assert!(!own.is_saying(114 * S));
    }

    #[test]
    fn sound_held_for_someone_stops_the_count() {
        let mut own = Own::new();
        own.said(3, FILL);
        own.said(3, "Hold on. ");
        own.said(3, FILL);
        // 2 s of it, a pause of 10 s, then the rest.
        play(&mut own, 3, 100 * S, 2);
        play(&mut own, 3, 112 * S, 7);
        assert!(!own.is_saying(106 * S), "it is quiet: a person's");
        assert!(!own.is_saying(112 * S));
        assert!(own.is_saying(114 * S + S / 2));
    }

    #[test]
    fn it_tells_which_word_was_due_and_when() {
        let mut own = Own::new();
        // "Wait" ends 124 letters in, 8.3 s at 15 a second.
        own.said(7, &FILL.repeat(2));
        own.said(7, "Wait, said the fox. ");
        play(&mut own, 7, 100 * S, 9);
        let due = own.word_at(108 * S).unwrap();
        assert_eq!((due.heard_s, due.learnt), (8.0, false));
        assert!((due.due_s - 124.0 / PACE).abs() < 0.01, "{due:?}");
        assert_eq!(own.word_at(102 * S), None);
    }

    #[test]
    fn it_tells_when_its_sound_ends() {
        let mut own = Own::new();
        own.said(1, FILL);
        assert_eq!(own.sounds_until_us(), None, "nothing has sounded");
        play(&mut own, 1, 10 * S, 4);
        assert_eq!(own.sounds_until_us(), Some(14 * S));
    }

    #[test]
    fn a_line_said_as_written_counts_from_its_start() {
        let mut own = Own::new();
        own.line("Wait, I heard something.", 50 * S);
        assert!(own.is_saying(50 * S + S / 2));
        assert!(!own.is_saying(50 * S + 4 * S));
    }

    #[test]
    fn a_reply_with_no_such_word_is_never_its_own() {
        let mut own = Own::new();
        own.said(4, &FILL.repeat(3));
        play(&mut own, 4, 0, 12);
        assert!((0..120).all(|tenth| !own.is_saying(tenth * S / 10)));
        // Nor is a cut or odd reply a pace.
        own.said(5, "Yes. ");
        play(&mut own, 5, 20 * S, 9);
        own.played(5);
        own.played(99);
        assert_eq!(own.pace, None);
    }

    #[test]
    fn the_words_that_sound_like_a_stop_are_found() {
        let found = |text: &str| stop_words(text).collect::<Vec<_>>();
        assert_eq!(found("Wait."), [(0, 4)]);
        assert_eq!(found("He STOPPED, waiting"), [(3, 10), (12, 19)]);
        assert_eq!(found("hold\u{2014}on, hold it"), [(0, 7)]);
        assert_eq!(found("It sounds like rain"), [(3, 14)]);
        assert_eq!(found("the doorstep, await, hold"), []);
    }
}
