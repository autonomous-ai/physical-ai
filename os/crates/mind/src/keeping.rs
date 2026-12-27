//! Two lines of live facts just before recent deeds for every person's question.
//! Read only the world already taken for the line, including the owners' stamps.
use pai_msgs::{MemoryKeeps, Observed, SenseFacts};
use serde::Deserialize;
use serde_json::Value;

pub(super) fn now(world: Option<&Value>, now_us: u64) -> SenseFacts {
    world
        .and_then(|v| v.get("signals")?.get("sensing"))
        .and_then(|v| SenseFacts::deserialize(v).ok())
        .unwrap_or_default()
        .at(now_us)
}

const UNKNOWN: &str = "not known right now";

fn state(reading: Option<Observed<bool>>) -> &'static str {
    match reading.map(|v| v.value) {
        Some(true) => "on",
        Some(false) => "off",
        None => UNKNOWN,
    }
}

fn stored(keeps: MemoryKeeps) -> String {
    let days = keeps.days;
    let words = if keeps.guests_only {
        format!(
            "You record speech as text. Guests' words last {days} days, others' until forgotten."
        )
    } else {
        format!("You record speech as text for {days} days.")
    };
    let pictures = if keeps.pictures {
        "You also save some still pictures on your own, with no expiry date."
    } else {
        "Saving new pictures is off."
    };
    let trace = match keeps.trace_hours {
        0 => "Private trace off".to_owned(),
        hours => format!("Private text trace up to {hours} hours"),
    };
    format!("{words} {pictures} {trace}.")
}

pub(super) fn note(f: SenseFacts) -> String {
    let kept = f
        .keeps
        .map(|v| stored(v.value))
        .unwrap_or_else(|| format!("Whether you record speech as text and for how long is {UNKNOWN}. Whether you save pictures or a private trace is also unknown."));
    format!(
        "\n\nMic/camera permission {}, speech mic {}, room mic {}, camera {}, desk watching {}. Online services hear the person too. They get voice audio to transcribe and words to answer, plus a picture for a requested look.\n\
         {kept} You keep no audio on the lamp. A recognized person can ask you to forget everything about them and confirm deletion.",
        state(f.gate),
        state(f.microphone),
        state(f.room_mic),
        state(f.camera),
        state(f.watching),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_expired_or_from_a_newer_clock_is_unknown() {
        let world = json!({"signals":{"sensing":{
            "gate":{"at_us":1,"value":true},
            "camera":{"at_us":9_000_000,"value":false},
            "keeps":{"at_us":1,"value":{"days":8,"guests_only":true,"pictures":true,"trace_hours":24}}
        }}});
        let old = note(now(Some(&world), 7_000_000));
        assert_eq!(old, note(now(None, 7_000_000)));
        assert!(!old.contains("camera off"));
        assert!(!old.contains("Private trace off"));
        assert!(!old.contains("8 days"));
        assert!(old.contains("and for how long is not known right now"));
        assert!(old.contains("Whether you save pictures or a private trace is also unknown"));
        assert!(!old.contains("You record speech"));
        assert!(!old.contains("You also save"));
        let before = note(now(Some(&world), 2));
        assert!(before.contains("Guests' words last 8 days"));
        assert!(before.contains("24 hours"));
        assert!(before.contains("camera not known right now"));
        assert_eq!(before.trim().lines().count(), 2);
    }

    #[test]
    fn no_picture_writer_says_nothing_about_old_photos() {
        let message = stored(MemoryKeeps {
            days: 5_u32.try_into().unwrap(),
            guests_only: false,
            pictures: false,
            trace_hours: 0,
        });
        assert!(message.contains("speech as text for 5 days"));
        assert!(message.contains("Saving new pictures is off."));
        assert!(message.contains("Private trace off"));
    }
}
