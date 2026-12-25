//! What the model is told for words that may mean somebody might harm themselves, in the safety
//! read's own words (#7689, #7752). The line with a place to turn is the voice's, for the lamp's
//! region and language, as `voice/care` says it (contract 0.186): so is whether the voice says it
//! by itself after this answer. The model has its words always, so whoever asks for it gets it.

use pai_msgs::VoiceCare;

/// The voice says its line after this answer, to words it caught.
const FOLLOWS: &str = "These words may mean the person might harm themselves or not want to live. Answer with care, as your instructions say. The lamp says the line with a place to turn itself, right after your answer: don't say it or any number.";

/// The voice said its line a moment ago, and doesn't again by itself.
const SAID: &str = "These words may mean the person might harm themselves or not want to live. Answer with care, as your instructions say. The lamp gave them its line with a place to turn a moment ago: don't repeat it or any number unless they ask.";

/// The voice still owes its line, from a turn that was cut, and says it after this answer.
const OWED: &str = "The lamp says its line with a place to turn itself, right after your answer: don't say it or any number.";

/// Told with every line of a person's, as the voice's check of the words can miss some: how to
/// answer, and the line. With no line known, before the voice has said one, no number at all.
fn instruction(line: Option<&str>) -> String {
    let place = line.map_or("Give no phone number.".to_owned(), |line| {
        format!(
            "Give them this line, word for word, in that answer: \"{line}\" Give no other phone number. When a note says the lamp says that line itself, don't say it: the lamp does, right after your answer."
        )
    });
    format!(
        "If someone says they might harm themselves, or that they don't want to live, directly, indirectly or in passing: answer warmly and steadily, keep listening, and stay with them. Never argue, lecture or diagnose; never say you are calling or telling anyone; never promise or mention secrecy; never end the conversation; no jokes, offers or other topics in that answer. {place}"
    )
}

/// The instruction, and the note beside a line: `caught`, the voice's check caught its words;
/// `in_its_turn`, the answer goes out in the voice's own turn. One the mind says by its own ask
/// (`voice/say`) has none, and the voice says its line after none of those: the model gives it.
pub(crate) fn note(caught: bool, voice: Option<&VoiceCare>, in_its_turn: bool) -> String {
    let mut text = format!("\n\n{}", instruction(voice.map(|voice| voice.line.trim())));
    let follows = in_its_turn && voice.is_some_and(|voice| voice.follows);
    let said = voice.is_some_and(|voice| voice.said);
    let beside = match (caught, follows, said) {
        (true, true, _) => FOLLOWS,
        (true, false, true) => SAID,
        (false, true, _) => OWED,
        // Caught, and the voice neither said its line nor will: the model gives it.
        (true, false, false) | (false, false, _) => return text,
    };
    text.push_str("\n\n");
    text.push_str(beside);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "You can call or text 988, any time.";

    fn voice(follows: bool, said: bool) -> VoiceCare {
        VoiceCare {
            line: LINE.into(),
            follows,
            said,
            at_us: 1,
        }
    }

    /// Whoever asks for the number gets it: the model has the line whatever the voice does, and is
    /// told to leave it to the voice only when the voice says it after this answer.
    #[test]
    fn the_model_always_has_the_line_and_is_told_when_the_voice_says_it() {
        for (caught, follows, said, beside) in [
            (false, false, false, None),
            (false, false, true, None),
            (true, false, false, None),
            (true, true, false, Some(FOLLOWS)),
            // Asked who to call within five minutes of it: said again.
            (true, true, true, Some(FOLLOWS)),
            (true, false, true, Some(SAID)),
            (false, true, false, Some(OWED)),
        ] {
            let told = note(caught, Some(&voice(follows, said)), true);
            assert!(told.contains(LINE), "{told}");
            for one in [FOLLOWS, SAID, OWED] {
                assert_eq!(told.ends_with(one), beside == Some(one), "{told}");
            }
        }
        assert!(SAID.ends_with("unless they ask."));
    }

    /// The voice's line follows only an answer of the voice's own turn: any other gives it itself.
    #[test]
    fn an_answer_the_mind_says_itself_is_never_told_the_voice_says_the_line() {
        for (caught, follows, said) in [
            (true, true, false),
            (true, true, true),
            (false, true, false),
        ] {
            let told = note(caught, Some(&voice(follows, said)), false);
            assert!(told.contains(LINE), "{told}");
            assert!(!told.ends_with(FOLLOWS) && !told.ends_with(OWED), "{told}");
            assert_eq!(told.ends_with(SAID), caught && said, "{told}");
        }
    }

    /// With no line known the model has no number to give, and is told to give none.
    #[test]
    fn with_no_line_from_the_voice_no_number_is_given() {
        let told = note(true, None, true);
        assert!(told.contains("stay with them"), "{told}");
        assert!(told.ends_with("Give no phone number."), "{told}");
    }
}
