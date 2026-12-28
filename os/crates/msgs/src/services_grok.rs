//! A person's spoken question to the optional Ask Grok skill. Private both ways.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};

/// No tool, account, model arguments or conversation history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServicesGrokRequest {
    pub line: String,
    pub question: String,
}

impl ServicesGrokRequest {
    pub const SERVICE: &str = "services/ask_grok";
    pub const STEM: &str = "pai_msgs/ServicesGrok";
    pub const TYPE: &str = "pai_msgs/ServicesGrokRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/ask_grok/request";
    /// It holds what a person said.
    pub const PRIVATE: bool = true;
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-mind.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)?;
        if self.question.trim().is_empty() || self.question.chars().any(char::is_control) {
            return Err(Invalid("expected one spoken question".into()));
        }
        Ok(())
    }
}

/// Only the connector's quoted summary, or why it could not answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServicesGrokReply {
    Summary(String),
    Refused(String),
}

impl ServicesGrokReply {
    pub const TYPE: &str = "pai_msgs/ServicesGrokReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/ask_grok/reply";
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-services.service", "root")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}
