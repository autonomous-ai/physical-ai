use super::*;

/// Prints of made voices: a block's samples are its voice's number, and a
/// piece's print is how much of each of the two it holds.
#[derive(Default)]
struct Made {
    waiting: VecDeque<(u64, Result<Vec<f32>, String>)>,
    asked: usize,
    /// No print can be made.
    broken: bool,
}

impl Printer for Made {
    fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
        self.asked += 1;
        assert_eq!(samples.len(), PIECE);
        let share = |voice: i16| {
            samples.iter().filter(|sample| **sample == voice).count() as f32 / PIECE as f32
        };
        let print = if self.broken {
            Err("no child".to_owned())
        } else {
            Ok(vec![share(1), share(2)])
        };
        self.waiting.push_back((request, print));
        true
    }
    fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
        self.waiting.pop_front()
    }
}

const RADIO: i16 = 1;
const ASKER: i16 = 2;
const BLOCK: usize = RATE / 50;
/// When the first sample was read.
const FROM_US: u64 = 5_000_000;

struct Line {
    of: AskerGone<Made>,
    at_us: u64,
}

impl Line {
    fn new() -> Self {
        Self {
            of: AskerGone::new(Made::default()),
            at_us: FROM_US,
        }
    }

    /// `voice` for so many ms, and what was told meanwhile, with when.
    fn says(&mut self, voice: i16, ms: u64) -> Vec<(u64, Voice)> {
        let mut told = Vec::new();
        for _ in 0..ms / 20 {
            self.at_us += 20_000;
            self.of.heard(&[voice; BLOCK], self.at_us);
            if let Some(voice) = self.of.look() {
                told.push((self.at_us, voice));
            }
        }
        told
    }
}

/// A radio talks, somebody calls the lamp over it, and it talks on: their voice
/// is gone within a second and a half, and their words' sound is the sound from
/// the name to where they stopped, give or take half a step.
#[test]
fn the_asker_is_gone_though_the_radio_talks_on() {
    for asks_ms in [1_600, 2_300, 7_100] {
        let mut line = Line::new();
        assert_eq!(line.says(RADIO, 4_000), []);
        let began_us = line.at_us;
        // The name is known once it is over.
        assert_eq!(line.says(ASKER, 700), []);
        line.of.called(began_us);
        assert_eq!(line.says(ASKER, asks_ms - 700), [], "{asks_ms}");
        let stopped_us = line.at_us;
        let told = line.says(RADIO, 5_000);
        let (at_us, Voice::Gone(said)) = told[0] else {
            panic!("{told:?}");
        };
        assert!(at_us - stopped_us <= 1_500_000, "{asks_ms}: {told:?}");
        assert!(
            said.until_us.abs_diff(stopped_us) <= 500_000,
            "{asks_ms}: {said:?}, {stopped_us}"
        );
        assert!(
            told[1..]
                .iter()
                .all(|(_, voice)| *voice == Voice::StillGone)
        );
        assert!(line.of.is_gone());
        let sound = line.of.sound(said);
        let theirs = sound.iter().filter(|sample| **sample == ASKER).count();
        assert_eq!(sound[0], ASKER);
        assert!(theirs as u64 * 1_000 / RATE as u64 + 500 >= asks_ms);
        // Not all of their words: once as far as the piece's end.
        let more = line.of.not_all().unwrap();
        assert_eq!(more.until_us, said.until_us + 750_000);
        assert_eq!(line.of.not_all(), None);
    }
}

/// Their sound ends in the first piece of the other's; only one that begins
/// after all of that has nothing of theirs.
#[test]
fn a_whole_piece_later_they_are_gone_since() {
    let mut line = Line::new();
    line.says(RADIO, 4_000);
    assert!(!line.of.is_called());
    line.of.called(line.at_us);
    line.says(ASKER, 3_000);
    assert!(line.of.is_called() && !line.of.is_gone_since());
    line.says(RADIO, 1_500);
    assert!(line.of.is_gone() && !line.of.is_gone_since());
    line.says(RADIO, 1_500);
    assert!(line.of.is_gone_since());
    line.says(ASKER, 1_500);
    assert!(!line.of.is_gone_since());
}

