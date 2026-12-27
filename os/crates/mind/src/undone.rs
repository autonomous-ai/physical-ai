//! It says it and doesn't do it: "Okay, I'll remind you at nine", and no reminder was set (the lamp, 26 Dec, #12992).
//! The model writes its words first, and nothing showed it that they had done nothing. So an answer that called no
//! function goes on by one ask, as after any function: its own words, and behind them what was really done. Counted on
//! `deepseek-flash` with a full day, the last exchange beside it as the talk it was: a reminder promised before, a
//! standing wish, one taken back, a timer no longer wanted, its light right after small talk, work for the agent. Done
//! in 21 of 60 without it, in 60 of 60 with it. In 60 lines that asked for nothing it called once, for what it had just
//! said that it does. No function has a sentence of its own here.

use serde_json::{Value, json};

/// What was really done, behind its words. The last but one sentence: without it "What should I remind you about?"
/// went out and the reminder was set as "Reminder", in 5 of 24 requests that lacked something; with it in none. "What
/// you have just asked them for, you wait for" left an offer out: "Shall I remind you at ten?" was set with no yes, 41 of
/// 60, and 1 of 60 as it stands (Bench M2 (b), 27 Dec).
pub const NOTHING: &str = "What you have done with this so far: nothing. Your words have set, changed and ended \
nothing: what was set before still runs, and what they asked of you before still stands. What they want done, or no \
longer want, and what you have just said you do, you do now, by its function, without a word. What you have just asked \
them or offered them, they haven't answered yet: wait for it. If there is nothing to do, answer: nothing.";

/// Its words of the round, `said`, and what was done behind them.
pub fn shown(said: &str) -> [Value; 2] {
    // One that said nothing at all is shown that too.
    let said = match said.trim() {
        "" => "[quiet]",
        said => said,
    };
    [
        json!({"role": "assistant", "content": said}),
        json!({"role": "user", "content": NOTHING}),
    ]
}

/// Whether an ask is the one that shows it so.
pub fn is_shown(ask: &crate::model::Ask) -> bool {
    (ask.messages.last()).is_some_and(|last| last["content"] == NOTHING)
}

/// Whether a function sets, changes or ends something. The others look, read or move for a moment: once its words are
/// said that comes too late, and a stop is found as the line comes.
pub(crate) fn lasts(name: &str) -> bool {
    use crate::{acts, app_phrases, remembered, see, status, time, work};
    ![
        acts::ACT,
        acts::LOOK,
        acts::STOP,
        "run_skill",
        "list_reminders",
        app_phrases::APP_HELP,
        remembered::RECALL,
        see::NAME,
        status::NAME,
        time::THERE,
        time::CALENDAR,
        work::READ,
    ]
    .contains(&name)
}

/// Whether what came of such a call leaves nothing to tell: it was taken and changed something, and nothing is to be
/// asked or worded.
pub(crate) fn is_done(result: &Value) -> bool {
    // A handoff can still be waiting for its start, including behind an open question.
    result["ok"] == true
        && result["state"] != "asked"
        && result["next"].is_null()
        && result[crate::acts::CLOSEST].is_null()
        && crate::acts::changed(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_sets_changes_or_ends_something_comes_after_its_words() {
        for name in [
            "light",
            "set_reminder",
            "not_any_more",
            "set_pose",
            "web_search",
        ] {
            assert!(lasts(name), "{name}");
        }
        for name in ["see", "look", "act", "recall", "list_reminders", "stop"] {
            assert!(!lasts(name), "{name}");
        }
    }

    #[test]
    fn it_is_shown_its_words_and_that_nothing_was_done() {
        let [own, fact] = shown(" Okay, at nine. ");
        assert_eq!(
            own,
            json!({"role": "assistant", "content": "Okay, at nine."})
        );
        assert_eq!(fact["content"], NOTHING);
        assert_eq!(shown("")[0]["content"], "[quiet]");
    }
}
