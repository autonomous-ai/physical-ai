//! What a pause holds (piece F of #12464's plan): a person who says "wait" over the lamp's words
//! has not had enough of them, as one who says "stop" has.
//!
//! - The mind keeps the words of its last answer, while it says them and after ([`Held::telling`]).
//! - `pai-call` judges the "wait" (`call/verdict`, `kind: "pause"`); the voice cuts the speech, and
//!   tells how much was heard with the next line it hands over (`mind/hear`'s `cut`).
//! - The "wait" itself is answered with nothing, and so is a "stop" `pai-call` heard, however its
//!   words were written ([`Held::asks_for_quiet`]).
//! - The next line is given what was heard and what was not, once ([`Held::for_the_next`]), and the
//!   model decides: go on with it, or turn to the new thing. No word list decides that here.
//!
//! A program's note is said in between and lets nothing go: what it came over is kept beside it
//! ([`Telling::over`]) for the person's next line.
//!
//! A stop after the pause lets it go, and so does [`KEPT_FOR`]. The words stay in this process: on
//! no topic, and in no log.
use pai_msgs::{CallKind, CallVerdict, CutHeard};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The longest a paused answer is kept to be gone on with.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);
/// One heard before any line began names none: the first line handed over within this is it.
/// `pai-call` takes a line for its own as long after (`HEARD_BEFORE_WORDS_US`): one came after 1.94 s.
pub const ITS_LINE_WITHIN: Duration = Duration::from_secs(3);

/// How long after a line that cut the lamp's words came its verdict may still be on its way:
/// `pai-call` judges it from the same final words the voice hands over, and nothing orders the
/// two. Nothing is said or done for such a line before this. The model is asked meanwhile, and its
/// first words mostly take longer.
pub const JUDGED_WITHIN: Duration = Duration::from_millis(300);

/// The last pause or stop `pai-call` judged, and when it came here.
#[derive(Debug, Clone)]
pub struct Judged {
    pub kind: CallKind,
    /// The line it judged; empty when it was heard before any began.
    pub line: String,
    pub at: Instant,
    /// The line's words then said it asks something after all: it is answered.
    pub reopened: bool,
}

/// The newest pause or stop, kept by the thread that reads `call/verdict`.
#[derive(Default)]
pub struct Calls(Mutex<Option<Judged>>);

impl Calls {
    /// `verdict`, come now. The newest for a line stands: one that calls the line a pause or a
    /// stop was judged on opens it again.
    pub fn keep(&self, verdict: CallVerdict) {
        let Ok(mut last) = self.0.lock() else {
            return;
        };
        if let Some(kind @ (CallKind::Pause | CallKind::Stop)) = verdict.kind {
            *last = Some(Judged {
                kind,
                line: verdict.line,
                at: Instant::now(),
                reopened: false,
            });
        } else if verdict.called.open
            && let Some(last) = last.as_mut()
        {
            last.reopened |= last.line.is_empty() || last.line == verdict.line;
        }
    }

    pub fn last(&self) -> Option<Judged> {
        self.0.lock().ok()?.clone()
    }
}

/// The last answer, as far as the model has written it.
#[derive(Clone)]
pub struct Telling {
    line: String,
    decision: String,
    words: String,
    began: Instant,
    /// The person cut it, by the voice's outcome or its next line.
    cut: bool,
    /// How many of its characters were heard, spaces left out, once the voice said.
    heard: Option<u32>,
    /// Whether it words a program's note, which nobody said.
    note: bool,
    /// The person's answer a note's words came after: still held, as a note ends nothing.
    over: Option<Box<Telling>>,
}

/// The last answer, and the pause or stop that already had its line.
#[derive(Default)]
pub struct Held {
    telling: Mutex<Option<Telling>>,
    /// The one that named no line, once it was matched to one.
    spent: Mutex<Option<Instant>>,
}

impl Held {
    /// `text` of the answer to `line` goes out now; `note` when that line is a program's note.
    pub fn telling(&self, line: &str, decision: &str, text: &str, note: bool) {
        let Ok(mut telling) = self.telling.lock() else {
            return;
        };
        match telling.as_mut() {
            Some(told) if told.decision == decision => told.words.push_str(text),
            _ => {
                let over = telling.take().filter(|_| note).and_then(|last| {
                    if last.note {
                        last.over
                    } else {
                        Some(Box::new(last))
                    }
                });
                *telling = Some(Telling {
                    line: line.to_owned(),
                    decision: decision.to_owned(),
                    words: text.to_owned(),
                    began: Instant::now(),
                    cut: false,
                    heard: None,
                    note,
                    over,
                });
            }
        }
    }

    /// What is known of a cut by now: the decision whose words the person cut, and what the voice
    /// says was heard of an answer.
    pub fn cut(&self, decision: Option<&str>, heard: Option<&CutHeard>) {
        let Ok(mut telling) = self.telling.lock() else {
            return;
        };
        let mut next = telling.as_mut();
        while let Some(told) = next {
            told.cut |= decision == Some(told.decision.as_str());
            if let Some(heard) = heard.filter(|heard| heard.line == told.line) {
                told.cut = true;
                told.heard = Some(heard.heard);
            }
            next = told.over.as_deref_mut();
        }
    }

    /// Whether `line` is itself the "wait" or the "stop", which kind it is.
    pub fn asks_for_quiet(&self, line: &str, last: Option<&Judged>) -> Option<CallKind> {
        let last = last.filter(|last| !last.reopened)?;
        self.is_its_line(line, last).then_some(last.kind)
    }

