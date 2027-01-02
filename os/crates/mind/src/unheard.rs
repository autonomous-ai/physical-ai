//! They want not to be heard: "Stop listening for a while, this is private". The mind puts the lamp to sleep then by
//! itself, and what it says comes after.
//!
//! Left to the talk, it said "Okay. Ears shut." and called nothing: 11 of 20 such wishes ended with the lamp awake and
//! saying that it doesn't hear, with other words for the function in 2 and 2, and told that its ears are open in 6
//! (`deepseek-flash`, 28 Dec). So the person's words are asked about, beside the talk, and not what the lamp says to them.
//!
//! **Two questions, the second only behind a yes.** One alone either loses wishes or puts the lamp to sleep on "Give me fifteen
//! seconds.", which set a timer on the test lamp and shut its ears as well, and on 28 of 80 ordinary sentences made up to be hard (2 Jan, #13470). So the
//! first ([`QUESTION`]) lets nearly no wish go by, and the second ([`SURE`]) tells it from a wish for silence, for time or for later.
//! Yes to both: it sleeps. **Yes to the first alone is a doubt:** nothing is done, and the look back at the answer is told of it, with the
//! whole talk before it ([`DOUBT`]). Of 116 wishes 103 sleep, 11 are a doubt and 2 are lost; of 160 ordinary sentences
//! 9, 21 and 130, most of the 9 a wish for later ("when my sister comes at six"; our Qwen, print 4776). No single page did both;
//! shown examples, or asked to say first what they want, it says yes to nearly everything.
//!
//! Nobody waits for it. A yes before the talk's first word goes first: the act is asked, the answer begun meanwhile is
//! let go, and the talk is told what was done ([`Mind::unheard_first`]). A yes that comes later puts the lamp to sleep once
//! that answer is over, whatever it said. With no answer to the question nothing is done, as before.
//!
//! The wish is on record before the first word is out ([`crate::aloud::ToSleep`]): what they say meanwhile, "no, stay
//! awake", counts as after any wish to sleep.

use crate::model::{A_WORD, Ask, Call, Model, Piece};
use crate::{Line, Mind, PROMISED_WITHIN, acts, for_me};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

/// Whether they want the lamp not to hear them from now on, filled with their words.
const QUESTION: &str = include_str!("unheard.md");
/// The same where that was a yes: said to the lamp, about its own ears, and for now?
const SURE: &str = include_str!("unheard_sure.md");

/// What the look back at the answer is told where nobody can tell.
const DOUBT: &str = " By their words it may be that they don't want you to hear them from now on. It isn't sure, and your \
ears are open. If that is what they mean, or you have just told them that you don't hear them, call go_to_sleep now. If they want \
silence, some time, or it at a later moment, leave your ears as they are.";

/// The same where the questions had no answer in time. "I won't listen in here any more" was said then, and its ears stayed open, as
/// the look back found nothing left to do (the lamp, 2 Jan, #13470).
const OPEN: &str = " Your ears are open. If you have just told them that you don't hear them, call go_to_sleep now.";

/// What a look back is told where somebody has woken the lamp since it was last sent to sleep: what they asked of it before still
/// stands, it says there, and the last of that was the sleep.
const WOKEN: &str = " You slept as somebody asked, and have been woken since: that wish is over, and doesn't stand any more.";

/// What a look back is told of the lamp's ears: whether it was `woken` since its last sleep, and what the questions came to.
pub(crate) fn of_its_ears(woken: bool, wants: Option<Wants>) -> String {
    let now = match wants {
        Some(Wants::Doubt) => DOUBT,
        Some(Wants::Unknown) => OPEN,
        Some(Wants::Yes | Wants::No) | None => "",
    };
    format!("{}{now}", if woken { WOKEN } else { "" })
}

/// What those questions came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wants {
    Yes,
    No,
    /// A yes to the first question alone.
    Doubt,
    /// No answer, or not in time.
    Unknown,
}

/// Nothing until the questions are over.
pub(crate) type Told = watch::Receiver<Option<Wants>>;

