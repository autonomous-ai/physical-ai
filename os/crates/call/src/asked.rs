//! What a line's words ask, whole: a stop, a pause, or the lamp's name first.
//! The backup for when no model heard it. A line that says anything more is
//! none of these: "stop the timer" is a request, for the brain.
use pai_msgs::CallKind;

/// The words that stop, alone or among [`WITH_IT`].
const STOPS: &[&str] = &["stop", "enough", "quiet", "hush", "shush"];
/// The words that pause, and the pairs that do together.
const PAUSES: &[&str] = &["wait", "pause"];
const PAUSE_PAIRS: &[(&str, &str)] = &[("hold", "on"), ("hang", "on")];
/// Words said with a stop or a pause that ask nothing more, as the voice's
/// own list has them (`pai-voice`, `wait_words`).
const WITH_IT: &[&str] = &[
    "it", "please", "now", "lamp", "lamb", "hey", "hi", "hello", "talking", "telling", "story",
    "the", "that", "that's", "is", "just", "a", "sec", "second", "moment", "minute", "okay", "ok",
    "yeah", "yes", "alright", "right", "um", "uh", "oh", "ah", "hm", "hmm", "mm", "no",
];
/// Words that open a question: after a stop word they ask ("Wait, is that
/// it").
const ASKS: &[&str] = &["is", "that's"];

const GREETINGS: &[&str] = &["hey", "hi", "hello"];
/// The name as speech-to-text writes it.
const NAMES: &[&str] = &["lamp", "lamb", "lam"];
/// Words between a greeting and a stop word that are no name: "Hey, don't
/// stop."
const NO_NAMES: &[&str] = &[
    "don't",
    "dont",
    "never",
    "not",
    "no",
    "can't",
    "cant",
    "cannot",
    "won't",
    "didn't",
    "doesn't",
    "couldn't",
    "wouldn't",
    "shouldn't",
    "to",
    "i",
    "we",
    "you",
    "they",
    "he",
    "she",
    "bus",
    "last",
    "next",
    "full",
    "non",
];
/// Sounds before the name that say nothing.
const SOUNDS: &[&str] = &["um", "uh", "oh", "ah", "okay", "ok"];

fn plain(text: &str) -> Vec<String> {
    text.replace('\u{2019}', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The whole line only stops or only pauses what the lamp does. A line with
/// both ("wait, stop") stops. After a greeting, one word right before the stop
/// is the name however it was written ("Hey Lam, stop."): of 24 such lines
/// played to the test lamp on 24 Dec, the voice took 7 for a stop that this did
/// not, and in 4 the pause was taken back (hear-m2, #12464).
pub fn stop_or_pause(text: &str) -> Option<CallKind> {
    if text.trim_end().ends_with(['?', '？']) {
        return None;
    }
    let words = plain(text);
    let (mut kind, mut at) = (None, 0);
    while at < words.len() {
        let word = words[at].as_str();
        let paired = |at: usize| match (words.get(at), words.get(at + 1)) {
            (Some(one), Some(two)) => PAUSE_PAIRS.contains(&(one.as_str(), two.as_str())),
            _ => false,
        };
        let pair = paired(at);
        let stops_next = words
            .get(at + 1)
            .is_some_and(|next| STOPS.contains(&next.as_str()) || PAUSES.contains(&next.as_str()))
            || paired(at + 1);
        let named = NAMES.contains(&word)
            || stops_next
                && at > 0
                && GREETINGS.contains(&words[at - 1].as_str())
                && !NO_NAMES.contains(&word);
        if STOPS.contains(&word) {
            kind = Some(CallKind::Stop);
        } else if pair || PAUSES.contains(&word) {
            kind.get_or_insert(CallKind::Pause);
            at += usize::from(pair);
        } else if !(named || WITH_IT.contains(&word)) || (kind.is_some() && ASKS.contains(&word)) {
            return None;
        }
        at += 1;
    }
    kind
}

/// The words are the lamp's name and nothing else ("Lamp.").
pub fn only_the_name(text: &str) -> bool {
    let words = plain(text);
    matches!(words.as_slice(), [word] if NAMES.contains(&word.as_str()))
}

/// How a line's words open, for its call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    /// With "hey", "hi" or "hello", and then nothing, or a word begun as the
    /// name is ("Hey, Lap"): not "Hey man" nor "Hello Max".
    pub nearly: bool,
    /// With "Hey Lamp", "Hi Lamp" or "Hello Lamp".
    pub names: bool,
}

pub fn opening(text: &str) -> Opening {
    let words = plain(text);
    let mut words = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| SOUNDS.contains(word));
    let greets = words.next().is_some_and(|word| GREETINGS.contains(&word));
    let next = words.next();
    Opening {
        nearly: greets && next.is_none_or(|word| word.starts_with("la")),
        names: greets && next.is_some_and(|word| NAMES.contains(&word)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_only_stops_or_only_pauses_is_told_apart_from_a_request() {
        for text in [
            "Stop.",
            "Lamp, stop.",
            "Hey Lamp, stop it please.",
            "Okay, that is enough.",
            "Wait, stop.",
            "Stop telling the story.",
            "Hey Lam, stop.",
            "Lam, stop.",
            "Hey land, stop.",
            "Okay, hey Liam, stop it.",
        ] {
            assert_eq!(stop_or_pause(text), Some(CallKind::Stop), "{text}");
        }
        for text in [
            "Wait.",
            "Hold on a second, Lamp.",
            "Hang on.",
            "Pause it.",
            "Hey Lan, hold on.",
        ] {
            assert_eq!(stop_or_pause(text), Some(CallKind::Pause), "{text}");
        }
        for text in [
            "Stop the timer.",
            "Don't stop.",
            "Hey, don't stop.",
            "Hey, never stop.",
            "Hey, we stop here.",
            "Hey Liam, stop the music.",
            "Hey Liam, dinner, stop.",
            "Liam, stop.",
            "Wait, what about tomorrow?",
            "Wait, is that it",
            "Stop?",
            "Hold the light on.",
            "Okay.",
            "",
        ] {
            assert_eq!(stop_or_pause(text), None, "{text}");
        }
    }

    #[test]
    fn the_name_counts_only_after_a_greeting_at_the_lines_start() {
        for text in ["Hey Lamp, what time is it?", "Hi, lamb.", "Um, hello Lamp"] {
            let both = Opening {
                nearly: true,
                names: true,
            };
            assert_eq!(opening(text), both, "{text}");
        }
        for (text, nearly) in [
            ("The lamp is on.", false),
            ("Lamp.", false),
            ("Hey, turn on the lamp.", false),
            ("Hey man, what time is it?", false),
            ("Hello Max.", false),
            ("Um, hey, Lap.", true),
            ("Hey", true),
        ] {
            let names = false;
            assert_eq!(opening(text), Opening { nearly, names }, "{text}");
        }
    }
}
