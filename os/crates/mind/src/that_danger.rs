//! Whether the lamp tells of the very danger its eyes have just seen, which its wish brings along ([`pai_msgs::MindTalk::HURTS`]).
//!
//! That danger goes with everything one thought wishes to say, so somebody has to tell which of it is the warning. Two questions did, by
//! the words alone, whether they are of a danger and whether somebody may be hurt: a fever and a cough passed for one, 4 of 40 into a call
//! and 5 of 40 into an empty room (print 4620 on #13270, 31 December). Told of the danger beside the words, the same questions took nearly
//! all else for it. Here it is what the words are held against, one question in place of the two: all of 102 warnings and all of 20 in other
//! words had a yes, and of 160 others 4, three of them small worries (prints 4624 and 4625).
use crate::for_me::quoted;
use crate::guest::Answer;
use crate::{Mind, moment::quiet};
use std::time::Instant;

const THAT_DANGER: &str = include_str!("that_danger.md");

impl Mind {
    /// Begins to ask it of `words`, a wish or what the lamp is about to say. `hurts`: what its eyes said.
    pub(crate) fn ask_that_danger(&self, hurts: &str, words: &str) -> Answer {
        let asked = format!("{hurts}\nThe lamp means to say: {}", quoted(words));
        self.guest_ask(THAT_DANGER, asked)
    }

    /// None without an answer by `until`. After a no the words are a remark like any other of its own, and all that is asked of those is
    /// asked of them.
    pub(crate) async fn is_that_danger(
        &self,
        hurts: &str,
        words: &str,
        until: Instant,
    ) -> Option<bool> {
        let word = Self::guest_word(self.ask_that_danger(hurts, words), until).await;
        eprintln!(
            "pai-mind: its eyes saw a danger, and its words tell of that one: {}",
            word.as_deref().unwrap_or("not known")
        );
        word.map(|word| word == "yes")
    }
}

/// Whether what holds the lamp's own words, if anything, gives way to them: a warning goes over what others say and over whose turn it
/// is, and with no answer whether it is one only over what nobody could tell either. What they have heard, or left open, stays unsaid.
pub(crate) fn gives_way(held: Option<&'static str>, tells: Option<bool>) -> bool {
    match held {
        None | Some(quiet::NO_VERDICT) => tells != Some(false),
        Some(quiet::OTHERS_TALK | quiet::THEIR_TURN) => tells == Some(true),
        Some(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a clear yes goes over what others say; no answer goes over no answer; what they have heard or left open stays unsaid.
    #[test]
    fn what_gives_way_to_a_warning() {
        let (yes, no) = (Some(true), Some(false));
        for (held, tells, gives) in [
            (None, yes, true),
            (None, None, true),
            (None, no, false),
            (Some(quiet::NO_VERDICT), yes, true),
            (Some(quiet::NO_VERDICT), None, true),
            (Some(quiet::NO_VERDICT), no, false),
            (Some(quiet::OTHERS_TALK), yes, true),
            (Some(quiet::OTHERS_TALK), None, false),
            (Some(quiet::THEIR_TURN), yes, true),
            (Some(quiet::THEIR_TURN), None, false),
            (Some(quiet::ASKED_BEFORE), yes, false),
            (Some(quiet::HELD), yes, false),
        ] {
            assert_eq!(gives_way(held, tells), gives, "{held:?}, {tells:?}");
        }
    }
}