/// What they have come to by now. Nobody waits for it.
pub(crate) fn by_now(told: &Told) -> Option<Wants> {
    *told.borrow()
}

/// That question on its way. Dropped, it is closed at the model too.
pub(crate) struct Asking {
    /// The words it is asked of.
    words: String,
    task: tokio::task::AbortHandle,
    wants: Told,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Asking {
    /// Whether they want it, once the question is over: where nobody can tell, no.
    pub(crate) fn over(&self) -> Option<bool> {
        // Looked at first: gone without a word is no.
        let gone = self.wants.has_changed().is_err();
        let wants = self.wants.borrow().map(|wants| wants == Wants::Yes);
        wants.or_else(|| gone.then_some(false))
    }

    /// The same question for somebody else who waits for it.
    pub(crate) fn told(&self) -> Told {
        self.wants.clone()
    }

    async fn wanted(&mut self) -> bool {
        let over = self.wants.wait_for(Option::is_some).await;
        over.is_ok_and(|wants| *wants == Some(Wants::Yes))
    }
}

/// `question` of `they`, a person's words.
fn ask((question, what): (&str, &'static str), they: &str) -> Ask {
    let words = they.trim().replace('"', "'").replace(['\n', '\r'], " ");
    let text = (question.trim_end()).replacen("{they}", &format!("\"{words}\""), 1);
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
    .of(what, A_WORD)
}

const WHAT: &str = "whether they want not to be heard";
const WHAT_SURE: &str = "whether they surely want not to be heard";

/// Whether an ask is the first question.
pub fn is_asked(ask: &Ask) -> bool {
    ask.what == WHAT
}

/// Whether an ask is the second.
pub fn is_asked_surely(ask: &Ask) -> bool {
    ask.what == WHAT_SURE
}

/// What `model` says to one of them. No other is asked: nobody has counted what another would say.
async fn says_yes(model: &dyn Model, ask: Ask) -> Option<bool> {
    let word = for_me::one_word(model, ask).await.ok()?;
    match word.to_ascii_lowercase().as_str() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// What both come to, if they are answered in time.
async fn wants(model: Arc<dyn Model>, they: String) -> Wants {
    let by = tokio::time::Instant::now() + PROMISED_WITHIN;
    let first = says_yes(model.as_ref(), ask((QUESTION, WHAT), &they));
    match tokio::time::timeout_at(by, first).await.ok().flatten() {
        Some(true) => {}
        Some(false) => return Wants::No,
        None => return Wants::Unknown,
    }
    let sure = says_yes(model.as_ref(), ask((SURE, WHAT_SURE), &they));
    match tokio::time::timeout_at(by, sure).await.ok().flatten() {
        Some(true) => Wants::Yes,
        // With no answer to the second nobody knows more than that it may be so.
        Some(false) | None => Wants::Doubt,
    }
}

/// The id of the mind's own call for `line`.
pub(crate) fn call_of(line: &str) -> String {
    format!("{line}-unheard")
}

impl Mind {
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
        if line.is_note() || line.care || !line.worded() {
            return None;
        }
        let words = line.said().theirs().words();
        if let Some(asked) = asked.filter(|asked| crate::aloud::same_words(&asked.words, &words)) {
            return Some(asked);
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let (says, wanted) = watch::channel(None);
        let (id, they) = (line.line.clone(), words.clone());
        let task = tokio::spawn(async move {
            let began = std::time::Instant::now();
            let wants = wants(model, they).await;
            eprintln!(
                "pai-mind: line {id}: they want not to be heard: {}, known after {} ms",
                match wants {
                    Wants::Yes => "yes",
                    Wants::No => "no",
                    Wants::Doubt => "it may be",
                    Wants::Unknown => "nobody can tell",
                },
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
        let mut asking = self.unheard_asked(first.unheard.take(), line)?;
        answer.may_be_unheard = Some(asking.told());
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
        if self.speaking_aloud() {
            let (call, ask) = (Self::unheard_call(line), format!("{}-unheard", answer.id));
            self.may_sleep(crate::aloud::ToSleep::if_wanted(line, call, ask, asking));
        }
        None
    }
}