#[test]
fn what_follows_the_last_sentence_is_told_apart() {
    for (words, whole) in [
        ("What time is it? for a", Some("What time is it?")),
        (
            "I'm cold. Turn it up! the oil",
            Some("I'm cold. Turn it up!"),
        ),
        ("Turn it to 3.5 degrees", None),
        ("What time is it? ", None),
        ("What time is it", None),
        ("", None),
    ] {
        assert_eq!(whole_sentences(words), whole, "{words}");
    }
}

/// Whoever calls was talking before the name too, to somebody else: all of it is
/// one voice, and nobody is gone.
#[test]
fn an_asker_who_talked_before_the_name_is_not_gone() {
    let mut line = Line::new();
    line.says(ASKER, 4_000);
    line.of.called(line.at_us);
    assert_eq!(line.says(ASKER, 8_000), []);
    assert!(line.of.prints.asked > 10);
}

/// They go on after all: said as soon as a piece is theirs again.
#[test]
fn a_voice_that_comes_back_is_theirs_again() {
    let mut line = Line::new();
    line.says(RADIO, 4_000);
    line.of.called(line.at_us);
    line.says(ASKER, 3_000);
    let gone = line.says(RADIO, 1_500);
    assert!(matches!(gone[0].1, Voice::Gone(_)), "{gone:?}");
    let back = line.says(ASKER, 1_500);
    assert_eq!(back.last().unwrap().1, Voice::Back, "{back:?}");
    assert!(!line.of.is_gone());
    assert!(matches!(line.says(RADIO, 1_500)[0].1, Voice::Gone(_)));
}

/// Nothing is asked for, so nothing is spent: with no name, with no other voice
/// before the name, or with a name from before the line.
#[test]
fn without_a_name_or_another_voice_nothing_is_printed() {
    let mut line = Line::new();
    line.says(RADIO, 20_000);
    assert_eq!(line.of.prints.asked, 0, "no name");
    assert!(line.of.sound.len() <= KEPT, "and little is kept");
    line.of.called(FROM_US - 1);
    line.says(RADIO, 2_000);
    assert_eq!(line.of.prints.asked, 0, "a name before the line");

    let mut line = Line::new();
    line.says(ASKER, 1_000);
    line.of.called(FROM_US + 100_000);
    line.says(ASKER, 5_000);
    line.says(RADIO, 5_000);
    assert_eq!(line.of.prints.asked, 0, "nobody before the name");
}

/// Without the prints nothing is told: the line ends as it does without this.
#[test]
fn no_print_tells_nothing() {
    let mut line = Line::new();
    line.of.prints.broken = true;
    line.says(RADIO, 4_000);
    line.of.called(line.at_us);
    assert_eq!(line.says(ASKER, 3_000), []);
    assert_eq!(line.says(RADIO, 5_000), []);
    assert_eq!(line.of.prints.asked, 1);
}

/// Called a second time in the line: whoever calls now is the asker, and an
/// answer about the call before is nothing.
#[test]
fn a_second_call_begins_anew() {
    let mut line = Line::new();
    line.says(RADIO, 4_000);
    line.of.called(line.at_us);
    line.says(ASKER, 2_000);
    line.says(RADIO, 5_000);
    assert!(line.of.is_gone());
    let second_us = line.at_us;
    line.of.called(second_us);
    assert!(!line.of.is_gone());
    line.says(ASKER, 2_000);
    let told = line.says(RADIO, 2_000);
    let Voice::Gone(said) = told[0].1 else {
        panic!("{told:?}");
    };
    assert_eq!(line.of.sound(said)[0], ASKER);
    assert!(said.until_us > second_us);
}
