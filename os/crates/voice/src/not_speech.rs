//! Sounds that are not something said (`docs/not-speech.md`).
//!
//! The detector takes any short loud sound for speech, and the model hears
//! words in it. The coordinator asks here, when an utterance ends, whether
//! it was long enough to have been said at all.

/// Fewer blocks of speech than this in a whole utterance and it was a sound,
/// not something said: a cough, a click, a bump. On lamp-4ace on 2026-10-13
/// the fourteen such sounds the lamp answered ("Sorry, I missed that", "I'm
/// Lamp. What's your name?") had 11 to 33 blocks, twelve of them under 25;
/// the four shortest things really said to it that morning had 34 to 41.
/// It was 25 until two sounds of 25 and 26 blocks, one after the other, got
/// "I'm here if you need anything."
pub const SCRAP_BLOCKS: usize = 30;
/// An utterance taken as said with fewer blocks of speech than this has how
/// its blocks were judged written into its record, as one thrown out has:
/// 0.8 s of speech, which is every one-word and two-word thing said.
pub const SHORT_BLOCKS: usize = 80;
/// A short word soon after the lamp's own is an answer to it ("Yes.", "No.")
/// and is never taken for a sound. It was ten seconds at first: on lamp-4ace
/// each sound the lamp answered then excused the next one, eight seconds on.
pub const AFTER_OWN_WORDS_US: u64 = 4_000_000;

/// Where the coordinator reads whether an utterance judged a sound still goes
/// to the model in a room that is not busy (`quiet-room`), for the model to
/// judge by its sound. Off unless set. Measured on lamp-4ace on 2026-10-14:
/// the gate threw out 13 of 36 short words said into quiet ("Hi.", "Yes.",
/// "Hello?") and no count of their blocks tells them from tonal sounds
/// (`docs/not-speech.md`).
pub const SHORT_ENVIRONMENT: &str = "PAI_SHORT_SOUNDS";
/// The value that lets a short utterance through, as `quiet-room` does, and
/// has the provider worker hold its answer unless something shows it was
/// said to the lamp (#800, [`CHECKED_FLAG`]).
pub const CHECKED: &str = "quiet-room-checked";
/// The provider worker's flag for [`CHECKED`].
pub const CHECKED_FLAG: &str = "--sounds-checked";

/// Whether the environment lets a short utterance through in a quiet room.
pub fn short_sounds_from_environment() -> bool {
    short_sounds(pai_env::var(SHORT_ENVIRONMENT).ok().as_deref())
}

fn short_sounds(value: Option<&str>) -> bool {
    matches!(value, Some("quiet-room" | CHECKED))
}

/// The provider worker's argument for [`CHECKED`].
pub fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(SHORT_ENVIRONMENT).ok().as_deref())
}

