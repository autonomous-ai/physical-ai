//! A running program's own phrase, and what an installed one says about itself (`docs/apps.md`,
//! contract 0.303), as functions of the model's.
//!
//! pai-control lists each running program's phrases on `apps/triggers` and each installed one's help on
//! `apps/help`. For a person's line the model may start a program by one of its phrases, in whatever
//! words they asked ([`START_APP`]), or read what it says about itself ([`APP_HELP`]). A start is told on
//! `apps/trigger`; the program that takes it (`apps/took`, within [`TAKEN_WITHIN`]) speaks for itself, and
//! the answer ends there. One that doesn't is told to the model, which says so.
//!
//! A program's words are data: a phrase is told only when it can't end a quote, and from its help on
//! nothing is called ([`crate::app_tools`]).
use crate::app_tools::{Apps, frame};
use pai_msgs::{AppsHelp, AppsTriggers};
use serde_json::{Value, json};
use std::time::Duration;

/// Starts a running program by one of its own phrases.
pub const START_APP: &str = "start_app";
/// Why nothing is handed over in a care turn: words of harm are answered by the lamp itself.
pub const ANSWER_THEM: &str = "answer_them_yourself";
/// Reads what an installed program says about itself.
pub const APP_HELP: &str = "app_help";
/// How long a program has to take a start: pai-control lets go of it then too.
pub const TAKEN_WITHIN: Duration = Duration::from_secs(3);

/// Whether a phrase can be told to the model: nothing in it ends a quote or begins a line.
fn tellable(phrase: &str) -> bool {
    phrase
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-'))
}

/// Each phrase a person can start something by, with its program. One that two programs have is
/// neither's: nothing says which was meant.
fn phrases(running: &[AppsTriggers]) -> Vec<(&str, &str)> {
    let all: Vec<(&str, &str)> = running
        .iter()
        .flat_map(|app| {
            let own = app.triggers.iter().filter(|phrase| tellable(phrase));
            own.map(move |phrase| (phrase.as_str(), app.app.as_str()))
        })
        .collect();
    let of_two = |one: &(&str, &str)| all.iter().any(|other| other.0 == one.0 && other.1 != one.1);
    all.iter().filter(|one| !of_two(one)).copied().collect()
}

/// The functions for a person's line: [`START_APP`] with a program running that has a phrase, and
/// [`APP_HELP`] with one installed that has help.
pub fn functions(running: &[AppsTriggers], helps: &[AppsHelp]) -> Vec<Value> {
    let mut functions = Vec::new();
    let phrases = phrases(running);
    if !phrases.is_empty() {
        let listed: Vec<String> = (phrases.iter())
            .map(|(phrase, app)| format!("\"{phrase}\": {app}"))
            .collect();
        let words: Vec<&str> = phrases.iter().map(|(phrase, _)| *phrase).collect();
        functions.push(function(
            START_APP,
            &format!(
                "Hands what they said to a program that is running on you, by one of the words it goes by. \
                 It then speaks for itself, with your voice, and you have nothing to add. The words, each \
                 with its program: {}",
                listed.join("; ")
            ),
            ("words", words.as_slice()),
        ));
    }
    if !helps.is_empty() {
        let apps: Vec<&str> = helps.iter().map(|one| one.app.as_str()).collect();
        functions.push(function(
            APP_HELP,
            "What a program on you says about itself: what it does and how it is used. It is all you know \
             of it, so read it before you tell them. Nothing is started.",
            ("app", apps.as_slice()),
        ));
    }
    functions
}

fn function(name: &str, description: &str, (one, of): (&str, &[&str])) -> Value {
    json!({"type": "function", "function": {
        "name": name,
        "description": description,
        "parameters": {"type": "object",
            "properties": {one: {"type": "string", "enum": of}}, "required": [one]},
    }})
}

/// What came of a [`START_APP`]: the program that was asked, if one was, whether it took the line, and
/// what the model is told. Blocking up to [`TAKEN_WITHIN`].
pub fn start(apps: &dyn Apps, line: &str, args: &Value) -> (Option<String>, bool, Value) {
    let running = apps.phrases();
    let found = phrases(&running)
        .into_iter()
        .find(|(phrase, _)| args["words"] == *phrase);
    let Some((phrase, app)) = found else {
        let why = "no program running now goes by those words; nothing was started";
        return (None, false, json!({"ok": false, "why": why}));
    };
    let took = apps.start(line, app, phrase);
    eprintln!(
        "pai-mind: line {line}: app {app}: {}",
        if took { "took it" } else { "did not take it" }
    );
    let told = if took {
        json!({"ok": true, "started": app, "speaks": "it answers the person itself"})
    } else {
        json!({"ok": false, "why": format!("{app} did not answer in time; it was not started")})
    };
    (Some(app.to_owned()), took, told)
}

/// What the model is told of an [`APP_HELP`]: the program's own words, in English, which it tells in
/// the person's language.
pub fn help(apps: &dyn Apps, args: &Value) -> Value {
    let helps = apps.helps();
    let found = helps.iter().find(|one| args["app"] == one.app.as_str());
    match found.and_then(|one| Some((&one.app, one.in_language(pai_msgs::app_help::ENGLISH)?.1))) {
        Some((app, words)) => json!({"ok": true, "from": frame(app), "result": words}),
        None => {
            json!({"ok": false, "why": "no program here has that name and says how it is used"})
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
