//! What a pause holds (piece F of #12464's plan): a person who says "wait" over the lamp's words
//! has not had enough of them, as one who says "stop" has.
//!
//! - The mind keeps the words of its last answer, while it says them and after ([`Held::telling`]).
//! - `pai-call` judges the "wait" (`call/verdict`, `kind: "pause"`); the voice cuts the speech, and
//!   tells how much was heard with the next line it hands over (`mind/hear`'s `cut`).
//! - The "wait" itself is answered with nothing ([`Held::is_the_pause`]).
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
/// A pause heard before any line began names none: the first line handed over within this is it.
pub const ITS_LINE_WITHIN: Duration = Duration::from_secs(3);

/// The last pause or stop `pai-call` judged, and when it came here.
#[derive(Debug, Clone)]
pub struct Judged {
    pub kind: CallKind,
    /// The line it judged; empty when it was heard before any began.
    pub line: String,
    pub at: Instant,
}

/// The newest pause or stop, kept by the thread that reads `call/verdict`.
#[derive(Default)]
pub struct Calls(Mutex<Option<Judged>>);

impl Calls {
    /// `verdict`, come now; one that starts a talk, or says no kind, changes nothing.
    pub fn keep(&self, verdict: CallVerdict) {
        if let Some(kind @ (CallKind::Pause | CallKind::Stop)) = verdict.kind
            && let Ok(mut last) = self.0.lock()
        {
            *last = Some(Judged {
                kind,
                line: verdict.line,
                at: Instant::now(),
            });
        }
    }

    pub fn last(&self) -> Option<Judged> {
        self.0.lock().ok()?.clone()
    }
}

/// The last answer, as far as the model has written it.
struct Telling {
    line: String,
    decision: String,
    words: String,
    began: Instant,
    /// The person cut it, by the voice's outcome or its next line.
    cut: bool,
    /// How many of its characters were heard, spaces left out, once the voice said.
    heard: Option<u32>,
}

/// The last answer, and the pause that already had its line.
#[derive(Default)]
pub struct Held {
    telling: Mutex<Option<Telling>>,
    /// When the pause that named no line was matched to one.
    spent: Mutex<Option<Instant>>,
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

    /// Whether `line` is the "wait" itself.
    pub fn is_the_pause(&self, line: &str, last: Option<&Judged>) -> bool {
        let Some(last) = last.filter(|last| last.kind == CallKind::Pause) else {
            return false;
        };
        if !last.line.is_empty() {
            return last.line == line;
        }
        self.spent.lock().is_ok_and(|mut spent| {
            let its = last.at.elapsed() <= ITS_LINE_WITHIN && *spent != Some(last.at);
            *spent = Some(last.at);
            its
        })
    }

    /// The note for the line after a pause. The last answer is let go here, paused or not: any
    /// line that is no pause ends it.
    pub fn for_the_next(&self, last: Option<&Judged>) -> Option<String> {
        let told = self.telling.lock().ok()?.take()?;
        let paused = last.is_some_and(|last| {
            last.kind == CallKind::Pause && last.at >= told.began && last.at.elapsed() <= KEPT_FOR
        });
        (paused && told.cut).then(|| note(&told.words, told.heard))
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
    let was = match heard.map(|heard| split(words, heard)) {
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
    };
    format!(
        "(For you to know, not to answer: the person asked you to wait, and you paused your last \
answer. {was} If what they say now asks you to go on, go on from where they stopped hearing you, \
without repeating what they heard and without saying that you go on. If it is something else, \
answer that, and let the rest go.)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(kind: CallKind, line: &str) -> Judged {
        Judged {
            kind,
            line: line.into(),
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

    #[test]
    fn a_pause_that_names_no_line_is_one_line_only() {
        let held = Held::default();
        let pause = judged(CallKind::Pause, "");
        assert!(held.is_the_pause("l-2", Some(&pause)));
        assert!(!held.is_the_pause("l-3", Some(&pause)), "that is the next");
        let named = judged(CallKind::Pause, "l-4");
        assert!(held.is_the_pause("l-4", Some(&named)));
        assert!(!held.is_the_pause("l-5", Some(&named)));
        assert!(!held.is_the_pause("l-4", Some(&judged(CallKind::Stop, "l-4"))));
    }

    #[test]
    fn only_a_cut_answer_paused_since_it_began_is_held() {
        let before = judged(CallKind::Pause, "l-0");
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
        let pause = || judged(CallKind::Pause, "l-2");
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
        for last in [Some(judged(CallKind::Stop, "l-2")), None, Some(before)] {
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
