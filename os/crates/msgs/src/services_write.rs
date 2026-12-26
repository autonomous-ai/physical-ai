//! A change in a person's linked accounts: a mail sent, an event made (contract 0.280). It is made
//! ready first (`services/prepare`), read back to them, and sent once they say yes, by the action layer
//! (`services/send`). `pai-services` keeps the links and what waits.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The talk's function for a person's answer to what was read back, and the act it is.
pub const SERVICE_SEND: &str = "service_send";

/// A change to make ready, asked for a person's line, by the mind alone. It changes nothing yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServicesPrepareRequest {
    /// The line it was asked in.
    pub line: String,
    /// The arguments of the function in [`crate::ServicesOffered::write`], as the model gave them.
    pub args: Value,
}

impl ServicesPrepareRequest {
    pub const SERVICE: &str = "services/prepare";
    pub const STEM: &str = "pai_msgs/ServicesPrepare";
    pub const TYPE: &str = "pai_msgs/ServicesPrepareRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/prepare/request";
    /// It holds the words of somebody's mail.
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
            .ok_or_else(|| Invalid("a change's arguments are an object".into()))
    }
}

/// What waits for the person's yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepared {
    /// Its id, which the yes names.
    pub id: String,
    /// All of what will be done, to be read to them.
    pub read_back: String,
    /// The addresses in it, each as it stands there, but for the account's own: a yes is a yes to those.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goes_to: Vec<String>,
    /// How long it waits from now.
    pub waits_ms: u64,
}

/// What came of it: one of the two.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicesPrepareReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<Prepared>,
    /// Why nothing was made ready, in words a person can be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl ServicesPrepareReply {
    pub const TYPE: &str = "pai_msgs/ServicesPrepareReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/prepare/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = crate::ServicesLinkedReply::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        (self.ready.is_some() != self.why.is_some())
            .then_some(())
            .ok_or_else(|| Invalid("a change waits, or there is why it doesn't".into()))
    }
}

/// Why a [`SERVICE_SEND`] act has no end anybody knows: it was handed over, and may be done.
pub const MAY_BE_DONE: &str = "may_be_done";

/// The person's answer to what was read back, by the action layer alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicesSendRequest {
    /// The line they answered in. `pai-services` holds it to `call/verdict`.
    pub line: String,
    /// What was read back, by its id.
    pub id: String,
    /// Whether to do it. A no lets go of it.
    pub yes: bool,
}

impl ServicesSendRequest {
    pub const SERVICE: &str = "services/send";
    pub const STEM: &str = "pai_msgs/ServicesSend";
    pub const TYPE: &str = "pai_msgs/ServicesSendRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/send/request";
    /// Its answer names what was made.
    pub const PRIVATE: bool = true;
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-act.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    /// The answer in the arguments of a [`SERVICE_SEND`] act, said in `line`: `{id, yes}` alone.
    pub fn of(line: &str, args: &Value) -> Option<Self> {
        let fields = args.as_object().filter(|fields| fields.len() == 2)?;
        let ask = Self {
            line: line.to_owned(),
            id: fields.get("id")?.as_str()?.to_owned(),
            yes: fields.get("yes")?.as_bool()?,
        };
        ask.check().is_ok().then_some(ask)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)?;
        crate::brain_v3::check_id("id", &self.id)
    }
}

/// How it went: one of the two.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServicesSendReply {
    /// What was done, as the account's service said it, or that it was let go of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Why nothing was sent, in words a person can be told, or a short code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// It was handed to the service and no answer came: it may be done all the same, and `why` says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsure: bool,
}

impl ServicesSendReply {
    pub const TYPE: &str = "pai_msgs/ServicesSendReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/send/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = crate::ServicesLinkedReply::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        (self.result.is_some() != self.why.is_some() && !(self.unsure && self.result.is_some()))
            .then_some(())
            .ok_or_else(|| Invalid("it was done, or there is why it wasn't".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_yes_names_what_was_read_back_and_nothing_more() {
        let of = |args: Value| ServicesSendRequest::of("l-2", &args);
        let yes = of(json!({"id": "w-1", "yes": true})).unwrap();
        assert_eq!((yes.id.as_str(), yes.yes), ("w-1", true));
        for not in [
            json!({"id": "w-1"}),
            json!({"yes": true}),
            json!({"id": "", "yes": true}),
            json!({"id": "w-1", "yes": "yes"}),
            json!({"id": "w-1", "yes": true, "to": "x@example.test"}),
        ] {
            assert_eq!(of(not.clone()), None, "{not}");
        }
        assert_eq!(
            ServicesSendRequest::of("", &json!({"id": "w-1", "yes": true})),
            None
        );
        assert!(ServicesPrepareReply::default().check().is_err());
        assert!(ServicesSendReply::default().check().is_err());
    }
}
