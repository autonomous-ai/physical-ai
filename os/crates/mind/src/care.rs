//! Words that may mean somebody might harm themselves: the mind's own check of them (`pai-care`, the
//! voice's), what the model is told, in the safety read's own words (#7689, #7752), and the line
//! with a place to turn. While `pai-voice` runs the line is the voice's, for the lamp's region and
//! language, as `voice/care` says it (contract 0.186): so is whether the voice says it by itself
//! after this answer. With no voice to say it, the mind's own answer ends with it. The model has its
//! words always, so whoever asks for it gets it.

use crate::{Line, Mind, person_of};
use pai_msgs::VoiceCare;
use std::time::{Duration, Instant};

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

/// Words that may mean somebody might harm themselves, as the talk is told of them later: when, and
/// whose they were by memory's id. Their words are kept nowhere.
#[derive(Clone, Debug)]
pub(crate) struct Hard {
    heard_us: u64,
    person: Option<String>,
}

/// What the talk is told of `hard` with a later line, at `now_us`. The day's page and what memory
/// finds have none of it, so past the last lines said nothing else tells of it. `person` is here now:
/// whoever said it is told, and never somebody known to be another. Where one of them isn't known,
/// it is told in a private room alone.
fn told_later(hard: &Hard, person: Option<&str>, private: bool, now_us: u64) -> String {
    let who = match (hard.person.as_deref(), person) {
        (Some(theirs), Some(now)) if theirs == now => "the person here now",
        (Some(_), Some(_)) => return String::new(),
        _ if private => "somebody here",
        _ => return String::new(),
    };
    let ago = pai_msgs::status::ago(Duration::from_micros(now_us.saturating_sub(hard.heard_us)));
    format!(
        "\n\n{ago}, {who} last said words that may mean they might harm themselves or not want to live, or asked who to call about it, and you answered. No page of the day tells of it."
    )
}

impl Mind {
    /// Words that belong to a care turn were heard: the lines after are told of it.
    fn keep_hard(&self, line: &Line) {
        let person = person_of(line, self.senses.world().as_ref());
        if let Ok(mut hard) = self.hard.lock() {
            *hard = Some(Hard {
                heard_us: line.start_us,
                person,
            });
        }
    }

    /// What [`told_later`] says now. Nothing from before a forget.
    pub(crate) fn hard_note(&self, person: Option<&str>) -> String {
        let private = self.senses.private_room();
        let forgot_us = self.senses.forgot_us();
        let hard = self.hard.lock().ok().and_then(|hard| hard.clone());
        hard.filter(|hard| hard.heard_us > forgot_us)
            .map_or_else(String::new, |hard| {
                told_later(&hard, person, private, crate::clock::now_us())
            })
    }

    /// What a line of `words` is to the lamp's care, over what its writer `marked`: whether they say
    /// that a person might harm themselves, whoever they were said to, and whether the line belongs
    /// to a care turn, by them or by asking who to call soon after such words. The lamp's own line
    /// heard back is neither, whoever marked it: a writer that only hears can't know whose it was.
    pub(crate) fn care_of(&self, words: &str, marked: pai_care::Heard) -> pai_care::Heard {
        let now = Instant::now();
        // Read first: the voice may have told since that it said its line.
        let _ = self.senses.care();
        let back = (self.senses.care_said())
            .is_some_and(|(line, at)| pai_care::heard_back(&line, at, words, now));
        if back || self.place.own_line_heard(words, now) {
            return pai_care::Heard::default();
        }
        let own = self.place.of_words(words, now);
        pai_care::Heard {
            harm: marked.harm || own.harm,
            turn: marked.turn || own.turn,
        }
    }

    /// `line`, which belongs to a care turn, is answered from now: the line with a place to turn is
    /// owed.
    pub(crate) fn care_turn(&self, line: &Line) {
        let now = Instant::now();
        self.place
            .mark(now, self.place.asked_again(&line.words, now));
        // The lamp's own words that it is still here are no words of theirs.
        if !line.is_note() {
            self.keep_hard(line);
        }
    }

    /// The line with a place to turn, and who says it: the voice's word, or with no voice the
    /// mind's own, which its answer ends with.
    pub(crate) fn place_told(&self) -> VoiceCare {
        self.senses.care().unwrap_or_else(|| {
            let now = Instant::now();
            VoiceCare {
                line: self.place.line(),
                follows: self.place.owes(now),
                said: self.place.said_lately(now),
                at_us: crate::clock::now_us(),
            }
        })
    }

    /// The line with a place to turn that an answer ends with now: none while the voice says it, or
    /// when none is owed.
    pub(crate) fn place_owed(&self) -> Option<String> {
        let voice = self.senses.care().is_some();
        (!voice).then(|| self.place.owed_line(Instant::now()))?
    }

    /// The line with a place to turn goes out at the end of an answer: heard back, it is the
    /// lamp's own.
    pub(crate) fn place_begins(&self, line: &str) {
        self.place.begins(line);
    }

    /// The answer that ended with `line` is over, heard `whole` or not: then it is owed still.
    pub(crate) fn place_ended(&self, line: &str, whole: bool) {
        let now = Instant::now();
        match whole {
            true => self.place.said(line, now),
            false => self.place.ended(now),
        }
    }
}

/// The instruction, and the note beside a line: `caught`, the voice's check caught its words;
/// `in_its_turn`, the answer goes out in the voice's own turn. The stream's `talk` has
/// none, and the voice says its line after none of those: the model gives it.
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
