//! When somebody begins to speak, pauses, goes on and ends, from the sound alone. The numbers are the ones
//! `pai-voice` has in the product today (`activity.rs`, `coordinator/endpoint.rs`), so both can be compared on the
//! same sound.
//!
//! **Begin:** 60 ms of sure speech, or as much of the softer kind within the last 300 ms, which is kept and comes with
//! it. **End:** after 200 ms of quiet Smart Turn is asked whether the person is done. Its yes ends the line at 400 ms,
//! its no at 1.5 s, and one between at 1.2 s. With no judgement, or too little speech to ask about, 600 ms do. What
//! the mind says of a pause ([`Turn::finished`]) comes before all of these.
use pai_turn_end_wire::{Classifier, Submit, Token};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::collections::VecDeque;

/// Samples in a block: 10 ms at 16 kHz.
pub const BLOCK: usize = 160;
pub const BLOCK_US: u64 = 10_000;

/// Kept from before a line, in blocks.
const LEAD: usize = 30;
/// Speech blocks that begin a line.
const BEGINS: u32 = 6;
/// A block scored this is speech; scored [`SURE`], surely so.
const SPEECH: f32 = 0.35;
const SURE: f32 = 0.80;

/// Quiet blocks after which Smart Turn is asked.
const ASKED_AT: u16 = 20;
/// Speech blocks a line needs for it to be asked at all, and for its yes to end the line early.
const ASKED_OF: u16 = 20;
const EARLY_OF: u16 = 50;
/// Its judgement: this and more is a yes, less than [`NO`] a no.
const YES: f32 = 0.9;
const NO: f32 = 0.5;
/// Quiet blocks that end a line: after its yes, after one between, after its no, and with none.
const YES_ENDS: u16 = 40;
const BETWEEN_ENDS: u16 = 120;
const NO_ENDS: u16 = 150;
const NONE_ENDS: u16 = 60;
/// The longest line kept, in samples: two minutes. Sound that never pauses goes on as the next line.
const LONGEST: usize = 12_000 * BLOCK;

