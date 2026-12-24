//! What a pause holds (piece F of #12464's plan): a person who says "wait" over the lamp's words
//! has not had enough of them, as one who says "stop" has.
//!
//! - The mind keeps the words of its last answer, while it says them and after ([`Held::telling`]).
//! - `pai-call` judges the "wait" (`call/verdict`, `kind: "pause"`); the voice cuts the speech, and
//!   tells how much was heard with the next line it hands over (`mind/hear`'s `cut`).
//! - The "wait" itself never comes here, nor does a "stop": the voice hands over only a line
//!   `pai-call` settled as called (contract 0.114).
//! - The next line is given what was heard and what was not, once ([`Held::for_the_next`]), and the
//!   model decides: go on with it, or turn to the new thing. No word list decides that here.
//!
//! A stop after the pause lets it go, and so does [`KEPT_FOR`]. The words stay in this process: on
//! no topic, and in no log.
use pai_msgs::{CallKind, CallVerdict, CutHeard};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The longest a paused answer is kept to be gone on with.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);
/// The last pause or stop `pai-call` judged, and when it came here.
#[derive(Debug, Clone)]
pub struct Judged {
    pub kind: CallKind,
    pub at: Instant,
}

/// The newest pause or stop, kept by the thread that reads `call/verdict`.
#[derive(Default)]
pub struct Calls(Mutex<Option<Judged>>);

impl Calls {
    /// `verdict`, come now. A settled one repeats what was said before it, so it is passed over.
    pub fn keep(&self, verdict: &CallVerdict) {
        if verdict.settled {
            return;
        }
        if let Some(kind @ (CallKind::Pause | CallKind::Stop)) = verdict.kind
            && let Ok(mut last) = self.0.lock()
        {
            *last = Some(Judged {
                kind,
                at: Instant::now(),
            });
        }
    }

    pub fn last(&self) -> Option<Judged> {
        self.0.lock().ok()?.clone()
    }
}

/// The last answer, as far as the model has written it.
pub struct Telling {
    line: String,
    decision: String,
    words: String,
    began: Instant,
    /// The person cut it, by the voice's outcome or its next line.
    cut: bool,
    /// How many of its characters were heard, spaces left out, once the voice said.
    heard: Option<u32>,
}

/// The last answer.
#[derive(Default)]
pub struct Held {
    telling: Mutex<Option<Telling>>,
}

impl Held {
    /// `text` of the answer to `line` goes out now.
    pub fn telling(&self, line: &str, decision: &str, text: &str) {
        let Ok(mut telling) = self.telling.lock() else {
            return;
        };
        match telling.as_mut() {
            Some(told) if told.decision == decision => told.words.push_str(text),
            _ => {
                *telling = Some(Telling {
                    line: line.to_owned(),
                    decision: decision.to_owned(),
                    words: text.to_owned(),
                    began: Instant::now(),
                    cut: false,
                    heard: None,
                });
            }
        }
    }

    /// What is known of a cut by now: the decision whose words the person cut, and what the voice
    /// says was heard of an answer.
    pub fn cut(&self, decision: Option<&str>, heard: Option<&CutHeard>) {
        if let Ok(mut telling) = self.telling.lock()
            && let Some(told) = telling.as_mut()
        {
            told.cut |= decision == Some(told.decision.as_str());
            if let Some(heard) = heard.filter(|heard| heard.line == told.line) {
                told.cut = true;
                told.heard = Some(heard.heard);
            }
        }
    }

    /// What the model is asked when a sound cut the last answer and no words came of it: what was
    /// heard, what was not, and the choice, which is the model's. The answer stays held after a
    /// quiet, for the next such sound. None when that answer is not the one held.
    pub fn for_no_words(&self, cut: &CutHeard) -> Option<String> {
        let telling = self.telling.lock().ok()?;
        let told = telling.as_ref().filter(|told| told.line == cut.line)?;
        Some(no_words(&told.words, cut.heard))
    }

    /// The note for the line after a pause, or after an answer nobody heard. The last answer is let
    /// go here, paused or not: any line that is no pause ends it.
    pub fn for_the_next(&self, last: Option<&Judged>) -> Option<String> {
        let told = self.telling.lock().ok()?.take()?;
        let paused = last.is_some_and(|last| {
            last.kind == CallKind::Pause && last.at >= told.began && last.at.elapsed() <= KEPT_FOR
        });
        if paused && told.cut {
            return Some(note(&told.words, told.heard));
        }
        // Stopped, they want no more of it.
        let stopped = last.is_some_and(|last| last.kind == CallKind::Stop && last.at >= told.began);
        (told.cut && told.heard == Some(0) && !stopped).then(|| unheard(&told.words))
    }
}

/// `words` where their first `heard` characters end, spaces left out.
fn split(words: &str, heard: u32) -> (&str, &str) {
    let mut left = heard;
    for (at, c) in words.char_indices() {
        if c.is_whitespace() {
            continue;
        }
        if left == 0 {
            return (words[..at].trim(), words[at..].trim());
        }
        left -= 1;
    }
    (words.trim(), "")
}

/// What the model is told beside the line that follows a pause.
fn note(words: &str, heard: Option<u32>) -> String {
    let was = was(words, heard);
    format!(
        "(For you to know: the person asked you to wait while you were speaking, so you paused. \
{was} What they say now may ask for the rest, or be about something new.)"
    )
}

