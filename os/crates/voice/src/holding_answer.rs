//! Whether a reply only asks the person to wait, or ends promising a check
//! it never called.
//!
//! This never sends input or grants speech. The coordinator decides whether
//! one continuation can still be asked of the voice that said the phrase.

pub(crate) const ENVIRONMENT: &str = "PAI_HOLDING_ANSWER";
pub(crate) const FLAG: &str = "--holding-answer";
pub(crate) const NOTE: &str = "Go on: you said you would, so say it now.";

pub(crate) fn on() -> bool {
    enabled(pai_env::var(ENVIRONMENT).ok().as_deref())
}

fn enabled(value: Option<&str>) -> bool {
    value == Some("on")
}

pub(crate) fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(ENVIRONMENT).ok().as_deref())
}

fn arguments(value: Option<&str>) -> Vec<String> {
    if enabled(value) {
        vec![FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

pub(crate) fn take(flags: &[String]) -> (bool, &[String]) {
    match flags.first().map(String::as_str) {
        Some(FLAG) => (true, &flags[1..]),
        _ => (false, flags),
    }
}

/// A holding answer: either the whole answer is a short wait phrase, or its
/// last sentence promises a check (`promises_a_check`). Either way the
/// caller has already required that nothing was called in the turn.
pub(crate) fn holding_only(text: &str) -> bool {
    let normalized = text
        .trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, '.' | '!' | '?' | '…') || full_width_terminator(c)
        })
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    // Whole phrases only: punctuation and whitespace may surround one;
    // extra words, an answer, a repeat or a quotation never qualify.
    let waiting = matches!(
        normalized.as_str(),
        "let me think"
            | "let me think for a moment"
            | "let me think for a second"
            | "one moment"
            | "just one moment"
            | "one second"
            | "just a second"
            | "just a moment"
            | "give me a second"
            | "give me a moment"
    );
    waiting || promises_a_check(text)
}

/// Promise openers for an answer's last sentence (#4711). "let me see" only
/// with what it will see: bare "Let me see." is a filler or asks to be
/// shown something. "let me look" counts: the lamp's own `LOOKING` line is
/// only said in a turn that called a look. A model's own "Let me look."
/// that asks for the eyes (`speak_up::asks_to_look`) is no promise left
/// unkept: the coordinator offers no continuation for a turn whose look is
/// wanted (`holding::Continuation::observed`).
const PROMISES: &[&str] = &[
    "let me check",
    "let me look",
    "let me find",
    "let me search",
    "i'll check",
    "i'll look",
    "i'll find",
    "i'll search",
    "i will check",
    "i will look",
    "i will find",
    "i will search",
];

/// Openers that already name what they will find out, so any short rest
/// may follow ("Let me see if it's open.").
const PROMISES_WITH_THEIR_OBJECT: &[&str] = &[
    "let me see how",
    "let me see what",
    "let me see if",
    "let me see whether",
];

/// The first word a short object after a promise may begin with: "Let me
/// check the price", "I'll look it up", "Let me find out". Anything else
/// after the opener is something other than a check ("I'll look forward to
/// it.", "I'll check in on you tomorrow.").
const OBJECT_WORDS: &[&str] = &[
    "the", "that", "this", "it", "them", "those", "these", "your", "my", "his", "her", "their",
    "if", "whether", "what", "how", "when", "where", "who", "which", "why", "for", "on", "into",
    "up", "out",
];

/// At most this many words may follow an opener: a longer rest is more
/// than an object, often the answer itself.
const MAX_OBJECT_WORDS: usize = 4;

/// Words that join a second clause, which is no object: "Let me check the
/// price and it's 499 dollars."
const JOINERS: &[&str] = &["and", "but", "so", "because", "then"];

/// Full-width terminators close a sentence with no space after them.
fn full_width_terminator(c: char) -> bool {
    matches!(c, '。' | '！' | '？')
}