/// What a block of sound changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Nobody speaks.
    Quiet,
    /// Somebody began to speak at `spoke_us`. The sound from `at_us` on, a little before that, this block's too.
    Began {
        at_us: u64,
        spoke_us: u64,
        sound: Vec<i16>,
    },
    /// The line goes on, in speech or in a quiet too short to ask about.
    Goes,
    /// Quiet since `since_us`, long enough to be a pause. Once for each pause.
    Pauses { since_us: u64 },
    /// They went on after a pause.
    Resumed,
    /// The line is over; its last speech ended at `spoke_us`.
    Ended { spoke_us: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Judged {
    /// Not asked in this pause.
    Not,
    Asked(Token),
    Heard(f32),
    /// It can't judge this pause.
    Cannot,
}

struct Open {
    sound: Vec<i16>,
    speech: u16,
    quiet: u16,
    spoke_us: u64,
    judged: Judged,
    /// What the mind said of this pause.
    finished: Option<bool>,
}

/// One microphone's turns.
pub struct Turn {
    vad: VoiceActivityDetectorWrapper,
    judge: Box<dyn Classifier>,
    before: VecDeque<(u64, [i16; BLOCK], f32)>,
    open: Option<Open>,
    utterance: u64,
    generation: u64,
}

impl Turn {
    pub fn new(judge: Box<dyn Classifier>) -> Self {
        Self {
            vad: VoiceActivityDetectorWrapper::new(sonora_simd::detect_backend(), 16_000),
            judge,
            before: VecDeque::with_capacity(LEAD),
            open: None,
            utterance: 0,
            generation: 0,
        }
    }

    /// Whether a line is open.
    pub fn open(&self) -> bool {
        self.open.is_some()
    }

    /// The open line's sound so far.
    pub fn sound(&self) -> &[i16] {
        self.open.as_ref().map_or(&[], |open| &open.sound)
    }

    /// The next block, heard from `at_us` on. `own`: whether what is left in it is the lamp's own sound, where that is
    /// known (`mic2/audio`, contract 0.266). Its own speech is nobody's: it begins no line and keeps none open.
    pub fn hear(&mut self, at_us: u64, block: &[i16; BLOCK], own: Option<bool>) -> Step {
        // The detector takes samples at their 16-bit size, not from -1 to 1.
        #[cfg(not(test))]
        let score = self.vad.analyze(&block.map(f32::from));
        // A test's tone is no speech to the detector: here loud is.
        #[cfg(test)]
        let score = f32::from(u8::from(block[0] != 0));
        self.scored(at_us, block, if own == Some(true) { 0.0 } else { score })
    }

    /// The mind says whether the person has finished. Speech after it begins a new question.
    pub fn finished(&mut self, finished: bool) {
        if let Some(open) = self.open.as_mut().filter(|open| open.quiet >= ASKED_AT) {
            open.finished = Some(finished);
        }
    }

    /// The senses shut, or sound was lost: nothing heard before counts any more. When the open line's last speech
    /// ended, if one was open.
    pub fn forget(&mut self) -> Option<u64> {
        self.judge.cancel();
        self.before.clear();
        self.vad = VoiceActivityDetectorWrapper::new(sonora_simd::detect_backend(), 16_000);
        self.open.take().map(|open| open.spoke_us)
    }

    fn scored(&mut self, at_us: u64, block: &[i16; BLOCK], score: f32) -> Step {
        if self.open.is_some() {
            self.goes(at_us, block, score)
        } else {
            self.waits(at_us, block, score)
        }
    }

    fn waits(&mut self, at_us: u64, block: &[i16; BLOCK], score: f32) -> Step {
        if self.before.len() == LEAD {
            self.before.pop_front();
        }
        self.before.push_back((at_us, *block, score));
        // Of the last 300 ms: a soft syllable or a gap between two doesn't begin the count again.
        let speech = (self.before.iter())
            .filter(|(_, _, score)| *score >= SPEECH)
            .count() as u32;
        let sure = (self.before.iter().rev())
            .take_while(|(_, _, score)| *score >= SURE)
            .count() as u32;
        if speech.max(sure) < BEGINS {
            return Step::Quiet;
        }
        self.utterance += 1;
        let began_us = self.before.front().map_or(at_us, |(at_us, ..)| *at_us);
        let first = self.before.iter().find(|(_, _, score)| *score >= SPEECH);
        let first_us = first.map_or(at_us, |(at_us, ..)| *at_us);
        let sound: Vec<i16> = (self.before.drain(..))
            .flat_map(|(_, block, _)| block)
            .collect();
        self.open = Some(Open {
            sound: sound.clone(),
            speech: speech as u16,
            quiet: 0,
            spoke_us: at_us + BLOCK_US,
            judged: Judged::Not,
            finished: None,
        });
        Step::Began {
            at_us: began_us,
            spoke_us: first_us,
            sound,
        }
    }

    fn goes(&mut self, at_us: u64, block: &[i16; BLOCK], score: f32) -> Step {
        let Some(open) = self.open.as_mut() else {
            return Step::Quiet;
        };
        open.sound.extend_from_slice(block);
        while let Some(outcome) = self.judge.poll() {
            if open.judged == Judged::Asked(outcome.token) {
                open.judged = (outcome.result)
                    .map_or(Judged::Cannot, |verdict| Judged::Heard(verdict.probability));
            }
        }
        if score >= SPEECH {
            let paused = open.quiet >= ASKED_AT;
            open.speech = open.speech.saturating_add(1);
            open.quiet = 0;
            open.spoke_us = at_us + BLOCK_US;
            open.finished = None;
            if open.judged != Judged::Not {
                open.judged = Judged::Not;
                self.judge.cancel();
            }
            if open.sound.len() < LONGEST {
                return if paused { Step::Resumed } else { Step::Goes };
            }
        }
        let longest = open.sound.len() >= LONGEST;
        if !longest {
            open.quiet = open.quiet.saturating_add(1);
        }
        if open.quiet >= ASKED_AT && open.speech >= ASKED_OF && open.judged == Judged::Not {
            self.generation += 1;
            let token = Token {
                utterance: self.utterance,
                generation: self.generation,
                check: 0,
            };
            open.judged = match self.judge.submit(token, &open.sound) {
                Submit::Accepted => Judged::Asked(token),
                // Asked again with the next block.
                Submit::Busy => Judged::Not,
                Submit::Unavailable => Judged::Cannot,
            };
        }
        let ends_at = match open.judged {
            Judged::Heard(done) if done >= YES && open.speech >= EARLY_OF => YES_ENDS,
            Judged::Heard(done) if done >= YES => NONE_ENDS,
            Judged::Heard(done) if done >= NO => BETWEEN_ENDS,
            Judged::Heard(_) => NO_ENDS,
            _ => NONE_ENDS,
        };
        let over = match open.finished {
            Some(true) => true,
            // Not done, says the mind: as long as after Smart Turn's own no.
            Some(false) => open.quiet >= NO_ENDS,
            None => open.quiet >= ends_at,
        };
        if over || longest {
            let spoke_us = open.spoke_us;
            self.judge.cancel();
            self.open = None;
            return Step::Ended { spoke_us };
        }
        if open.quiet == ASKED_AT {
            return Step::Pauses {
                since_us: open.spoke_us,
            };
        }
        Step::Goes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_turn_end_wire::{Availability, Outcome, Verdict};
    use std::sync::{Arc, Mutex};

    /// Answers each ask at once with what it was given, or can't.
    #[derive(Clone, Default)]
    struct Judge(Arc<Mutex<Answers>>);

    #[derive(Default)]
    struct Answers {
        done: Option<f32>,
        asked: Option<Token>,
        asks: usize,
    }

    impl Classifier for Judge {
        fn submit(&mut self, token: Token, _: &[i16]) -> Submit {
            let mut judge = self.0.lock().unwrap();
            judge.asks += 1;
            if judge.done.is_none() {
                return Submit::Unavailable;
            }
            judge.asked = Some(token);
            Submit::Accepted
        }
        fn poll(&mut self) -> Option<Outcome> {
            let mut judge = self.0.lock().unwrap();
            let token = judge.asked.take()?;
            let probability = judge.done?;
            Some(Outcome {
                token,
                worker: 1,
                request: 1,
                result: Ok(Verdict {
                    probability,
                    ..Verdict::default()
                }),
            })
        }
        fn availability(&self) -> Availability {
            Availability::Ready
        }
        fn cancel(&mut self) {
            self.0.lock().unwrap().asked = None;
        }
    }

    struct Heard {
        turn: Turn,
        judge: Judge,
        at: u64,
    }

    impl Heard {
        fn new(done: Option<f32>) -> Self {
            let judge = Judge::default();
            judge.0.lock().unwrap().done = done;
            Self {
                turn: Turn::new(Box::new(judge.clone())),
                judge,
                at: 0,
            }
        }

        /// `blocks` of sound scored `score`: the steps that aren't `Quiet` or `Goes`, with the block each came at.
        fn hears(&mut self, blocks: usize, score: f32) -> Vec<(usize, Step)> {
            let mut steps = Vec::new();
            for block in 1..=blocks {
                let step = self.turn.scored(self.at * BLOCK_US, &[1; BLOCK], score);
                self.at += 1;
                if !matches!(step, Step::Quiet | Step::Goes) {
                    steps.push((block, step));
                }
            }
            steps
        }

        /// Speaks for a second, then is quiet: after how many quiet blocks the line ends.
        fn ends_after(&mut self, speech: usize) -> usize {
            assert_eq!(self.hears(speech, 0.9).len(), 1);
            let steps = self.hears(400, 0.0);
            let Some((at, Step::Ended { .. })) = steps.last() else {
                panic!("{steps:?}")
            };
            *at
        }
    }

    #[test]
    fn a_line_begins_with_the_sound_before_it_and_a_knock_begins_none() {
        let mut heard = Heard::new(None);
        assert_eq!(heard.hears(100, 0.0), []);
        assert_eq!(heard.hears(5, 0.9), []);
        assert_eq!(heard.hears(100, 0.0), []);
        let steps = heard.hears(6, 0.9);
        let [
            (
                6,
                Step::Began {
                    at_us,
                    spoke_us,
                    sound,
                },
            ),
        ] = &steps[..]
        else {
            panic!("{steps:?}")
        };
        // 300 ms, the sixth speech block's own 10 ms among them.
        assert_eq!(*at_us, (heard.at - 30) * BLOCK_US);
        assert_eq!(*spoke_us, (heard.at - 6) * BLOCK_US);
        assert_eq!(sound.len(), 30 * BLOCK);
        assert_eq!(heard.turn.sound().len(), 30 * BLOCK);
    }

    #[test]
    fn soft_syllables_with_gaps_begin_a_line_too() {
        let mut heard = Heard::new(None);
        for _ in 0..5 {
            assert_eq!(heard.hears(1, 0.4), []);
            assert_eq!(heard.hears(3, 0.1), []);
        }
        assert!(matches!(heard.hears(1, 0.4)[..], [(1, Step::Began { .. })]));
    }

    #[test]
    fn how_long_a_quiet_ends_a_line_is_what_smart_turn_made_of_it() {
        for (done, speech, quiet) in [
            (Some(0.95), 100, 40),
            (Some(0.7), 100, 120),
            (Some(0.2), 100, 150),
            (None, 100, 60),
            // Under half a second a yes doesn't hurry it, and a scrap isn't asked about.
            (Some(0.95), 30, 60),
            (Some(0.2), 10, 60),
        ] {
            let mut heard = Heard::new(done);
            assert_eq!(heard.ends_after(speech), quiet, "{done:?} {speech}");
            assert_eq!(
                heard.judge.0.lock().unwrap().asks,
                usize::from(speech >= 20)
            );
            assert!(!heard.turn.open());
        }
    }

    #[test]
    fn a_pause_is_told_once_and_going_on_after_it_asks_anew() {
        let mut heard = Heard::new(Some(0.2));
        heard.hears(100, 0.9);
        let spoke_us = heard.at * BLOCK_US;
        assert_eq!(
            heard.hears(100, 0.0),
            [(20, Step::Pauses { since_us: spoke_us })]
        );
        assert_eq!(heard.hears(50, 0.9), [(1, Step::Resumed)]);
        // Too short for a pause: nothing is said of it.
        assert_eq!(heard.hears(19, 0.0), []);
        assert_eq!(heard.hears(10, 0.9), []);
        let spoke_us = heard.at * BLOCK_US;
        assert_eq!(
            heard.hears(150, 0.0),
            [
                (20, Step::Pauses { since_us: spoke_us }),
                (150, Step::Ended { spoke_us })
            ]
        );
        assert_eq!(heard.judge.0.lock().unwrap().asks, 2);
    }

    #[test]
    fn the_mind_ends_a_line_at_once_or_lets_it_wait() {
        let mut heard = Heard::new(Some(0.2));
        heard.hears(100, 0.9);
        // Said of no pause: nothing to say it of.
        heard.turn.finished(true);
        heard.hears(25, 0.0);
        heard.turn.finished(true);
        assert!(matches!(heard.hears(1, 0.0)[..], [(1, Step::Ended { .. })]));

        let mut heard = Heard::new(Some(0.95));
        heard.hears(100, 0.9);
        heard.hears(25, 0.0);
        heard.turn.finished(false);
        assert!(matches!(
            heard.hears(200, 0.0)[..],
            [(125, Step::Ended { .. })]
        ));
    }

    #[test]
    fn sound_that_never_pauses_goes_on_as_the_next_line() {
        let mut heard = Heard::new(None);
        let steps = heard.hears(12_010, 0.9);
        assert!(
            matches!(
                steps[..],
                [
                    (6, Step::Began { .. }),
                    (12_000, Step::Ended { .. }),
                    (12_006, Step::Began { .. })
                ]
            ),
            "{:?}",
            steps.iter().map(|(at, _)| at).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_shut_microphone_leaves_nothing_of_what_it_heard() {
        let mut heard = Heard::new(Some(0.95));
        heard.hears(100, 0.9);
        assert_eq!(heard.turn.forget(), Some(heard.at * BLOCK_US));
        assert_eq!(heard.turn.forget(), None);
        assert!(heard.turn.sound().is_empty());
        let steps = heard.hears(6, 0.9);
        let [(6, Step::Began { sound, .. })] = &steps[..] else {
            panic!("{steps:?}")
        };
        assert_eq!(sound.len(), 6 * BLOCK);
    }
}
