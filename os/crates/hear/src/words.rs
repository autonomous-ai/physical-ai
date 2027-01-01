//! One line's words, put together from what speech to text sends back while it listens. Nova and Parakeet answer in the
//! same shape: results that may still change, and final ones that won't.
use serde::Deserialize;

/// A result may end this much before the speech it was asked about and still cover it, in seconds: a frame of 20 ms and
/// a little rounding.
pub const COVERED: f64 = 0.05;

/// One word, and when it was said, in seconds from the stream's first sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub word: String,
    pub from: f64,
    pub to: f64,
}

/// How sure a reader is of so many words, one by one from 0 to 1 and added up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sure {
    sum: f64,
    words: usize,
    /// Of the word it is least sure of.
    least: f64,
}

impl Sure {
    /// The mean over them.
    pub fn mean(self) -> f64 {
        self.sum / self.words.max(1) as f64
    }
}

/// One result, in seconds from the stream's first sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Empty for silence.
    pub words: String,
    /// The same one by one, from a service that says when each was said.
    pub each: Vec<Word>,
    pub sure: Option<Sure>,
    pub r#final: bool,
    /// The answer to a `Finalize`: every word asked for is here.
    pub asked_for: bool,
    pub from: f64,
    pub to: f64,
}

#[derive(Deserialize)]
pub(crate) struct Alternative {
    transcript: String,
    #[serde(default)]
    words: Vec<Said>,
}
#[derive(Deserialize)]
struct Said {
    word: String,
    punctuated_word: Option<String>,
    start: Option<f64>,
    end: Option<f64>,
    confidence: Option<f64>,
}

impl Alternative {
    /// How sure the reader is of its words. None from one that doesn't say, and with no words.
    pub(crate) fn sure(&self) -> Option<Sure> {
        let sure: Option<Vec<f64>> = self.words.iter().map(|said| said.confidence).collect();
        let sure = sure.filter(|sure| !sure.is_empty())?;
        Some(Sure {
            sum: sure.iter().sum(),
            words: sure.len(),
            least: sure.iter().copied().fold(1.0, f64::min),
        })
    }

    pub(crate) fn line(self) -> (String, Vec<Word>) {
        let mut each = Vec::new();
        for said in self.words {
            // Parakeet says no time with them.
            let (Some(from), Some(to)) = (said.start, said.end) else {
                each.clear();
                break;
            };
            // Nova may write one with a space in it ("10 AM"): whoever counts the words of a line counts two.
            let written = said.punctuated_word.unwrap_or(said.word);
            let words = written.split_whitespace().map(|word| Word {
                word: word.to_owned(),
                from,
                to,
            });
            each.extend(words);
        }

        (self.transcript.trim().to_owned(), each)
    }
}

impl Heard {
    /// The same, its times counted from `from` seconds on.
    pub(crate) fn since(mut self, from: f64) -> Self {
        let since = |at: &mut f64| *at = (*at - from).max(0.0);
        since(&mut self.from);
        since(&mut self.to);
        for word in &mut self.each {
            since(&mut word.from);
            since(&mut word.to);
        }
        self
    }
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
    let results: Results = serde_json::from_str(message).ok()?;
    if results.kind != "Results" {
        return None;
    }
    let best = results.channel?.alternatives.into_iter().next()?;
    let sure = best.sure();
    let (words, each) = best.line();
    Some(Heard {
        words,
        each,
        sure,
        r#final: results.is_final,
        asked_for: results.from_finalize,
        from: results.start,
        to: results.start + results.duration,
    })
}

/// The line's words so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    settled: String,
    /// The newest result that may still change.
    open: String,
    /// The words of both one by one: so many of them are settled.
    each: Vec<Word>,
    each_settled: usize,
    /// How far the settled words go, in seconds.
    through: f64,
    /// How far any result went, one that may still change and an empty one too, and whether one of them ever had a word.
    listened: f64,
    had_one: bool,
    /// How sure its reader is of the settled words, and whether it didn't say so of any.
    sure: Sure,
    unsaid: bool,
}

impl Words {
    /// Takes the next result. Whether the settled words grew.
    pub fn add(&mut self, heard: Heard) -> bool {
        self.listened = self.listened.max(heard.to);
        self.had_one |= !heard.words.is_empty();
        self.each.truncate(self.each_settled);
        if !heard.r#final {
            self.open = heard.words;
            self.each.extend(heard.each);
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
        if !self.settled.is_empty() {
            self.settled.push(' ');
        }
        self.settled.push_str(&heard.words);
        match heard.sure {
            Some(sure) => {
                self.sure.least = match self.sure.words {
                    0 => sure.least,
                    _ => self.sure.least.min(sure.least),
                };
                self.sure.sum += sure.sum;
                self.sure.words += sure.words;
            }
            None => self.unsaid = true,
        }
        self.each.extend(heard.each);
        self.each_settled = self.each.len();
        true
    }

    /// How far any result went, in seconds: what was said until then and has no word here is speech it could make nothing of.
    pub fn listened(&self) -> f64 {
        self.listened
    }

    /// All words so far one by one, those too that may still change. None from a service that doesn't say when each was said.
    pub fn each(&self) -> &[Word] {
        &self.each
    }

