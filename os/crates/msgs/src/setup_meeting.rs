//! What a new lamp has not met yet (`setup/meeting`, contract 0.212): four facts, each told by the
//! program that owns it, and the first talk it ever had. Kept by `pai-setup meeting`; both minds are
//! told what is still open, and nothing leads them through it.
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};

/// What the lamp has met since it was set up. Every time is in Unix ms, and absent until then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupMeeting {
    /// The first talk with a person in it began. The lamp's own words begin none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_ms: Option<u64>,
    /// That talk was over: once, for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_ms: Option<u64>,
    /// A face was well in view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_ms: Option<u64>,
    /// Somebody's face is remembered, under their name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_ms: Option<u64>,
    /// The head was touched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub petted_ms: Option<u64>,
    /// Somebody called it by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called_ms: Option<u64>,
    /// The first update after setup is still owed: the lamp starts again when it is in.
    #[serde(default)]
    pub updating: bool,
}

impl SetupMeeting {
    pub const TYPE: &str = "pai_msgs/SetupMeeting";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "setup/meeting";

    /// The newest replaces the last; kept with no period and no lifespan.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.ended_ms.is_some() && self.began_ms.is_none() {
            return crate::invalid("a first talk that ended had begun".into());
        }
        Ok(())
    }

    /// Whether one of the four is still open, or the first update is owed: what `world/state` tells.
    pub fn open(&self) -> bool {
        self.updating
            || [self.seen_ms, self.face_ms, self.petted_ms, self.called_ms].contains(&None)
    }
}

/// The topic of what a new lamp has met.
pub fn setup_meeting_topics() -> Vec<(&'static str, Declaration)> {
    vec![(SetupMeeting::TOPIC, SetupMeeting::declaration())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_open_until_all_four_are_met_and_no_update_is_owed() {
        let mut met = SetupMeeting::default();
        assert_eq!(
            serde_json::to_string(&met).unwrap(),
            r#"{"updating":false}"#
        );
        assert!(met.open());
        met.seen_ms = Some(1);
        met.face_ms = Some(2);
        met.petted_ms = Some(3);
        assert!(met.open(), "nobody has called it yet");
        met.called_ms = Some(4);
        assert!(!met.open());
        met.updating = true;
        assert!(met.open());
        assert!(crate::declaration_of(SetupMeeting::TOPIC).is_some());
    }

    #[test]
    fn a_talk_that_ended_had_begun() {
        let said = |began_ms, ended_ms| SetupMeeting {
            began_ms,
            ended_ms,
            ..SetupMeeting::default()
        };
        assert!(said(None, None).check().is_ok());
        assert!(said(Some(1), None).check().is_ok());
        assert!(said(Some(1), Some(2)).check().is_ok());
        assert!(said(None, Some(2)).check().is_err());
    }
}
