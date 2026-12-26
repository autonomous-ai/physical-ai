//! "Forget everything about me" (contract 0.297): all that is kept of the person who asks goes, once
//! they have said yes to the lamp's one question. It can't be undone, and a word may have been
//! misheard.
//!
//! - **The question** is open until the next line said to the lamp, as "which work?" is
//!   ([`crate::tasks::AskedWhich`]): that line is the yes, or nothing is forgotten. It is theirs alone,
//!   and stands only once it was said and any of it was heard, and while it is the last thing the
//!   lamp said: after "Shall I dim the light?" a yes is to that.
//! - **Whether it was a yes** the model is asked once more by itself, with nothing else to do ([`YES`]):
//!   with an answer to give and a function to choose besides, it took "Will you still know my name?"
//!   for one.
//! - **Whose** it is, is memory's own word for who said the line. When nobody can tell, nothing goes.
//! - **Each part that keeps something is asked for itself** and answers, so the lamp says what is gone
//!   and what isn't. Memory is first: while it hasn't let go, nothing else does.
//! - **The town set in the app, the agents' conversations and the kept logs** are the one's who set the lamp up,
//!   whom memory knows by the name they typed.
//! - **Their face and their name stay** (the PM, #12964): the face is `forget_face`'s, for whoever
//!   wants it gone too.
use crate::acts::{Actors, MEMORY_FORGET, SCHEDULE_CALL, Service};
use crate::model::{Ask, Model};
use serde_json::{Value, json};
use std::time::Duration;

pub const FORGET_ME: &str = "forget_everything";
/// The agents' conversations, `pai-tasks`' own to forget.
pub const FORGET_SESSIONS: Service = Service {
    name: "tasks/forget_sessions",
    stem: "pai_msgs/TasksForgetSessions",
    private: true,
};

/// Somebody was asked whether everything about them is to be forgotten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// Some only for a personal page. A yes can never cross the two questions.
    pub page: Option<String>,
    /// Memory's id of who was asked.
    pub person: String,
    /// The line the question answered.
    pub line: String,
    pub at_us: u64,
    /// The lamp said something after it was told to ask: until then nobody was.
    pub said: bool,
    /// The words it asked with.
    pub question: String,
}

/// Whether they said yes, as the model is asked it. Beside its answer and its choice of a function it
/// took a question or a doubt for a yes 5 times of 20, and by itself 0 of 60, with every one of 30
/// yeses seen. "Yes, but what happens to my timers?" passed until the last words stood here: then 0 of
/// 130, and 60 of 60 yeses (core-loop-m2 on #12964, 26 Dec).
const YES: &str = "You are given your question and what they said next. Did they say yes to it? Answer with one word: yes or no. If \
they ask something back, doubt it, want something changed first or speak of something else, it isn't a \
yes, even when it begins with one.";

impl Asked {
    /// Whether the lamp said something else since, by `own`, its last lines: a yes may be to that.
    pub fn spoken_past(&self, own: &[crate::Own], now_us: u64) -> bool {
        let since = Duration::from_micros(now_us.saturating_sub(self.at_us));
        own.iter().any(|line| {
            line.lamps()
                && line.ago < since
                && !line.text.trim().is_empty()
                && !line.of.contains(&self.line)
        })
    }
}

/// Whether `words` are a yes to what they were `asked`. With no clear yes it is none.
pub async fn is_yes(model: &dyn Model, asked: &Asked, words: &str) -> bool {
    let quoted = |words: &str| words.trim().replace('"', "'");
    let told = format!(
        "You asked: \"{}\"\nThey said: \"{}\"",
        quoted(&asked.question),
        quoted(words)
    );
    let question = match &asked.page {
        Some(name) => format!(
            "Verify that the question was to permanently delete the skill {name} and that they agreed to delete it. Turning it off is different. {YES}"
        ),
        None => format!(
            "You asked somebody whether to forget everything you know about them, for good. {YES}"
        ),
    };
    match crate::for_me::one_word(model, Ask::line(&question, &told, Vec::new())).await {
        Ok(word) => word.eq_ignore_ascii_case("yes"),
        Err(why) => {
            eprintln!("pai-mind: their confirmation isn't known: {}", why.0);
            false
        }
    }
}

pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": FORGET_ME,
        "description": "Forget everything you know about the person who asks, for good: only when they \
            ask for all of it (\"forget everything about me\", \"delete all you know of me\"). For one \
            thing there is forget, and for their face alone forget_face. Call it at once when they ask: \
            nothing goes yet, you are told what would, and you ask them. Once they have said yes to \
            that, call it with `yes`.",
        "parameters": {"type": "object", "properties": {
            "yes": {"type": "boolean",
                "description": "true only when what they say now is a yes to your question. Leave it out \
                                otherwise."}}},
    }})
}

/// Beside the next line, once they were asked.
pub fn note(asked: &Asked, now_us: u64) -> String {
    if let Some(name) = &asked.page {
        return format!(
            "You just asked whether to delete the personal skill {name} for good. Only if they agree call remove_skill with that exact skill and yes=true. Turning it off keeps it."
        );
    }
    let ago = crate::ago(Duration::from_micros(now_us.saturating_sub(asked.at_us)));
    format!(
        "(For you to know, not to answer: {ago} you asked whether to forget everything about them. \
         {STAYS} would stay. If this is their yes, call {FORGET_ME} with yes, before you say anything. \
         If they ask something about it, call it without yes: you are told again what goes and what \
         stays, to answer them and ask again. Nothing is forgotten before a clear yes.)"
    )
}

/// What the model is told when they haven't said yes: what would go of theirs, and to ask. `owner`:
/// whether they set the lamp up, as memory's page of them has it; none when memory didn't say.
pub fn ask_first(owner: Option<bool>) -> Value {
    let mut would_go = vec![
        "everything they told you, their reminders and timers",
        "the days and the pictures you kept, for everybody here",
    ];
    match owner {
        Some(true) => would_go.push(OWNERS),
        Some(false) => {}
        None => would_go.push(IF_OWNER),
    }
    json!({"ok": false, "why": crate::tasks::ASK_FIRST, "would_go": would_go, "stays": STAYS,
        "next": "Nothing is forgotten yet. If they asked something about it, answer that first. Then ask \
                 them as a friend would, in two short sentences: what goes, everybody's days and pictures \
                 too, and what stays, that it can't be undone, and whether you should. Then wait."})
}

/// What goes besides when it is the one who set the lamp up.
const OWNERS: &str =
    "the town they set, what your agent and they worked on, and the logs of your last days";
const IF_OWNER: &str = "if they set you up: the town they set, what your agent and they worked on, and the \
                        logs of your last days";

/// What doesn't go.
const STAYS: &str = "Their face and their name";

/// What goes with one person's, as memory can't tell whose it is.
const EVERYBODYS: &str = "every day you wrote down, every picture you kept and what you learned of the home, \
                          for everybody who lives here";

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
    let mut gone = vec![
        "what they told you and asked of you, and your talks",
        EVERYBODYS,
    ];
    let mut not_gone = Vec::new();
    let mut part = |what, went: bool| if went { &mut gone } else { &mut not_gone }.push(what);
    let body = json!({"op": pai_schedule::tools::FORGET_OP, "person": person});
    let reminders = actors.ask(SCHEDULE_CALL, &format!("{ask}-r"), &body);
    part(
        "their reminders and timers",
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
        part(MONITORED, monitored.is_ok());
    }
    if kept["owner"] == true {
        let sessions = actors.ask(FORGET_SESSIONS, &format!("{ask}-s"), &json!({}));
        part(
            "what your agent and they worked on",
            // Whether there was any.
            sessions.is_ok_and(|answer| answer["forgotten"].is_boolean()),
        );
        part(
            "the town they set in the app",
            actors.set_up(&json!({"owner_place": null})).is_ok(),
        );
        part(
            "the logs you kept of your last days",
            actors.set_up(&json!({"kept_logs": null})).is_ok(),
        );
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
