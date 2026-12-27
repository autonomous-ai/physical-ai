//! `services/linked` (contract 0.191): which of a person's accounts are linked to the lamp, by name,
//! asked of `pai-services`, which keeps the links. No address and no key is in it.
use crate::Invalid;
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};

/// Asked for a person's line, or for a skill's moment. Private, as whose accounts are linked is theirs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicesLinkedRequest {
    /// The line it was asked in.
    pub line: String,
}

impl ServicesLinkedRequest {
    pub const SERVICE: &str = "services/linked";
    pub const STEM: &str = "pai_msgs/ServicesLinked";
    pub const TYPE: &str = "pai_msgs/ServicesLinkedRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/linked/request";
    /// Its askers, as the kernel names them: `pai-mind` for the line a person asks in, `pai-control`
    /// for an agent, with the line its work was asked for in, and `pai-thought` for whether the moment
    /// of a skill that reads one has come (its own id for a line).
    pub const CALLERS: &'static [Writer] = &[
        Writer::new("pai-mind.service", "pai"),
        Writer::new("pai-control.service", "pai"),
        Writer::new("pai-thought.service", "root"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        crate::brain_v3::check_id("line", &self.line)
    }
}

/// One linked account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedAccount {
    /// The service, as a person says it: `Gmail`.
    pub name: String,
    /// Its link has ended: they have to link it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ended: bool,
    /// Nothing can be read there the way they signed in: Google's sign-in for Gmail only sends (contract
    /// 0.383).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cant_read: bool,
    /// Nothing can be written there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cant_write: bool,
}

/// The answer: every one, each service once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicesLinkedReply {
    pub linked: Vec<LinkedAccount>,
}

impl ServicesLinkedReply {
    pub const TYPE: &str = "pai_msgs/ServicesLinkedReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "services/linked/reply";
    /// Its one writer, as the kernel names it.
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-services.service", "root")];
    /// Refused: nobody can say that the one who asks is the accounts' owner.
    pub const NOT_THE_OWNER: &str = "not_the_owner";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}