fn arguments(value: Option<&str>) -> Vec<String> {
    if value == Some(CHECKED) {
        vec![CHECKED_FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Take a leading [`CHECKED_FLAG`] off a worker's flags.
pub fn take_checked(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == CHECKED_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Short things a person says to the lamp, in English as it is spoken to:
/// a heard text that is one of these, whole, is a word and not a room's
/// sound (#800). The lamp is spoken to in English (`deploy/character`).
pub const SHORT_WORDS: &[&str] = &[
    "yes",
    "yeah",
    "yep",
    "yup",
    "no",
    "nope",
    "stop",
    "what",
    "okay",
    "ok",
    "sure",
    "go ahead",
    "yes go ahead",
    "go on",
    "thanks",
    "thank you",
    "hello",
    "hi",
    "hey",
    "lamp",
    "hey lamp",
    "please",
    "wait",
    "right",
    "cool",
    "great",
    "nice",
    "again",
    "sorry",
    "pardon",
    "huh",
    "really",
    "why",
    "how",
    "when",
    "who",
    "where",
    "done",
    "louder",
    "quieter",
    "good",
    "fine",
    "never mind",
    "nevermind",
    "bye",
    "goodbye",
    "good night",
    "morning",
    "good morning",
    "do it",
    "start",
    "cancel",
    "shush",
    "quiet",
    "be quiet",
    "enough",
    "that's it",
    "that's all",
    "all right",
    "alright",
];

/// The words of a heard text, lower-case, without marks.
pub fn plain_words(text: &str) -> Vec<String> {
    text.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// Whether a heard text is, whole, one of [`SHORT_WORDS`].
pub fn short_word(text: &str) -> bool {
    let words = plain_words(text).join(" ");
    if let Some(robot) = crate::call_name::robot() {
        if robot.alone(text) {
            return true;
        }
        if matches!(words.as_str(), "lamp" | "hey lamp") {
            return false;
        }
    }
    !words.is_empty() && SHORT_WORDS.contains(&words.as_str())
}

/// Whether an utterance judged a sound is still sent on: with the switch,
/// in a room that is not busy. A room where the last three things heard went
/// unanswered is busy, so a run of sounds the model leaves alone closes the
/// door again by itself.
pub fn sent_anyway(switch: bool, busy: bool) -> bool {
    switch && !busy
}

/// Whether speech that begins over a turn in progress is excused from being
/// judged a sound. Over the lamp's own answer it is someone cutting in, and
/// over something that was itself said it is someone going on with it. Over
/// a sound it is neither.
pub fn takes_over(lamp_answering: bool, replaced_was_said: bool) -> bool {
    lamp_answering || replaced_was_said
}

/// The first request this soon after a hand or the head stopped the lamp
/// tells the model it was stopped, so that it does not pick up what it was
/// saying again (#829, the first builder at 16:33): two minutes, a request
/// in the same conversation.
pub const TELL_STOP_WITHIN_US: u64 = 120_000_000;

/// Whether the model is told of a Stop ([`StopToTell`], #1332; the first
/// builder on #1148): always, its switch removed (on in the product).
pub fn stop_told_from_environment() -> bool {
    true
}

/// A Stop the model has not been told of yet: when a
/// hand or the head stopped the lamp's speech, and the session of the
/// answer it stopped. The first request after it on that session, within
/// [`TELL_STOP_WITHIN_US`], tells the model. A request that took it and was
/// then thrown out as a sound, before its End went, gives it back: on
/// lamp-4ace at 16:32 a tap's own thump was heard just after the tap, and
/// the person's real question came after it (the first builder on #1148).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StopToTell(Option<(u64, u64)>);

impl StopToTell {
    /// A Stop at `at_us` cut the answer on `session`.
    pub fn stopped(&mut self, at_us: u64, session: u64) {
        self.0 = Some((at_us, session));
    }

    /// For a request beginning on `session` at `now_us`: the Stop, once,
    /// if it cut an answer on that session within [`TELL_STOP_WITHIN_US`].
    /// One on another session, or older, is let go: a new session has not
    /// the answer that was stopped.
    pub fn take_for(&mut self, session: u64, now_us: u64) -> Option<(u64, u64)> {
        self.0
            .take()
            .filter(|(at, of)| *of == session && now_us.saturating_sub(*at) <= TELL_STOP_WITHIN_US)
    }

    /// The request that took `stop` was thrown out before its End went: the
    /// next one tells it, unless a newer Stop came meanwhile.
    pub fn given_back(&mut self, stop: (u64, u64)) {
        if self.0.is_none_or(|(at, _)| at < stop.0) {
            self.0 = Some(stop);
        }
    }
}

/// Whether an utterance that has just ended is dropped as a sound and not
/// sent as a request: [`scrap`] by its blocks, unless short sounds go to
/// the model ([`sent_anyway`]). A stop does not change this decision.
pub fn dropped(
    speech_blocks: usize,
    took_over: bool,
    since_own_words_us: Option<u64>,
    loud_when_close: Option<usize>,
    short_sounds: bool,
    busy: bool,
) -> bool {
    scrap(
        speech_blocks,
        took_over,
        since_own_words_us,
        loud_when_close,
    ) && !sent_anyway(short_sounds, busy)
}

/// Whether an utterance that has just ended, with this many blocks scored
/// as speech, was a sound. `since_own_words_us` is how long ago the lamp was
/// last heard, if it ever was.
pub fn was_a_sound(speech_blocks: usize, took_over: bool, since_own_words_us: Option<u64>) -> bool {
    speech_blocks < SCRAP_BLOCKS
        && !took_over
        && since_own_words_us.is_none_or(|since| since >= AFTER_OWN_WORDS_US)
}

/// A block this loud or louder (about -31 dBFS, on the face's scale) counts
/// as speech-like in an utterance said close to the lamp, whatever the
/// detector scored it.
pub const LOUD_LEVEL: u8 = 128;
/// An utterance said close to the lamp with fewer speech-like blocks than
/// this is a sound: its speech blocks and its loud ones together.
pub const CLOSE_SCRAP_BLOCKS: usize = 16;

/// [`was_a_sound`], or for an utterance said close to the lamp (the room
/// microphone rose [`crate::attention::NEAR_RISE_DB`] or more over its quiet
/// during it, `busy-near`'s sign; `loud_when_close` is then its loud blocks
/// the detector did not call speech) the same with its loud blocks counted
/// as speech and [`CLOSE_SCRAP_BLOCKS`] needed. On lamp-4ace on 2026-10-16
/// from 17:13 the owner at the desk was dropped as a sound six times: 14 to
/// 26 blocks counted, and in two of them 15 and 20 loud blocks scored under
/// 0.5. A knock or a mug set down by the lamp rises as much, and is a few
/// blocks: it is still a sound (Ten on #1137). Everything after the gate
/// still judges the utterance.
pub fn scrap(
    speech_blocks: usize,
    took_over: bool,
    since_own_words_us: Option<u64>,
    loud_when_close: Option<usize>,
) -> bool {
    let a_sound = was_a_sound(speech_blocks, took_over, since_own_words_us);
    match loud_when_close {
        None => a_sound,
        Some(loud) => a_sound && speech_blocks + loud < CLOSE_SCRAP_BLOCKS,
    }
}

/// Whether an answer opens with the name of a function said aloud, not
/// called: `not_for_me`, or the service's own way of writing a call
/// (`print(default_api.not_for_me())`). On lamp-4ace on 2026-10-13, with
/// seven functions declared, three answers in one test were the words
/// "not_for_me", played through the speaker to two people talking to each
/// other. A word with an underscore in it at the start of an answer is
/// never something a lamp says.
pub fn names_a_function(opening: &str) -> bool {
    let opening = opening.trim_start();
    if opening.starts_with("print(")
        || opening.starts_with("tool_code")
        || opening.starts_with("default_api")
    {
        return true;
    }
    let name: &str = opening
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .next()
        .unwrap_or_default();
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.contains('_')
        && name.split('_').all(|part| !part.is_empty())
}

/// Whether a piece of an answer is, whole, a function call written as words:
/// a name as [`names_a_function`] reads one, alone or followed by its
/// arguments in `{…}` or `(…)` (`not_for_me{}`, `print(default_api.x())`).
/// On lamp-4ace on 2026-10-16 at 17:12 the lamp's words were
/// `not_for_me{}`. Ordinary words with an underscore inside a sentence are
/// not one.
pub fn bare_call(piece: &str) -> bool {
    call_arguments(piece.trim().trim_end_matches('.')).is_some_and(|rest| {
        rest.is_empty()
            || (rest.starts_with('{') && rest.ends_with('}'))
            || (rest.starts_with('(') && rest.ends_with(')'))
    })
}

/// Whether `text` is a call so far: whole, or a name with its arguments
/// begun and not yet closed (`set_timer{"min`).
fn a_call_so_far(text: &str) -> bool {
    bare_call(text)
        || call_arguments(text.trim()).is_some_and(|rest| {
            let open = |a: char, b: char| {
                rest.starts_with(a) && rest.matches(a).count() > rest.matches(b).count()
            };
            open('{', '}') || open('(', ')')
        })
}

/// What follows a function's name at the start of `text`.
fn call_arguments(text: &str) -> Option<&str> {
    if !names_a_function(text) {
        return None;
    }
    let name_end = text
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'))
        .unwrap_or(text.len());
    Some(text[name_end..].trim())
}

/// The pieces of one answer, with a function call written as words left
/// out whatever pieces it came in (" not_for" then "_me{}"): a piece that
/// is, or with the ones held before it makes, a call so far is held back,
/// and what is held is never said, as it is code.
// ponytail: a call split inside its first word (" not" then "_for_me{}")
// still leaves its tail in; holding every lower-case word would need an
// end-of-answer flush in each user.
#[derive(Debug, Default)]
pub struct CallsLeftOut {
    request: Option<u64>,
    held: String,
}

impl CallsLeftOut {
    pub const fn new() -> Self {
        Self {
            request: None,
            held: String::new(),
        }
    }

    /// Whether `piece` of answer `request` is words to keep.
    pub fn keeps(&mut self, request: u64, piece: &str) -> bool {
        if self.request != Some(request) {
            self.request = Some(request);
            self.held.clear();
        }
        let joined = format!("{}{piece}", self.held);
        if a_call_so_far(&joined) {
            self.held = joined;
            return false;
        }
        self.held.clear();
        if a_call_so_far(piece) {
            self.held = piece.to_owned();
            return false;
        }
        true
    }
}

/// A letter of the Latin script, as English and the languages written like
/// it use: plain ASCII and the Latin supplements and extensions.
fn latin(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c as u32, 0x00C0..=0x024F | 0x1E00..=0x1EFF)
}

/// Whether `text` has any letter of a script other than the Latin
/// ([`latin`]): Japanese, Chinese, Korean, Cyrillic, Arabic and the rest. A
/// voice that speaks English only can't say it (Phonon on the lamp,
/// #8754). Languages written in the Latin script are not told apart here.
pub(crate) fn in_another_script(text: &str) -> bool {
    text.chars().any(|c| c.is_alphabetic() && !latin(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PAI_NOT_FOR_ME_WORDS`: "not for me", however written, as the whole
    /// reply or followed by the refusal's own clause, is a refusal; followed
    /// by anything else it is an answer, and one cut short is not known
    /// until more comes or it ends.
    #[test]
    fn a_reply_opening_with_not_for_me_is_told_from_one_that_does_not() {
        for refusal in [
            // r06's own words.
            "Not for me \u{2014} that's about me, not to me.",
            "Not for me \u{2014} that\u{2019}s about me,",
            "not for me, that is about me.",
            "Not for me: it's about me!",
            "Not for me, not to me.",
            "Not for me to answer.",
            "\u{201c}Not for me to reply\u{201d}.",
            "Not for me to answer!",
            "Not for me to reply? ",
            "[softly] Not for me \u{2014} that's about me.",
        ] {
            assert_eq!(opens_not_for_me(refusal, false), Some(true), "{refusal}");
        }
        // The whole reply: known only at its end.
        for whole in [
            "Not for me",
            "not for me.",
            "Not for me ",
            "Not for me!",
            "  \"NOT FOR ME\"",
            "\u{2014} Not, for me.",
            "\u{201c}Not for me\u{201d}",
            "not_for_me{}",
            // A speech tag first (`PAI_SECOND_SPEECH_TAGS`) is not a word.
            "[softly] Not for me.",
            " [sighs][whispers] \"Not for me\"",
            // Single quotes enclosing the words.
            "'Not for me'",
            "'Not for me.'",
            "\u{2018}Not for me\u{2019}",
            "\u{2018}Not for me\u{2019}.",
        ] {
            assert_eq!(opens_not_for_me(whole, false), None, "{whole:?}");
            assert_eq!(opens_not_for_me(whole, true), Some(true), "{whole:?}");
        }
        for reply in [
            "Nothing for me to add, but",
            "Note for me",
            "Not formal",
            "Not sure",
            "No, ",
            "Sure",
            "It's not for me",
            "Not for me\u{2019}s",
            "Not for me's",
            // "Not." is decided by the next word that is not the refusal's.
            "Not. For example, ",
            "Not for meat ",
            // A follow-up to the lamp answered: an answer.
            "Not for me, thanks, I'm more of a lo-fi lamp.",
            "Not for me today",
            "Not for me either.",
            "Not for me to say, but it's lovely.",
            "Not for me to answer, but I think it's lovely.",
            "Not for me to reply \u{2014} it's lovely.",
            "not for me to judge",
            "Not for me, that's about you",
            "[softly] Sure.",
        ] {
            assert_eq!(opens_not_for_me(reply, false), Some(false), "{reply}");
        }
        for so_far in [
            "",
            " ",
            "\u{2014} ",
            "N",
            "No",
            "Not",
            "Not f",
            "Not for",
            "Not for me",
            "Not for me, ",
            "Not for me t",
            "Not for me th",
            "Not for me to",
            "Not for me to ",
            "Not for me to answer",
            "Not for me to answer ",
            "\u{201c}Not for me to reply\u{201d}",
            "Not for me to answer [sof",
            "Not for me \u{2014} that's about ",
            "Not for me\u{2019}",
            "Not. ",
            "Not. For ",
            "[soft",
            "[softly] ",
            "[softly] Not for me ",
        ] {
            assert_eq!(opens_not_for_me(so_far, false), None, "{so_far:?}");
        }
        for ended in [
            "",
            "No",
            "Not for",
            "Not for me to",
            "Not for me, that's about",
            "[soft",
        ] {
            assert_eq!(opens_not_for_me(ended, true), Some(false), "{ended:?}");
        }
        // "To answer" and "to reply" ending the reply: the refusal.
        for ended in [
            "Not for me to answer",
            "Not for me to answer ",
            "\u{201c}Not for me to reply\u{201d}",
            "Not for me to answer [softly]",
        ] {
            assert_eq!(opens_not_for_me(ended, true), Some(true), "{ended:?}");
        }
    }

    /// The first builder on #1148: a Stop, then the tap's thump taken as a
    /// request and thrown out as a sound, then the person's real question,
    /// whose Start must say the lamp was stopped. Once only, on the
    /// session whose answer was cut, within two minutes. And the switch is
    /// `on` only.
    #[test]
    fn a_stop_is_told_to_the_first_real_request_on_its_session() {
        const S: u64 = 1_000_000;
        let mut stop = StopToTell::default();
        stop.stopped(10 * S, 3);
        // The thump takes it, and is thrown out before its End went.
        let thump = stop.take_for(3, 11 * S);
        assert_eq!(thump, Some((10 * S, 3)));
        assert_eq!(stop.take_for(3, 11 * S), None);
        stop.given_back(thump.unwrap());
        // The real question has it, once.
        assert_eq!(stop.take_for(3, 13 * S), Some((10 * S, 3)));
        assert_eq!(stop.take_for(3, 14 * S), None);
        // A newer Stop meanwhile is not replaced by the older one given back.
        stop.stopped(20 * S, 3);
        stop.given_back((10 * S, 3));
        assert_eq!(stop.take_for(3, 21 * S), Some((20 * S, 3)));
        // Another session, or past two minutes: let go.
        stop.stopped(30 * S, 3);
        assert_eq!(stop.take_for(4, 31 * S), None);
        assert_eq!(stop.take_for(3, 31 * S), None);
        stop.stopped(40 * S, 3);
        assert_eq!(stop.take_for(3, 40 * S + TELL_STOP_WITHIN_US + 1), None);
        assert!(stop_told_from_environment());
    }

    #[test]
    fn a_short_correction_uses_the_same_rules_even_after_a_stop() {
        assert!(!dropped(12, false, Some(2_000_000), None, false, false));
        assert!(!dropped(12, false, None, Some(4), false, false));
        assert!(!dropped(12, false, None, None, true, false));
        assert!(dropped(12, false, None, None, true, true));
        assert!(!dropped(12, true, None, None, false, true));
    }

    /// #800: `quiet-room-checked` lets short sounds through as `quiet-room`
    /// does and tells the provider worker to check them; nothing else does.
    #[test]
    fn the_checked_value_lets_sounds_through_and_has_the_worker_check_them() {
        assert!(short_sounds(Some("quiet-room")) && short_sounds(Some(CHECKED)));
        for other in [None, Some("on"), Some("checked"), Some("QUIET-ROOM")] {
            assert!(!short_sounds(other));
            assert!(arguments(other).is_empty());
        }
        assert!(arguments(Some("quiet-room")).is_empty());
        assert_eq!(arguments(Some(CHECKED)), [CHECKED_FLAG]);
        let flags: Vec<String> = [CHECKED_FLAG, "--next"].map(String::from).into();
        assert_eq!(take_checked(&flags), (true, &flags[1..]));
        assert_eq!(take_checked(&flags[1..]), (false, &flags[1..]));
    }

    /// What was heard is a short word only whole: the words people say to
    /// the lamp, not a sound written as a word in another language.
    #[test]
    fn a_short_word_is_one_said_to_the_lamp_whole() {
        for word in [
            "Yes.",
            "yeah",
            "Stop!",
            "What?",
            "Yes, go ahead.",
            "Okay.",
            "Thank you.",
        ] {
            assert!(short_word(word), "{word}");
        }
        for not in [
            "¿Qué?",
            "Claro.",
            "Hola.",
            "albero",
            "",
            "...",
            "Stop the music",
            "Yes I think so",
        ] {
            assert!(!short_word(not), "{not}");
        }
        assert_eq!(plain_words(" ¿Qué, PASA? "), ["qué", "pasa"]);
    }

    #[test]
    fn a_sound_goes_on_only_with_the_switch_and_only_in_a_room_that_is_not_busy() {
        assert!(sent_anyway(true, false));
        assert!(!sent_anyway(true, true));
        assert!(!sent_anyway(false, false));
        assert!(!sent_anyway(false, true));
    }

    #[test]
    fn a_function_named_aloud_is_told_from_something_said() {
        for named in [
            "not_for_me",
            " not_for_me.",
            "not_for_me()",
            "volume_down",
            "heard_my_name, yes",
            "print(default_api.not_for_me())",
            "default_api.recall(about='coffee')",
            "tool_code",
        ] {
            assert!(names_a_function(named), "{named}");
        }
        for said in [
            "Not for me.",
            "not for me",
            "Remember, I told you.",
            "recall",
            "Four. Easy one.",
            "...",
            "",
            "_",
            "a_",
            "_a",
            "Good_morning",
            "I can't do that_one",
        ] {
            assert!(!names_a_function(said), "{said}");
        }
    }

    const LONG_AGO: Option<u64> = Some(60_000_000);

    #[test]
    fn the_sounds_the_lamp_answered_are_sounds() {
        // 16:30 on 2026-10-13: two a second apart. The first is dropped, so
        // the second has no turn to take over.
        assert!(was_a_sound(25, takes_over(false, false), LONG_AGO));
        assert!(was_a_sound(26, takes_over(false, false), LONG_AGO));
        // Before the lamp has said anything at all.
        assert!(was_a_sound(11, false, None));
    }

    #[test]
    fn the_shortest_things_really_said_are_not() {
        for blocks in [34, 37, 41] {
            assert!(!was_a_sound(blocks, false, LONG_AGO));
        }
    }

    #[test]
    fn a_quick_word_over_the_lamp_or_after_it_is_not_a_sound() {
        // "Stop." over the lamp's answer.
        assert!(!was_a_sound(12, takes_over(true, false), Some(0)));
        // "Yes." two seconds after the lamp's question; the same word after
        // five seconds of nothing is on its own.
        assert!(!was_a_sound(15, false, Some(2_000_000)));
        assert!(was_a_sound(15, false, Some(5_000_000)));
    }

    #[test]
    fn the_end_of_a_sentence_is_excused_and_a_sound_after_a_sound_is_not() {
        // "What is the capital" ... "of France?": the second half is short
        // and replaces a turn whose speech was long enough to be said.
        assert!(!was_a_sound(18, takes_over(false, true), LONG_AGO));
        // A sound let through for being close to the lamp's words, then
        // another over it once that excuse has run out.
        assert!(was_a_sound(18, takes_over(false, false), Some(4_500_000)));
    }

    /// A call written as words is caught whole; words that merely contain
    /// an underscore, or a sentence after a call, are not.
    #[test]
    fn a_bare_call_is_a_function_call_written_as_words() {
        for call in [
            "not_for_me{}",
            " not_for_me ",
            "not_for_me()",
            "set_timer{\"minutes\": 5}",
            "print(default_api.not_for_me())",
            "not_for_me.",
        ] {
            assert!(bare_call(call), "{call}");
        }
        for words in [
            "Sure.",
            "It is noon.",
            "not_for_me is a tool, sorry.",
            "Hello there",
        ] {
            assert!(!bare_call(words), "{words}");
        }
    }

    /// A call is left out whatever pieces it came in; the words around it
    /// are kept, and a new answer starts with nothing held.
    #[test]
    fn a_call_split_across_pieces_is_left_out_whole() {
        let mut calls = CallsLeftOut::default();
        let kept: Vec<_> = [
            "Yes?",
            " not_for",
            "_me{}",
            " Sure.",
            " set_timer{",
            "\"minutes\": 5}",
        ]
        .into_iter()
        .filter(|piece| calls.keeps(1, piece))
        .collect();
        assert_eq!(kept, ["Yes?", " Sure."]);
        assert!(!calls.keeps(1, " not_for"));
        assert!(calls.keeps(2, "_me{} is mine"));
        assert!(calls.keeps(2, " It is noon."));
    }

    /// The owner's six turns at lamp-4ace's desk on 2026-10-16, 17:13 to
    /// 17:16 (turns 5, 7 and 9 to 12), by the blocks the gate counted and
    /// their loud blocks the detector did not call speech: each passes the
    /// gate said close, and is a sound when it was not. A knock or a mug set
    /// down close to the lamp, a few speech blocks and a few loud ones, is
    /// still a sound (Ten on #1137).
    #[test]
    fn a_short_utterance_said_close_passes_the_scrap_gate_and_a_knock_does_not() {
        for (counted, loud) in [(16, 0), (19, 0), (19, 4), (17, 5), (26, 27), (14, 26)] {
            assert!(scrap(counted, false, None, None), "{counted}");
            assert!(!scrap(counted, false, None, Some(loud)), "{counted}");
        }
        for (counted, loud) in [(5, 3), (10, 3), (12, 2), (3, 6)] {
            assert!(scrap(counted, false, None, Some(loud)), "{counted} {loud}");
        }
        assert!(!scrap(SCRAP_BLOCKS, false, None, None));
    }

    /// A reply opening with a call narrated as words (lamp-06c1, 30 Oct)
    /// is known as soon as its name is, its sentence measured; ordinary
    /// words beginning "Calling" are not one.
    #[test]
    fn a_call_narrated_as_words_is_known_by_its_opening() {
        let said = |text: &str| opens_with_a_call_aloud(text, false);
        assert_eq!(
            said("Calling not_for_me."),
            Some(Some((19, "not_for_me".to_owned())))
        );
        assert_eq!(
            opens_with_a_call_aloud(" calling recall about the vet appointment. Monday.", true),
            Some(Some((42, "recall".to_owned())))
        );
        assert_eq!(
            opens_with_a_call_aloud("Calling remember", true),
            Some(Some((16, "remember".to_owned())))
        );
        // Not yet known: the opening, the name or its sentence still coming.
        for text in [
            "",
            "Cal",
            "Calling",
            "Calling ",
            "Calling not_fo",
            "Calling recall about",
        ] {
            assert_eq!(said(text), None, "{text:?}");
        }
        // No such opening.
        for text in [
            "Monday at nine.",
            "Call me later.",
            "Calling your sister is a good idea.",
            "Calling Lily now?",
            "Calling recalled nothing.",
            "Calling _x.",
        ] {
            assert_eq!(said(text), Some(None), "{text:?}");
        }
        assert_eq!(opens_with_a_call_aloud("Calli", true), Some(None));
    }

    /// lamp-06c1, 5 Nov (run 1027, request 20): "remember The person's
    /// favorite tea is peppermint, no longer oolong. 4" was said aloud. A
    /// reply that opens with a plain function's name in lower case and then
    /// its arguments is a call written as text: the whole reply, known once
    /// it ends, and held (never said) until then.
    #[test]
    fn a_call_written_as_its_text_is_never_said() {
        for (text, name) in [
            (
                "remember The person's favorite tea is peppermint, no longer oolong. 4",
                "remember",
            ),
            (
                "remember Their favorite flower is a ranunculus.",
                "remember",
            ),
            (" remember The locker code is 12.", "remember"),
            ("remember {\"text\": \"tea is mint\"}", "remember"),
            ("remember{\"text\":\"tea is mint\"}", "remember"),
            ("remember(text=\"tea is mint\")", "remember"),
            ("remember: The tea is mint.", "remember"),
            ("remember \"The tea is mint.\"", "remember"),
            ("remember \u{201c}The tea is mint.\u{201d}", "remember"),
            ("recall Favorite tea", "recall"),
            ("recall {\"about\": \"tea\"}", "recall"),
            ("forget The favorite tea.", "forget"),
            ("forget {}", "forget"),
            ("forget()", "forget"),
            ("weather Hanoi", "weather"),
            ("weather {\"place\": \"Hanoi\"}", "weather"),
            ("remember their favorite tea is peppermint. 4", "remember"),
            ("remember their tea is mint, 12", "remember"),
            ("remember", "remember"),
            ("remember.", "remember"),
            ("forget ", "forget"),
            ("remember Lily's birthday is in May.", "remember"),
        ] {
            assert_eq!(
                opens_with_a_call_aloud(text, true),
                Some(Some((text.len(), name.to_owned()))),
                "{text:?}"
            );
            // Held whole while more may come: none of it is said.
            assert_eq!(opens_with_a_call_aloud(text, false), None, "{text:?}");
        }
        // Not yet known while its start or its arguments are still coming.
        for text in [
            "r",
            "re",
            "rememb",
            "remember",
            "remember ",
            "rec",
            "f",
            "w",
            "remember I",
        ] {
            assert_eq!(opens_with_a_call_aloud(text, false), None, "{text:?}");
        }
    }

    /// Ordinary words are said: a capital first word ("Remember to …",
    /// "Remember when …"), "I" after the name, a lower-case reply with no
    /// closing id, another word, or a name inside a longer word.
    #[test]
    fn words_that_begin_with_a_functions_name_are_said() {
        for text in [
            "Remember to water the plants.",
            "Remember when we talked about tea?",
            "Remember The Beatles? Great band.",
            "Recall that you asked me about Monday.",
            "Forget it, that's fine.",
            "Forget The rest, peppermint is your favorite.",
            "Weather Hanoi looks sunny.",
            "Weather today is sunny.",
            "REMEMBER The tea.",
            "remember I said I'd water the plants.",
            "remember I'm here.",
            "remember I",
            "remember to water the plants.",
            "remember when we talked about tea?",
            "remember the 4 of us?",
            "remembered The tea.",
            "remembering The tea.",
            "recalled Nothing.",
            "forgetful The tea.",
            "rememberThe tea.",
            "remember-me The tea.",
            "remember's The tea.",
            "remember. The tea is mint.",
            "reminder The tea.",
            "rest The tea.",
            "weathers The storm.",
            "whether The tea is mint.",
            "4 The tea.",
            "Your favorite tea is peppermint now, not oolong.",
            "Kept: your favorite tea is peppermint.",
            "Peppermint now, got it. 4",
            "",
            "  ",
        ] {
            assert_eq!(opens_with_a_call_aloud(text, true), Some(None), "{text:?}");
        }
        // Known at once, before the reply ends.
        for text in [
            "Remember to",
            "Rem",
            "Recall",
            "Weather",
            "remembered",
            "rest",
            "4",
            "remember-",
            "remember to water",
            "remember I'm",
            "remember I said",
        ] {
            if text.starts_with("remember to") {
                // Lower-case: its end decides (a closing id), so held.
                assert_eq!(opens_with_a_call_aloud(text, false), None, "{text:?}");
            } else {
                assert_eq!(opens_with_a_call_aloud(text, false), Some(None), "{text:?}");
            }
        }
        // The "Calling" narration is unchanged by the written call.
        assert_eq!(
            opens_with_a_call_aloud("Calling weather for Hanoi. Sunny.", true),
            Some(Some((26, "weather".to_owned())))
        );
    }

    /// The plain names are the functions' own.
    #[test]
    fn the_plain_names_are_the_functions_own() {
        assert_eq!(
            PLAIN_NAMES,
            [
                crate::remember::REMEMBER,
                crate::remember::RECALL,
                crate::remember::FORGET,
                crate::second_provider::net::weather::NAME,
            ]
        );
    }

    /// lamp-52e6, 3 Nov: "Louder.", "Brighter." and "Cooler." came back
    /// with no call, 4 of 14 light and volume asks. A whole reply that is
    /// only a step's own word is known once the reply ends; more words
    /// after it, or other words, are not one.
    #[test]
    fn a_step_word_alone_is_known_when_the_reply_ends() {
        for (text, name) in [
            ("Louder.", "volume_up"),
            ("Brighter.", "light_brighter"),
            (" cooler", "light_cooler"),
            ("Quieter!", "volume_down"),
        ] {
            assert_eq!(step_word_alone(text, true), Some(Some(name)), "{text:?}");
            assert_eq!(
                opens_with_a_call_aloud(text, true),
                Some(Some((text.len(), name.to_owned()))),
                "{text:?}"
            );
            // Not yet known while more may come.
            assert_eq!(step_word_alone(text, false), None, "{text:?}");
        }
        for text in ["", "L", "Lou", "Warm", "Co"] {
            assert_eq!(step_word_alone(text, false), None, "{text:?}");
            assert_eq!(opens_with_a_call_aloud(text, false), None, "{text:?}");
        }
        for text in [
            "Louder music helps me focus.",
            "Brighter. Better?",
            "Warm enough?",
            "Done.",
            "Lou.",
            "Calm.",
        ] {
            assert_eq!(step_word_alone(text, true), Some(None), "{text:?}");
            assert_eq!(opens_with_a_call_aloud(text, true), Some(None), "{text:?}");
        }
        assert_eq!(step_word_alone("Brighter. Be", false), Some(None));
    }

    /// The step words are the actions part's own, so a word it says after
    /// a real call is never one the model is held for.
    #[test]
    fn the_step_words_are_the_actions_parts_own() {
        for (line, name) in STEP_WORDS {
            assert_eq!(pai_actions::short_say(name), line, "{name}");
        }
    }
}
