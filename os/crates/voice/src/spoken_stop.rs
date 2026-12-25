//! A stop said over the lamp's answer ends it and says nothing, never a
//! question to the model (#3985), off unless `PAI_SPOKEN_STOP_ENDS=on`.
//!
//! On lamp-29e7 (stable 8001, 28 Oct 09:05) a person cut a long story with
//! "Stop" (heard as "Stop them."): the cut-in committed and the line went to
//! the model as a new request, which answered "Stop who?". Then "Stop
//! telling story." was answered "I wasn't telling a story": the model read
//! its last answer, not the story it had been stopped in. A short line that
//! asks the lamp to stop ([`is_stop_request`]), said over its own answer,
//! now ends here: the lamp goes quiet and stays quiet. It said [`LINE`]
//! until 23 Dec, when the product owner heard every stop answered. [`LINE`]
//! is said only for a stop that ends a skill's run while the lamp is quiet
//! (#8475), as nothing else shows it. The second route only.
//!
//! A stop said just after the answer ended, within [`JUST_AFTER`] of its
//! last sound, is the same stop (lamp-29e7 on 30 Oct, Sixth's item 6 on
//! #4710: "Stop" said as the story's last words played out went to the
//! model, or was held as a word of the room's).
//!
//! A stop that names the agent's work ([`names_agent_work`]: "Stop that
//! task.", "Stop the research.") is not answered here only while the model
//! can stop that work: there is a tasks part (`stop_agent_task`, `pai-mind`)
//! and work this voice handed over may still
//! be going (`agent_tasks::work_handed`). Then it asks to stop work handed
//! over, not the lamp's words, and goes to the model. On a lamp on 29 Nov,
//! "Hey, Lamp. Stop that task." said within 3 s of "I'm still getting
//! ready; I'll start in a moment." got "Okay, I'll stop there.", and the
//! task kept working. Without the tool, or with no work going, it is a
//! stop as any (the Reviewer-lead's P2 on #8996): the
//! model would have nothing to stop it with.

/// Where the coordinator reads the switch.
pub const ENVIRONMENT: &str = "PAI_SPOKEN_STOP_ENDS";
/// The provider worker's flag for it.
pub const FLAG: &str = "--spoken-stop-ends";
/// What the lamp says to a stop that ends a skill's run while it is quiet.
pub const LINE: &str = "Okay, I'll stop there.";
/// The most words a stop request has: "Okay, stop telling the story." is
/// six; a longer line asks for more than a stop and goes to the model.
const MOST_WORDS: usize = 6;

/// Whether `text` asks the lamp to stop, and nothing more: "stop" or
/// "enough" (never after "don't", [`crate::stop_words::stop_phrase`]) or
/// "never mind", in a line of at most [`MOST_WORDS`] words that asks
/// nothing. "Stop them." (speech to text's "Stop"), "Stop it.", "Stop
/// telling the story.", "That's enough." and "Okay, enough." are; "Wait,
/// what?", "Hold on, who?" and "Quiet, what was that?" are questions for the
/// model, as are the other stop words alone (Nine's and Eighth's P2s on
/// #4004).
pub fn is_stop_request(text: &str) -> bool {
    let words = crate::not_speech::plain_words(text);
    if words.is_empty() || words.len() > MOST_WORDS || asks(text, &words) {
        return false;
    }
    let mind = words
        .windows(2)
        .any(|pair| pair[0] == "never" && pair[1] == "mind");
    mind || (words
        .iter()
        .any(|word| matches!(word.as_str(), "stop" | "enough"))
        && crate::stop_words::stop_phrase(text))
}

/// Words that open or carry a question.
const ASKING: &[&str] = &[
    "what", "who", "whom", "whose", "why", "how", "where", "when", "which", "could", "would",
    "did", "does", "are", "was", "were", "should",
];

/// Whether the line asks something: a question mark, or a question word.
fn asks(text: &str, words: &[String]) -> bool {
    text.contains('?') || words.iter().any(|word| ASKING.contains(&word.as_str()))
}

