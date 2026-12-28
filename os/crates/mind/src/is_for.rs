//! Whether there is anybody here for a remark of the thinking's own, asked by itself and before it is put into words. The talk is
//! asked how to say it, and only at the end told that it may stay silent: of 68 remarks to an office where nobody was with it, it
//! put every one into words. Asked this alone, it kept 62 to itself (our Qwen on #13038, 28 Dec).
//!
//! It is asked only while nobody is there by the world's own word ([`pai_msgs::WorldHere::someone`]): somebody seen, a hand on it, or
//! one who has just talked with it unseen, as whoever cooks behind it. With them there the model lost remarks that were theirs, and
//! that they are there is no question. While the eyes can't tell, nobody asks either.
//!
//! A danger is for everybody who can hear it, and this question doesn't see that: with it in its own words it said no to nine dangers of
//! ten. It wants a question of its own beside it, which isn't here yet.
use crate::guest::Answer;
use crate::{Mind, now};
use serde_json::Value;
use std::time::Instant;

const IS_FOR: &str = include_str!("is_for.md");

/// Who is with it, what was said lately, and `wish`. None where somebody is there, or nobody can say.
fn told(wish: &str, lately: &str, world: &Value) -> Option<String> {
    // Somebody in view is in view, also across the room, where they haven't come to the lamp (contract 0.539).
    if world["here"]["someone"] != false || world["people_in_view"].as_u64().unwrap_or(0) > 0 {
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
    ) -> Option<Answer> {
        let told = told(wish, lately, world?)?;
        Some(self.guest_ask(IS_FOR, told))
    }

    /// Whether it is said. With no answer by `until` it isn't, as nobody waits for it.
    pub(crate) async fn is_for_somebody(asked: Answer, until: Instant) -> bool {
        let word = Self::guest_word(asked, until).await;
        let said = word.as_deref() == Some("yes");
        eprintln!(
            "pai-mind: nobody is there: somebody here it is for: {}: its own words are {}",
            word.as_deref().unwrap_or("not known"),
            if said { "allowed" } else { "left unsaid" }
        );
        said
    }
}
