//! What is left of the Gemini Live client: the shape of a function a model may
//! call ([`Tool`], [`ToolCall`]), the bounds the voice still holds its notes,
//! pictures and functions to, and the checks on the provider file every
//! installed lamp has ([`SessionConfig`]). The client itself went with the
//! voice's Live route (23 Dec 2026): nothing here opens a connection.
#![forbid(unsafe_code)]

mod config;
pub mod wire;

pub use config::{
    GOOGLE_ENDPOINT, MAX_CONTEXT_TOKENS, MAX_THINKING_BUDGET, SessionConfig, ThinkingLevel,
    Timeouts, valid_credential, valid_language_code,
};
use serde::{Deserialize, Serialize};
use std::{fmt, time::Duration};

/// The oldest audio a request may bring. A person who speaks over the lamp
/// is held while the lamp falls silent and listens for more: up to 1.6 s of
/// that person's speech precedes the moment their request is accepted.
pub const MAX_INPUT_AGE: Duration = Duration::from_millis(2_500);
/// The most samples of 24 kHz sound in one piece of an answer: two seconds.
pub const MAX_OUTPUT_SAMPLES: usize = 48_000;
/// Largest JPEG sent beside speech.
pub const MAX_IMAGE_BYTES: usize = 64 * 1024;
/// Largest JPEG a look may send: the still of a look asked for at a side of
/// its own (`pai-eyes`, `full_look::LARGE_MOST_BYTES`), for writing on paper
/// (#941). Pictures with speech keep [`MAX_IMAGE_BYTES`].
pub const MAX_LOOK_IMAGE_BYTES: usize = 184 * 1024;
/// Functions one session may be told of.
pub const MAX_TOOLS: usize = 32;
/// The most bytes of a function's description [`Tool::validate`] takes. A
/// route holds its own ([`Tool::validate_within`], #8756).
pub const MOST_DESCRIPTION_BYTES: usize = 1_024;
/// The most a function's declared parameters, a call's arguments or an
/// answer to a call may be, as JSON text.
pub const MAX_TOOL_JSON_BYTES: usize = 4_096;
/// The most a session's instruction may be: a character file, and what the
/// runtime adds to it for one session.
pub const MAX_INSTRUCTION_BYTES: usize = 16_384;

/// A function the model may ask this side to run. The model names it and
/// gives arguments that fit `parameters`; what is run, and whether, is
/// decided by whoever receives the [`ToolCall`], never by the model.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    /// A lower-case letter, then up to 47 of `a-z`, `0-9` and `_`.
    pub name: String,
    /// What it does and when to call it, for the model. At most
    /// [`MOST_DESCRIPTION_BYTES`] unless the route says its own.
    pub description: String,
    /// A JSON Schema object for the arguments. Absent: it takes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<serde_json::Value>,
    /// Nothing is to be said on account of this function. It is declared
    /// as one the service need not wait for, and its answer is sent as one
    /// to take note of without generating anything. A request whose calls
    /// were all of this kind ends when the service completes the turn it
    /// made them in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
}
impl Tool {
    /// Whether it is well formed, with a description of at most
    /// [`MOST_DESCRIPTION_BYTES`].
    pub fn validate(&self) -> Result<()> {
        self.validate_within(MOST_DESCRIPTION_BYTES)
    }

    /// [`Tool::validate`] with a description of at most `most` bytes: a
    /// route's own bound (#8756).
    pub fn validate_within(&self, most: usize) -> Result<()> {
        let mut name = self.name.bytes();
        let named = name.next().is_some_and(|first| first.is_ascii_lowercase())
            && self.name.len() <= 48
            && name.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
        let described = !self.description.trim().is_empty()
            && self.description.len() <= most
            && !self.description.contains('\0');
        let shaped = self.parameters.as_ref().is_none_or(|parameters| {
            parameters.is_object() && parameters.to_string().len() <= MAX_TOOL_JSON_BYTES
        });
        if named && described && shaped {
            Ok(())
        } else {
            Err(Error::InvalidConfiguration)
        }
    }
}

/// One call the service made. `id` is the service's own and is empty when it
/// sent none; `args` is whatever JSON it sent, an empty object when it sent
/// nothing, and is not checked against the declared parameters here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

/// Which write to the service did not finish within its deadline
/// (the voice's `Fault::WriteTimeout`), so a connection lost that way says what it
/// was writing (the first builder on lampOS#705, `write_timeout`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Write {
    /// The session's setup, its first message.
    Setup,
    /// A block of the person's audio.
    Audio,
    /// A camera frame sent with speech.
    Image,
    /// A written turn with its picture: the lamp's look.
    Picture,
    /// A written turn without one.
    Written,
    /// An activity's start or end.
    Activity,
    /// The note that goes beside a request.
    Note,
    /// Context, between requests.
    Context,
    /// A tool's response.
    Tool,
    /// A ping or a pong.
    Keepalive,
}

/// A value that is not taken. It never says which, so that nothing private
/// is echoed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidConfiguration,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid configuration")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
