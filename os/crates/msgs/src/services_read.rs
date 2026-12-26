//! One read in a person's linked account, for an agent at its work (contract 0.311): `services/read`,
//! asked of `pai-services`, which keeps the sign-ins. The answer is the account's data, and no order.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One read, asked for the work a person asked for. `pai-control` asks, once the work's skill names
/// the account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServicesReadRequest {
    /// The line the work was asked for in.
    pub line: String,
    /// Which account, what of it, and with what, as the agent gave them.
    pub args: Value,
    /// The work does a skill that came with the lamp: it may read a mail whole, as "what does Anna
    /// write?" asks (contract 0.328). `pai-control` says so, by the skill's own folder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lamps_own: bool,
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
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-control.service", "pai")];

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
    fn a_read_has_one_end() {
        let ask = |args: Value| ServicesReadRequest {
            line: "l-1".into(),
            args,
            lamps_own: false,
        };
        ask(json!({"service": "gmail"})).check().unwrap();
        // Said only of the lamp's own: whoever doesn't say it reads as before.
        assert!(json!(ask(json!({})))["lamps_own"].is_null());
        assert!(ask(json!("gmail")).check().is_err());
        let end = |value: Value| serde_json::from_value::<ServicesReadReply>(value).unwrap();
        end(json!({"result": {"items": []}})).check().unwrap();
        end(json!({"why": "It isn't linked."})).check().unwrap();
        assert!(end(json!({})).check().is_err());
        assert!(end(json!({"result": 1, "why": "x"})).check().is_err());
    }
}
