//! The opening address shared by the hearing and the judge. The caller supplies any proof of the name.
pub const SOUNDS: &[&str] = &["um", "uh", "oh", "ah", "okay", "ok"];
pub const GREETINGS: &[&str] = &["hey", "hi", "hello"];
/// The word that could be an opening address, for the judge to identify or leave alone.
pub fn address(text: &str) -> Option<std::ops::Range<usize>> {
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
    // Without a greeting a short reply may be everything that was written down.
    if !GREETINGS.contains(&first.to_lowercase().as_str()) {
        return None;
    }
    let name = word();
    // A greeting followed straight by a sentence has no separate address.
    if name.is_empty()
        || name.eq_ignore_ascii_case("lamp")
        || GREETINGS.contains(&name.to_lowercase().as_str())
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

/// Whether the lamp's name stands anywhere in `text`, as it is written.
pub fn has_name(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("lamp"))
}

/// `text` past the openings that call the lamp by its name, as a heard line begins and the question
/// asked of memory with it, each in turn ("Hey Lamp. Hey Lamp, where ..."): any [`SOUNDS`], then one
/// or more greetings of [`GREETINGS`] and the name ("Okay, hey Lamp, where ...", "Hey, hey Lamp,
/// ..."), the name and "ơi" ("Lamp ơi, ...", the Vietnamese call, `docs/name.md`; in any Unicode form,
/// or written "oi" in plain letters, always after a space), or the name alone with a mark after it
/// ("Lamp, ...", "Lamp: ...", "Lamp - ..."). The name ends at a space or a mark: "Lamp-post" and
/// "Lamp's" are words, and so is another word after the name ("Lamp ổi" is the lamp and a guava). The
/// name anywhere else is words ("where is my lamp?", "Lamp oil, where ...", and a call at the end,
/// "..., Lamp?"), and so is a line with no such opening, or with nothing after it ("Hey Lamp."):
/// those are given whole ([`address_alone`] tells the last). For what was heard or asked only, never
/// a kept thing's own words.
pub fn past_address(text: &str) -> &str {
    let mut rest = text;
    while let Some(past) = past_one_address(rest).filter(|past| !past.is_empty()) {
        rest = past;
    }
    rest
}

/// Whether `text` is nothing but calls to the lamp ("Hey Lamp.", "Hey Lamp. Lamp ơi."): a heard line
/// that says nothing of the speaker's own.
pub fn address_alone(text: &str) -> bool {
    let mut rest = text;
    while let Some(past) = past_one_address(rest) {
        if past.is_empty() {
            return true;
        }
        rest = past;
    }
    false
}

/// What follows the one opening call `text` begins with ("" when nothing does), or none.
fn past_one_address(text: &str) -> Option<&str> {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    const MARKS: [char; 14] = [
        ',', '.', '!', '?', ':', ';', '…', '-', '–', '—', '，', '。', '！', '？',
    ];
    let letter = |c: char| c.is_alphanumeric() || is_combining_mark(c);
    // The next word as written and in small letters (composed, NFC); an apostrophe or a hyphen
    // between letters is in it ("Lamp's", "Lamp-post").
    fn word<'a>(rest: &mut &'a str, letter: impl Fn(char) -> bool) -> (&'a str, String) {
        *rest = rest.trim_start_matches(|c: char| !letter(c));
        let mut end = rest.len();
        let mut chars = rest.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let joins = matches!(c, '\'' | '’' | '-')
                && chars.peek().is_some_and(|&(_, next)| letter(next));
            if !letter(c) && !joins {
                end = at;
                break;
            }
        }
        let (word, after) = rest.split_at(end);
        *rest = after;
        let small = match word.is_ascii() {
            true => word.to_ascii_lowercase(),
            false => word.nfc().flat_map(char::to_lowercase).collect(),
        };
        (word, small)
    }
    let mut rest = text;
    let (_, mut first) = word(&mut rest, letter);
    while SOUNDS.contains(&first.as_str()) {
        first = word(&mut rest, letter).1;
    }
    let mut greeted = false;
    while GREETINGS.contains(&first.as_str()) {
        (greeted, first) = (true, word(&mut rest, letter).1);
    }
    if first != "lamp" {
        return None;
    }
    let mut called = greeted;
    let mut after = rest;
    let (written, next) = word(&mut after, letter);
    if rest.starts_with(char::is_whitespace) && (next == "ơi" || written.eq_ignore_ascii_case("oi"))
    {
        (rest, called) = (after, true);
    }
    let tail = rest.trim_start();
    if !(called || tail.is_empty() || tail.starts_with(MARKS)) {
        return None;
    }
    Some(rest.trim_start_matches(|c: char| !c.is_alphanumeric()))
}

/// With a sure sound, does the wording still need a verdict? An ordinary
/// mention can produce the same sound. If the reader missed the name
/// altogether, the sound stands. A greeting may follow other people's words.
pub fn needs_judge(text: &str) -> bool {
    needs_judge_at(text, false)
}