/// Whether a line begun at `began_us` follows a stop with nothing said since:
/// the lamp's words still end at `until_us`, where the stop left them
/// (`stopped_us`, 0 for no stop), within the 20 s a conversation carries
/// ([`crate::follows_on::WITHIN_US`]). A stop said again then is the same
/// stop, not something to answer.
pub fn said_again(began_us: u64, until_us: u64, stopped_us: u64) -> bool {
    began_us != 0
        && stopped_us != 0
        && until_us == stopped_us
        && began_us <= until_us.saturating_add(crate::follows_on::WITHIN_US)
}

/// The worker's flags for the switch, from the coordinator's environment.
pub fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(ENVIRONMENT).ok().as_deref())
}

pub(crate) fn arguments(value: Option<&str>) -> Vec<String> {
    if value == Some("on") {
        vec![FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Take a leading [`FLAG`] off a worker's flags.
pub fn take(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == FLAG => (true, rest),
        _ => (false, flags),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_on_only_for_on_and_its_flag_is_taken_first() {
        assert_eq!(arguments(Some("on")), [FLAG]);
        for off in [None, Some(""), Some("off"), Some("1"), Some("ON")] {
            assert!(arguments(off).is_empty(), "{off:?}");
        }
        let flags = [FLAG.to_owned(), "x".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        let other = ["x".to_owned()];
        assert_eq!(take(&other), (false, &other[..]));
    }

    /// The product owner's session, 23 Dec: "stop" 11 s after a stop.
    #[test]
    fn a_stop_said_again_follows_a_stop_with_nothing_said_since() {
        let stopped = 100_000_000;
        assert!(said_again(stopped + 11_000_000, stopped, stopped));
        assert!(
            !said_again(stopped + 20_000_001, stopped, stopped),
            "long after"
        );
        assert!(
            !said_again(stopped + 11_000_000, stopped + 1, stopped),
            "it spoke since"
        );
        assert!(!said_again(stopped + 11_000_000, stopped, 0), "no stop");
        assert!(!said_again(0, stopped, stopped), "no start known");
    }

    #[test]
    fn a_stop_with_the_lamps_name_is_one_and_a_long_line_with_stop_is_not() {
        for stop in [
            "Stop Lamp.",
            "Stop, Lamp!",
            "Lamp, stop.",
            "Lamp stop",
            "Hey Lamp, stop.",
            "Okay Lamp, stop it.",
        ] {
            assert!(is_stop_request(stop), "{stop}");
        }
        for not in [
            "Don't stop.",
            "Lamp, don't stop.",
            "I had to stop at the shop on the way home today.",
            "We stopped at the bus stop and then walked all the way home.",
        ] {
            assert!(!is_stop_request(not), "{not}");
        }
    }

    #[test]
    fn a_plain_ask_to_stop_is_one_in_its_own_words() {
        // #3985's five, and 29e7's two.
        for stop in [
            "Stop.",
            "Stop it.",
            "Stop telling the story.",
            "That's enough.",
            "Okay, enough.",
            "Stop them.",
            "Stop telling story.",
            "Okay, okay, stop telling the story.",
            "Never mind.",
            "That is enough.",
        ] {
            assert!(is_stop_request(stop), "{stop}");
        }
    }

    #[test]
    fn a_stop_that_names_the_agents_work_is_the_models() {
        // Still a stop line, so a stop over the lamp is never held as the
        // room's (`worker`'s `stop_over_the_lamp`) and reaches the model.
        assert!(is_stop_request("Hey, Lamp. Stop that task."));
    }

    #[test]
    fn a_line_asking_more_or_not_to_stop_goes_to_the_model() {
        for not in [
            "",
            "Don't stop.",
            "No, never stop, go on.",
            "Tell me more about the ogre.",
            "Stop, and tell me what the weather is like tomorrow.",
            "Okay, what happened to the ogre in the end?",
            "Wait, what did you say?",
            "Wait, what?",
            "Hold on, who?",
            "Quiet, what was that?",
            "Wait.",
            "Pause.",
        ] {
            assert!(!is_stop_request(not), "{not}");
        }
    }
}
