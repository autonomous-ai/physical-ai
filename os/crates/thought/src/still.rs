//! Whether somebody is still at what they were at, by a question of its own over the looks' own lines, without a picture (Quiet 2 on #13470, 2 January).
//!
//! What somebody does begins no thought by itself: most of it is how they sit while they work. But whoever shuts their laptop, gets up or lays their head on their arms has left off, and a friend beside them looks up. Asked for tact ("would
//! a friend look up at this?") our Qwen missed 26 and 19 of 36; asked for the fact it missed 0 of 42 and took 5 of 62 for one (prints 4786 and 4790). **It is no safety net:** over real looks it took 13 of 35 for one, and at a desk where somebody
//! worked it never said so, also at the one moment where they half got up.
use crate::stream::ago;
use pai_mind::model::{A_WORD, Ask};
use serde_json::json;

const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/still.md");

/// How many lines of the looks before go along: what they were at.
pub const BEFORE: usize = 3;

/// The question of `now`, what the newest look wrote, beside what those before it did, each with when.
pub(crate) fn ask(before: &[(u64, String)], now: &str, now_us: u64) -> Ask {
    let each = before.iter();
    let each = each.map(|(at_us, what)| format!("{}: {what}", ago(now_us.saturating_sub(*at_us))));
    let page = PROMPT.trim_end();
    let page = page.replacen("{before}", &each.collect::<Vec<_>>().join("\n"), 1);
    Ask {
        messages: vec![json!({"role": "user", "content": page.replacen("{now}", now, 1)})],
        ..Ask::default()
    }
    .of("whether they are still at it", A_WORD)
}

/// Whether they have stopped, by `answer`: none where it is neither word.
pub(crate) fn stopped(answer: &str) -> Option<bool> {
    let word = answer.trim_matches(|c: char| !c.is_ascii_alphabetic());
    let word = word
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or_default();
    match word.to_ascii_lowercase().as_str() {
        "stopped" => Some(true),
        "still" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_has_what_they_were_at_and_what_they_do_now() {
        let before = [
            (1_000_000, "types".to_owned()),
            (61_000_000, "types, looks down".to_owned()),
        ];
        let ask = ask(&before, "shuts the laptop", 71_000_000);
        let told = ask.messages[0]["content"].as_str().unwrap();
        assert!(
            told.contains(": types\n10 s ago: types, looks down\nNow: shuts the laptop\n"),
            "{told}"
        );
        assert!(!told.contains('{') && told.ends_with("still or stopped."));
    }

    #[test]
    fn one_word_is_read() {
        for (answer, want) in [
            ("stopped", Some(true)),
            ("**Stopped.**", Some(true)),
            ("still", Some(false)),
            ("still: they type", Some(false)),
            ("they stopped", None),
            ("", None),
        ] {
            assert_eq!(stopped(answer), want, "{answer}");
        }
    }
}
