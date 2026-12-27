//! Semantic room-sound scores (#1669). This type grants no authority to react.
//! Capture, retention and final privacy checks remain the publisher's job.
use crate::Invalid;
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const SOUND_RAW_AGE_US: u64 = 2_000_000;
pub const SOUND_RESULT_AGE_US: u64 = 2_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundUnavailable {
    WarmingUp,
    Privacy,
    DeviceGap,
    Overloaded,
    InvalidModel,
    InferenceFailed,
    OwnVoice,
    OwnVoiceUnknown,
}

/// Missing voice state is not evidence that the lamp was quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnVoiceEvidence {
    Clear,
    Present,
    Unknown,
}

/// Independent model scores; their sum need not be one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundScores {
    pub speech: f32,
    pub music: f32,
    pub laughter: f32,
    /// A door (the highest of YAMNet's Door, Sliding door, Slam and
    /// Knock), and someone walking (#2562, guard mode's arrivals by
    /// sound). Added to version 1: an older pai-ears says neither, read
    /// as 0, which is no door and no footsteps.
    #[serde(default)]
    pub door: f32,
    #[serde(default)]
    pub footsteps: f32,
}

/// The styles of music the lamp has a dance for that the sound model can
/// name (#12464, the PM's 23:49 on 23 Dec 2026, item 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicStyle {
    Classical,
    HipHop,
    Jazz,
    Rock,
}

/// The most kinds told for one window: a bound on the message's size.
pub const SOUND_KINDS_MOST: usize = 5;

/// A kind of sound the model hears, by AudioSet's own name ("Dog", "Alarm clock").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundKind {
    pub name: String,
    pub score: f32,
}

/// The original source window and completion time, all on the capture clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundWindow {
    pub start_us: u64,
    pub end_us: u64,
    pub completed_us: u64,
    pub capture_epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum SoundClasses {
    /// No scores can survive in an unavailable message.
    Unavailable { reason: SoundUnavailable },
    Scored {
        model_id: String,
        window: SoundWindow,
        scores: SoundScores,
        own_voice: OwnVoiceEvidence,
        /// The music playing, likeliest style first, each of the four once:
        /// an order over the last 20 s of it, never a sureness, and there is
        /// one for a style that is none of the four too. Empty until 5 s of
        /// music were heard, and for a window with none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        styles: Vec<MusicStyle>,
        /// The likeliest kinds of sound in the window of all the model
        /// knows, surest first, each with its score: no bar was put on them,
        /// so a quiet room has some too, all unsure. Empty from an
        /// older pai-ears.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<SoundKind>,
    },
}

