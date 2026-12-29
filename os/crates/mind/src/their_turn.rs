//! Something new of the lamp's own while it waits for somebody's answer ([`crate::asked_first::Waits`]): "Piano or
//! guitar?", and eight seconds later what is in the blue box. The wording, told that it waits, never kept one back (0 of
//! 12), and one question for all of it kept back the hint for the riddle too (core-loop-m2's counts on #13006, 27 Dec).
//! So three small ones of the thinking's wish, beside its wording and beside whether somebody may be hurt
//! ([`crate::asked_before`]):
//!
//! - Does it belong to what is open: a hint, the question once more, whether they still want to?
//! - Must it be said now?
//! - Do they still mean to answer? What it waits for ends with an answer alone, and who shrugs a riddle off would have a
//!   lamp that says nothing of its own any more. Asked only once the talk is over (`conversation_open`): while the lamp still
//!   listens for them it is their turn, and asked then, the model gave up on 12 of 20 after some ten seconds (28 Dec).
//!
//! Any of them that lets it out does so, and a danger waits for none of them. With one unanswered and no other that lets it
//! out it waits, as beside others' talk ([`crate::guest`]). Its finished words are asked about
//! once too, whether somebody may be hurt: "mention the pan" is no danger yet, "The pan is on fire!" is one (Reviewer 1, 27 Dec).
use crate::Mind;
use crate::asked_before::Warning;
use crate::clock;
use crate::guest::Answer;
use crate::moment::{MARGIN, quiet};
use serde_json::Value;
use std::time::Instant;

/// Is it about the matter that is open?
const BELONGS: &str = include_str!("turn-belongs.md");
/// Would it be too late in a minute?
const NOW: &str = include_str!("turn-now.md");
/// Do they still mean to answer?
const STILL: &str = include_str!("turn-still.md");

/// The three, asked while the lamp finds its words.
pub(crate) struct Asked {
    /// What it waits for, as the questions are told it, and the wish they are asked of.
    open: String,
    wish: String,
    belongs: Answer,
    now: Answer,
    /// None while the talk is open: then they do.
    still: Option<Answer>,
}

impl Mind {
    /// Asks them of `wish`. None when it waits for nobody's answer, or for that of somebody who isn't here.
    pub(crate) fn check_their_turn(
        &self,
        wish: Option<&str>,
        world: Option<&Value>,
    ) -> Option<Asked> {
        let wish = wish?;
        let open = self.waits_for.open_since(clock::now_us())?;
        let wish = wish.split_whitespace().collect::<Vec<_>>().join(" ");
        let means = format!("{open}\nIt means to say: {wish}");
        let listens = world.is_some_and(|world| world["conversation_open"] == true);
        Some(Asked {
            belongs: self.guest_ask(BELONGS, means.clone()),
            now: self.guest_ask(NOW, means),
            still: (!listens).then(|| self.guest_ask(STILL, open.clone())),
            open,
            wish,
        })
    }

    /// Why it is kept back, by `until`; none where it may be said.
    pub(crate) async fn is_their_turn(
        asked: Option<Asked>,
        until: Instant,
    ) -> Option<&'static str> {
        let Asked {
            belongs,
            now,
            still,
            ..
        } = asked?;
        let (belongs, now, still) = tokio::join!(
            Self::guest_word(belongs, until),
            Self::guest_word(now, until),
            async {
                match still {
                    Some(still) => Self::guest_word(still, until).await,
                    None => Some("yes".to_owned()),
                }
            }
        );
        let why = match (belongs.as_deref(), now.as_deref(), still.as_deref()) {
            (Some("yes"), ..) | (_, Some("yes"), _) | (.., Some("no")) => None,
            (Some("no"), Some("no"), Some("yes")) => Some(quiet::THEIR_TURN),
            _ => Some(quiet::MODEL),
        };
        let told = |word: Option<String>| word.unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: it waits for their answer: its own words belong to it: {}, can't wait: {}, they still mean to answer: {}: {}",
            told(belongs),
            told(now),
            told(still),
            why.unwrap_or("allowed")
        );
        why
    }

    /// A warning if `words`, its finished ones, tell of a danger that the wish of `open` didn't: `(open, wish)`.
    ///
    /// Beside the three and not behind them: one of them that is late took the time of this one with it, and "The pan is on
    /// fire!" was kept back. And waited for whatever they say: let out by them alone it was a remark that somebody can talk
    /// over, and no warning (Rooms A and Customize, 27 Dec).
    /// Without an answer it goes out as the three say, in time for the voice.
    pub(crate) async fn hurts_in_their_turn(
        &self,
        open: Option<(String, String)>,
        words: &str,
        until: Instant,
    ) -> Result<(), Warning> {
        if let Some((open, wish)) = open
            && words != wish
        {
            let until = until.checked_sub(MARGIN).unwrap_or(until);
            self.may_be_hurt(&open, words, until).await?;
        }
        Ok(())
    }
}

impl Asked {
    /// What it waits for, and the wish.
    pub(crate) fn of(&self) -> (String, String) {
        (self.open.clone(), self.wish.clone())
    }
}
