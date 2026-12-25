//! What can be read in a person's linked accounts (contract 0.273): `services/readable`, kept, is the
//! function a model is given for it, and `services/read` is one read, asked of `pai-services`, which
//! keeps the links. The whole answer is the account's data.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The function that reads the accounts linked now. It names whose services they are, so it stays on
/// the lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServicesReadable {
    /// As a model is told a function: what each account has to read. Absent when none can be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Its arguments, as JSON Schema. With `description` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
}

impl ServicesReadable {
    pub const TYPE: &str = "pai_msgs/ServicesReadable";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/readable";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = crate::ServicesLinkedReply::WRITERS;

    /// A kept value, said again only when an account was linked or its link ended.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let whole = match (&self.description, &self.parameters) {
            (None, None) => true,
            (Some(told), Some(parameters)) => !told.is_empty() && parameters.is_object(),
            _ => false,
        };
        whole
            .then_some(())
            .ok_or_else(|| Invalid("a function has its description and its parameters".into()))
    }
}

/// One read, asked for a person's line, by the mind alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServicesReadRequest {
    /// The line it was asked in.
    pub line: String,
    /// The function's arguments, as the model gave them.
    pub args: Value,
}

impl ServicesReadRequest {
    pub const SERVICE: &str = "services/read";
    pub const STEM: &str = "pai_msgs/ServicesRead";
    pub const TYPE: &str = "pai_msgs/ServicesReadRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/read/request";
    /// Its answer is somebody's mail.
    pub const PRIVATE: bool = true;
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-mind.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)?;
        (self.args.is_object())
            .then_some(())
            .ok_or_else(|| Invalid("a read's arguments are an object".into()))
    }
}

/// What came of it: one of the two.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServicesReadReply {
    /// What the account holds, as data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Why nothing was read, in words a person can be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl ServicesReadReply {
    pub const TYPE: &str = "pai_msgs/ServicesReadReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/read/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = crate::ServicesLinkedReply::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        (self.result.is_some() != self.why.is_some())
            .then_some(())
            .ok_or_else(|| Invalid("a read has what came or why nothing did".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_function_is_whole_and_a_read_has_one_end() {
        let of = |value: Value| serde_json::from_value::<ServicesReadable>(value).unwrap();
        for whole in [
            json!({}),
            json!({"description": "Read.", "parameters": {"type": "object"}}),
        ] {
            of(whole.clone()).check().unwrap();
            assert_eq!(serde_json::to_value(of(whole.clone())).unwrap(), whole);
        }
        assert!(of(json!({"description": "Read."})).check().is_err());
        assert!(of(json!({"parameters": {}})).check().is_err());
        let ask = |args: Value| ServicesReadRequest {
            line: "l-1".into(),
            args,
        };
        ask(json!({"service": "gmail"})).check().unwrap();
        assert!(ask(json!("gmail")).check().is_err());
        let end = |value: Value| serde_json::from_value::<ServicesReadReply>(value).unwrap();
        end(json!({"result": {"items": []}})).check().unwrap();
        end(json!({"why": "It isn't linked."})).check().unwrap();
        assert!(end(json!({})).check().is_err());
        assert!(end(json!({"result": 1, "why": "x"})).check().is_err());
    }
}
