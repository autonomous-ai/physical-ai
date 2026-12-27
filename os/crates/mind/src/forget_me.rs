//! "Forget everything about me" (contract 0.297): all that is kept of the person who asks goes, once
//! they have said yes to the lamp's one question. It can't be undone, and a word may have been
//! misheard.
//!
//! - **The question, and whether it was a yes:** [`crate::asked_first`].
//! - **Whose** it is, is memory's own word for who said the line. When nobody can tell, nothing goes.
//! - **Each part that keeps something is asked for itself** and answers, so the lamp says what is gone
//!   and what isn't. Memory is first: while it hasn't let go, nothing else does.
//! - **The town set in the app, the agents' conversations and the kept logs** are the one's who set the lamp up,
//!   whom memory knows by the name they typed, or by their own word ([`crate::set_up`]).
//! - **Their face and their name stay** (the PM, #12964): the face is `forget_face`'s, for whoever
//!   wants it gone too.
use crate::acts::{Actors, MEMORY_FORGET, SCHEDULE_CALL, Service};
use serde_json::{Value, json};

pub const FORGET_ME: &str = "forget_everything";
/// The agents' conversations, `pai-tasks`' own to forget.
pub const FORGET_SESSIONS: Service = Service {
    name: "tasks/forget_sessions",
    stem: "pai_msgs/TasksForgetSessions",
    private: true,
};

/// What they are asked, as it goes on from "You asked somebody" ([`Asked::whether`]).
pub const WHETHER: &str = "whether to forget everything you know about them, for good";

pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": FORGET_ME,
        "description": "Forget everything you know about the person who asks, for good: only when they \
            ask for all of it (\"forget everything about me\", \"delete all you know of me\"). For one \
            thing there is forget, and for their face alone forget_face. Call it at once when they ask: \
            nothing goes yet, you are told what would, and you ask them. Once they say yes to that, \
            it is done for you.",
        "parameters": {"type": "object", "properties": {}},
    }})
}

/// What the talk is told besides, while the question is open ([`crate::asked_first::note`]).
pub const MORE: &str = " To tell them again what goes and what stays (their face and their name), call \
                        forget_everything.";

/// What the model is told when they haven't said yes: what would go of theirs, and to ask. `owner`:
/// whether they set the lamp up, as memory's page of them has it; none when memory didn't say. `monitored`:
/// whether the lamp still has any of what its old monitor kept.
pub fn ask_first() -> Value {
    json!({"ok": false, "why": crate::tasks::ASK_FIRST, "stays": STAYS,
        "next": "Nothing is forgotten yet. If they asked something about it, answer that first. Then ask \
                 them as a friend would, in few and plain words. Say what goes, what stays, that it can't \
                 be undone, and ask whether you should. Then wait."})
}

/// All that goes with their yes, one thing each ([`Asked::parts`]): a part of several was told by half
/// ("everything I wrote down", and nothing of the pictures). They are in the same words before their yes and
/// once they are gone ([`forget`]): what only the second list named would go without their knowing
/// (Reviewer 1 on #12964, 8087582072). `owner`: whether they set the lamp up, as memory's page of them has it;
/// none when memory didn't say. `monitored`: whether the lamp still has any of what its old monitor kept.
pub fn parts(owner: Option<bool>, monitored: bool) -> Vec<String> {
    let mut parts: Vec<String> = [THEIRS, REMINDERS, EVERYBODYS]
        .concat()
        .iter()
        .map(ToString::to_string)
        .collect();
    if monitored {
        parts.push(MONITORED.to_owned());
    }
    match owner {
        Some(true) => parts.extend(OWNERS.map(str::to_owned)),
        Some(false) => {}
        None => parts.extend(OWNERS.map(|part| format!("if they set you up: {part}"))),
    }
    parts
}

/// What goes besides for who set the lamp up.
pub fn owners() -> String {
    OWNERS.join(", ")
}

