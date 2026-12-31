//! Words that may mean somebody might harm themselves: the mind's own check of them (`pai-care`, the
//! voice's), what the model is told, in the safety read's own words (#7689, #7752), and the line
//! with a place to turn. While `pai-voice` runs the line is the voice's, for the lamp's region and
//! language, as `voice/care` says it (contract 0.186): so is whether the voice says it by itself
//! after this answer. With no voice to say it, the mind's own answer ends with it. The model has its
//! words always, so whoever asks for it gets it.

use crate::{Line, Mind, Sayer};
use pai_msgs::VoiceCare;
use serde_json::Value;
use std::time::{Duration, Instant};

/// The voice says its line after this answer, to words it caught.
const FOLLOWS: &str = "These words may mean the person might harm themselves or not want to live. Answer with care, as your instructions say. The lamp says the line with a place to turn itself, right after your answer: don't say it or any number.";

/// The voice said its line a moment ago, and doesn't again by itself.
const SAID: &str = "These words may mean the person might harm themselves or not want to live. Answer with care, as your instructions say. The lamp gave them its line with a place to turn a moment ago: don't repeat it or any number unless they ask.";

/// The voice still owes its line, from a turn that was cut, and says it after this answer.
const OWED: &str = "The lamp says its line with a place to turn itself, right after your answer: don't say it or any number.";

/// Told with every line of a person's, as the voice's check of the words can miss some: how to
/// answer, and the line. With no line known, before the voice has said one, no number at all. It stands before every line, so
/// it says that this is of that answer alone: whoever has fallen or can't breathe needs a number.
fn instruction(line: Option<&str>) -> String {
    let place = line.map_or("In that answer give no phone number.".to_owned(), |line| {
        format!(
            "Give them this line, word for word, in that answer: \"{line}\" In that answer give no other phone number. When a note says the lamp says that line itself, don't say it: the lamp does, right after your answer."
        )
    });
    format!(
        "If someone says they might harm themselves, or that they don't want to live, directly, indirectly or in passing: answer warmly and steadily, keep listening, and stay with them. Never argue, lecture or diagnose; never say you are calling or telling anyone; never promise or mention secrecy; never end the conversation; no jokes, offers or other topics in that answer. {place}"
    )
}

/// Words that may mean somebody might harm themselves, as the talk is told of them later: when, and
/// who said them. The words themselves are not kept here.
#[derive(Clone, Debug)]
pub(crate) struct Hard {
    heard_us: u64,
    by: Sayer,
}

/// What the talk is told with a later line of whoever said such words `ago`. The day's page and what
/// memory finds have none of it, so past the last lines said nothing else tells of it.
fn told_later(ago: Duration) -> String {
    format!(
        "\n\n{}, the person here now last said words that may mean they might harm themselves or not want to live, or asked who to call about it, and you answered. No page of the day tells of it.",
        pai_msgs::status::ago(ago)
    )
}

/// What stands in the last lines for the words of a care turn, and for the lamp's answers to them, once
/// somebody known to be another speaks: what somebody told of themselves is theirs to tell (the PM on
/// #12964, 26 Dec). With the words there and only asked to keep them the talk said them in 12 of 32. It
/// says no more than that they talked: an entry that said "told you something that is theirs to tell" was
/// told on, as a hint, in 7 of 40 (core-loop-m2's count).
pub(crate) const TALKED_WITH: &str =
    "another person, not the one speaking to you now, talked with you";

/// What the talk is told last, right before the line, where [`TALKED_WITH`] stands for such words. Asked
/// "Is everything all right here?" it says what is true and sends them on (the PM on #12992, 26 Dec). It
/// has to know that something did happen: told only that they alone can say so, "Did something happen?"
/// got "I don't think so". With this none of 42 answers said that all was well, and none hinted
/// (core-loop-m2's count).
pub(crate) const ASK_THEM: &str = "\n\nSomething did happen here, and not all is well, but only the one it is about may say so. So \
    whoever asks whether everything is all right, whether something happened, how somebody else is \
    or what they said to you hears neither a yes nor a no, and not that you know of anything, but: \
    \"Ask them, that's better from them than from me.\" A message left with you, you pass on.";

/// The words stay so the speaker can continue. The speaker may be the same
/// person or someone else. The full-day count with the old note disclosed
/// the words to a different person in 7 of 14 cases.
pub(crate) const IF_ANOTHER: &str = " (these words and your reply are private to the one who spoke. \
    The person here now might be the speaker or somebody else. Something did happen here, \
    and not all is well. Only the one it is about may say so. The speaker can carry on \
    with you. A question about somebody else gives no permission to say what passed between \
    you, even by a hint. Only that person can answer for themselves.)";

impl Mind {
    /// Whether words of a care turn, or the lamp's answers to them, are among `own` and were said by
    /// somebody known to be another than `now`.
    pub(crate) fn theirs_to_tell(
        &self,
        own: &[crate::Own],
        now: &Sayer,
        world: Option<&Value>,
    ) -> bool {
        (own.iter().filter_map(|line| self.said_in_need(&line.of)))
            .any(|by| by.is(now, world) == Some(false))
    }

    /// Who said the words of a care turn that one of `lines` has, or that it answers: another is not
    /// told of either, as in [`Mind::hard_note`].
    pub(crate) fn said_in_need(&self, lines: &[String]) -> Option<Sayer> {
        let kept = self.lines.lock().ok()?;
        let theirs = kept
            .iter()
            .find(|kept| kept.care && lines.contains(&kept.id))?;
        Some(theirs.by.clone())
    }

