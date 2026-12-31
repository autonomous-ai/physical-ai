//! Whether there is anybody here for a remark of the thinking's own, asked by itself and before it is put into words. The talk is
//! asked how to say it, and only at the end told that it may stay silent: of 68 remarks to an office where nobody was with it, it
//! put every one into words. Asked this alone, it kept 62 to itself (our Qwen on #13038, 28 Dec).
//!
//! It is asked only while nobody is there by the world's own word ([`pai_msgs::WorldHere::someone`]): somebody seen, a hand on it, or
//! one who has just talked with it unseen, as whoever cooks behind it. With them there the model lost remarks that were theirs, and
//! that they are there is no question. While the eyes can't tell, nobody asks either.
//!
//! A danger is for everybody who can hear it, and that is a question of its own beside it, of the wish alone: what comes of it if nobody
//! hears it. In the first one's words it took nine dangers of ten away, and asked whether something is going wrong at this moment it
//! took ten remarks of 44 for one, most of them on the air. Put so it took none of 68 (28 Dec).
use crate::guest::{Answer, IN_DANGER, means_to_say};
use crate::moment::quiet;
use crate::{Mind, now};
use serde_json::Value;
use std::time::Instant;

const IS_FOR: &str = include_str!("is_for.md");
const HARM: &str = include_str!("harm.md");

/// Both questions, on their way.
pub(crate) struct Asked {
    is_for: Answer,
    harm: Answer,
    /// Its eyes saw that somebody will be hurt: whether the wish is of a danger, and whether somebody may be hurt by it.
    looks: Option<(Answer, Answer)>,
}

/// Who is with it, what was said lately, `wish`, and what its thought `saw`: whoever sat down beside it is an arm and a hand on the
/// keyboard to it, and nobody by any face (the PM on #13331, 31 Dec). None where somebody is there, or nobody can say.
fn told(wish: &str, lately: &str, world: &Value, saw: Option<&str>) -> Option<String> {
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
    let saw = saw.map(crate::guest::what_it_saw).unwrap_or_default();
    Some(format!(
        "Who is with it:\n{with}What was said lately, oldest first:\n{said}\nIt wishes to say: {}{saw}",
        wish.trim()
    ))
}

impl Mind {
    /// Begins to ask it of `wish`, beside whatever else is looked up for it. `hurts`: its eyes saw that somebody will be hurt.
    pub(crate) fn ask_is_for(
        &self,
        wish: &str,
        hurts: bool,
        lately: &str,
        world: Option<&Value>,
        saw: Option<&str>,
    ) -> Option<Asked> {
        let told = told(wish, lately, world?, saw)?;
        Some(Asked {
            is_for: self.guest_ask(IS_FOR, told),
            harm: self.guest_ask(HARM, means_to_say(wish)),
            looks: hurts.then(|| {
                (
                    self.guest_ask(IN_DANGER, means_to_say(wish)),
                    self.ask_may_be_hurt(lately, wish),
                )
            }),
        })
    }

    /// Why it isn't said, if it isn't: nobody is here it is for, and no harm comes of it if nobody hears it. With no answer by `until` it
    /// isn't either, as nobody waits for it, and that is told as what it is: nobody has said then that nobody is here.
    /// Did its eyes see that somebody will be hurt, it is said then: a word to an empty room costs less than a fire nobody is told of.
    /// Nor is one no enough for that: with a yes from both looks at a danger it is said, and only with a no from both as well it is
    /// none. All of it goes by the wish alone, which may be about something else than what the eyes saw. So our Qwen let all of 40
    /// new warnings out, 5 small worries of 40 and 3 plain remarks of 40; told of the danger beside them, 34 and 30 of such (4620, 4608 on #13270).
    pub(crate) async fn is_for_nobody(asked: Asked, until: Instant) -> Option<&'static str> {
        let (is_for, harm) = tokio::join!(
            Self::guest_word(asked.is_for, until),
            Self::guest_word(asked.harm, until)
        );
        let why = match (is_for.as_deref(), harm.as_deref(), asked.looks) {
            (Some("yes"), ..) | (_, Some("yes"), _) | (_, None, Some(_)) => None,
            (is_for, _, Some((danger, hurt))) => {
                let looks = tokio::join!(
                    Self::guest_word(danger, until),
                    Self::guest_word(hurt, until)
                );
                match (looks.0.as_deref(), looks.1.as_deref()) {
                    (Some("yes"), Some("yes")) => None,
                    (Some("no"), Some("no")) if is_for == Some("no") => Some(quiet::NO_DANGER),
                    _ => Some(quiet::NO_VERDICT),
                }
            }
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
        why
    }
}