    /// The words that won't change any more; none when there are none.
    pub fn settled(&self) -> Option<&str> {
        (!self.settled.is_empty()).then_some(self.settled.as_str())
    }

    /// How sure its reader is of them, the mean over them. None when it doesn't say, and with no words.
    pub fn sure(&self) -> Option<f64> {
        (!self.unsaid && self.sure.words > 0).then(|| self.sure.mean())
    }

    /// How sure it is of the one it is least sure of; none where [`Self::sure`] is none.
    pub fn least(&self) -> Option<f64> {
        self.sure().map(|_| self.sure.least)
    }

    /// The settled words and those that may still change: what there is when the stream breaks.
    pub fn all(&self) -> Option<String> {
        let words = [self.settled.as_str(), self.open.as_str()];
        let words: Vec<&str> = words.into_iter().filter(|part| !part.is_empty()).collect();
        (!words.is_empty()).then(|| words.join(" "))
    }

    /// Whether no word is under way.
    pub fn is_settled(&self) -> bool {
        self.open.is_empty()
    }

    /// Whether the first `spoke` seconds were listened to and never a word was heard in them, not even one that went again. A
    /// reader that hasn't got so far yet says nothing of it: that is a third answer, and no "no".
    pub fn none_in(&self, spoke: f64) -> bool {
        !self.had_one && self.listened + COVERED >= spoke
    }

    /// Whether every word of the first `spoke` seconds is settled.
    pub fn covers(&self, spoke: f64) -> bool {
        self.open.is_empty() && self.through + COVERED >= spoke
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
            (one.words.as_str(), one.r#final, one.asked_for),
            ("Hey Lamp.", true, false)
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
        assert_eq!(words.settled(), Some("Hey Lamp,"));
        assert_eq!(words.all().as_deref(), Some("Hey Lamp, what"));
        assert!(!words.covers(1.4));
        assert!(words.add(result("what is two plus two?", true, 1.0, 2.5)));
        assert_eq!(words.settled(), Some("Hey Lamp, what is two plus two?"));
        assert!(words.covers(2.5) && words.covers(2.54) && !words.covers(2.6));
    }

    #[test]
    fn each_word_has_its_time_also_while_it_may_still_change() {
        let result = |r#final: bool, said: &[(&str, f64)]| {
            let word = |(word, from): &(&str, f64)| {
                json!({"word": word.to_lowercase(), "punctuated_word": word,
                "start": from, "end": from + 0.3})
            };
            let words: Vec<_> = said.iter().map(word).collect();
            let all: Vec<&str> = said.iter().map(|(word, _)| *word).collect();
            let (from, to) = (said[0].1, said[said.len() - 1].1 + 0.3);
            let message = json!({"type": "Results", "is_final": r#final, "start": from, "duration": to - from,
                "channel": {"alternatives": [{"transcript": all.join(" "), "words": words}]}});
            heard(&message.to_string()).unwrap()
        };
        let parakeet = r#"{"type": "Results", "is_final": true, "start": 0.0, "duration": 1.0,
            "channel": {"alternatives": [{"transcript": "Hey", "words": [{"word": "hey", "punctuated_word": "Hey"}]}]}}"#;
        let untimed = heard(parakeet).unwrap();
        assert_eq!((untimed.words.as_str(), untimed.each.len()), ("Hey", 0));
        let mut words = Words::default();
        let each = |words: &Words| -> Vec<(String, f64)> {
            let each = words.each().iter();
            each.map(|word| (word.word.clone(), word.from)).collect()
        };
        words.add(result(false, &[("Hey", 0.1), ("lamb", 0.4)]));
        words.add(result(true, &[("Hey", 0.1), ("Lamp,", 0.4)]));
        words.add(result(false, &[("what", 0.9)]));
        words.add(result(false, &[("what", 0.9), ("time", 1.2)]));
        let said = [("Hey", 0.1), ("Lamp,", 0.4), ("what", 0.9), ("time", 1.2)];
        assert_eq!(
            each(&words),
            said.map(|(word, from)| (word.to_owned(), from))
        );
        words.add(result(true, &[("What", 0.9), ("time?", 1.2)]));
        assert_eq!(each(&words).len(), 4);
        assert_eq!(words.settled(), Some("Hey Lamp, What time?"));
        // One word of Nova's may be two of a line's.
        let at_ten = result(true, &[("At", 2.0), ("10 AM.", 2.3)]);
        assert_eq!(at_ten.each.len(), at_ten.words.split_whitespace().count());
    }

    #[test]
    fn the_same_sound_answered_twice_is_said_once() {
        let mut words = Words::default();
        assert!(words.add(result("Turn it off.", true, 0.0, 1.0)));
        assert!(!words.add(result("Turn it off.", true, 0.0, 1.0)));
        assert_eq!(words.settled(), Some("Turn it off."));
    }

    #[test]
    fn silence_is_listened_to_and_leaves_no_words() {
        let mut words = Words::default();
        assert!(!words.add(result("", true, 0.0, 2.0)));
        assert!(words.covers(2.0));
        assert_eq!((words.settled(), words.all()), (None, None));
    }
}
