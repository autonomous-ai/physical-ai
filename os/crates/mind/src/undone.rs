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
called again it would be done twice. Nothing else is done. Beyond it your words have set, changed and ended nothing:";
const STILL: &str =
    " what was set before still runs, and what they asked of you before still stands.";
/// What a look back is for, behind those. Its last but one sentence: without it "What should I remind you about?" went
/// out and the reminder was set as "Reminder", in 5 of 24 requests that lacked something; with it in none. "What you
/// have just asked them for, you wait for" left an offer out: "Shall I remind you at ten?" was set with no yes, 41 of
/// 60, and 1 of 60 as it stands (Bench M2 (b), 27 Dec).
const LOOK: &str = " What they want done, or no longer want, and what you have just said you do, you do now, by its \
function, without a word. What you have just asked them or offered them, they haven't answered yet: wait for it. If \
there is nothing to do, answer: nothing.";

/// What was done with a line whose answer `called` something, or nothing. Behind an exchange whose look back was ended
/// it stands alone: with [`LOOK`] too, the next answer said no word, 12 times of 12 (27 Dec).
pub(crate) fn fact(called: bool) -> String {
    let what = if called { THESE } else { NOTHING };
    format!("{what}{STILL}")
}

/// What a look back is shown: what it said and didn't call anything beside, `own`, where it did so last, and what was
/// done.
pub(crate) fn shown(own: Option<&str>, called: bool) -> Vec<Value> {
    // One that said nothing at all is shown that too.
    let own = own.map(|said| match said.trim() {
        "" => "[quiet]",
        said => said,
    });
    (own.map(|said| json!({"role": "assistant", "content": said}))
        .into_iter())
    .chain([json!({"role": "user", "content": fact(called) + LOOK})])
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

/// Whether a look back may call a function: what sets, changes or ends something ([`lasts`]), a move, and a picture. "Let
/// me look." was said on the lamp and nothing was looked at, 3 times of 10; asked once more the model called `see` in 24
/// of 24, in 12 of 24 that had guessed, and in none of 24 that needed no picture (Qwen, 27 Dec), and it was thrown
/// away here. What else only brings something to be told comes too late, and a stop is found as the line comes.
pub(crate) fn may_follow(name: &str) -> bool {
    use crate::{acts, see};
    lasts(name) || [acts::ACT, acts::LOOK, "run_skill", see::NAME].contains(&name)
}

/// Whether a function sets, changes or ends something: what the next lines are told of ([`crate::Mind::deeds`]). The
/// others look, read or move for a moment.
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

/// Whether a call is one of the `settings` on offer that sets, changes or ends something. What comes of it is that it
/// was done or not; an app's or an agent's answer, or a look's, is itself to be told.
pub(crate) fn sets(name: &str, settings: &[Value]) -> bool {
    lasts(name) && settings.iter().any(|setting| setting["name"] == name)
}

/// Behind what came of its deeds, where words went with them: that those were heard. They stand in the talk as its own
/// anyhow, and yet "I'm already as bright as I go" was said twice in one breath where the light answered that it was so
/// already, in 2 of 16 answers (27 Dec).
pub(crate) fn heard_note(said: &str) -> Value {
    let said = json!(said);
    json!({"role": "user", "content": format!(
        "(For you to know, not said by anybody: they have just heard you say {said}. What came of it stands above. Tell \
         them only what those words got wrong or left open; if that is nothing, write only [quiet].)"
    )})
}

/// Whether what came of such a call leaves nothing to tell: it was taken and changed something, and nothing is to be
/// asked or worded.
pub(crate) fn is_done(name: &str, result: &Value) -> bool {
    // What a picture shows is still to be said. A handoff can be waiting for its start, including behind an open question.
    name != crate::see::NAME
        && result["ok"] == true
        && result["state"] != "asked"
        && result["next"].is_null()
        && result[crate::acts::CLOSEST].is_null()
        && crate::acts::changed(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_a_move_or_a_picture_may_follow_its_words_and_no_read_or_stop() {
        for name in [
            "light",
            "set_reminder",
            "not_any_more",
            "set_pose",
            "web_search",
        ] {
            assert!(may_follow(name) && lasts(name), "{name}");
        }
        for name in ["act", "look", "run_skill", "see"] {
            assert!(may_follow(name) && !lasts(name), "{name}");
        }
        for name in ["recall", "list_reminders", "status", "stop"] {
            assert!(!may_follow(name), "{name}");
        }
    }

    #[test]
    fn only_a_setting_that_changes_something_is_a_deed() {
        let settings = [json!({"name": "light"}), json!({"name": "list_reminders"})];
        for (name, deed) in [
            ("light", true),
            ("list_reminders", false),
            ("web_search", false),
            ("start_agent_task", false),
        ] {
            assert_eq!(sets(name, &settings), deed, "{name}");
        }
        let note = heard_note("That's \"all\" I've got.").to_string();
        assert!(note.contains("all") && note.contains("[quiet]"), "{note}");
    }

    #[test]
    fn it_is_shown_its_words_and_what_was_done() {
        let own = json!({"role": "assistant", "content": "Okay, at nine."});
        let look = |called| json!({"role": "user", "content": fact(called) + LOOK});
        assert_eq!(shown(Some(" Okay, at nine. "), false), [own, look(false)]);
        assert_eq!(shown(Some(""), false)[0]["content"], "[quiet]");
        // Words that went with a call are in the talk already, with it.
        assert_eq!(shown(None, true), [look(true)]);
        assert!(!fact(true).contains("so far: nothing"));
    }

    #[test]
    fn what_nobody_knows_the_end_of_is_not_done() {
        assert!(is_done("light", &json!({"ok": true, "state": "done"})));
        let taken = json!({"ok": true, "state": "started"});
        assert!(!is_done("light", &crate::outcomes::not_known(taken)));
    }
}
