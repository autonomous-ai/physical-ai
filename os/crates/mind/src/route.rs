//! Where the stream's model is asked: the model and its base from the door ([`crate::door`]),
//! the key from the voice's settings file, thinking off. The voice's `llm_extra` is the voice's
//! model's (DeepSeek's `thinking`, say) and is never sent to the stream's. No rule about model
//! names lives here: which base a model takes is the door's line.
use crate::door::Line;
use crate::model::{Ask, ChatModel, REPLY_TEMPERATURE, Route, Settings, allowed_url};
use serde_json::{Map, Value, json};
use std::io;
use std::path::Path;

/// The fields that turn the model's thinking off, sent with every request.
pub fn thinking_off() -> Map<String, Value> {
    effort("none")
}

fn effort(how: &str) -> Map<String, Value> {
    Map::from_iter([("reasoning_effort".into(), json!(how))])
}

/// The route for the door's `line`: on its base when it names one, else on the settings'
/// `llm_base_url` as it is, at the reply temperature with thinking off, and nothing of the
/// voice's `llm_extra`.
pub fn route(settings: &Settings, line: &Line) -> io::Result<Route> {
    let base = line
        .base
        .as_deref()
        .unwrap_or(&settings.llm_base_url)
        .trim_end_matches('/')
        .to_owned();
    if !allowed_url(&base) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the model's address must be https (or plain http on loopback)",
        ));
    }
    let mut extra = Map::new();
    extra.insert("temperature".into(), json!(REPLY_TEMPERATURE));
    extra.extend(thinking_off());
    Ok(Route {
        url: format!("{base}/chat/completions"),
        model: line.model.clone(),
        extra,
        deepseek: false,
    })
}

/// The stream's model from the settings file at `path`: a refusal says the service's reason in
/// the journal (its error's fields, 300 bytes at most).
/// With it, the route's path for the journal (never the host or the key). `key_file` is the key in
/// place of the file the settings name ([`Settings::key_in`]).
pub fn chat(path: &Path, key_file: Option<&Path>, line: &Line) -> io::Result<(ChatModel, String)> {
    let mut settings = Settings::read(path)?;
    let key = settings.key_in(key_file)?;
    let route = route(&settings, line)?;
    let told = told_path(&route.url);
    let chat = ChatModel::new(route, &key)?
        .telling_refusals()
        .telling_the_most();
    Ok((chat.in_the_manner(line.manner.clone()), told))
}

/// The same model, thinking a little before it answers: for a question nobody waits on.
pub fn thinking_first(path: &Path, key_file: Option<&Path>, line: &Line) -> io::Result<ChatModel> {
    let mut settings = Settings::read(path)?;
    let key = settings.key_in(key_file)?;
    let mut route = route(&settings, line)?;
    route.extra.extend(effort("low"));
    let chat = ChatModel::new(route, &key)?
        .telling_refusals()
        .telling_the_most();
    Ok(chat.in_the_manner(line.manner.clone()))
}

/// The path of `url`, its scheme and host left out.
pub fn told_path(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.find('/').map_or("/", |at| &rest[at..]).to_owned()
}

/// The one-line chat asked once at start, so a route or a field the service refuses shows in
/// the journal before any step.
pub fn first_ask() -> Ask {
    Ask {
        messages: vec![
            json!({"role": "system", "content": "Answer with one word."}),
            json!({"role": "user", "content": "Say ok."}),
        ],
        ..Ask::default()
    }
    .of("the first ask", crate::model::A_WORD)
}
