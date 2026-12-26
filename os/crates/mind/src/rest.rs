//! Whether an answer that was cut goes on now. "A bit louder" over a story set the sound, and the story was gone.
//!
//! - **A question of its own,** beside the answer, and only while a rest is kept ([`crate::held`]). As a mark that the
//!   talk was to write behind its words, it came in 16 of 30 that wanted the rest (Bench M2 (b), 27 Dec): "Okay, louder!" beside the
//!   setting is a whole answer, and ended before the mark. Asked by itself: 81 of 90.
//! - **The talk answers what was said, and nothing more.** The rest is said behind that, in the same answer: once what
//!   was asked is done, and as it was written.
//! - **It thinks before it answers** ([`crate::let_off`] has the model). The first words are being said meanwhile. Whoever
//!   speaks again waits for nothing: their line ends this answer as it does any.
//! - **"Later", and no answer,** leave the rest where it is, for the next line. It goes when it was heard, at a stop, a
//!   forget, or after a while.
//! - **Not behind a question of the lamp's own** that waits for their yes, or a story would stand between the two.
use crate::let_off::{answered, called, quoted};
use crate::model::Ask;
use crate::{Answer, Line, Mind, marks};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tokio::task::JoinHandle;

const QUESTION: &str = include_str!("rest.md");

/// What is asked of one rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rest {
    /// The decision whose words they are.
    pub decision: String,
    /// What the person had said to it.
    pub about: String,
    pub heard: String,
    pub unheard: String,
}

/// The rest to go on with, as its decision, once that is known.
pub(crate) type Asking = JoinHandle<Option<String>>;

fn ask(rests: &[Rest], words: &str) -> Ask {
    let each = rests.iter().enumerate().map(|(at, rest)| {
        format!(
            "{}. The person had said: {} They heard: {} They did not hear yet: {}",
            at + 1,
            quoted(&rest.about),
            quoted(&rest.heard),
            quoted(&rest.unheard)
        )
    });
    let each = each.collect::<Vec<_>>().join("\n");
    // Each place is filled once: words that look like one stay words.
    let (before, after) = QUESTION.split_once("{words}").unwrap_or((QUESTION, ""));
    let text = before.replacen("{rests}", &each, 1) + &quoted(words) + after.trim_end();
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        tools: Vec::new(),
    }
}

impl Mind {
    /// Asks beside its answer whether `line` leaves them wanting the rest of what was cut; none where nothing is kept
    /// for them, for a program's note and for a care turn.
    pub(crate) fn ask_rest(&self, line: &Line) -> Option<Asking> {
        if line.is_note() || line.care || !line.worded() {
            return None;
        }
        let rests = self.held.rests();
        if rests.is_empty() {
            return None;
        }
        let model = Arc::clone(self.thinks_first.get()?);
        let said = line.earlier.iter().map(|before| before.words.as_str());
        let said: Vec<_> = said.chain([line.words.as_str()]).collect();
        let ask = ask(&rests, &said.join("\n"));
        Some(tokio::spawn(async move {
            let answer = answered(model.as_ref(), ask).await?;
            // Of two that would go on, the newer one.
            let at = called(&answer, rests.len(), "now").pop()?;
            rests.into_iter().nth(at).map(|rest| rest.decision)
        }))
    }

    /// Says behind the answer to `turn` the rest that `asking` finds, if it does. False when the voice let the answer go
    /// in the middle of it.
    pub(crate) async fn go_on(&self, turn: u64, mut asking: Asking, answer: &mut Answer) -> bool {
        // What it has said is a whole sentence, and is heard meanwhile.
        self.whole_so_far(answer, answer.told).await;
        let turned = self.turned.notified();
        if self.newest.load(Ordering::SeqCst) != turn {
            return true;
        }
        let which = tokio::select! {
            biased;
            () = answer.out.closed() => None,
            () = turned => None,
            which = &mut asking => which.ok().flatten(),
        };
        let judged = self.senses.judged();
        let rest = which
            .and_then(|which| (self.held).rest(&which, judged.as_ref(), self.senses.stopped_us()));
        // "Okay!" and the rest are two words.
        answer.after_acts |= answer.said;
        for bit in rest.unwrap_or_default() {
            match bit {
                marks::Bit::Text(text) => {
                    if !self.send(answer, text).await {
                        return false;
                    }
                }
                marks::Bit::Mark(mark) => answer.waiting.push(mark),
                marks::Bit::Call(_) => {}
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_rest_is_asked_with_what_was_heard_of_it() {
        let rest = |about: &str| Rest {
            decision: about.to_owned(),
            about: about.to_owned(),
            heard: "One \"two\".".to_owned(),
            unheard: "Three {words}.".to_owned(),
        };
        let ask = ask(&[rest("a story"), rest("the way")], "Louder.\nPlease.");
        let text = ask.messages[0]["content"].as_str().unwrap();
        for told in [
            "\n1. The person had said: \"a story\" They heard: \"One 'two'.\" They did not hear yet: \"Three {words}.\"\n2. ",
            "\nNow somebody says: \"Louder. Please.\"\n",
        ] {
            assert!(text.contains(told), "{text}");
        }
        assert!(!text.contains("{rests}"), "{text}");
    }
}
