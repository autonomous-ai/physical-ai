//! One line's words, put together from what speech to text sends back while it listens. Nova and Parakeet answer in the
//! same shape: results that may still change, and final ones that won't.
use serde::Deserialize;

/// A result may end this much before the sound it was asked about and still cover it, in seconds: a frame of 20 ms and
/// a little rounding.
const COVERED: f64 = 0.05;

/// A word as it is written, with its marks, and when it was said, where the service told.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub written: String,
    pub at: Option<(f64, f64)>,
}

/// The lamp's name as it is written.
const NAME: &str = "Lamp";

/// The lamp's name, heard as a sound by `pai-name` (`name/heard`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Name {
    /// When it was sure, in seconds from the line's first sound: at the end of the word, still in it.
    pub from: f64,
}

/// A transcript word by word. `times`: of each of its words, in order; as many as it has words, or they are of others.
pub fn split(transcript: &str, times: &[(f64, f64)]) -> Vec<Word> {
    let words: Vec<&str> = transcript.split_whitespace().collect();
    let timed = words.len() == times.len();
    let times = times.iter().map(|at| Some(*at)).filter(|_| timed);
    (words.iter().zip(times.chain(std::iter::repeat(None))))
        .map(|(written, at)| Word {
            written: (*written).to_owned(),
            at,
        })
        .collect()
}

/// The words as one text. Where the name was heard, the word said at that moment is the name, however it was written
/// down: "Hey, Helen. What time is it?" (`pai-name` heard 20 calls on a lamp of which 3 were written right, 26 Dec). One
/// call may be heard more than once: with the name there or before it, nothing is to mend.
pub fn written(words: &[Word], names: &[Name]) -> Option<String> {
    let mut written: Vec<String> = words.iter().map(|word| word.written.clone()).collect();
    for name in names {
        let over =
            |word: &Word| (word.at).is_some_and(|(from, to)| (from..to).contains(&name.from));
        let Some(at) = words.iter().position(over) else {
            continue;
        };
        if !written[..=at]
            .iter()
            .any(|word| letters(word).eq_ignore_ascii_case(NAME))
        {
            written[at] = written[at].replace(letters(&written[at]), NAME);
        }
    }
    (!written.is_empty()).then(|| written.join(" "))
}

/// A word without the marks around it.
fn letters(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// One result, in seconds from the stream's first sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// None for silence.
    pub words: Vec<Word>,
    pub r#final: bool,
    /// The answer to a `Finalize`: every word asked for is here.
    pub asked_for: bool,
    pub from: f64,
    pub to: f64,
}

/// None for a message that carries no words of a line (`Metadata`, `SpeechStarted`, `UtteranceEnd`).
pub fn heard(message: &str) -> Option<Heard> {
    #[derive(Deserialize)]
    struct Results {
        #[serde(rename = "type")]
        kind: String,
        channel: Option<Channel>,
        #[serde(default)]
        is_final: bool,
        #[serde(default)]
        from_finalize: bool,
        #[serde(default)]
        start: f64,
        #[serde(default)]
        duration: f64,
    }
    #[derive(Deserialize)]
    struct Channel {
        alternatives: Vec<Alternative>,
    }
    #[derive(Deserialize)]
    struct Alternative {
        transcript: String,
        #[serde(default)]
        words: Vec<Time>,
    }
    #[derive(Deserialize)]
    struct Time {
        start: f64,
        end: f64,
    }
    let results: Results = serde_json::from_str(message).ok()?;
    if results.kind != "Results" {
        return None;
    }
    let best = results.channel?.alternatives.into_iter().next()?;
    let times: Vec<(f64, f64)> = best
        .words
        .iter()
        .map(|word| (word.start, word.end))
        .collect();
    Some(Heard {
        words: split(&best.transcript, &times),
        r#final: results.is_final,
        asked_for: results.from_finalize,
        from: results.start,
        to: results.start + results.duration,
    })
}

/// The line's words so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    settled: Vec<Word>,
    /// The newest result that may still change.
    open: Vec<Word>,
    names: Vec<Name>,
    /// How far the settled words go, in seconds.
    through: f64,
}

