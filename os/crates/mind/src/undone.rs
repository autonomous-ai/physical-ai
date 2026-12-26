//! It says it and doesn't do it: "Okay, I'll remind you at nine", and no reminder was set (the lamp, 26 Dec, #12992).
//! The model writes its words first, and nothing showed it that they had done nothing. So an answer that called no
//! function goes on by one ask, as after any function: its own words, and behind them what was really done. Counted on
//! `deepseek-flash` with a full day, the last exchange beside it as the talk it was: a reminder promised before, a
//! standing wish, one taken back, a timer no longer wanted, its light right after small talk, work for the agent. Done
//! in 21 of 60 without it, in 60 of 60 with it. In 60 lines that asked for nothing it called once, for what it had just
//! said that it does. No function has a sentence of its own here.
//!
//! An answer that called something is shown that too, and one look follows another until it calls nothing: "Make your
//! light warm, and turn your voice down too" was half done, and the other half, promised in the same breath, never came.
//! Told what it had called, the look did that half in 20 of 20, and nothing twice (27 Dec).

use serde_json::{Value, json};

/// What the lamp has done with a line so far, where it called nothing and where it did: facts alone.
const NOTHING: &str =
    "What you have done with this so far: nothing. Your words have set, changed and ended nothing:";
/// That it is done, and would be done twice, stands there since "There, my light's down", said after its call, was taken
/// for words alone: dimmed a second time in 3 of 48 lights that the schedule brought up, with it in 0 of 60 (27 Dec).
const THESE: &str = "What you have done with this so far is what you called above: it is done as its answer says, and \
called again it would be done twice.";
/// Where that, or a move, is all there is.
const NO_MORE: &str =
    " Nothing else is done. Beyond it your words have set, changed and ended nothing:";
/// "Until you end it" since "It's fine, talk if you like" was answered "Okay. What are you working on?", and the wish that
/// it be quiet stayed: told that it still stands and no more, such words took it back in 40 of 50, with this in 49 of 50,
/// and ten lines that let it off nothing in 0 of 50 (27 Dec).
const STILL: &str = " what was set before still runs, and what they asked of you before still stands until you end \
it, also where they have just let you off it.";
/// What a look back is for, behind those. Its last but one sentence: without it "What should I remind you about?" went
/// out and the reminder was set as "Reminder", in 5 of 24 requests that lacked something; with it in none. "What you
/// have just asked them for, you wait for" left an offer out: "Shall I remind you at ten?" was set with no yes, 41 of
/// 60, and 1 of 60 as it stands (Bench M2 (b), 27 Dec).
const LOOK: &str = " What they want done, or no longer want, and what you have just said you do, you do now, by its \
function, without a word. What you have just asked them or offered them, they haven't answered yet: wait for it. If \
there is nothing to do, answer: nothing.";

/// What was done with a line whose answer `called` something, or nothing, and whose marks made the body `moves`: they
/// are taken out of its words, and told "so far: nothing" of "[nod] There." it nodded once more. A marked light isn't
/// told: it goes back by itself, and the one they asked for is still to be made. Behind an exchange whose look back was
/// ended it stands alone: with [`LOOK`] too, the next answer said no word, 12 times of 12 (27 Dec).
pub(crate) fn fact(called: bool, moves: &[String]) -> String {
    if !called && moves.is_empty() {
        return format!("{NOTHING}{STILL}");
    }
    let calls = if called {
        THESE
    } else {
        "What you have done with this so far:"
    };
    let moved = match moves {
        [] => String::new(),
        moves => format!(
            " Your body has made the moves you marked: {}.",
            moves.join(", ")
        ),
    };
    format!("{calls}{moved}{NO_MORE}{STILL}")
}

/// What a look back is shown: what it said and didn't call anything beside, `own`, where it did so last, and what was
/// done ([`fact`]).
pub(crate) fn shown(own: Option<&str>, called: bool, moves: &[String]) -> Vec<Value> {
    // One that said nothing at all is shown that too.
    let own = own.map(|said| match said.trim() {
        "" => "[quiet]",
        said => said,
    });
    (own.map(|said| json!({"role": "assistant", "content": said}))
        .into_iter())
    .chain([json!({"role": "user", "content": fact(called, moves) + LOOK})])
    .collect()
}

/// Whether an ask is a look back.
pub fn is_shown(ask: &crate::model::Ask) -> bool {
    let last = ask
        .messages
        .last()
        .and_then(|last| last["content"].as_str());
    last.is_some_and(|last| last.ends_with(LOOK))
}

/// Whether a function does something: it sets, changes or ends it, or moves. The others only bring something to be told,
/// which comes too late once its words are said, and a stop is found as the line comes.
pub(crate) fn lasts(name: &str) -> bool {
    use crate::{acts, app_phrases, remembered, see, status, time, work};
    ![
        acts::STOP,
        "list_reminders",
        app_phrases::APP_HELP,
        remembered::RECALL,
        see::NAME,
        status::NAME,
        time::THERE,
        work::READ,
    ]
    .contains(&name)
}

/// Whether what came of such a call leaves nothing to tell: it was taken, and nothing is to be asked or worded.
pub(crate) fn is_done(result: &Value) -> bool {
    result["ok"] == true && result["next"].is_null() && result[crate::acts::CLOSEST].is_null()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_something_comes_after_its_words_and_what_only_brings_something_does_not() {
        for name in [
            "light",
            "set_reminder",
            "not_any_more",
            "set_pose",
            "act",
            "look",
            "run_skill",
        ] {
            assert!(lasts(name), "{name}");
        }
        for name in ["see", "recall", "list_reminders", "stop"] {
            assert!(!lasts(name), "{name}");
        }
    }

    #[test]
    fn it_is_shown_its_words_and_what_was_done() {
        let own = json!({"role": "assistant", "content": "Okay, at nine."});
        let look = |called| json!({"role": "user", "content": fact(called, &[]) + LOOK});
        assert_eq!(
            shown(Some(" Okay, at nine. "), false, &[]),
            [own, look(false)]
        );
        assert_eq!(shown(Some(""), false, &[])[0]["content"], "[quiet]");
        // Words that went with a call are in the talk already, with it.
        assert_eq!(shown(None, true, &[]), [look(true)]);
        assert!(!fact(true, &[]).contains("so far: nothing"));
    }

    /// The moves are told beside what it called and beside nothing, and what is still to do stays so.
    #[test]
    fn a_move_its_marks_made_is_done_and_nothing_else_is() {
        let moves = ["nod".to_owned(), "sway".to_owned()];
        for called in [false, true] {
            let told = fact(called, &moves);
            assert!(told.contains("the moves you marked: nod, sway. Nothing else is done."));
            assert_eq!(told.contains("what you called above"), called, "{told}");
            assert!(!told.contains("so far: nothing"), "{told}");
        }
    }

    #[test]
    fn what_nobody_knows_the_end_of_is_not_done() {
        assert!(is_done(&json!({"ok": true, "state": "done"})));
        let taken = json!({"ok": true, "state": "started"});
        assert!(!is_done(&crate::outcomes::not_known(taken)));
    }
}
