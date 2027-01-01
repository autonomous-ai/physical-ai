//! What a line's words ask, whole: a stop, a pause, or the lamp's name first.
//! The backup for when no model heard it. A line that says anything more is
//! none of these: "stop the timer" is a request, for the brain.
use pai_msgs::CallKind;
pub(crate) use pai_msgs::address::address;
use pai_msgs::address::{GREETINGS, SOUNDS};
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

/// A stop that points at a thing ("Stop that."): it stops what the lamp does, as any stop, and the talk hears it
/// too, which may stop the only work going (contract 0.185, #13440). "Stop it." and "Okay, that is enough." only stop.
pub(crate) fn points_at_a_thing(text: &str) -> bool {
    let words = plain(text);
    let points = words
        .windows(2)
        .any(|pair| STOPS.contains(&pair[0].as_str()) && pair[1] == "that");
    points && stop_or_pause(text) == Some(CallKind::Stop)
}

/// The name as speech-to-text writes it.
const NAMES: &[&str] = &["lamp", "lamb", "lam"];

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

/// Whether more was said behind the lamp's name than a stop, a pause or the words that go with them: what they ask has begun.
pub fn asks_behind_its_name(text: &str) -> bool {
    let words = plain(text);
    let known = |word: &&String| {
        [STOPS, PAUSES, WITH_IT]
            .iter()
            .any(|list| list.contains(&word.as_str()))
    };
    let at = words.iter().position(|word| word == "lamp");
    let behind = at.map_or(&[][..], |at| &words[at + 1..]);
    match behind.iter().position(|word| !known(&word)) {
        // The first half of "hold on" and "hang on" says nothing yet.
        Some(more) => {
            behind[more..] != ["hold"]
                && behind[more..] != ["hang"]
                && !PAUSE_PAIRS
                    .iter()
                    .any(|(one, two)| behind[more..] == [*one, *two])
        }
        None => false,
    }
}

/// How a line's words open, for its call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    /// With "hey", "hi" or "hello", and then a word begun as the name is
    /// ("Hey, Lap"): not "Hey man", "Hello Max" nor "Hello?" alone. Or "Hey Lamp" stands further on ([`within`]).
    pub nearly: bool,
    /// With "Hey Lamp", "Hi Lamp" or "Hello Lamp".
    pub names: bool,
    /// Hearing "lamp" may mean an ordinary word in the sentence.
    pub mention: bool,
    /// With its name written as a call, a greeting before it or not ("Lamp, wake up"): one with its sound.
    pub written: bool,
}

pub fn opening(text: &str) -> Opening {
    opening_at(text, false)
}

/// How `heard` opens, whose words are `words`. In a home with two languages the name can stand in the other reading alone: a
/// reader told that it is Vietnamese never wrote "Lamp" (contract 0.540). It can as well be made of what the surer one read rightly,
/// "Này Lâm" to somebody of that name, so there it is a name nearly written: a call with its sound, and without for the judge.
pub(super) fn opening_of(words: &str, heard: &pai_msgs::HearingLine) -> Opening {
    let own = opening_at(words, heard.words_before_name);
    let other = heard.other_reading.as_ref();
    let nearly = other.is_some_and(|other| opening(&other.words).nearly);
    // The name can be lost in the whole line and written in the piece up to it, read by itself (contract 0.547). Where the line has the name
    // too, its own words say what it was.
    let by_itself = heard.sound.is_some_and(|sound| sound.named)
        && !heard.words_before_name
        && !pai_msgs::address::has_name(words);
    // A reader makes a word of what beeps in front of it: "Yes. Hey Lamp, who am I?" (the test lamp, 29 Dec). Written as a call it is one with
    // its sound there too, as it always was at a sure one.
    let further_on = within(words, false).is_some();
    let in_other = other.is_some_and(|other| opening(&other.words).written);
    Opening {
        nearly: own.nearly || nearly || further_on,
        names: own.names || by_itself,
        written: own.written || in_other,
        ..own
    }
}

/// The two words a line opens with, behind whatever is only a sound. Who says hello first and then calls ("Hi. Hey Lamp") opens with the
/// call: by the first two words alone it was a greeting and another word, and the call was taken back (Hearing on #13080, 29 Dec).
fn first_two(words: &[String]) -> (Option<&str>, Option<&str>) {
    let sound = |word: &&String| SOUNDS.contains(&word.as_str());
    let words = &words[words.iter().take_while(sound).count()..];
    let greets = |at: usize| {
        words
            .get(at)
            .is_some_and(|word| GREETINGS.contains(&word.as_str()))
    };
    // As it is written, and not nearly: "Hello? Hi Lam, it's me." is how one picks up a telephone.
    let named = words.get(2).is_some_and(|word| word == "lamp");
    let from = usize::from(greets(0) && greets(1) && named);
    let word = |at: usize| words.get(at).map(String::as_str);
    (word(from), word(from + 1))
}

/// The reader may have timed words before the detector heard the name.
fn opening_at(text: &str, words_before_name: bool) -> Opening {
    let words = plain(text);
    let (first, next) = first_two(&words);
    let greets = first.is_some_and(|word| GREETINGS.contains(&word));
    let mention = pai_msgs::address::needs_judge_at(text, words_before_name);
    Opening {
        nearly: greets && next.is_some_and(|word| word.starts_with("la")),
        names: greets && next.is_some_and(|word| NAMES.contains(&word)),
        mention,
        written: !mention && pai_msgs::address::has_name(text),
    }
}

