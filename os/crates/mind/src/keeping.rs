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
    let text = if keeps.guests_only {
        format!(
            "conversations as text (if guest {days} days, otherwise until forgotten, this setting gives no identity)"
        )
    } else {
        format!("conversations as text for {days} days")
    };
    let pictures = if keeps.pictures {
        "selected moments as still photos with no expiry"
    } else {
        "saving new pictures off"
    };
    let trace = if keeps.trace_hours == 0 { "off" } else { "on" };
    format!(
        "Recordings here: {text}. Photo storage policy: {pictures}. Separate local processing trace {trace}."
    )
}

pub(super) fn note(f: SenseFacts) -> String {
    let devices = if f == SenseFacts::default() {
        "No current readings. Hearing, camera and watching status unknown.".to_owned()
    } else {
        format!(
            "Mic/camera permission {}, speech mic {}, room mic {}, camera {}, permission to watch the desk on your own {}.",
            state(f.gate),
            state(f.microphone),
            state(f.room_mic),
            state(f.camera),
            state(f.watching),
        )
    };
    let kept = f.keeps.map(|v| stored(v.value)).unwrap_or_else(|| {
        format!("Whether text or photos are stored here and for how long is {UNKNOWN}. Storage may be active.")
    });
    let vision = match (
        f.gate.map(|g| g.value),
        f.camera.map(|c| c.value),
        f.watching.map(|w| w.value),
    ) {
        (Some(false), _, _) | (_, Some(false), _) => {
            "No new pictures or visual uploads now, regardless of desk setting."
        }
        (Some(true), Some(true), Some(false)) => {
            "No automatic watching or saving new moments. A requested look sends a photo online."
        }
        (Some(true), Some(true), Some(true)) => {
            "Sequences of pictures can go online without being asked, also a photo for a requested look."
        }
        (_, _, Some(false)) => {
            "Automatic watching disabled. A requested look needs a working camera."
        }
        _ => "Whether pictures can go online now is unknown.",
    };
    let voice = match (f.microphone, f.room_mic) {
        (Some(speech), Some(room)) if !speech.value && !room.value => {
            "Both mics are closed. No new sound from the room."
        }
        _ if f.gate.is_some_and(|g| !g.value) => "Hearing disabled by the gate.",
        _ => {
            "When hearing is active, detected speech goes online for transcription even before you know who it addresses."
        }
    };
    format!(
        "\n\nPrivacy status (already read): {devices} {vision} On this lamp sound is temporary. {kept} Recognized people can request and confirm deletion.\n\
        Who hears: {voice} Prior words and context can still go online for answers or learning, even with mics off. Human listeners and service retention unknown. Answer only the privacy point asked, in ONE short sentence. For missing facts say you don't know, without guessing or calling status again."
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
        assert!(old.contains("Storage may be active"));
        assert!(!old.contains("Both mics are closed"));
        assert!(!old.contains("camera off"));
        assert!(!old.contains("Separate local processing trace off"));
        assert!(!old.contains("8 days"));
        assert!(old.contains("how long is not known right now"));
        assert!(!old.contains("Recordings here:"));
        assert!(!old.contains("selected moments as still photos"));
        let before = note(now(Some(&world), 2));
        assert!(before.contains("if guest 8 days, otherwise until forgotten"));
        assert!(before.contains("selected moments as still photos"));
        assert!(before.contains("Separate local processing trace on"));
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
        assert!(message.contains("conversations as text for 5 days"));
        assert!(message.contains("saving new pictures off."));
        assert!(message.contains("Separate local processing trace off"));
    }
}
