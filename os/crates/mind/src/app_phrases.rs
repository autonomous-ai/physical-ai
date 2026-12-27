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

/// Each phrase a person can start something by, with its program.
fn phrases(running: &[AppsTriggers]) -> impl Iterator<Item = (&str, &str)> {
    running.iter().flat_map(|app| {
        let own = app.triggers.iter().filter(|phrase| tellable(phrase));
        own.map(move |phrase| (phrase.as_str(), app.app.as_str()))
    })
}

/// Each once, in the order they come.
fn once<'a>(all: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut once = Vec::new();
    for one in all {
        if !once.contains(&one) {
            once.push(one);
        }
    }
    once
}

/// The functions for a person's line: [`START_APP`] with a program running that has a phrase, and
/// [`APP_HELP`] with one installed that has help.
pub fn functions(running: &[AppsTriggers], helps: &[AppsHelp]) -> Vec<Value> {
    let mut functions = Vec::new();
    let phrases: Vec<_> = phrases(running).collect();
    if !phrases.is_empty() {
        let listed: Vec<String> = (phrases.iter())
            .map(|(phrase, app)| format!("\"{phrase}\": {app}"))
            .collect();
        let words = once(phrases.iter().map(|(phrase, _)| *phrase));
        let programs = once(phrases.iter().map(|(_, app)| *app));
        let mut start = function(
            START_APP,
            &format!(
                "Hands what they said to a program that is running on you, by one of the words it goes by. \
                 It then speaks for itself, with your voice, and you have nothing to add. The words, each \
                 with its program: {}. Two may go by the same words: name the program only when the person did, and you are told which there are.",
                listed.join("; ")
            ),
            &[("words", words.as_slice()), ("app", programs.as_slice())],
            &["words"],
        );
        // Without it the first of two was named for them (6 of 15, 26 December).
        start["function"]["parameters"]["properties"]["app"]["description"] =
            json!("Only when they said which program they mean. Leave it out otherwise.");
        functions.push(start);
    }
    if !helps.is_empty() {
        let apps: Vec<&str> = helps.iter().map(|one| one.app.as_str()).collect();
        functions.push(function(
            APP_HELP,
            "What a program on you says about itself: what it does and how it is used. It is all you know \
             of it, so read it before you tell them. Nothing is started.",
            &[("app", apps.as_slice())],
            &["app"],
        ));
    }
    functions
}

fn function(name: &str, description: &str, takes: &[(&str, &[&str])], required: &[&str]) -> Value {
    let properties: serde_json::Map<String, Value> = (takes.iter())
        .map(|(one, of)| ((*one).to_owned(), json!({"type": "string", "enum": of})))
        .collect();
    json!({"type": "function", "function": {
        "name": name,
        "description": description,
        "parameters": {"type": "object",
            "properties": properties, "required": required},
    }})
}

/// What came of a [`START_APP`]: the program that was asked, if one was, whether it took the line, and
/// what the model is told. Blocking up to [`TAKEN_WITHIN`].
pub fn start(apps: &dyn Apps, line: &str, args: &Value) -> (Option<String>, bool, Value) {
    let running = apps.phrases();
    // A capital makes no other words, as a manifest counts them.
    let words = args["words"].as_str().unwrap_or_default().to_lowercase();
    let found: Vec<_> = phrases(&running)
        .filter(|(phrase, app)| {
            phrase.to_lowercase() == words && (args["app"].is_null() || args["app"] == *app)
        })
        .collect();
    let (phrase, app) = match found[..] {
        [one] => one,
        [] => {
            let why = "no program running now has those words, or not the one you named; nothing was started";
            return (None, false, json!({"ok": false, "why": why}));
        }
        _ => {
            let of: Vec<&str> = found.iter().map(|(_, app)| *app).collect();
            let why = "more than one program goes by those words; nothing was started";
            return (None, false, json!({"ok": false, "why": why, "apps": of}));
        }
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
