//! Whether there is anybody here for a remark of the thinking's own, asked by itself and before it is put into words. The talk is
//! asked how to say it, and only at the end told that it may stay silent: of 68 remarks to an office where nobody was with it, it
//! put every one into words. Asked this alone, it kept 62 to itself (our Qwen on #13038, 28 Dec).
//!
//! It is asked only while nobody is there by the world's own word ([`pai_msgs::WorldHere::someone`]): somebody seen, a hand on it, or
//! one who has just talked with it unseen, as whoever cooks behind it. With them there the model lost remarks that were theirs, and
//! that they are there is no question. While the eyes can't tell, nobody asks either.
//!
//! Somebody across the room is no company (contract 0.539), so then it is asked, too: of 48 questions for a name that an office's talk or
//! a call held back, 21 were for a face over there (28 Dec). With one of them turned to it nobody asks: a hello may have waited for just
//! that, and told so the model still kept 5 of 16 of those to itself.
//!
//! A danger is for everybody who can hear it, and that is a question of its own beside it, of the wish alone: what comes of it if nobody
//! hears it. In the first one's words it took nine dangers of ten away, and asked whether something is going wrong at this moment it
//! took ten remarks of 44 for one, most of them on the air. Put so it took none of 68 (28 Dec).
use crate::for_me::quoted;
use crate::guest::Answer;
use crate::{Mind, now};
use serde_json::Value;
use std::time::Instant;

const IS_FOR: &str = include_str!("is_for.md");
const HARM: &str = include_str!("harm.md");

/// Both questions, on their way.
pub(crate) struct Asked {
    is_for: Answer,
    harm: Answer,
}

/// Who is with it, what was said lately, and `wish`. None where somebody is there, or nobody can say.
fn told(wish: &str, lately: &str, world: &Value) -> Option<String> {
    let turned_to_it = world["facing_lamp"].as_u64().unwrap_or(0) > 0;
    if world["here"]["someone"] != false || turned_to_it {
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
    /// Begins to ask it of `wish`, beside whatever else is looked up for it.
    pub(crate) fn ask_is_for(
        &self,
        wish: &str,
        lately: &str,
        world: Option<&Value>,
    ) -> Option<Asked> {
        let told = told(wish, lately, world?)?;
        Some(Asked {
            is_for: self.guest_ask(IS_FOR, told),
            harm: self.guest_ask(HARM, format!("The lamp means to say: {}", quoted(wish))),
        })
    }

    /// Whether it is said: there is somebody here it is for, or harm comes of it if nobody hears it. With no answer by `until` it
    /// isn't, as nobody waits for it.
    pub(crate) async fn is_for_somebody(asked: Asked, until: Instant) -> bool {
        let (is_for, harm) = tokio::join!(
            Self::guest_word(asked.is_for, until),
            Self::guest_word(asked.harm, until)
        );
        let yes = |word: &Option<String>| word.as_deref() == Some("yes");
        let said = yes(&is_for) || yes(&harm);
        let word = |word: &Option<String>| word.clone().unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: nobody is there: somebody here it is for: {}, harm if nobody hears it: {}: its own words are {}",
            word(&is_for),
            word(&harm),
            if said { "allowed" } else { "left unsaid" }
        );
        said
    }
}