    /// As [`Held::asks_for_quiet`], for a line already being answered: only a verdict that names it.
    /// One that names none may be of the person's next words, over this very answer.
    pub fn asks_after_all(line: &str, last: Option<&Judged>) -> Option<CallKind> {
        last.filter(|last| !last.reopened && last.line == line)
            .map(|last| last.kind)
    }

    /// The last answer as it is held now, to be put back by [`Held::put_back`].
    pub fn now(&self) -> Option<Telling> {
        self.telling.lock().ok()?.clone()
    }

    /// The line being answered was the "wait" after all: what it let go is held again.
    pub fn put_back(&self, before: Option<Telling>) {
        if let Ok(mut telling) = self.telling.lock() {
            *telling = before;
        }
    }

    fn is_its_line(&self, line: &str, last: &Judged) -> bool {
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
    /// line of a person's that is no pause ends it, and what a program's note came after with it.
    pub fn for_the_next(&self, last: Option<&Judged>) -> Option<String> {
        let mut next = self.telling.lock().ok()?.take();
        while let Some(told) = next {
            let paused = last.is_some_and(|last| {
                last.kind == CallKind::Pause
                    && last.at >= told.began
                    && last.at.elapsed() <= KEPT_FOR
            });
            if paused && told.cut {
                return Some(note(&told.words, told.heard));
            }
            next = told.over.map(|over| *over);
        }
        None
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
        "(For you to know: the person asked you to wait while you were speaking, so you paused. \
{was} What they say now may ask for the rest, or be about something new.)"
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
            reopened: false,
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
        let quiet = |line: &str, last: &Judged| held.asks_for_quiet(line, Some(last));
        assert_eq!(quiet("l-2", &pause), Some(CallKind::Pause));
        assert_eq!(quiet("l-3", &pause), None, "that is the next");
        // A line that cut its words is handed over once its words are in.
        let ago = |ms| Judged {
            at: Instant::now()
                .checked_sub(Duration::from_millis(ms))
                .expect("up that long"),
            ..judged(CallKind::Pause, "")
        };
        assert_eq!(quiet("l-3", &ago(2_500)), Some(CallKind::Pause));
        assert_eq!(quiet("l-3", &ago(3_500)), None);
        for kind in [CallKind::Pause, CallKind::Stop] {
            let named = judged(kind, "l-4");
            assert_eq!(quiet("l-4", &named), Some(kind));
            assert_eq!(quiet("l-5", &named), None);
        }
        assert_eq!(held.asks_for_quiet("l-4", None), None);
    }

    /// The newest verdict for a line stands: "stop, what time is it?" is answered.
    #[test]
    fn a_line_called_after_its_stop_is_answered() {
        let verdict = |line: &str, open: bool, kind: Option<CallKind>| CallVerdict {
            line: line.into(),
            called: pai_msgs::Called {
                open,
                why: open.then_some(pai_msgs::CalledWhy::Window),
            },
            score: None,
            waited_ms: 0,
            at_us: 1,
            kind,
            unsure: false,
        };
        let held = Held::default();
        for named in ["l-2", ""] {
            let calls = Calls::default();
            calls.keep(verdict(named, false, Some(CallKind::Stop)));
            calls.keep(verdict("l-2", false, None));
            assert!(!calls.last().unwrap().reopened);
            calls.keep(verdict("l-2", true, Some(CallKind::Start)));
            assert!(calls.last().unwrap().reopened);
            assert_eq!(held.asks_for_quiet("l-2", calls.last().as_ref()), None);
        }
    }

    #[test]
    fn only_a_cut_answer_paused_since_it_began_is_held() {
        let before = judged(CallKind::Pause, "l-0");
        std::thread::sleep(Duration::from_millis(2));
        let told = || {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. ", false);
            held.telling("l-1", "d-1", "Three four.", false);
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

    /// The story paused, then two programs' notes: the story is still what the next line is given.
    /// A "wait" over a note holds the note's own words. A person's own next answer lets both go.
    #[test]
    fn a_programs_note_ends_nothing_that_is_held() {
        let cut = |line: &str| CutHeard {
            line: line.into(),
            heard: 7,
        };
        let story = || {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. Three four.", false);
            held.cut(None, Some(&cut("l-1")));
            let paused = judged(CallKind::Pause, "l-2");
            std::thread::sleep(Duration::from_millis(2));
            held.telling("n-1", "d-2", "Tea is ready.", true);
            held.telling("n-2", "d-3", "Rice is, too.", true);
            (held, paused)
        };
        let (held, paused) = story();
        let given = held.for_the_next(Some(&paused)).expect("the story");
        assert!(given.contains("not yet hear: \"Three four.\""), "{given}");
        assert!(held.for_the_next(Some(&paused)).is_none(), "once");
        // Its cut told only after the note began is still its own.
        let held = Held::default();
        held.telling("l-1", "d-1", "One two. Three four.", false);
        let paused = judged(CallKind::Pause, "l-2");
        held.telling("n-1", "d-2", "Tea is ready.", true);
        held.cut(Some("d-1"), None);
        let given = held.for_the_next(Some(&paused)).expect("the story");
        assert!(given.contains("Three four."), "{given}");
        // Paused over the second note.
        let (held, _) = story();
        held.cut(None, Some(&cut("n-2")));
        let given = held.for_the_next(Some(&judged(CallKind::Pause, "l-3")));
        let given = given.expect("the note");
        assert!(given.contains("They heard: \"Rice is,\""), "{given}");
        // Answered since.
        let (held, paused) = story();
        held.telling("l-4", "d-4", "It's ten.", false);
        assert!(held.for_the_next(Some(&paused)).is_none());
    }
}
