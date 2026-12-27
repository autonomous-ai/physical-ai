//! One earlier setting. The model supplies only a name. Only the mind adds
//! the identifier of the earlier act, after checking whose line it was.
use serde::{Deserialize, Serialize};

pub const PUT_BACK: &str = "put_back";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Back {
    Volume,
    Light,
    Pace,
    Voice,
}

impl Back {
    pub fn name(self) -> &'static str {
        match self {
            Self::Volume => crate::VOLUME,
            Self::Light => "light",
            Self::Pace => crate::SPEECH_SPEED,
            Self::Voice => crate::VOICE,
        }
    }

    pub fn owner(self) -> crate::Actor {
        match self {
            Self::Volume => crate::Actor::Voice,
            Self::Light => crate::Actor::Light,
            Self::Pace | Self::Voice => crate::Actor::Actions,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PutBack {
    pub setting: Back,
    pub original: String,
}

impl PutBack {
    pub fn read(args: &serde_json::Value) -> Option<Self> {
        serde_json::from_value::<Self>(args.clone())
            .ok()
            .filter(|r| crate::is_id(&r.original))
    }
}

/// One slot per setting, private to the program doing the write. Replace it
/// on the next write, including a restore. Never search past a mismatch.
#[derive(Clone, Debug)]
pub struct Previous<T> {
    pub ask: String,
    pub before: T,
    pub after: T,
}

impl<T: PartialEq> Previous<T> {
    pub fn target(&self, ask: &str, current: &T) -> Option<&T> {
        (self.ask == ask && &self.after == current && self.before != self.after)
            .then_some(&self.before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn put_back_needs_a_persons_line_and_a_fresh_id() {
        let accepted = |from: &str, by: Option<&str>, original: &str| {
            let request:crate::ActRequest=serde_json::from_value(json!({
                "id":"fresh","at_us":1,"cause":"l-1","asked_by":by,"from":from,
                "action":{"kind":"call","what":PUT_BACK,"args":{"setting":"pace","original":original}}
            })).unwrap();
            request.check().is_ok()
        };
        assert!(accepted("talk", Some("l-1"), "old"));
        assert!(!accepted("talk", Some("l-1"), "fresh"));
        assert!(!accepted("talk", None, "old"));
        for from in ["thought", "skill", "agent", "app"] {
            assert!(!accepted(from, Some("l-1"), "old"));
        }
    }

    #[test]
    fn only_a_named_setting_and_an_original_ask_go_to_the_owner() {
        let mut call = json!({"setting":"light","original":"a-1"});
        assert_eq!(PutBack::read(&call).unwrap().setting, Back::Light);
        call["value"] = 3.into();
        assert!(PutBack::read(&call).is_none());
        for name in ["last", "usage_reports", "watching_desk", ""] {
            assert!(PutBack::read(&json!({"setting":name,"original":"a-1"})).is_none());
        }
    }
}
