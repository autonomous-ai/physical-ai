//! They want not to be heard: "Stop listening for a while, this is private". The mind puts the lamp to sleep then by
//! itself, and what it says comes after.
//!
//! Left to the talk, it said "Okay. Ears shut." and called nothing: 11 of 20 such wishes ended with the lamp awake and
//! saying that it doesn't hear, with other words for the function in 2 and 2, and told that its ears are open in 6
//! (`deepseek-flash`, 28 Dec). So the person's words are asked about, beside the talk, and not what the lamp says to them.
//! That question found 34 of 34 wishes and took none of 44 other lines for one, Vietnamese among both (our Qwen, the
//! same day).
//!
//! Nobody waits for it. A yes before the talk's first word goes first: the act is asked, and the answer begun meanwhile is
//! let go ([`Mind::unheard_first`]). A yes that comes later breaks that answer off: 13 of 34 such answers asked them something
//! and fell asleep, or never said how to wake it ([`Mind::good_night_late`]). Either way they hear one line, the same each
//! time ([`GOOD_NIGHT`]), at once. The ears shut at its end. What else they asked in the same
//! breath is answered apart from it ([`crate::same_breath`]).
//! No answer is held back for the question: in a tenth of them the first sound comes 0.36 s after the first word, and
//! the question takes longer (29 Dec). With no answer to the question nothing is done, as before.
//!
//! Only a wish the talk would keep from now on waits for the answer: nobody hears that. "While they're on that call I don't
//! listen" would stand when the lamp is awake again. With a no, or none in time, it is kept.
//!
//! The wish is on record before the first word is out ([`crate::aloud::ToSleep`]): what they say meanwhile, "no, stay
//! awake", counts as after any wish to sleep.

use crate::model::{A_WORD, Ask, Call, Model, Piece};
use crate::{Line, Mind, PROMISED_WITHIN, acts, for_me};
use pai_msgs::word_for_word::in_language;
use serde_json::json;
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

/// Whether they want the lamp not to hear them from now on, filled with their words.
const QUESTION: &str = include_str!("unheard.md");

/// That question on its way. Dropped, it is closed at the model too.
pub(crate) struct Asking {
    /// The words it is asked of.
    words: String,
    task: tokio::task::AbortHandle,
    /// Nothing until it is over. Then whether they want it, or that nobody can tell.
    wants: watch::Receiver<Option<Option<bool>>>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Asking {
    /// Whether they want it, once the question is over: where nobody can tell, no.
    pub(crate) fn over(&self) -> Option<bool> {
        match self.wants.has_changed() {
            // Whoever asked is gone without a word.
            Err(_) => Some(self.wants.borrow().flatten().unwrap_or(false)),
            Ok(_) => self.wants.borrow().map(|wants| wants.unwrap_or(false)),
        }
    }

    /// The same question for somebody else who waits for it.
    pub(crate) fn told(&self) -> watch::Receiver<Option<Option<bool>>> {
        self.wants.clone()
    }

    async fn wanted(&mut self) -> bool {
        let over = self.wants.wait_for(Option::is_some).await;
        over.is_ok_and(|wants| wants.flatten().unwrap_or(false))
    }
}

/// The question of `they`, a person's words.
fn ask(they: &str) -> Ask {
    let words = they.trim().replace('"', "'").replace(['\n', '\r'], " ");
    let text = (QUESTION.trim_end()).replacen("{they}", &format!("\"{words}\""), 1);
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
    .of(WHAT, A_WORD)
}

/// What the lamp says once that is done, in their language ([`pai_msgs::word_for_word`]): `pai-speak` has its sound ready.
pub(crate) const GOOD_NIGHT: &str =
    "I'll sleep now and only listen for my name; say it, and I'm awake.";

/// What they hear where the talk fails at that: true where nothing of it was done, where a part was, and for who asked for
/// nothing else (the Lead, 29 Dec). Their next answer is told the same ([`crate::same_breath`]). Its sound is ready too.
const NOT_DONE: &str = "I may not have done everything you just asked. Call me, and I'll tell you.";

/// What the talk is told then: it answers what else they asked, apart from that ([`crate::same_breath`]).
pub(crate) const SAID: &str = "You have told them good night: \"{said}\" With that you are asleep, and they know how to wake you. Your voice and your volume \
    stay as they are. If they asked for something else in the same breath, that is still open: call it, or answer it in one short sentence. \
    What you couldn't do without asking them isn't done: tell them so, and that they call you for it. If they asked for nothing \
    else, call nothing_else.";

/// The fact beside whatever a function gives back then.
pub(crate) const ASLEEP: &str = "you are asleep and hear no answer: they can't tell you now what is missing. Without it this isn't done: say \
    that, and that they call you for it.";

const WHAT: &str = "whether they want not to be heard";

/// Whether an ask is that question.
pub fn is_asked(ask: &Ask) -> bool {
    ask.what == WHAT
}

/// What `model` says, if it answers in time. No other is asked: nobody has counted what another would say.
async fn wants(model: Arc<dyn Model>, ask: Ask) -> Option<bool> {
    let word = for_me::one_word(model.as_ref(), ask);
    match tokio::time::timeout(PROMISED_WITHIN, word).await {
        Ok(Ok(word)) if word.eq_ignore_ascii_case("yes") => Some(true),
        Ok(Ok(word)) if word.eq_ignore_ascii_case("no") => Some(false),
        _ => None,
    }
}

/// The id of the mind's own call for `line`.
pub(crate) fn call_of(line: &str) -> String {
    format!("{line}-unheard")
}

impl Mind {
    /// [`GOOD_NIGHT`] in the language `line` was spoken in, where its reader told it: in a home with two it reads each in both.
    /// Else in the lamp's own.
    pub(crate) fn good_night(&self, line: &str) -> String {
        in_language(GOOD_NIGHT, &self.spoken_in(line)).into_owned()
    }

