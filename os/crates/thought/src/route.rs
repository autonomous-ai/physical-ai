//! Where the stream's model is asked: the model and its base from the door ([`crate::door`]),
//! the key from the voice's settings file, thinking off. The voice's `llm_extra` is the voice's
//! model's (DeepSeek's `thinking`, say) and is never sent to the stream's. No rule about model
//! names lives here: which base a model takes is the door's line.
use crate::door::Line;
use pai_mind::model::{Ask, REPLY_TEMPERATURE, Route, Settings, allowed_url};
use serde_json::{Map, Value, json};
use std::io;

/// The fields that turn the model's thinking off, sent with every request.
pub fn thinking_off() -> Map<String, Value> {
    let mut off = Map::new();
    off.insert("reasoning_effort".into(), json!("none"));
    off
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
        tools: Vec::new(),
    }
}
