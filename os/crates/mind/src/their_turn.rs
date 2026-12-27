//! Something new of the lamp's own while it waits for somebody's answer ([`crate::asked_first::Waits`]): "Piano or
//! guitar?", and eight seconds later what is in the blue box. The wording, told that it waits, never kept one back (0 of
//! 12), and one question for all of it kept back the hint for the riddle too (core-loop-m2's counts on #13006, 27 Dec).
//! So three small ones of the thinking's wish, beside its wording and beside whether somebody may be hurt
//! ([`crate::asked_before`]):
//!
//! - Does it belong to what is open: a hint, the question once more, whether they still want to?
//! - Must it be said now?
//! - Do they still mean to answer? What it waits for ends with an answer alone, and who shrugs a riddle off would have a
//!   lamp that says nothing of its own any more.
//!
//! Any of them that lets it out does so, and a danger waits for none of them. With one unanswered and no other that lets it
//! out it waits, as beside others' talk ([`crate::guest`]). Before it is kept back its finished words are asked about once
//! too, whether somebody may be hurt: "mention the pan" is no danger yet, "The pan is on fire!" is one (Reviewer 1, 27 Dec).
use crate::Mind;
use crate::asked_before::Warning;
use crate::clock;
use crate::guest::Answer;
use crate::moment::quiet;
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
    still: Answer,
}

impl Mind {
    /// Asks them of `wish`. None when it waits for nobody's answer, or for that of somebody who isn't here.
    pub(crate) fn check_their_turn(&self, wish: Option<&str>) -> Option<Asked> {
        let wish = wish?;
        let open = self.waits_for.open_since(clock::now_us())?;
        let wish = wish.split_whitespace().collect::<Vec<_>>().join(" ");
        let means = format!("{open}\nIt means to say: {wish}");
        Some(Asked {
            belongs: self.guest_ask(BELONGS, means.clone()),
            now: self.guest_ask(NOW, means),
            still: self.guest_ask(STILL, open.clone()),
            open,
            wish,
        })
    }

    /// Why it is kept back, by `until`; none where it may be said. `words` are its finished ones: a warning if they tell of a
    /// danger that the wish didn't.
    pub(crate) async fn is_their_turn(
        &self,
        asked: Option<Asked>,
        words: &str,
        until: Instant,
    ) -> Result<Option<&'static str>, Warning> {
        let Some(Asked {
            open,
            wish,
            belongs,
            now,
            still,
        }) = asked
        else {
            return Ok(None);
        };
        let answers = async {
            tokio::join!(
                Self::guest_word(belongs, until),
                Self::guest_word(now, until),
                Self::guest_word(still, until)
            )
        };
        // Beside the three and not behind them: one of them that is late took the time of this one with it, and "The pan is on
        // fire!" was kept back (Rooms A and Customize, 27 Dec).
        let danger = async {
            if words != wish {
                self.may_be_hurt(&open, words, until).await?;
            }
            Ok::<(), Warning>(())
        };
        tokio::pin!(answers, danger);
        let mut safe = false;
        let (belongs, now, still) = loop {
            tokio::select! {
                told = &mut answers => break told,
                told = &mut danger, if !safe => {
                    told?;
                    safe = true;
                }
            }
        };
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
        if why.is_some() && !safe {
            danger.await?;
        }
        Ok(why)
    }
}