/// Where a greeting stands among the current words. Use the same address
/// as the opening check. A mention alone locates nothing, nor do two possible calls.
/// Only the greeting and name can go in the system note, never the surrounding speech.
pub(crate) fn within(text: &str, heard_name: bool) -> Option<String> {
    let words = plain(text);
    let mut calls = words
        .windows(2)
        .filter(|pair| GREETINGS.contains(&pair[0].as_str()) && NAMES.contains(&pair[1].as_str()));
    let pair = calls.next()?;
    // Without a sound to support an alternate spelling, quote only the actual name.
    (calls.next().is_none() && !opening(text).names && (heard_name || pair[1] == "lamp"))
        .then(|| pair.join(" "))
}

/// `text` from `call` on, as [`within`] found it there: what was said to the lamp for certain. All of it, where
/// nothing comes behind the call ("You can talk to me again, hey Lamp.").
pub(crate) fn from_the_call<'a>(text: &'a str, call: &str) -> &'a str {
    let in_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '\u{2019}';
    let mut before = false;
    let mut begins = text.char_indices().filter_map(|(at, c)| {
        let begins = in_word(c) && !before;
        before = in_word(c);
        begins.then_some(at)
    });
    let from = begins.find(|at| {
        let words = plain(&text[*at..]);
        words.len() > 2 && words[..2].join(" ") == call
    });
    from.map_or(text, |at| &text[at..])
}

/// Only a word explicitly identified by the judge stands for the name.
/// Keep the greeting, marks and the rest of the line verbatim.
pub fn addressed(text: &str, confirmed: bool) -> Cow<'_, str> {
    if !confirmed {
        return text.into();
    }
    let Some(range) = address(text) else {
        return text.into();
    };
    let mut words = text.to_owned();
    words.replace_range(range, "Lamp");
    words.into()
}

/// Whether `text` begins with all the words of `first`, and has more.
pub(super) fn goes_on_behind(text: &str, first: &str) -> bool {
    let (text, first) = (plain(text), plain(first));
    text.len() > first.len() && text.starts_with(&first)
}

/// What kind of opening `text` has, for the journal: never a word of it.
pub fn opens_with(text: &str) -> &'static str {
    match first_two(&plain(text)) {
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
    fn what_was_said_to_it_for_certain_begins_with_the_call() {
        for (text, from) in [
            (
                "No need to whisper, love. Hey, Lamp! What time is it?",
                "Hey, Lamp! What time is it?",
            ),
            (
                "You can talk again, hey Lamp.",
                "You can talk again, hey Lamp.",
            ),
            ("Ça va, Zoë ? Hey Lamp, louder.", "Hey Lamp, louder."),
            ("Not now, sweetheart.Hey Lamp, louder.", "Hey Lamp, louder."),
        ] {
            let call = within(text, true).unwrap();
            assert_eq!(from_the_call(text, &call), from);
        }
    }

    #[test]
    fn only_the_opening_address_changes() {
        assert_eq!(
            addressed("Um, hey, ma’am! Tell Lynn.", true),
            "Um, hey, Lamp! Tell Lynn."
        );
        assert_eq!(
            addressed("Hey Helen, call mom.", true),
            "Hey Lamp, call mom."
        );
        for words in [
            "Yes.",
            "Louder.",
            "Hey Lamp, call Lynn",
            "hey lamp",
            "HEY LAMP!",
            "hi LaMp, call Lynn.",
            "Hey, call Lynn.",
            "Call mom.",
            "What time is it?",
            "Hey",
        ] {
            assert_eq!(addressed(words, true), words);
        }
        for words in [
            "Hey Lynn",
            "Yes.",
            "Hey, play.",
            "Hello there!",
            "Hi, thanks.",
            "Hey, no!",
            "Hi, Anna.",
            "Hey, no, the other one.",
            "Hey, louder!",
        ] {
            assert_eq!(addressed(words, false), words);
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
            ("Hi. Hey Lamp, what time is it?", "a greeting and the name"),
            ("Oh, hello. Hello Lamp.", "a greeting and the name"),
            // Only the name makes it a call: on the phone, and to somebody else.
            ("Hello? Hello?", "a greeting and another word"),
            ("Hi. Hey Max, look.", "a greeting and another word"),
            ("Hello. Hey Lap.", "a greeting and another word"),
            ("Hello? Hi Lam, it's me.", "a greeting and another word"),
            ("Lamp, what time is it?", "the name with no greeting"),
            ("What time is it?", "another word"),
        ] {
            assert_eq!(opens_with(text), kind, "{text}");
            let calls = opening(text);
            assert_eq!(calls.names, kind == "a greeting and the name", "{text}");
            assert_eq!(
                calls.nearly,
                calls.names || kind == "a greeting and nearly the name",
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
            "Hey Lamp, stop that.",
            "Stop that, please.",
        ] {
            assert_eq!(stop_or_pause(text), Some(CallKind::Stop), "{text}");
        }
        // "Stop that" stops, and points at a thing for the talk too (#13440).
        for (text, points) in [
            ("Hey Lamp, stop that.", true),
            ("Stop that, please.", true),
            ("Hey Lamp, stop it please.", false),
            ("Okay, that is enough.", false),
            ("Stop.", false),
            ("Stop, stop.", false),
            ("Stop that timer.", false),
        ] {
            assert_eq!(points_at_a_thing(text), points, "{text}");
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
                mention: false,
                written: text.contains("Lamp"),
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
            ("Hey", false),
            ("Okay. Hello.", false),
        ] {
            let first = opening(text);
            assert_eq!((first.nearly, first.names), (nearly, false), "{text}");
        }
    }
}
