use crate::{Error, Result};
use http::Uri;
use serde::{Deserialize, Serialize};
use std::{str::FromStr, time::Duration};

pub const GOOGLE_ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

/// Whether `secret` can go in a request's header: some ASCII, no space at
/// either end and no control character.
pub fn valid_credential(secret: &str) -> bool {
    !secret.is_empty()
        && secret.len() <= 4096
        && secret.trim() == secret
        && secret
            .bytes()
            .all(|byte| byte == b'\t' || (b' '..=b'~').contains(&byte))
}

/// The provider file's own waits. Both are finite.
#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    /// Ended input to the first output of its response.
    pub response: Duration,
    /// Ended input to the moment nothing is taken as no answer. It has to end
    /// before `response`. `None`: only `response` bounds the wait.
    pub unanswered: Option<Duration>,
}
impl Default for Timeouts {
    fn default() -> Self {
        Self {
            response: Duration::from_secs(30),
            unanswered: None,
        }
    }
}
impl Timeouts {
    fn validate(self) -> Result<()> {
        let least = Duration::from_millis(1);
        if self.response < least
            || self.response > Duration::from_secs(300)
            || self
                .unanswered
                .is_some_and(|wait| wait < least || wait >= self.response)
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(())
    }
}

/// Explicit provider thinking depth; absence retains the model's own default.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ThinkingLevel {
    Minimal,
    Low,
    Medium,
    High,
}
impl FromStr for ThinkingLevel {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "MINIMAL" => Ok(Self::Minimal),
            "LOW" => Ok(Self::Low),
            "MEDIUM" => Ok(Self::Medium),
            "HIGH" => Ok(Self::High),
            _ => Err(Error::InvalidConfiguration),
        }
    }
}

/// The provider file's values, checked one by one. It keeps only what a later
/// value is held against.
#[derive(Clone, Debug)]
pub struct SessionConfig {
    model: String,
    thinking_level: Option<ThinkingLevel>,
    thinking_budget: Option<u32>,
}
impl SessionConfig {
    /// Custom proxies are explicit WSS endpoints. Authentication belongs only in
    /// a private header; userinfo, queries and fragments are rejected entirely.
    pub fn new(endpoint: &str) -> Result<Self> {
        validate_endpoint(endpoint)?;
        Ok(Self {
            model: "gemini-3.8-live".into(),
            thinking_level: None,
            thinking_budget: None,
        })
    }
    pub fn model(mut self, model: &str) -> Result<Self> {
        if !identifier(model, 128) {
            return Err(Error::InvalidConfiguration);
        }
        validate_thinking_level(model, self.thinking_level)?;
        self.model = model.into();
        Ok(self)
    }
    pub fn voice(self, voice: &str) -> Result<Self> {
        identifier(voice, 64)
            .then_some(self)
            .ok_or(Error::InvalidConfiguration)
    }
    /// Select the model first. Known incompatible explicit requests fail;
    /// unknown proxy model capabilities remain the provider's responsibility.
    pub fn thinking_level(mut self, level: ThinkingLevel) -> Result<Self> {
        validate_thinking_level(&self.model, Some(level))?;
        if self.thinking_budget.is_some() {
            return Err(Error::InvalidConfiguration);
        }
        self.thinking_level = Some(level);
        Ok(self)
    }
    /// The most tokens the model may spend thinking before it answers; zero
    /// asks for none. Never together with a thinking level.
    pub fn thinking_budget(mut self, tokens: u32) -> Result<Self> {
        if self.thinking_level.is_some() || tokens > MAX_THINKING_BUDGET {
            return Err(Error::InvalidConfiguration);
        }
        self.thinking_budget = Some(tokens);
        Ok(self)
    }
    /// The conversation the service keeps: past `trigger` tokens the oldest
    /// turns go, down to `target`.
    pub fn context_window(self, trigger: u32, target: u32) -> Result<Self> {
        (target > 0 && target < trigger && trigger <= MAX_CONTEXT_TOKENS)
            .then_some(self)
            .ok_or(Error::InvalidConfiguration)
    }
    pub fn language_code(self, language_code: &str) -> Result<Self> {
        valid_language_code(language_code)
            .then_some(self)
            .ok_or(Error::InvalidConfiguration)
    }
    pub fn timeouts(self, timeouts: Timeouts) -> Result<Self> {
        timeouts.validate()?;
        Ok(self)
    }
}
/// A bound on what is accepted here, not a limit of the service.
pub const MAX_THINKING_BUDGET: u32 = 32_768;
/// The same, for the conversation the service is asked to keep.
pub const MAX_CONTEXT_TOKENS: u32 = 1_048_576;

fn validate_thinking_level(model: &str, level: Option<ThinkingLevel>) -> Result<()> {
    // These exact combinations are evidenced by the pinned V1 setup. Do not
    // infer capabilities of unknown aliases from substrings or clamp silently.
    if level.is_some() && model == "gemini-3.8-live"
        || level == Some(ThinkingLevel::Minimal) && model == "gemini-3.8-live-extended-thinking"
    {
        return Err(Error::InvalidConfiguration);
    }
    Ok(())
}
/// Whether `value` is a language tag this crate takes: the voice checks a
/// switch's value with it before passing it on, so the two never differ.
pub fn valid_language_code(value: &str) -> bool {
    // Bounded language/script/region/variant form, not a registry allowlist or
    // full BCP-47 extension/private-use parser. The provider checks support.
    if value.len() > 63 {
        return false;
    }
    let mut subtags = value.split('-');
    subtags.next().is_some_and(|language| {
        (2..=8).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_alphabetic())
    }) && subtags.all(|subtag| {
        (2..=8).contains(&subtag.len()) && subtag.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}
fn identifier(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
}
fn validate_endpoint(value: &str) -> Result<()> {
    if value.len() > 2048 || value.contains(['?', '#', '@']) {
        return Err(Error::InvalidConfiguration);
    }
    let uri: Uri = value.parse().map_err(|_| Error::InvalidConfiguration)?;
    if uri.scheme_str() != Some("wss")
        || uri.host().is_none_or(str::is_empty)
        || uri.authority().is_none()
    {
        return Err(Error::InvalidConfiguration);
    }
    Ok(())
}
