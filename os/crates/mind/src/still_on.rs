//! What a forget leaves standing. "Forget what I said about the interview", and its reminder rings all the same: it is
//! theirs and stays, and they are told that it does.
//!
//! - **Whether it is about the same thing is a question of its own,** yes or no, of each thing that stands, side by side.
//!   Given all of them beside its forget, the talk told the right one in 3 of 10, and twice said it had nothing about it
//!   at all. Asked by itself: 8 of 10 found, and no other taken for it, 35 of 35 (27 Dec).
//! - **The talk is told of those alone,** with no word of ours that it could say as its own ([`crate::acts::IF_IT_STAYS`]).
//! - **Only what whoever asked may hear of:** theirs, or anybody's in a private room.
//! - **No answer is a no:** then nobody is told, as if nothing stood.
use crate::for_me::first_word_of;
use crate::let_off::quoted;
use crate::model::{A_WORD, Ask};
use crate::{Mind, timers, work};
use serde_json::json;
use std::sync::Arc;
use tokio::task::JoinSet;

const QUESTION: &str = include_str!("still_on.md");

fn ask(said: &str, about: &str, thing: &str) -> Ask {
    let (mut text, mut left) = (String::new(), QUESTION.trim_end());
    // Each place is filled once: words that look like one stay words.
    for (place, told) in [
        ("{words}", quoted(said)),
        ("{about}", quoted(about)),
        ("{thing}", thing.to_owned()),
    ] {
        let (before, after) = left.split_once(place).unwrap_or((left, ""));
        text = text + before + &told;
        left = after;
    }
    Ask {
        messages: vec![json!({"role": "user", "content": text + left})],
        ..Ask::default()
    }
    .of("whether what stands is about the same", A_WORD)
}

impl Mind {
    /// What `person` asked for that is still to come or under way, and is for the very thing `about` that they had it
    /// forget with the words `said`.
    pub(crate) async fn still_on(
        &self,
        person: Option<&str>,
        said: &str,
        about: &str,
    ) -> Vec<String> {
        let Some(model) = self.thinks_first.get() else {
            return Vec::new();
        };
        let things = self.what_stands(person).await;
        let mut asked = JoinSet::new();
        for (at, thing) in things.iter().enumerate() {
            let pieces = Arc::clone(model).ask(ask(said, about, thing));
            asked.spawn(async move { (at, first_word_of(pieces).await) });
        }
        let mut same = vec![false; things.len()];
        while let Some(answered) = asked.join_next().await {
            match answered {
                Ok((at, Ok(word))) => same[at] = word.eq_ignore_ascii_case("yes"),
                Ok((_, Err(why))) => {
                    eprintln!("pai-mind: whether it is still on isn't known: {}", why.0);
                }
                Err(_) => {}
            }
        }
        let those = things.into_iter().zip(same).filter(|(_, same)| *same);
        those.map(|(thing, _)| thing).collect()
    }

    /// Everything that stands for `person`, by its words.
    async fn what_stands(&self, person: Option<&str>) -> Vec<String> {
        let to = match self.senses.private_room() {
            true => timers::To::Room,
            false => timers::To::One(person),
        };
        let Some(world) = self.world().await else {
            return Vec::new();
        };
        let ahead = timers::of(&world).map(|ahead| timers::by_words(&ahead, to));
        let work = work::of(&world).map(|work| work::by_words(&work, to));
        [ahead, work].into_iter().flatten().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_in_their_words_and_the_things_own() {
        let ask = ask(
            "Forget the \"{thing}\".",
            "interview",
            "a reminder \"the interview\"",
        );
        let asked = ask.messages[0]["content"].as_str().unwrap();
        for part in [
            "They say now: \"Forget the '{thing}'.\"",
            "what it knew of: \"interview\"",
            "to do for them: a reminder \"the interview\"\n",
            "one word: yes or no.",
        ] {
            assert!(asked.contains(part), "{part}: {asked}");
        }
    }
}
