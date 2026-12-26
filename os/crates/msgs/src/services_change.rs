//! A change in a person's linked account, for an agent at its work (contract 0.328): `services/change`,
//! asked of `pai-services`, which keeps the sign-ins. Asked without `agreed` it changes nothing and says
//! all of what it would do; asked again with that, once the person said yes to it, it does it, if that is
//! still what it would do.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One change, asked for the work a person asked for. `pai-control` asks, once the work's skill may
/// write in the account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServicesChangeRequest {
    /// The line the work was asked for in.
    pub line: String,
    /// Which account, what to do there, and with what, as the agent gave them.
    pub args: Value,
    /// What it said it would do, and the person said yes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<WouldDo>,
}

impl ServicesChangeRequest {
    pub const SERVICE: &str = "services/change";
    pub const STEM: &str = "pai_msgs/ServicesChange";
    pub const TYPE: &str = "pai_msgs/ServicesChangeRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/change/request";
    /// It holds somebody's mail.
    pub const PRIVATE: bool = true;
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &'static [Writer] = crate::ServicesReadRequest::CALLERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)?;
        (self.args.is_object())
            .then_some(())
            .ok_or_else(|| Invalid("a change's arguments are an object".into()))
    }
}

/// What a change would do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WouldDo {
    /// What they are asked, in words for the person: all of it, but for `more`.
    pub read_back: String,
    /// What that leaves out, for them to hear first if they ask: the text of a mail that goes to the
    /// linked account's own address alone (contract 0.368).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<String>,
    /// The linked account it is made in.
    pub account: String,
    /// The addresses in it that something goes to. Whoever says yes has to have heard each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goes_to: Vec<String>,
}

/// What came of it: one of the three.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServicesChangeReply {
    /// Nothing is changed yet: this is what a yes would do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub would: Option<WouldDo>,
    /// It is done, and what the service said of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<Value>,
    /// Why it isn't, in words a person can be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// With `why`: it was handed over and no answer came, so it may be done all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsure: bool,
}

impl ServicesChangeReply {
    pub const TYPE: &str = "pai_msgs/ServicesChangeReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/change/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = crate::ServicesLinkedReply::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let ends = [
            self.would.is_some(),
            self.done.is_some(),
            self.why.is_some(),
        ];
        let one = ends.iter().filter(|end| **end).count() == 1;
        (one && (!self.unsure || self.why.is_some()))
            .then_some(())
            .ok_or_else(|| Invalid("a change is read back, or done, or has why it isn't".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_change_has_one_end_and_only_one_not_done_is_unsure() {
        let ask = |args: Value| ServicesChangeRequest {
            line: "l-1".into(),
            args,
            agreed: None,
        };
        ask(json!({"service": "gmail"})).check().unwrap();
        assert!(ask(json!("gmail")).check().is_err());
        let end = |value: Value| serde_json::from_value::<ServicesChangeReply>(value).unwrap();
        for good in [
            json!({"would": {"read_back": "Send it to Bo.", "account": "ana@example.test", "goes_to": ["bo@example.test"]}}),
            json!({"done": {"sent": true}}),
            json!({"why": "It isn't linked."}),
            json!({"why": "Gmail gave no answer.", "unsure": true}),
        ] {
            end(good).check().unwrap();
        }
        for bad in [
            json!({}),
            json!({"done": {}, "why": "x"}),
            json!({"done": {}, "unsure": true}),
        ] {
            assert!(end(bad).check().is_err());
        }
    }
}
