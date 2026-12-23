//! Where the stream's model is asked: the voice's settings file for the relay and the key, the
//! stream's own model on its own route there, thinking off. The voice's `llm_extra` is the
//! voice's model's (DeepSeek's `thinking`, say) and is never sent to the stream's.
use pai_mind::model::{Ask, ChatModel, REPLY_TEMPERATURE, Route, Settings, allowed_url};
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

/// An OpenAI-compatible base for `model`: on the relay, `.../ai` gains `/v1`, and a Qwen model
/// goes on the relay's Qwen route, `.../ai/v1/qwen/v1`, where the desk trials asked it (its
/// `.../ai/v1` is the voice's DeepSeek route, which refuses a Qwen model: every step's 400 on
/// the main test lamp, 23 Dec 04:36, #11876 c7968912889). The relay given as `.../ai/v1` is
/// taken as its `.../ai`. Any other base is taken as it is.
pub fn base(url: &str, model: &str) -> String {
    let base = url.trim_end_matches('/');
    // The relay's `.../ai/v1`, as a settings file may already give it, is its `.../ai`.
    let base = match base.strip_suffix("/v1") {
        Some(ai) if base.contains(RELAY_HOST) && ai.ends_with("/ai") => ai,
        _ => base,
    };
    if base.contains(RELAY_HOST) && base.ends_with("/ai") {
        if model.starts_with("qwen/") {
            format!("{base}/v1/qwen/v1")
        } else {
            format!("{base}/v1")
        }
    } else {
        base.to_owned()
    }
}

/// The route for `model`: on `model_base` when given (`--model-base`), else on the settings'
/// `llm_base_url` as [`base`] takes it, at the reply temperature with thinking off, and nothing
/// of the voice's `llm_extra`.
pub fn route(settings: &Settings, model: &str, model_base: Option<&str>) -> io::Result<Route> {
    let base = match model_base {
        Some(given) => given.trim_end_matches('/').to_owned(),
        None => base(&settings.llm_base_url, model),
    };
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
        model: model.to_owned(),
        extra,
        deepseek: false,
    })
}

/// The stream's model from the settings file at `path`: a refusal says the service's reason in
/// the journal (its error's fields, 300 bytes at most).
/// With it, the route's path for the journal (never the host or the key).
pub fn chat(path: &Path, model: &str, model_base: Option<&str>) -> io::Result<(ChatModel, String)> {
    let settings = Settings::read(path)?;
    let route = route(&settings, model, model_base)?;
    let told = told_path(&route.url);
    let chat = ChatModel::new(route, &settings.key()?)?.telling_refusals();
    Ok((chat, told))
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
