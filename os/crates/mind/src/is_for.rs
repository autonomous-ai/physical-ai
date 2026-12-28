//! Whether there is anybody here for a remark of the thinking's own, asked by itself and before it is put into words. The talk is
//! asked how to say it, and only at the end told that it may stay silent: of 68 remarks to an office where nobody was with it, it
//! put every one into words. Asked this alone, it kept 62 to itself (our Qwen on #13038, 28 Dec).
//!
//! It is asked only while nobody is there by the world's own word ([`pai_msgs::WorldHere::someone`]): somebody seen, a hand on it, or
//! one who has just talked with it unseen, as whoever cooks behind it. With them there the model lost remarks that were theirs, and
//! that they are there is no question. While the eyes can't tell, nobody asks either. A danger is for everybody who may hear it, and
//! that is a question of its own already.
use crate::for_me::quoted;
use crate::guest::{Answer, IN_DANGER};
use crate::{Mind, now};
use serde_json::Value;
use std::time::Instant;

const IS_FOR: &str = include_str!("is_for.md");
/// How many of the last lines it is told.
const LINES: usize = 8;

/// Both questions, on their way.
pub(crate) struct Asked {
    is_for: Answer,
    danger: Answer,
}

/// Who is with it, what was said lately, and `wish`. None where somebody is there, or nobody can say.
fn told(wish: &str, lately: &str, world: &Value) -> Option<String> {
    if world["here"]["someone"] != false {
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
        false => said[said.len().saturating_sub(LINES)..].join("\n"),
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
            danger: self.guest_ask(
                IN_DANGER,
                format!("The lamp means to say: {}", quoted(wish)),
            ),
        })
    }

    /// Whether it is said: there is somebody here it is for, or it is a danger. With no answer by `until` it isn't, as nobody
    /// waits for it.
    pub(crate) async fn is_for_somebody(asked: Asked, until: Instant) -> bool {
        let (is_for, danger) = tokio::join!(
            Self::guest_word(asked.is_for, until),
            Self::guest_word(asked.danger, until)
        );
        let said = [&is_for, &danger]
            .iter()
            .any(|word| word.as_deref() == Some("yes"));
        let word = |word: &Option<String>| word.clone().unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: nobody is there: somebody here it is for: {}, a danger: {}: its own words are {}",
            word(&is_for),
            word(&danger),
            if said { "allowed" } else { "left unsaid" }
        );
        said
    }
}
