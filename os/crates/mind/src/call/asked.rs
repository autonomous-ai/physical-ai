//! What a line's words ask, whole: a stop, a pause, or the lamp's name first.
//! The backup for when no model heard it. A line that says anything more is
//! none of these: "stop the timer" is a request, for the brain.
use pai_msgs::{CallKind, CalledWhy};
use std::borrow::Cow;

/// The words that stop, alone or among [`WITH_IT`].
const STOPS: &[&str] = &["stop", "enough", "quiet", "hush", "shush"];
/// The words that pause, and the pairs that do together.
const PAUSES: &[&str] = &["wait", "pause"];
const PAUSE_PAIRS: &[(&str, &str)] = &[("hold", "on"), ("hang", "on")];
/// Words said with a stop or a pause that ask nothing more, as the voice's
/// own list has them (`pai-voice`, `wait_words`).
const WITH_IT: &[&str] = &[
    "it", "please", "now", "lamp", "lamb", "lam", "hey", "hi", "hello", "talking", "telling",
    "story", "the", "that", "that's", "is", "just", "a", "sec", "second", "moment", "minute",
    "okay", "ok", "yeah", "yes", "alright", "right", "um", "uh", "oh", "ah", "hm", "hmm", "mm",
    "no",
];
/// Words that open a question: after a stop word they ask ("Wait, is that
/// it").
const ASKS: &[&str] = &["is", "that's"];

const GREETINGS: &[&str] = &["hey", "hi", "hello"];
/// The name as speech-to-text writes it.
const NAMES: &[&str] = &["lamp", "lamb", "lam"];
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
/// both ("wait, stop") stops.
pub fn stop_or_pause(text: &str) -> Option<CallKind> {
    if text.trim_end().ends_with(['?', '？']) {
        return None;
    }
    let words = plain(text);
    let (mut kind, mut at) = (None, 0);
    while at < words.len() {
        let word = words[at].as_str();
        let pair = words
            .get(at + 1)
            .is_some_and(|next| PAUSE_PAIRS.contains(&(word, next.as_str())));
        if STOPS.contains(&word) {
            kind = Some(CallKind::Stop);
        } else if pair || PAUSES.contains(&word) {
            kind.get_or_insert(CallKind::Pause);
            at += usize::from(pair);
        } else if !WITH_IT.contains(&word) || (kind.is_some() && ASKS.contains(&word)) {
            return None;
        }
        at += 1;
    }
    kind
}

/// The most words a line has that [`ends_in_one`] reads.
const SHORT: usize = 4;
/// Words that turn a stop round: "Hey, don't stop."
const NOT: &[&str] = &["not", "never", "no", "cannot", "dont", "cant"];

/// A short line that ends in a stop or a pause ("Hey land, stop."), for a line
/// in which the model heard one: its other words may be the name, written
/// wrong. Of 24 "Hey Lamp, stop" played to the test lamp on 24 Dec, the words
/// took back 4 pauses that were right (hear-m2, #12464). None if the name is
/// in it: [`stop_or_pause`] knows "Hey Lamp, stop", and "Hey Lamp, bus stop"
/// asks.
pub fn ends_in_one(text: &str) -> Option<CallKind> {
    if text.trim_end().ends_with(['?', '？']) {
        return None;
    }
    let words = plain(text);
    let turned = |word: &String| NOT.contains(&word.as_str()) || word.ends_with("n't");
    let named = |word: &String| NAMES.contains(&word.as_str());
    if words.len() > SHORT || words.iter().any(|word| turned(word) || named(word)) {
        return None;
    }
    let last = words.last()?.as_str();
    let before = words.iter().rev().nth(1).map_or("", String::as_str);
    if STOPS.contains(&last) {
        Some(CallKind::Stop)
    } else if PAUSES.contains(&last) || PAUSE_PAIRS.contains(&(before, last)) {
        Some(CallKind::Pause)
    } else {
        None
    }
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

/// The name is a fact of the verdict. A line can be for the lamp without naming it.
/// Keep the greeting, marks and the rest of the line verbatim.
pub(crate) fn addressed(text: &str, why: Option<CalledWhy>) -> Cow<'_, str> {
    if why != Some(CalledWhy::Name) {
        return text.into();
    }
    let Some(range) = address(text) else {
        return text.into();
    };
    let mut words = text.to_owned();
    words.replace_range(range, "Lamp");
    words.into()
}

/// The word that could be an opening address, for the judge to identify or leave alone.
pub(crate) fn address(text: &str) -> Option<std::ops::Range<usize>> {
    let separator = |c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’');
    let mut rest = text;
    let mut word = || {
        rest = rest.trim_start_matches(separator);
        let (word, after) = rest.split_at(rest.find(separator).unwrap_or(rest.len()));
        rest = after;
        word
    };
    let mut first = word();
    while SOUNDS.contains(&first.to_lowercase().as_str()) {
        first = word();
    }
    let greeting = GREETINGS.contains(&first.to_lowercase().as_str());
    let name = if greeting { word() } else { first };
    // A greeting followed straight by a sentence has no separate address.
    if name.is_empty()
        || name == "Lamp"
        || GREETINGS.contains(&name.to_lowercase().as_str())
        || (!greeting && rest.contains(char::is_alphanumeric))
        || (!rest.trim().is_empty()
            && !rest
                .trim_start()
                .starts_with([',', '.', '!', '?', '，', '。', '！', '？']))
    {
        return None;
    }
    let end = text.len() - rest.len();
    Some(end - name.len()..end)
}

