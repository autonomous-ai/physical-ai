//! One line's words, put together from what speech to text sends back while it listens. Nova and Parakeet answer in the
//! same shape: results that may still change, and final ones that won't.
use serde::Deserialize;

/// A result may end this much before the speech it was asked about and still cover it, in seconds: a frame of 20 ms and
/// a little rounding.
const COVERED: f64 = 0.05;

/// One result, in seconds from the stream's first sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Empty for silence.
    pub words: String,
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
    }
    let results: Results = serde_json::from_str(message).ok()?;
    if results.kind != "Results" {
        return None;
    }
    let best = results.channel?.alternatives.into_iter().next()?;
    Some(Heard {
        words: best.transcript.trim().to_owned(),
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
        if !self.settled.is_empty() {
            self.settled.push(' ');
        }
        self.settled.push_str(&heard.words);
        true
    }

    /// The words that won't change any more; none when there are none.
    pub fn settled(&self) -> Option<&str> {
        (!self.settled.is_empty()).then_some(self.settled.as_str())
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
