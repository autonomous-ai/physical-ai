//! The lamp falls asleep by itself (the product owner's rule of 23 December, for homes since the PM's word of 31 December, #13330):
//! somebody around, it is awake; nobody for fifteen minutes, it sleeps; somebody comes, calls or touches it, it wakes. No clock is in it.
//!
//! That is another sleep than the one a person sends it to, which is `pai-gate`'s: its eyes and ears stay open, or it couldn't see who comes.
//! Asleep it begins no thought and no question. Only its small look goes on, or it would miss whoever shows no face ([`crate::describe`]). `mind/state` says so (`asleep`), and `pai-world` passes it on.
//! Whoever wants it otherwise asks for it as for anything from then on (contract 0.263): what they asked is read by the model, once for each
//! list, and by no program.
use crate::stream::View;
use pai_mind::model::Ask;
use serde_json::{Value, json};
use std::time::Duration;

/// How long nobody has to have been around: the product owner's number, 23 December.
pub const NOBODY_FOR: Duration = Duration::from_secs(15 * 60);

/// What it is asked, ASKED being what they asked of it.
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/sleep.md");

/// When there was last a sign of somebody around, on the clock of `now_us`: seen, felt, or heard talking, to the lamp or not. None while
/// somebody is here, also across the room, and while nobody knows, as with the camera shut.
pub(crate) fn last_sign_us(view: &View, now_us: u64) -> Option<u64> {
    let here = &view.world["here"];
    if here["someone"] != false || view.people > 0 {
        return None;
    }
    let seen = here["last_sign_us"]
        .as_u64()
        .or(here["since_us"].as_u64())?;
    let spoke = view.world["heard"]["spoke_ms_ago"].as_u64();
    let spoke = spoke.map(|ms| now_us.saturating_sub(ms.saturating_mul(1_000)));
    Some(
        seen.max(here["last_heard_us"].as_u64().unwrap_or(0))
            .max(spoke.unwrap_or(0)),
    )
}

/// Whether nobody has been around for as long as it takes.
pub(crate) fn nobody_for_long(view: &View, now_us: u64) -> bool {
    last_sign_us(view, now_us)
        .is_some_and(|sign| now_us.saturating_sub(sign) >= NOBODY_FOR.as_micros() as u64)
}

/// The question whether something of `asked`, the list of what they asked of it, keeps it awake.
pub(crate) fn ask(asked: &str) -> Ask {
    let messages: Vec<Value> = vec![json!({"role": "user",
        "content": PROMPT.trim().replacen("ASKED", asked.trim(), 1)})];
    Ask {
        messages,
        ..Ask::default()
    }
    .of("whether something they asked keeps it awake", 200)
}

/// Whether it may sleep, by `answer`: only a plain "no" as its last word lets it.
pub(crate) fn may(answer: &str) -> bool {
    let last = answer
        .split(|c: char| !c.is_alphabetic())
        .rfind(|word| !word.is_empty());
    last.is_some_and(|word| word.eq_ignore_ascii_case("no"))
}

/// What the stream keeps of it.
#[derive(Default)]
pub(crate) struct Sleep {
    /// Since when it sleeps by itself.
    pub since_us: Option<u64>,
    /// The list it was last answered for, and whether that lets it sleep.
    pub known: Option<(String, bool)>,
    /// The list for which no answer came: it stays awake until that is another, or somebody has been around.
    pub failed: Option<String>,
    pub asking: Option<Asking>,
    /// How often it was asked.
    pub n: u64,
}

pub(crate) struct Asking {
    pub asked: String,
    pub call: crate::stream::Call,
    pub about: Option<pai_ipc::day_record::About>,
    pub began: std::time::Instant,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_no_lets_it_sleep() {
        for (answer, sleeps) in [
            ("None of these is about that: no", true),
            ("The light stays on by itself. \"No\".", true),
            ("1 asks me to stay awake: yes", false),
            ("no, wait, the first one does: yes.", false),
            ("nothing", false),
            ("", false),
        ] {
            assert_eq!(may(answer), sleeps, "{answer}");
        }
    }
}
