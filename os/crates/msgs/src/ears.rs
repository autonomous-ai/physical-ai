//! What the room microphone hears, as levels only (`pai-ears`,
//! `docs/ears.md`). No sound is in either message.
use crate::Invalid;
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The quietest a level is said to be, in dBFS: digital silence is said as
/// this, never as minus infinity.
pub const EARS_SILENCE_DB: f32 = -120.0;

fn level(name: &str, value: f32) -> Result<(), Invalid> {
    if value.is_finite() && (EARS_SILENCE_DB..=0.0).contains(&value) {
        Ok(())
    } else {
        Err(Invalid(format!(
            "{name} is {value}: dBFS from {EARS_SILENCE_DB} to 0"
        )))
    }
}

/// How loud the room is at the lamp now (`ears/level`): the last 100 ms of
/// the room microphone against the room's own quiet, in dBFS.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomSound {
    /// Room microphone level over the last 100 ms in dBFS, relative to digital full
    /// scale.
    pub level_db: f32,
    /// Background level in dBFS, the tenth percentile of the last 30 s without the
    /// robot's voice. Absent until two seconds of such audio are available.
    pub floor_db: Option<f32>,
    /// Whether the robot was speaking or had just stopped during this measurement.
    pub own_voice: bool,
}

impl RoomSound {
    pub const TYPE: &str = "pai_msgs/RoomSound";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "ears/level";

    /// The level now replaces the one before, ten times a second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Duration::from_millis(100))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        level("level_db", self.level_db)?;
        match self.floor_db {
            Some(floor) => level("floor_db", floor),
            None => Ok(()),
        }
    }
}

/// A sudden sound the lamp can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuddenKind {
    Knock,
    Clap,
    Glass,
}

/// A sudden sound in the room (`ears/sudden`), told in two ways: a knock, a clap
/// or glass breaking that the sound model names, however quiet it is; and any
/// sound that rose far out of the quiet, before anybody knows what it is. A
/// loud knock is told both ways, the second time by name.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuddenSound {
    /// Its name. None for a loud one that has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<SuddenKind>,
    /// The model's share for that name among all it knows, 0 to 1. Nothing is
    /// kept back by it: who reads it decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure: Option<f32>,
    /// Level of the loudest 20 ms of the sound in dBFS.
    pub peak_db: f32,
    /// The room's quiet in dBFS.
    pub floor_db: f32,
    /// How long it was 10 dB or more over the quiet: of the 300 ms a loud one is watched, or of
    /// the second a named one is in.
    pub loud_ms: u32,
    /// Whether it was loud for under 200 ms.
    pub short: bool,
    /// Elapsed time to this report: from its start, or from a named one's loudest moment.
    pub ago_ms: u32,
}

impl SuddenSound {
    /// Whether it is one to look up at: a sound with a name, or a short one.
    /// A long one with none is a voice beginning, a chair or music.
    pub fn startles(&self) -> bool {
        self.what.is_some() || self.short
    }

    pub const TYPE: &str = "pai_msgs/SuddenSound";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "ears/sudden";

    /// Each is over when it has been sent. None is promised.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        level("peak_db", self.peak_db)?;
        level("floor_db", self.floor_db)?;
        if let Some(sure) = self.sure
            && !(0.0..=1.0).contains(&sure)
        {
            return Err(Invalid(format!("sure is {sure}: a share from 0 to 1")));
        }
        if self.peak_db < self.floor_db {
            return Err(Invalid(format!(
                "peak_db {} is under floor_db {}",
                self.peak_db, self.floor_db
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_level_is_two_levels_and_whether_the_lamp_was_speaking() {
        let heard = RoomSound {
            level_db: -44.5,
            floor_db: Some(-51.0),
            own_voice: false,
        };
        let text = serde_json::to_string(&heard).unwrap();
        assert_eq!(
            text,
            "{\"level_db\":-44.5,\"floor_db\":-51.0,\"own_voice\":false}"
        );
        assert_eq!(serde_json::from_str::<RoomSound>(&text).unwrap(), heard);
        assert_eq!(heard.check(), Ok(()));
        let unknown = RoomSound {
            floor_db: None,
            ..heard
        };
        assert_eq!(unknown.check(), Ok(()));
        let odd = RoomSound {
            level_db: 3.0,
            ..heard
        };
        assert!(odd.check().unwrap_err().0.contains("level_db"));
        let declared = RoomSound::declaration();
        assert_eq!(
            (declared.kind, declared.period()),
            (Kind::Latest, Some(Duration::from_millis(100)))
        );
    }

    #[test]
    fn a_sudden_sound_is_how_loud_out_of_what_quiet_and_for_how_long() {
        let heard = SuddenSound {
            what: Some(SuddenKind::Knock),
            sure: Some(0.8),
            peak_db: -14.0,
            floor_db: -50.5,
            loud_ms: 60,
            short: true,
            ago_ms: 300,
        };
        let text = serde_json::to_string(&heard).unwrap();
        assert!(text.contains(r#""what":"knock""#), "{text}");
        assert_eq!(serde_json::from_str::<SuddenSound>(&text).unwrap(), heard);
        let odd = SuddenSound {
            sure: Some(1.1),
            ..heard
        };
        assert!(odd.check().is_err());
        let unnamed = SuddenSound {
            what: None,
            sure: None,
            ..heard
        };
        let long = |sound| SuddenSound {
            short: false,
            ..sound
        };
        assert!(heard.startles() && long(heard).startles() && unnamed.startles());
        assert!(!long(unnamed).startles(), "a voice beginning");
        let older = serde_json::to_string(&unnamed).unwrap();
        assert!(!older.contains("what") && !older.contains("sure"));
        assert_eq!(
            serde_json::from_str::<SuddenSound>(&older).unwrap().what,
            None
        );
        assert_eq!(heard.check(), Ok(()));
        let odd = SuddenSound {
            peak_db: -60.0,
            ..heard
        };
        assert!(odd.check().unwrap_err().0.contains("under"));
        let declared = SuddenSound::declaration();
        assert_eq!((declared.kind, declared.period()), (Kind::Event, None));
    }
}
