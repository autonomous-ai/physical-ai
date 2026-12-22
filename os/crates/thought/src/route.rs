//! Where the stream's model is asked: the voice's settings file for the relay and the key, the
//! stream's own model on it, thinking off.
use pai_mind::model::{ChatModel, REPLY_TEMPERATURE, Route, Settings, allowed_url};
use serde_json::{Map, Value, json};
use std::io;
use std::path::Path;

/// The stream's model unless `--model` names another (the product owner's choice for the
/// stream, 22 Dec 23:30, #11876).
pub const DEFAULT_MODEL: &str = "qwen/qwen4-35b-a3b";
/// The company relay's host: its `.../ai` base takes `/v1`, as the voice and the mind take it.
const RELAY_HOST: &str = "campaign-api.autonomous.ai";

/// The fields that turn the model's thinking off, sent with every request.
pub fn thinking_off() -> Map<String, Value> {
    let mut off = Map::new();
    off.insert("reasoning_effort".into(), json!("none"));
    off
}

/// An OpenAI-compatible base as the voice takes it: the relay's `.../ai` gains `/v1`.
pub fn base(url: &str) -> String {
    let base = url.trim_end_matches('/');
    if base.contains(RELAY_HOST) && base.ends_with("/ai") {
        format!("{base}/v1")
    } else {
        base.to_owned()
    }
}

/// The route for `model` on the settings' `llm_base_url`, with their `llm_extra`, the reply
/// temperature and thinking off.
pub fn route(settings: &Settings, model: &str) -> io::Result<Route> {
    let base = base(&settings.llm_base_url);
    if !allowed_url(&base) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the model's address must be https (or plain http on loopback)",
        ));
    }
    let mut extra = settings.llm_extra.clone();
    extra.insert("temperature".into(), json!(REPLY_TEMPERATURE));
    extra.extend(thinking_off());
    for field in ["model", "messages", "stream", "tools", "tool_choice"] {
        extra.remove(field);
    }
    Ok(Route {
        url: format!("{base}/chat/completions"),
        model: model.to_owned(),
        extra,
        deepseek: false,
    })
}

/// The stream's model from the settings file at `path`.
pub fn chat(path: &Path, model: &str) -> io::Result<ChatModel> {
    let settings = Settings::read(path)?;
    ChatModel::new(route(&settings, model)?, &settings.key()?)
}
