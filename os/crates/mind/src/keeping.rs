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
            "conversations as text (guests {days} days, others until forgotten, this setting does not identify the speaker)"
        )
    } else {
        format!("conversations as text for {days} days")
    };
    let pictures = if keeps.pictures {
        "occasional still photos with no expiry when watching is allowed and the camera is open"
    } else {
        "saving new pictures off"
    };
    let trace = if keeps.trace_hours == 0 { "off" } else { "on" };
    format!("Recordings here: {text}, {pictures}. Separate private text log {trace}.")
}

pub(super) fn note(f: SenseFacts) -> String {
    let devices = if f == SenseFacts::default() {
        "No current readings. Whether you can hear, see or watch right now is unknown. The question reaching you proves none of these.".to_owned()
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
    let voice = match (f.microphone, f.room_mic) {
        (Some(speech), Some(room)) if !speech.value && !room.value => {
            "Both mics are closed. No speech in the room reaches you or goes online through you now."
        }
        _ => "For a voice request, the speaker's audio goes online for transcription.",
    };
    format!(
        "\n\nYour own privacy facts now (already read): {devices} {voice} Words sent to you go online for answers, a requested view goes online as a photo. You cannot tell whether any human is listening nearby or online.\n\
        Local retention: the sound itself is transient on the lamp. {kept} Recognized people can request and confirm deletion. Answer just the privacy point asked in ONE short sentence. For missing facts say you don't know, without guessing or calling status again."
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
        assert!(!old.contains("private text log off"));
        assert!(!old.contains("8 days"));
        assert!(old.contains("how long is not known right now"));
        assert!(!old.contains("Recordings here:"));
        assert!(!old.contains("occasional still photos"));
        let before = note(now(Some(&world), 2));
        assert!(before.contains("guests 8 days"));
        assert!(before.contains("private text log on"));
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
        assert!(message.contains("private text log off"));
    }
}