impl SoundClasses {
    pub const TYPE: &str = "pai_msgs/SoundClasses";
    pub const VERSION: u32 = 1;
    /// By the microphone in the base.
    pub const TOPIC: &str = "ears/classes";
    /// The same by the microphone in the head (contract 0.494), where the lamp's own voice is taken out. Read for what a sound is,
    /// and for nothing else: that board evens loudness out and makes speech of a laugh.
    pub const HEAD_TOPIC: &str = "ears/head_classes";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Duration::from_millis(500))
            .lasting(Duration::from_millis(1500))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let Self::Scored {
            model_id,
            window,
            scores,
            styles,
            kinds,
            ..
        } = self
        else {
            return Ok(());
        };
        if model_id.is_empty()
            || model_id.len() > 128
            || !model_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c))
        {
            return Err(Invalid(
                "sound model id is a bounded identifier, not a path".into(),
            ));
        }
        for (name, score) in [
            ("speech", scores.speech),
            ("music", scores.music),
            ("laughter", scores.laughter),
            ("door", scores.door),
            ("footsteps", scores.footsteps),
        ] {
            if !score.is_finite() || !(0.0..=1.0).contains(&score) {
                return Err(Invalid(format!(
                    "{name} score must be finite and within [0,1]"
                )));
            }
        }
        if kinds.len() > SOUND_KINDS_MOST
            || kinds
                .iter()
                .any(|kind| kind.name.is_empty() || !(0.0..=1.0).contains(&kind.score))
            || !kinds.is_sorted_by(|a, b| a.score >= b.score)
        {
            return Err(Invalid(format!(
                "at most {SOUND_KINDS_MOST} kinds of sound, surest first, each named and within [0,1]"
            )));
        }
        if styles
            .iter()
            .enumerate()
            .any(|(at, style)| styles[..at].contains(style))
        {
            return Err(Invalid("a music style is told once".into()));
        }
        if window.start_us >= window.end_us
            || window.end_us > window.completed_us
            || window.completed_us.saturating_sub(window.start_us) > SOUND_RAW_AGE_US
        {
            return Err(Invalid(
                "sound window, queue and inference must share the two-second raw age bound".into(),
            ));
        }
        Ok(())
    }

    /// Structural/source-age checks only. A caller must still verify clock,
    /// epoch, current privacy authority and final behaviour gates.
    pub fn check_at(&self, now_us: u64) -> Result<(), Invalid> {
        self.check()?;
        if let Self::Scored { window, .. } = self
            && (window.completed_us > now_us
                || now_us.saturating_sub(window.end_us) > SOUND_RESULT_AGE_US)
        {
            return Err(Invalid(
                "sound result is future-dated or too old at publication".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scored() -> SoundClasses {
        SoundClasses::Scored {
            model_id: "yamnet-fixture-v1".into(),
            window: SoundWindow {
                start_us: 1_000_000,
                end_us: 2_000_000,
                completed_us: 2_100_000,
                capture_epoch: 7,
            },
            scores: SoundScores {
                speech: 0.9,
                music: 0.9,
                laughter: 0.2,
                door: 0.1,
                footsteps: 0.0,
            },
            own_voice: OwnVoiceEvidence::Unknown,
            styles: Vec::new(),
            kinds: Vec::new(),
        }
    }

    #[test]
    fn the_likeliest_kinds_are_surest_first_and_left_out_when_there_are_none() {
        let kind = |name: &str, score| SoundKind {
            name: name.into(),
            score,
        };
        let mut value = scored();
        assert!(!serde_json::to_string(&value).unwrap().contains("kinds"));
        let mut told = |new: Vec<SoundKind>| {
            if let SoundClasses::Scored { kinds, .. } = &mut value {
                *kinds = new;
            }
            value.clone()
        };
        let good = told(vec![kind("Dog", 0.9), kind("Bark", 0.4)]);
        good.check().unwrap();
        let text = serde_json::to_string(&good).unwrap();
        assert!(
            text.contains(r#""kinds":[{"name":"Dog","score":"#),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<SoundClasses>(&text).unwrap(), good);
        for bad in [
            vec![kind("Bark", 0.4), kind("Dog", 0.9)],
            vec![kind("", 0.4)],
            vec![kind("Dog", f32::NAN)],
            vec![kind("Dog", 1.2)],
            vec![kind("Dog", 0.1); SOUND_KINDS_MOST + 1],
        ] {
            assert!(told(bad.clone()).check().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_styles_are_an_order_left_out_when_there_is_none() {
        let mut value = scored();
        let text = serde_json::to_string(&value).unwrap();
        assert!(!text.contains("styles"), "{text}");
        assert_eq!(serde_json::from_str::<SoundClasses>(&text).unwrap(), value);
        let SoundClasses::Scored { styles, .. } = &mut value else {
            unreachable!()
        };
        *styles = vec![MusicStyle::HipHop, MusicStyle::Jazz];
        value.check().unwrap();
        let text = serde_json::to_string(&value).unwrap();
        assert!(text.contains(r#""styles":["hip_hop","jazz"]"#), "{text}");
        assert_eq!(serde_json::from_str::<SoundClasses>(&text).unwrap(), value);
        let SoundClasses::Scored { styles, .. } = &mut value else {
            unreachable!()
        };
        styles.push(MusicStyle::HipHop);
        assert!(value.check().is_err());
    }

    #[test]
    fn scores_are_multilabel_and_missing_own_voice_is_not_clear() {
        let value = scored();
        assert!(value.check_at(2_100_000).is_ok());
        let mut json = serde_json::to_value(&value).unwrap();
        assert_eq!(json["own_voice"], "unknown");
        assert_eq!(
            serde_json::from_value::<SoundClasses>(json.clone()).unwrap(),
            value
        );
        json.as_object_mut().unwrap().remove("own_voice");
        assert!(serde_json::from_value::<SoundClasses>(json).is_err());
    }

    /// #2562: an older pai-ears says no door or footsteps; read as none.
    #[test]
    fn scores_without_a_door_or_footsteps_read_as_none() {
        let json = serde_json::json!({"speech": 0.1, "music": 0.2, "laughter": 0.0});
        let scores: SoundScores = serde_json::from_value(json).unwrap();
        assert_eq!((scores.door, scores.footsteps), (0.0, 0.0));
    }

    #[test]
    fn unavailable_cannot_carry_old_scores_or_a_source_window() {
        let value = SoundClasses::Unavailable {
            reason: SoundUnavailable::Privacy,
        };
        let mut json = serde_json::to_value(&value).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"status":"unavailable","reason":"privacy"})
        );
        assert!(value.check_at(u64::MAX).is_ok());
        json["scores"] = serde_json::json!({"speech":0,"music":1,"laughter":0});
        assert!(serde_json::from_value::<SoundClasses>(json).is_err());
    }

    #[test]
    fn old_or_reversed_windows_and_nonfinite_scores_are_refused() {
        for (start, end, completed, now) in [
            (2, 1, 3, 3),
            (1, 1, 3, 3),
            (1, 3, 2, 3),
            (1, 1_000_001, 2_000_002, 2_000_002),
            (1, 1_000_001, 1_100_001, 1_100_000),
            (1, 1_000_001, 1_100_001, 3_000_002),
        ] {
            let mut value = scored();
            if let SoundClasses::Scored { window, .. } = &mut value {
                *window = SoundWindow {
                    start_us: start,
                    end_us: end,
                    completed_us: completed,
                    capture_epoch: 7,
                };
            }
            assert!(value.check_at(now).is_err());
        }
        for score in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let mut value = scored();
            if let SoundClasses::Scored { scores, .. } = &mut value {
                scores.music = score;
            }
            assert!(value.check().is_err());
            let mut value = scored();
            if let SoundClasses::Scored { scores, .. } = &mut value {
                scores.door = score;
            }
            assert!(value.check().is_err());
        }
        let mut value = scored();
        if let SoundClasses::Scored { model_id, .. } = &mut value {
            *model_id = "/a/model.onnx".into();
        }
        assert!(value.check().is_err());
    }

    #[test]
    fn classification_has_its_own_expiring_latest_topic() {
        let declaration = SoundClasses::declaration();
        assert_eq!(declaration.kind, Kind::Latest);
        assert_eq!(declaration.period(), Some(Duration::from_millis(500)));
        assert_eq!(declaration.lifespan(), Some(Duration::from_millis(1500)));
        assert_eq!(
            crate::declaration_of(SoundClasses::TOPIC),
            Some(declaration)
        );
        assert_eq!(crate::first_topics().len(), 17);
        assert_ne!(SoundClasses::TOPIC, crate::RoomSound::TOPIC);
        assert_ne!(SoundClasses::TOPIC, crate::SuddenSound::TOPIC);
    }
}
