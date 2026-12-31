//! Whether there is anybody here for a remark of the thinking's own, asked by itself and before it is put into words. The talk is
//! asked how to say it, and only at the end told that it may stay silent: of 68 remarks to an office where nobody was with it, it
//! put every one into words. Asked this alone, it kept 62 to itself (our Qwen on #13038, 28 Dec).
//!
//! It is asked only while nobody is there by the world's own word ([`now::nobody_there`]): somebody seen, a hand on it, or
//! one who has just talked with it unseen, as whoever cooks behind it. With them there the model lost remarks that were theirs, and
//! that they are there is no question. While the eyes can't tell, nobody asks either. Until 31 December it went by the visit, which is
//! held for a minute after they go: a guessing game began for a man who had left the hallway 4 s before (#13270).
//!
//! A danger is for everybody who can hear it, and that is a question of its own beside it, of the wish alone: what comes of it if nobody
//! hears it. In the first one's words it took nine dangers of ten away, and asked whether something is going wrong at this moment it
//! took ten remarks of 44 for one, most of them on the air. Put so it took none of 68 (28 Dec).
use crate::guest::{Answer, means_to_say};
use crate::moment::quiet;
use crate::{Mind, now};
use serde_json::Value;
use std::time::Instant;

const IS_FOR: &str = include_str!("is_for.md");
const HARM: &str = include_str!("harm.md");

/// The questions, on their way.
pub(crate) struct Asked {
    is_for: Answer,
    harm: Answer,
    /// Its eyes saw that somebody will be hurt: whether the wish tells of that ([`crate::that_danger`]).
    that: Option<Answer>,
}

/// Who is with it, what was said lately, and `wish`. None where somebody is there, or nobody can say.
fn told(wish: &str, lately: &str, world: &Value) -> Option<String> {
    // Somebody in view is in view, also across the room, where they haven't come to the lamp (contract 0.539).
    if !now::nobody_there(world) || world["people_in_view"].as_u64().unwrap_or(0) > 0 {
        return None;
    }
    let with = now::nobody_with_it(world);
    let with = if with.is_empty() { "nobody\n" } else { &with };
    let said: Vec<&str> = lately
        .lines()
        .filter(|line| line.contains(" said"))
        .collect();
    let said = match said.is_empty() {
        true => "- nothing".to_owned(),
        false => said.join("\n"),
    };
    Some(format!(
        "Who is with it:\n{with}What was said lately, oldest first:\n{said}\nIt wishes to say: {}",
        wish.trim()
    ))
}

impl Mind {
    /// Begins to ask it of `wish`, beside whatever else is looked up for it. `hurts`: what its eyes said of who will be hurt.
    pub(crate) fn ask_is_for(
        &self,
        wish: &str,
        hurts: Option<&str>,
        lately: &str,
        world: Option<&Value>,
    ) -> Option<Asked> {
        let told = told(wish, lately, world?)?;
        Some(Asked {
            is_for: self.guest_ask(IS_FOR, told),
            harm: self.guest_ask(HARM, means_to_say(wish)),
            that: hurts.map(|hurts| self.ask_that_danger(hurts, wish)),
        })
    }

    /// Why it isn't said, if it isn't: nobody is here it is for, and no harm comes of it if nobody hears it. With no answer by `until` it
    /// isn't either, as nobody waits for it, and that is told as what it is: nobody has said then that nobody is here.
    /// Did its eyes see that somebody will be hurt, it is said when it tells of that, and when nobody can tell whether it does: a word to an
    /// empty room costs less than a fire nobody is told of. Clearly not of that, for nobody and of no harm, it is over (`no_danger`).
    /// Beside why: whether it tells of that danger, where that has an answer.
    pub(crate) async fn is_for_nobody(
        asked: Asked,
        until: Instant,
    ) -> (Option<&'static str>, Option<bool>) {
        let Asked { is_for, harm, that } = asked;
        let that = async {
            match that {
                Some(that) => Some(Self::guest_word(that, until).await),
                None => None,
            }
        };
        let (is_for, harm, that) = tokio::join!(
            Self::guest_word(is_for, until),
            Self::guest_word(harm, until),
            that
        );
        let that = that.map(|that| that.map(|that| that == "yes"));
        let why = match (is_for.as_deref(), harm.as_deref(), that) {
            (Some("yes"), ..) | (_, Some("yes"), _) | (.., Some(None | Some(true))) => None,
            (Some("no"), Some("no"), Some(Some(false))) => Some(quiet::NO_DANGER),
            (Some("no"), Some("no"), None) => Some(quiet::NOBODY),
            _ => Some(quiet::NO_VERDICT),
        };
        let word = |word: &Option<String>| word.clone().unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: nobody is there: somebody here it is for: {}, harm if nobody hears it: {}: its own words are {}",
            word(&is_for),
            word(&harm),
            if why.is_none() {
                "allowed"
            } else {
                "left unsaid"
            }
        );
        (why, that.flatten())
    }
}