impl Words {
    /// Takes the next result. Whether the settled words grew.
    pub fn add(&mut self, heard: Heard) -> bool {
        if !heard.r#final {
            self.open = heard.words;
            return false;
        }
        self.open.clear();
        // Never back: a second answer about the same sound has nothing new in it.
        if heard.to <= self.through && !heard.words.is_empty() {
            return false;
        }
        self.through = self.through.max(heard.to);
        if heard.words.is_empty() {
            return false;
        }
        self.settled.extend(heard.words);
        true
    }

    /// Takes a name. Whether that changes the settled words.
    pub fn name(&mut self, name: Name) -> bool {
        let before = self.settled();
        self.names.push(name);
        self.settled() != before
    }

    /// The names heard, for another reading of the same sound.
    pub fn names(&self) -> &[Name] {
        &self.names
    }

    /// The words that won't change any more; none when there are none.
    pub fn settled(&self) -> Option<String> {
        written(&self.settled, &self.names)
    }

    /// The settled words and those that may still change: what there is when the stream breaks.
    pub fn all(&self) -> Option<String> {
        written(&[&self.settled[..], &self.open[..]].concat(), &self.names)
    }

    /// Whether no word is under way.
    pub fn is_settled(&self) -> bool {
        self.open.is_empty()
    }

    /// Whether every word of the first `sent` seconds is settled.
    pub fn covers(&self, sent: f64) -> bool {
        self.open.is_empty() && self.through + COVERED >= sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn result(words: &str, r#final: bool, from: f64, to: f64) -> Heard {
        let message = json!({
            "type": "Results", "is_final": r#final, "from_finalize": false,
            "start": from, "duration": to - from,
            "channel": {"alternatives": [{"transcript": words, "confidence": 0.9}, {"transcript": "not this"}]},
        });
        heard(&message.to_string()).unwrap()
    }

    #[test]
    fn a_result_is_read_and_no_other_message_is_taken_for_one() {
        let one = result(" Hey Lamp. ", true, 0.5, 1.5);
        assert_eq!(
            (one.words, one.r#final, one.asked_for),
            (split("Hey Lamp.", &[]), true, false)
        );
        assert_eq!((one.from, one.to), (0.5, 1.5));
        for other in [
            r#"{"type":"Metadata","duration":3.0}"#,
            r#"{"type":"SpeechStarted","timestamp":0.2}"#,
            r#"{"type":"Results","channel":{"alternatives":[]}}"#,
            "not json",
        ] {
            assert_eq!(heard(other), None, "{other}");
        }
    }

    #[test]
    fn final_words_add_up_and_the_changing_ones_are_replaced() {
        let mut words = Words::default();
        assert_eq!((words.settled(), words.all()), (None, None));
        assert!(!words.add(result("hey", false, 0.0, 0.5)));
        assert!(!words.add(result("hey lamb", false, 0.0, 0.9)));
        assert_eq!(words.settled(), None);
        assert_eq!(words.all().as_deref(), Some("hey lamb"));
        assert!(words.add(result("Hey Lamp,", true, 0.0, 1.0)));
        assert!(!words.add(result("what", false, 1.0, 1.4)));
        assert_eq!(words.settled().as_deref(), Some("Hey Lamp,"));
        assert_eq!(words.all().as_deref(), Some("Hey Lamp, what"));
        assert!(!words.covers(1.4));
        assert!(words.add(result("what is two plus two?", true, 1.0, 2.5)));
        assert_eq!(
            words.settled().as_deref(),
            Some("Hey Lamp, what is two plus two?")
        );
        assert!(words.covers(2.5) && words.covers(2.54) && !words.covers(2.6));
    }

    #[test]
    fn the_same_sound_answered_twice_is_said_once() {
        let mut words = Words::default();
        assert!(words.add(result("Turn it off.", true, 0.0, 1.0)));
        assert!(!words.add(result("Turn it off.", true, 0.0, 1.0)));
        assert_eq!(words.settled().as_deref(), Some("Turn it off."));
    }

    #[test]
    fn silence_is_listened_to_and_leaves_no_words() {
        let mut words = Words::default();
        assert!(!words.add(result("", true, 0.0, 2.0)));
        assert!(words.covers(2.0));
        assert_eq!((words.settled(), words.all()), (None, None));
    }

    /// Real readings of calls (hear-m2, 26 Dec): what they were, when the name was sure, and what is written then.
    #[test]
    fn the_word_at_the_moment_of_the_name_is_the_name() {
        let hey = [
            (0.16, 0.64),
            (0.64, 1.12),
            (1.12, 1.44),
            (1.44, 1.60),
            (1.60, 2.0),
        ];
        for (read, times, names, is) in [
            (
                "Hey, ma'am. Do the twist.",
                &hey[..],
                &[0.84][..],
                "Hey, Lamp. Do the twist.",
            ),
            // The same call heard twice, the second time over "the".
            (
                "Hey, ma'am. Do the twist.",
                &hey,
                &[0.84, 1.56],
                "Hey, Lamp. Do the twist.",
            ),
            (
                "Hey, Lamp. Do the twist.",
                &hey,
                &[1.56],
                "Hey, Lamp. Do the twist.",
            ),
            (
                "Helen, be shy.",
                &[(0.24, 1.04), (1.04, 1.28), (1.28, 1.68)],
                &[0.78],
                "Lamp, be shy.",
            ),
            // Between two words, or after them: nobody knows which.
            ("Elon.", &[(0.32, 0.80)], &[0.83], "Elon."),
            ("Hey, Helen.", &[], &[0.84], "Hey, Helen."),
        ] {
            let names: Vec<Name> = names.iter().map(|from| Name { from: *from }).collect();
            let words = split(read, times);
            assert_eq!(written(&words, &names).as_deref(), Some(is), "{read}");
        }
    }

    #[test]
    fn the_name_is_written_into_words_told_before_and_after_it() {
        let result = |words: &str, times: &[(f64, f64)]| {
            let each: Vec<_> = (times.iter())
                .map(|(start, end)| json!({"word": "x", "start": start, "end": end}))
                .collect();
            let message = json!({
                "type": "Results", "is_final": true, "start": 0.0, "duration": times.last().unwrap().1,
                "channel": {"alternatives": [{"transcript": words, "words": each}]},
            });
            heard(&message.to_string()).unwrap()
        };
        let mut words = Words::default();
        assert!(!words.name(Name { from: 0.7 }), "no word yet");
        assert!(words.add(result("Hey Alan,", &[(0.1, 0.4), (0.4, 0.9)])));
        assert_eq!(words.settled().as_deref(), Some("Hey Lamp,"));
        let mut words = Words::default();
        words.add(result("Hey Alan,", &[(0.1, 0.4), (0.4, 0.9)]));
        assert!(words.name(Name { from: 0.7 }));
        assert!(!words.name(Name { from: 0.8 }), "it is there");
        assert_eq!(words.settled().as_deref(), Some("Hey Lamp,"));
    }
}