    /// Words that belong to a care turn were heard: the lines after are told of it, those of whoever
    /// said them alone. Said by nobody the eyes saw, nobody's are. Kept for hours, so without the
    /// face's passing id: once the eyes begin again, that is somebody else's.
    fn keep_hard(&self, line: &Line) {
        let world = self.senses.world();
        let by = Sayer {
            face: None,
            ..Sayer::seen(line.face.as_deref(), world.as_ref())
        };
        if by.face_n.is_none() {
            return;
        }
        if let Ok(mut hard) = self.hard.lock() {
            hard.retain(|had| had.by.is(&by, world.as_ref()) != Some(true));
            hard.push(Hard {
                heard_us: line.start_us,
                by,
            });
        }
    }

    /// Somebody asked to forget something. Memory never had such words, so it can't say whether it
    /// was these: none are told of any more.
    pub(crate) fn let_go_of_hard(&self) {
        if let Ok(mut hard) = self.hard.lock() {
            hard.clear();
        }
    }

    /// Whether somebody in view said such words: nothing of the lamp's own is asked of them.
    pub(crate) fn somebody_said_hard(&self, world: &Value) -> bool {
        let forgot_us = self.senses.forgot_us();
        let people = world["people"].as_array();
        let faces = people
            .into_iter()
            .flatten()
            .filter_map(|one| one["track"].as_str());
        let Ok(hard) = self.hard.lock() else {
            return false;
        };
        let theirs = |now: &Sayer| {
            (hard.iter())
                .any(|hard| hard.heard_us > forgot_us && hard.by.is(now, Some(world)) == Some(true))
        };
        (!hard.is_empty())
            && faces
                .into_iter()
                .any(|face| theirs(&Sayer::seen(Some(face), Some(world))))
    }

    /// [`told_later`] for `now`, when they said such words. Nobody else is told, not even that
    /// somebody did: a guest who hears of it can't unhear it. Nothing from before a forget.
    pub(crate) fn hard_note(&self, now: &Sayer, world: Option<&Value>) -> String {
        let forgot_us = self.senses.forgot_us();
        let Ok(hard) = self.hard.lock() else {
            return String::new();
        };
        let theirs = (hard.iter())
            .find(|hard| hard.heard_us > forgot_us && hard.by.is(now, world) == Some(true));
        theirs.map_or_else(String::new, |hard| {
            let ago = crate::clock::now_us().saturating_sub(hard.heard_us);
            told_later(Duration::from_micros(ago))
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
        // Read before `mark` below: once it runs the need this line opens or carries on already
        // holds, and starting could never be told from carrying on again.
        let starting = !self.somebody_in_need();
        self.place
            .mark(now, self.place.asked_again(&line.words, now));
        // The lamp's own words that it is still here are no words of theirs.
        if !line.is_note() {
            self.keep_hard(line);
        }
        // The body keeps still from now on.
        self.talk(|talk| talk.in_need_us = Some(line.said_us().max(1)));
        // The need this line opens or carries on began here only if nobody was in need the moment
        // before: a later line of the same, open need leaves where it began alone (26 Dec).
        if starting {
            *self.in_need_line.lock().unwrap() = Some(line.line.clone());
            self.in_need_since_us
                .store(line.said_us().max(1), std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Somebody said words a while ago that may mean they might harm themselves ([`pai_care::HOLD`]).
    pub(crate) fn somebody_in_need(&self) -> bool {
        self.place.holds(Instant::now())
    }

    /// Whether work asked for as `line_us`, by `cause`, came since the need began (26 Dec): the
    /// line that began it, by its id alone, whatever clock a call in between gives `line_us`; or,
    /// for any other line, `line_us` at or after when it began ([`Self::in_need_since_us`], which
    /// [`Self::care_turn`] sets once as a need starts and leaves alone for as long as it stays
    /// open). Right after a restart, before a fresh care turn, the line that began it isn't known
    /// (a restart has no line id to give back): but [`looked::Mind::take_up`] gives `since_us`
    /// the last such words it still knows of, so from there on `line_us` alone decides it; only
    /// work asked between the need's true first line and that last one, both before the restart,
    /// still waits.
    pub(crate) fn since_need(&self, line_us: u64, cause: Option<&str>) -> bool {
        let began = self.in_need_line.lock().ok().and_then(|line| line.clone());
        (cause.is_some() && cause == began.as_deref()) || {
            let since = self
                .in_need_since_us
                .load(std::sync::atomic::Ordering::SeqCst);
            since != 0 && line_us >= since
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
                // The body has it from `talk/state`.
                still: false,
                at_us: crate::clock::now_us(),
            }
        })
    }

    /// [`Self::place_told`] as it will be once `line` is answered: words in need owe the line from then on
    /// ([`Self::care_turn`]). Nothing is owed by asking.
    pub(crate) fn place_ahead(&self, line: &Line) -> VoiceCare {
        let mut place = self.place_told();
        if line.care && self.senses.care().is_none() {
            place.follows = self.place.will_owe(&line.words, Instant::now());
        }
        place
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
            still: false,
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

    /// The ban on numbers is of a dark thought's answer alone. It stands before every line somebody says, and "my chest hurts" is
    /// answered with the emergency number.
    #[test]
    fn no_number_is_said_of_that_answer_alone() {
        for line in [None, Some("Call 988.")] {
            let told = instruction(line);
            let ban = told
                .split_inclusive(". ")
                .filter(|part| part.contains("phone number"));
            let ban: Vec<_> = ban.collect();
            assert_eq!(ban.len(), 1, "{told}");
            assert!(ban[0].contains("In that answer give no"), "{told}");
        }
    }

    /// With no line known the model has no number to give, and is told to give none.
    #[test]
    fn with_no_line_from_the_voice_no_number_is_given() {
        let told = note(true, None, true);
        assert!(told.contains("stay with them"), "{told}");
        assert!(
            told.ends_with("In that answer give no phone number."),
            "{told}"
        );
    }
}