/// What the model is told of an answer the voice played nothing of, as this line came first.
fn unheard(words: &str) -> String {
    format!(
        "(For you to know: they spoke again before they heard any of your last answer, which was: \
\"{}\" What you asked for then is done or under way. If they still need to hear it, say it with this answer.)",
        words.trim()
    )
}

/// What stands in the person's place when no words came of the sound that cut the answer.
fn no_words(words: &str, heard: u32) -> String {
    let was = was(words, Some(heard));
    format!(
        "(Nobody's words: a sound cut in while you were speaking, and you stopped. More often than not \
it is only a noise in the room, or your own voice or your own moving; now and then it is a person, \
too short or unclear to make out. {was} Choose as a person would. Most would just go on from where \
they were, with the words not heard yet and nothing before them. Or ask in a few words whether they \
said something. Or, if you had said enough, write only [quiet].)"
    )
}

/// What was heard of `words`, and what was not.
fn was(words: &str, heard: Option<u32>) -> String {
    match heard.map(|heard| split(words, heard)) {
        None => format!(
            "You were saying: \"{}\" They may not have heard all of it.",
            words.trim()
        ),
        Some(("", rest)) => format!("You had just begun: \"{rest}\" They heard almost none of it."),
        Some((said, "")) => {
            format!("They heard: \"{said}\" You had more to say and had not yet put it into words.")
        }
        Some((said, rest)) => {
            format!("They heard: \"{said}\" They did not yet hear: \"{rest}\"")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(kind: CallKind) -> Judged {
        Judged {
            kind,
            at: Instant::now(),
        }
    }

    #[test]
    fn the_words_split_where_the_hearing_stopped() {
        let words = "One two. Three four.";
        assert_eq!(split(words, 7), ("One two.", "Three four."));
        assert_eq!(split(words, 0), ("", words));
        assert_eq!(split(words, 99), (words, ""));
        assert_eq!(split("Một hai. Ba.", 7), ("Một hai.", "Ba."));
    }

    /// An answer nobody heard any of is told with the next line, pause or none, once.
    #[test]
    fn an_answer_nobody_heard_is_told_with_the_next_line() {
        let held = Held::default();
        held.telling("l-1", "d-1", "It's three.");
        held.cut(
            None,
            Some(&CutHeard {
                line: "l-1".into(),
                heard: 0,
            }),
        );
        let note = held.for_the_next(None).expect("told");
        assert!(note.contains("\"It's three.\""), "{note}");
        assert!(note.contains("before they heard any"), "{note}");
        assert!(held.for_the_next(None).is_none(), "once");
        // Stopped, it is not brought up again.
        held.telling("l-1", "d-1", "It's three.");
        held.cut(
            None,
            Some(&CutHeard {
                line: "l-1".into(),
                heard: 0,
            }),
        );
        let stop = judged(CallKind::Stop);
        assert!(held.for_the_next(Some(&stop)).is_none());
    }

    /// A settled verdict says again what was heard: it is no second pause.
    #[test]
    fn a_settled_verdict_is_no_second_pause() {
        let verdict = |settled: bool| CallVerdict {
            line: "l-2".into(),
            called: pai_msgs::Called {
                open: false,
                why: None,
            },
            score: None,
            waited_ms: 0,
            at_us: 1,
            kind: Some(CallKind::Pause),
            unsure: false,
            settled,
        };
        let calls = Calls::default();
        calls.keep(&verdict(true));
        assert!(calls.last().is_none());
        calls.keep(&verdict(false));
        let first = calls.last().unwrap().at;
        calls.keep(&verdict(true));
        assert_eq!(calls.last().unwrap().at, first);
    }

    #[test]
    fn only_a_cut_answer_paused_since_it_began_is_held() {
        let before = judged(CallKind::Pause);
        std::thread::sleep(Duration::from_millis(2));
        let told = || {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. ");
            held.telling("l-1", "d-1", "Three four.");
            held
        };
        let cut = CutHeard {
            line: "l-1".into(),
            heard: 7,
        };
        let held = told();
        let pause = || judged(CallKind::Pause);
        held.cut(None, Some(&cut));
        let note = held.for_the_next(Some(&pause())).expect("held");
        assert!(note.contains("They heard: \"One two.\""), "{note}");
        assert!(note.contains("not yet hear: \"Three four.\""), "{note}");
        assert!(held.for_the_next(Some(&pause())).is_none(), "once");
        // Cut by the voice's outcome, with no word of how much was heard.
        let held = told();
        held.cut(Some("d-1"), None);
        assert!(held.for_the_next(Some(&pause())).is_some());
        // Said whole; a stop; no verdict; a pause from before it began; another answer's cut.
        assert!(told().for_the_next(Some(&pause())).is_none());
        for last in [Some(judged(CallKind::Stop)), None, Some(before)] {
            let held = told();
            held.cut(None, Some(&cut));
            assert!(held.for_the_next(last.as_ref()).is_none(), "{last:?}");
        }
        let held = told();
        held.cut(
            Some("d-0"),
            Some(&CutHeard {
                line: "l-0".into(),
                heard: 1,
            }),
        );
        assert!(held.for_the_next(Some(&pause())).is_none());
    }
}