/// The answer's last sentence promises to check, look, see or find out, and
/// says nothing after it but a short object: any earlier sentence may be
/// anything (the lamp-4ace run of 31 Oct: "…do you mean the Aeron chair? Let
/// me check the price."). A question at the end, or the answer given in the
/// same sentence ("Let me check: it's $1,895.") or after it, never qualifies.
fn promises_a_check(text: &str) -> bool {
    let text = text.trim();
    if text.ends_with(['?', '？']) {
        return false;
    }
    let body = text.trim_end_matches(['.', '!', '…', '。', '！']);
    // A sentence ends at a terminator followed by a space, so "$1.5" or
    // "4.5 s" never splits one, or at a full-width one with or without.
    let last = body
        .char_indices()
        .rev()
        .find(|&(at, c)| {
            full_width_terminator(c)
                || (matches!(c, '.' | '!' | '?' | '…')
                    && body[at + c.len_utf8()..].starts_with(char::is_whitespace))
        })
        .map_or(body, |(at, c)| &body[at + c.len_utf8()..]);
    let last = last
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
        .replace('’', "'");
    if last.contains([':', ';', ',', '—', '–', '"', '“']) {
        return false;
    }
    let rest_of = |openers: &[&str]| {
        openers.iter().find_map(|opener| {
            last.strip_prefix(opener)
                .filter(|rest| rest.is_empty() || rest.starts_with(' '))
                .map(|rest| rest.split_whitespace().collect::<Vec<_>>())
        })
    };
    let short = |rest: &[&str]| {
        rest.len() <= MAX_OBJECT_WORDS && !rest.iter().any(|word| JOINERS.contains(word))
    };
    if let Some(rest) = rest_of(PROMISES_WITH_THEIR_OBJECT) {
        return short(&rest);
    }
    rest_of(PROMISES).is_some_and(|rest| {
        short(&rest) && rest.first().is_none_or(|word| OBJECT_WORDS.contains(word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_explicit_on_value_enables_holding_answers() {
        for value in [None, Some(""), Some("off"), Some("true"), Some("ON")] {
            assert!(!enabled(value));
        }
        assert!(enabled(Some("on")));
    }

    #[test]
    fn holding_worker_arguments_are_empty_unless_on_and_preserve_the_following_flags() {
        for value in [None, Some(""), Some("off"), Some("true"), Some("ON")] {
            assert!(arguments(value).is_empty(), "{value:?}");
        }
        let mut flags = arguments(Some("on"));
        assert_eq!(flags, [FLAG]);
        flags.push("--camera".into());
        let (on, rest) = take(&flags);
        assert!(on);
        assert_eq!(rest, ["--camera"]);
        let (on, rest) = take(&flags[1..]);
        assert!(!on);
        assert_eq!(rest, ["--camera"]);
    }

    #[test]
    fn whole_holding_phrases_accept_case_spacing_and_terminal_punctuation() {
        for phrase in [
            "Let me think",
            "One moment.",
            "give me a second!",
            "  LET ME\nTHINK...  ",
            "Just a moment.",
            "Let me think for a second.",
            "Let me check that one.",
            "let me check",
            "Let me look that up…",
            "Let me find out!",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            "",
            "  ...",
            "Let me see",
            "  LET ME\nSEE…  ",
            "Let me see. It is yellow.",
            "One moment of silence",
            "Give me a second opinion",
            "Let me think about your answer: four.",
            "\"Let me think\"",
            "I said let me see",
            "Let me see: four",
            "one moment; the answer is four",
            "Let me think. Let me think.",
            // A check with its answer is no holding answer. "Let me look."
            // and "Let me check the light" moved to the promises (#4711):
            // a promise left unkept with no call is what the continuation
            // is for.
            "Let me check: it's $1,895.",
            "Let me check that one. It's about $1,800.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }

    #[test]
    fn a_last_sentence_promising_a_check_is_a_holding_answer() {
        for phrase in [
            // The first builder's lamp-4ace run, 31 Oct (#4711).
            "Let me look.",
            "Let me see how it's going.",
            "Hmm, \"Aaron Chan\" — do you mean the Aeron chair? Let me check the price.",
            // #4684's price lines, the promises (that run's first two made
            // their search, so the call keeps them out).
            "Let me check.",
            "I'll check that for you.",
            "Hmm — Herman Miller's Aeron, right? Let me look.",
            "I’ll look it up",
            "Let me check the light",
            "Let me see if it's open.",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            // #4684's price lines, the answers.
            "$499 on Autonomous's own page for the ErgoChair Pro.",
            "Four hundred ninety-nine dollars, straight from Autonomous's own page.",
            "Then $449 it is — …I'm not going to argue with the page.",
            "Ah, then 449 it is — the page in front of you wins. My search must've pulled an older price.",
            // A check followed by its answer.
            "Let me check. It's $1,895.",
            "Let me check — it's $1,895.",
            "Let me check... it's 499.",
            // A bare "let me see" may ask to be shown something.
            "Let me see.",
            "Let me see it.",
            "Let me see that!",
            // A question, alone or last.
            "Do you mean the Aeron chair?",
            "Let me check the price, shall I?",
            "Let me know if you need anything.",
            "\"Let me check\"",
            "Let me checkmate you.",
            // An opener followed by more than a short object is no promise.
            "Sounds fun! I'll look forward to it.",
            "I'll check in on you tomorrow.",
            "Let me check the price and it's 499 dollars.",
            "It's 391. I'll check again if you like.",
            "Let me see if it's open and tell you what I think.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }

    #[test]
    fn full_width_terminators_end_a_sentence_and_a_question() {
        for phrase in [
            "Let me check the price。",
            "It's a chair。Let me check the price。",
            "Do you mean the Aeron chair？Let me check！",
        ] {
            assert!(holding_only(phrase), "{phrase}");
        }
        for phrase in [
            "Let me check the price？",
            "Let me check。It's 499。",
            "Let me check！It's 499.",
        ] {
            assert!(!holding_only(phrase), "{phrase}");
        }
    }
}
