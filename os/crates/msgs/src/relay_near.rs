//! `relay/near` (contract 0.309, #2882): which of the relay's services have a nearer address now, as
//! the relay told `pai-cloud`, the one program that asks it. The lamp's own programs read it: each
//! asks its service there, with the relay's key, and at the relay's own address when that fails.
//! An address of a person's own is never replaced. No skill reads it and no journal says an address.
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The near addresses: none is the relay's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayNear {
    /// When the relay said so, on this boot's monotonic clock. An address that failed is tried
    /// again only once this is newer.
    pub read_us: u64,
    /// The talk's model: takes the place of the address that ends `/deepseek`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// The voice's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech: Option<String>,
    /// The recogniser's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<String>,
}

impl RelayNear {
    pub const TYPE: &str = "pai_msgs/RelayNear";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "relay/near";
    /// How often it is said again: a reader that begins later has it by then.
    pub const EVERY: Duration = Duration::from_secs(10);
    /// How long one is good for: with `pai-cloud` gone every service is at the relay's own address.
    pub const GOOD_FOR: Duration = Duration::from_secs(30);
    /// Its one writer, as the kernel names it. A reader takes it from nobody else: the relay's key
    /// goes where it says.
    pub const WRITERS: &'static [Writer] = &[Writer::new("pai-cloud.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::GOOD_FOR)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let near = [&self.chat, &self.speech, &self.listening];
        match near.into_iter().flatten().all(|url| usable(url)) {
            true => Ok(()),
            false => invalid("a near address is https, with a host and no user or query".into()),
        }
    }
}

/// Whether the relay's key may be sent to `url`.
pub fn usable(url: &str) -> bool {
    crate::own_model::https_url(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_near_address_is_https_and_none_is_left_out() {
        let none = RelayNear {
            read_us: 1,
            ..Default::default()
        };
        assert!(none.check().is_ok());
        assert_eq!(serde_json::to_string(&none).unwrap(), r#"{"read_us":1}"#);
        for (url, good) in [
            ("https://near.example/v1/deepseek", true),
            ("http://near.example/v1/deepseek", false),
            ("https://who@near.example/v1", false),
        ] {
            let chat = RelayNear {
                chat: Some(url.into()),
                ..none.clone()
            };
            assert_eq!(chat.check().is_ok(), good, "{url}");
        }
        assert_eq!(
            crate::declaration_of(RelayNear::TOPIC),
            Some(RelayNear::declaration())
        );
    }
}