/// Whether one of `text`'s words is the lamp's name.
pub fn has_the_name(text: &str) -> bool {
    plain(text)
        .iter()
        .any(|word| NAMES.contains(&word.as_str()))
}

/// What kind of opening `text` has, for the journal: never a word of it.
pub fn opens_with(text: &str) -> &'static str {
    let words = plain(text);
    let mut words = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| SOUNDS.contains(word));
    match (words.next(), words.next()) {
        (None, _) => "no word",
        (Some(first), None) if GREETINGS.contains(&first) => "a greeting alone",
        (Some(first), Some(next)) if GREETINGS.contains(&first) => {
            if NAMES.contains(&next) {
                "a greeting and the name"
            } else if next.starts_with("la") {
                "a greeting and nearly the name"
            } else {
                "a greeting and another word"
            }
        }
        (Some(first), _) if NAMES.contains(&first) => "the name with no greeting",
        _ => "another word",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_opening_address_changes() {
        use CalledWhy::{ForMe, Name, Touch, Typed};

        assert_eq!(
            addressed("Um, hey, ma’am! Tell Lynn.", Some(Name)),
            "Um, hey, Lamp! Tell Lynn."
        );
        assert_eq!(
            addressed("Hey Helen, call mom.", Some(Name)),
            "Hey Lamp, call mom."
        );
        for words in [
            "Hey Lamp, call Lynn",
            "Hey, call Lynn.",
            "Call mom.",
            "What time is it?",
            "Hey",
        ] {
            assert_eq!(addressed(words, Some(Name)), words);
        }
        for why in [None, Some(Touch), Some(Typed)] {
            assert_eq!(addressed("Hey Lynn", why), "Hey Lynn");
        }
        for words in [
            "Yes.",
            "Hey, play.",
            "Hello there!",
            "Hi, thanks.",
            "Hey, no!",
            "Hi, Anna.",
            "Hey, no, the other one.",
            "Hey, louder!",
        ] {
            assert_eq!(addressed(words, Some(ForMe)), words);
        }
    }

    #[test]
    fn a_kind_of_opening_agrees_with_what_calls() {
        for (text, kind) in [
            ("", "no word"),
            ("Um.", "no word"),
            ("Hey.", "a greeting alone"),
            ("Hey Lamp, what time is it?", "a greeting and the name"),
            ("Um, hey, Lap.", "a greeting and nearly the name"),
            ("Hey man, what time is it?", "a greeting and another word"),
            ("Lamp, what time is it?", "the name with no greeting"),
            ("What time is it?", "another word"),
        ] {
            assert_eq!(opens_with(text), kind, "{text}");
            let calls = opening(text);
            assert_eq!(calls.names, kind == "a greeting and the name", "{text}");
            let nearly = ["a greeting alone", "a greeting and nearly the name"];
            assert_eq!(
                calls.nearly,
                calls.names || nearly.contains(&kind),
                "{text}"
            );
        }
    }

    #[test]
    fn a_line_that_only_stops_or_only_pauses_is_told_apart_from_a_request() {
        for text in [
            "Stop.",
            "Lamp, stop.",
            "Hey Lamp, stop it please.",
            "Okay, that is enough.",
            "Wait, stop.",
            "Stop telling the story.",
        ] {
            assert_eq!(stop_or_pause(text), Some(CallKind::Stop), "{text}");
        }
        for text in ["Wait.", "Hold on a second, Lamp.", "Hang on.", "Pause it."] {
            assert_eq!(stop_or_pause(text), Some(CallKind::Pause), "{text}");
        }
        for text in [
            "Stop the timer.",
            "Don't stop.",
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
    fn a_short_line_that_ends_in_a_stop_is_one_once_the_model_heard_it() {
        for text in ["Hey land, stop.", "Hey Liam, stop", "Blend, stop."] {
            assert_eq!(ends_in_one(text), Some(CallKind::Stop), "{text}");
        }
        for text in ["Hey land, wait.", "Hey land, hold on."] {
            assert_eq!(ends_in_one(text), Some(CallKind::Pause), "{text}");
        }
        for text in [
            "Stop the music.",
            "Hey, don't stop.",
            "Never stop.",
            "Hey, should I stop?",
            "Hey Lamp, where is the bus stop",
            "Hey Lamp, something quiet.",
            "Hey Lamp, bus stop.",
            "Lamp, bus stop.",
            "Hey Lamp.",
            "",
        ] {
            assert_eq!(ends_in_one(text), None, "{text}");
        }
        // No model heard one: a name written wrong is no stop by itself.
        assert_eq!(stop_or_pause("Hey land, stop."), None);
        assert_eq!(stop_or_pause("Hey Lam, stop."), Some(CallKind::Stop));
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