    /// [`NOT_DONE`] in the same language.
    pub(crate) fn broke_off(&self, line: &str) -> String {
        in_language(NOT_DONE, &self.spoken_in(line)).into_owned()
    }

    fn spoken_in(&self, line: &str) -> String {
        let theirs = (self.senses.heard_line(line)).and_then(|heard| heard.language);
        theirs.unwrap_or_else(|| self.senses.place().1)
    }

    /// The mind's own call for `line`.
    fn unheard_call(line: &Line) -> Call {
        Call {
            id: call_of(&line.line),
            name: acts::GO_TO_SLEEP.to_owned(),
            args: json!({}),
        }
    }

    /// Asks whether `line` wants the lamp not to hear them: `asked` already of the same words, or asked now. None for a
    /// program's note, words in need, and a mind with nobody to ask.
    pub(crate) fn unheard_asked(&self, asked: Option<Asking>, line: &Line) -> Option<Asking> {
        if line.is_note() || line.care || !line.worded() || self.says_good_night(&line.line) {
            return None;
        }
        let words = line.said().theirs().words();
        if let Some(asked) = asked.filter(|asked| crate::aloud::same_words(&asked.words, &words)) {
            return Some(asked);
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let (says, wanted) = watch::channel(None);
        let (id, ask) = (line.line.clone(), ask(&words));
        let task = tokio::spawn(async move {
            let began = std::time::Instant::now();
            let wants = wants(model, ask).await;
            eprintln!(
                "pai-mind: line {id}: they want not to be heard: {}, known after {} ms",
                wants.map_or("nobody can tell", |yes| if yes { "yes" } else { "no" }),
                began.elapsed().as_millis()
            );
            let _ = says.send(Some(wants));
        });
        Some(Asking {
            words,
            task: task.abort_handle(),
            wants: wanted,
        })
    }

    /// Sees to a yes that comes once the answer of `turn` to `line` has begun.
    fn watch_for_late_yes(
        &self,
        turn: u64,
        line: Line,
        mut told: watch::Receiver<Option<Option<bool>>>,
    ) {
        let Some(mind) = self.me.upgrade() else {
            return;
        };
        tokio::spawn(async move {
            let wants = (told.wait_for(Option::is_some).await)
                .is_ok_and(|wants| wants.flatten() == Some(true));
            if wants {
                mind.good_night_late(turn, line).await;
            }
        });
    }

    /// Before anything is said to `line`, in `turn`: the mind's own call where a yes comes before the talk's first word.
    /// Its answer, `begun` or asked for now, is let go then. Whoever is first decides: the talk is made to wait for nothing.
    pub(crate) async fn unheard_first(
        &self,
        (turn, line): (u64, &Line),
        first: &mut crate::begun::Asking,
        begun: &mut Option<mpsc::Receiver<Piece>>,
        answer: &mut crate::Answer,
    ) -> Option<Call> {
        let offered = |tool: &serde_json::Value| tool["function"]["name"] == acts::GO_TO_SLEEP;
        if !first.first.ask.tools.iter().any(offered) {
            return None;
        }
        // Its answer had begun before the yes, and is let go: this one says it.
        if self.good_night_begins(&line.line) {
            *begun = None;
            return Some(Self::unheard_call(line));
        }
        let mut asking = self.unheard_asked(first.unheard.take(), line)?;
        let mut pieces = begun
            .take()
            .unwrap_or_else(|| (self.model).ask_telling(first.first.ask.clone(), first.by.taken()));
        let turned = self.turned.notified();
        let mut came = None;
        let wanted = self.newest.load(std::sync::atomic::Ordering::SeqCst) == turn
            && tokio::select! {
                biased;
                () = answer.out.closed() => false,
                () = turned => false,
                wanted = asking.wanted() => wanted,
                piece = pieces.recv() => {
                    came = Some(piece);
                    false
                }
            };
        if wanted {
            eprintln!(
                "pai-mind: line {}: not to be heard, known before the talk's first word",
                line.line
            );
            return Some(Self::unheard_call(line));
        }
        *begun = Some(crate::begun::after(came.flatten(), pieces));
        // Only an answer said here is known to be over, as with the talk's own call.
        if self.speaking_aloud()
            && let Ok(mut to_sleep) = self.to_sleep.lock()
            && to_sleep.as_ref().is_none_or(|sleep| sleep.unwanted())
        {
            let (call, ask) = (Self::unheard_call(line), format!("{}-unheard", answer.id));
            let told = asking.told();
            *to_sleep = Some(crate::aloud::ToSleep::if_wanted(line, call, ask, asking));
            self.watch_for_late_yes(turn, line.clone(), told);
        }
        None
    }
}