/// With earlier speech in the recording, a missed name can also be a
/// different word that sounded like the name. Let the judge hear both.
pub fn needs_judge_at(text: &str, words_before_name: bool) -> bool {
    let mut mentioned = words_before_name;
    let mut greeting = false;
    let mut opening = !words_before_name;
    let mut rest = text;
    let separator = |c: char| !c.is_alphanumeric();
    while !rest.is_empty() {
        rest = rest.trim_start_matches(separator);
        let (word, tail) = rest.split_at(rest.find(separator).unwrap_or(rest.len()));
        rest = tail;
        if word.eq_ignore_ascii_case("lamp") {
            let tail = rest.trim_start();
            if greeting
                || opening
                    && (tail.is_empty()
                        || tail.starts_with([',', '.', '!', '?', '，', '。', '！', '？']))
            {
                return false;
            }
            mentioned = true;
        }
        greeting = GREETINGS.iter().any(|g| word.eq_ignore_ascii_case(g));
        opening &= SOUNDS.iter().any(|s| word.eq_ignore_ascii_case(s));
    }
    mentioned
}

#[cfg(test)]
mod tests {
    use super::{address_alone, needs_judge, needs_judge_at, past_address};

    #[test]
    fn what_is_asked_is_past_the_opening_that_calls_the_lamp() {
        for (line, asked) in [
            (
                "Hey Lamp, where are the passports?",
                "where are the passports?",
            ),
            ("Hey, Lamp. Where?", "Where?"),
            ("Okay, hey Lamp, who is Martha?", "who is Martha?"),
            ("Hello Lamp, who is Martha?", "who is Martha?"),
            ("um hi lamp what time is it", "what time is it"),
            ("Lamp, what time is it?", "what time is it?"),
            // Vietnamese: "Lamp ơi" is the lamp's call; the question is "where are the keys?".
            ("Lamp ơi, chìa khóa để ở đâu?", "chìa khóa để ở đâu?"),
            // The same call written without its marks, and in decomposed Unicode (NFD).
            ("Lamp oi, chìa khóa để ở đâu?", "chìa khóa để ở đâu?"),
            (
                "Lamp o\u{31b}i, chi\u{300}a kho\u{301}a?",
                "chi\u{300}a kho\u{301}a?",
            ),
            (
                "Hey Lamp. Hey Lamp, where are my keys?",
                "where are my keys?",
            ),
            ("Lamp: where are my keys?", "where are my keys?"),
            ("Lamp - where are my keys?", "where are my keys?"),
            ("Hey Lamp: where are my keys?", "where are my keys?"),
            ("Hey, hey Lamp, where?", "where?"),
            ("Lamp; where are my keys?", "where are my keys?"),
            ("Lamp… where are my keys?", "where are my keys?"),
            // After a call, "ổi" (a guava) is the question's own word: "where is the guava?".
            ("Hey Lamp, ổi để ở đâu?", "ổi để ở đâu?"),
            // Calls and nothing else: the last is given whole, as a single one is.
            ("Hey Lamp. Hey Lamp.", "Hey Lamp."),
        ] {
            assert_eq!(past_address(line), asked, "{line}");
        }
        for line in [
            "where is my lamp?",
            "Lamp oil, where did I put it?",
            "Lamplight, please",
            "Hey Lamp-post, where is it?",
            "Lamp-post, where is it?",
            "Lamp's bulb is out.",
            "Hey Lamp.",
            "Where are my keys, Lamp?",
            // Vietnamese: "ổi" is a guava, "ối" a cry of pain, "ới" a call to someone far: words
            // after the name, not the lamp's call.
            "Lamp ổi để ở đâu?",
            "Lamp ối, đau quá.",
            "Lamp ới ra đây.",
            "Hey mom, where is it?",
            "Okay, where is it?",
            "",
        ] {
            assert_eq!(past_address(line), line, "{line}");
        }
        for (line, alone) in [
            ("Hey Lamp.", true),
            ("Hey Lamp. Lamp ơi.", true),
            ("Hey Lamp, yes.", false),
            ("Lamp oil.", false),
            ("", false),
        ] {
            assert_eq!(address_alone(line), alone, "{line}");
        }
    }

    #[test]
    fn a_sound_inside_other_speech_needs_a_verdict_without_an_address() {
        for text in [
            "Both lamps are broken",
            "We're having lamb tonight.",
            "Look at the lamplight",
            "It is Caleb",
            "Lamp, off.",
        ] {
            assert!(needs_judge_at(text, true), "{text}");
        }
        assert!(!needs_judge_at("What's the weather, hey Lamp?", true));
        assert!(!needs_judge_at("Hey mom!", false));
    }

    #[test]
    fn a_mention_still_needs_a_verdict_even_under_a_sure_sound() {
        for line in [
            "I bought a new lamp for the living room.",
            "Turn the lamp on.",
            "Lamp shade",
            "C’est une lamp.",
        ] {
            assert!(needs_judge(line), "{line}");
        }
        for line in [
            "Caleb",
            "Hey, mom!",
            "Hey lamp",
            "Lamp!",
            "Lamp, wake up",
            "No, thanks. Hey, LAMP! Light up.",
            "What's the weather, hey Lamp?",
            "Hey Lamp, turn the lamp on",
            "lamplight",
        ] {
            assert!(!needs_judge(line), "{line}");
        }
    }
}
