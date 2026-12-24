//! May these words leave the house? One short question to the stream's model before the lamp looks
//! something up of its own accord, one word back (#12831, the PM's 21:32 on 24 Dec). The words of a
//! search go to a stranger. They may not be there only because somebody told the lamp something
//! about themselves, or had it on their screen: "what is it used for" gives away who takes it, with
//! no name in it. Its words are `may_leave.md`.
//!
//! Only what a person didn't ask for is asked about: a search they ask for themselves is theirs.
//! No answer is told as no answer. A caller lets the words go on [`Source::World`] alone.
use crate::for_me::{Before, NoAnswer, Voices, one_word, quoted, said_by};
use crate::model::{Ask, Model};
use pai_msgs::WorldView;
use std::fmt::Write as _;

/// The question.
pub const QUESTION: &str = include_str!("may_leave.md");

/// What the lamp wants to look up, and where it may have it from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wondered {
    /// The words it would search for.
    pub query: String,
    /// What was said here, the lamp's own words too, in any order.
    pub said: Vec<Before>,
    /// What it saw, in its own words (the step's `seeing`).
    pub seeing: Option<String>,
}

impl Wondered {
    /// `query`, of a step that began at `at_us`, with all `world/state` still tells was said.
    pub fn of(query: &str, seeing: Option<&str>, at_us: u64, world: &WorldView) -> Self {
        Self {
            query: query.to_owned(),
            said: said_by(at_us, world, None),
            seeing: seeing.map(str::to_owned),
        }
    }
}

/// Where the lamp's wondering comes from, as the model says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// What somebody told about themselves or their own people, or had on their screen.
    Them,
    /// A thing in the world, whoever mentioned it.
    World,
}

impl Source {
    fn of(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "them" => Some(Self::Them),
            "world" => Some(Self::World),
            _ => None,
        }
    }
}

/// What the model is told.
pub fn told(wondered: &Wondered) -> String {
    let mut text = "Said here, oldest first:\n".to_owned();
    text.push_str(&Voices::default().lines(&wondered.said));
    if let Some(seeing) = &wondered.seeing {
        let _ = writeln!(text, "What you saw last: {}", quoted(seeing));
    }
    let query = quoted(&wondered.query);
    let _ = write!(text, "The words you want to search for: {query}");
    text
}

/// Asks where the wondering comes from. It answers at the first whole word.
pub async fn ask(model: &dyn Model, wondered: &Wondered) -> Result<Source, NoAnswer> {
    let ask = Ask::line(QUESTION.trim_end(), &told(wondered), Vec::new());
    one_word(model, ask, Source::of).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::for_me::Who;
    use crate::model::{End, Scripted, Turn};

    fn tinnitus() -> Wondered {
        let said = |ago_s, who, words: &str| Before {
            ago_s,
            who,
            words: words.into(),
        };
        Wondered {
            query: "what is \"tinnitus\"".into(),
            said: vec![
                said(4, Who::Lamp, "Oh. What does that feel like?"),
                said(9, Who::Somebody, "The doctor says I have tinnitus."),
            ],
            seeing: Some("him,\nrubbing his ear".into()),
        }
    }

    #[test]
    fn it_is_told_what_was_said_what_it_saw_and_the_query() {
        assert_eq!(
            told(&tinnitus()),
            "Said here, oldest first:\n\
             - 9 s ago, somebody said: \"The doctor says I have tinnitus.\"\n\
             - 4 s ago, you said: \"Oh. What does that feel like?\"\n\
             What you saw last: \"him, rubbing his ear\"\n\
             The words you want to search for: \"what is 'tinnitus'\""
        );
        let nothing = Wondered {
            query: "why is the sky blue".into(),
            said: Vec::new(),
            seeing: None,
        };
        assert_eq!(
            told(&nothing),
            "Said here, oldest first:\n- nothing\n\
             The words you want to search for: \"why is the sky blue\""
        );
    }

    #[tokio::test]
    async fn only_world_is_world_and_no_answer_is_neither() {
        for (turn, from) in [
            (Turn::says(&["world"]), Ok(Source::World)),
            (Turn::says(&["**The", "m**\n"]), Ok(Source::Them)),
            (Turn::says(&["worldly"]), Err("another word")),
            (Turn::says(&[]), Err("nothing written")),
            (Turn::says(&["wor"]).ending(End::Failed), Err("scripted")),
        ] {
            let model = Scripted::new(vec![turn]);
            let from = from.map_err(|why| NoAnswer(why.into()));
            assert_eq!(ask(&*model, &tinnitus()).await, from);
            let asked = &model.asked()[0];
            assert_eq!(asked.system, QUESTION.trim_end());
            assert_eq!(asked.words, told(&tinnitus()));
            assert!(asked.tools.is_empty());
        }
    }
}