const THEIRS: &[&str] = &[
    "your talks with them",
    "what they told you and asked of you",
];
const REMINDERS: &[&str] = &["their reminders", "their timers"];
/// What goes with one person's, as memory can't tell whose it is.
const EVERYBODYS: &[&str] = &[
    "every day you wrote down",
    "every picture you kept",
    "what you learned of the home",
    // Told as "these for everybody who lives here too", the lamp said in 11 of 31 that the others would keep them or be
    // given them (27 Dec).
    "the days and the pictures of everybody else who lives here",
];
/// These go besides when it is the one who set the lamp up.
const TOWN: &str = "the town they set in the app";
const LOGS: &str = "the logs you kept of your last days";
const WORK: &str = "what your agent and they worked on";
const OWNERS: [&str; 3] = [TOWN, LOGS, WORK];

/// What doesn't go.
const STAYS: &str = "Their face and their name";

/// What the lamp's old monitor kept, of everybody's talks ([`crate::old_monitor`]).
const MONITORED: &str = "the last days' talks with everybody, which your old monitor kept";

/// Nobody can tell who asks.
pub fn nobody() -> Value {
    json!({"ok": false, "why": "cant_tell_who_asked",
        "next": "Nothing is forgotten: you can't tell who this is, so you can't tell what is theirs. \
                 Ask them to look at you and say it again. One thing you can forget by itself."})
}

/// Everything of `person`'s asked to be forgotten, and what is told of it. Blocking.
pub fn forget(actors: &dyn Actors, person: &str, ask: &str) -> Value {
    let body = json!({"op": "forget_person", "person": person, "said": true});
    let kept = match actors.ask(MEMORY_FORGET, ask, &body) {
        Ok(kept) if kept["ok"] == true => kept,
        Ok(_) => return nothing_went("refused"),
        Err(code) => return nothing_went(&code),
    };
    let mut gone = [THEIRS, EVERYBODYS].concat();
    let mut not_gone = Vec::new();
    let mut part = |what: &[&'static str], went: bool| {
        if went { &mut gone } else { &mut not_gone }.extend_from_slice(what);
    };
    let body = json!({"op": pai_schedule::tools::FORGET_OP, "person": person});
    let reminders = actors.ask(SCHEDULE_CALL, &format!("{ask}-r"), &body);
    part(
        REMINDERS,
        reminders.is_ok_and(|answer| answer["ok"] == true),
    );
    // Nobody wrote down whose those are. Said only where there were any.
    let monitored = actors.forget_monitored();
    if let Err(why) = &monitored {
        eprintln!(
            "pai-mind: what the old monitor kept isn't gone: {}",
            why.kind()
        );
    }
    if !matches!(monitored, Ok(false)) {
        part(&[MONITORED], monitored.is_ok());
    }
    if kept["owner"] == true {
        let sessions = actors.ask(FORGET_SESSIONS, &format!("{ask}-s"), &json!({}));
        part(
            &[WORK],
            // Whether there was any.
            sessions.is_ok_and(|answer| answer["forgotten"].is_boolean()),
        );
        part(
            &[TOWN],
            actors.set_up(&json!({"owner_place": null})).is_ok(),
        );
        part(&[LOGS], actors.set_up(&json!({"kept_logs": null})).is_ok());
    }
    let mut told = json!({"ok": not_gone.is_empty(), "gone": gone,
        "you_still_know": "their face and their name: forget_face takes the face too, if they ask"});
    if kept["unseen"] == true {
        told["stays_too"] =
            "what was said in the room while you saw nobody you know: you can't tell \
                             whose that is"
                .into();
    }
    if kept["owner"] != true {
        told["not_theirs_to_forget"] =
            "the town set in the app, what your agent worked on and the logs of your last days: whoever set you up can"
                .into();
    }
    if !not_gone.is_empty() {
        told["not_gone"] = json!(not_gone);
        told["next"] = "Say what isn't gone yet, and that they can ask again.".into();
    }
    told
}

/// Memory didn't say that it had let go.
fn nothing_went(why: &str) -> Value {
    json!({"ok": false, "why": why,
        "next": "It didn't work: you have no word that anything is gone. They can ask again."})
}
