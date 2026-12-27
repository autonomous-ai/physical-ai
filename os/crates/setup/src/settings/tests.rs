//! What the settings program keeps and answers, on a folder of the test's own.
use super::*;
use pai_msgs::consent::{
    BY_APP, BY_VOICE, FACE_EXPRESSIONS, OLD_NOS_DONE, ROOM_SOUNDS, SEEN_ACTIVITY,
    SEEN_ACTIVITY_LOCK, allowed, bytes, file_in, kept_no, mark_in, no_bytes, read,
};
use std::cell::RefCell;
use std::path::PathBuf;

#[test]
fn pace_is_kept_before_answering_and_leaves_the_voice_alone() {
    let files = Files::new("pace");
    let language = files.0.join("language");
    let voice = files.0.join("voice");
    std::fs::write(&voice, "Brian\n").unwrap();
    let path = files.0.join(pai_msgs::SPEECH_SPEED_FILE);
    let ask = |value| {
        answered(
            &json!({"line":"l-1","name":"speech_speed","value":value}),
            &|_, word| pace(&language, None, word),
        )
    };
    // The first one kept is no change when they hear none by it.
    for (word, was) in [
        ("normal", "normal"),
        ("slow", "normal"),
        ("slow", "slow"),
        ("fast", "slow"),
        ("normal", "fast"),
    ] {
        let (reply, changed) = (ask(word).unwrap(), word != was);
        assert_eq!(reply["was"], was);
        assert_eq!(reply["value"], word);
        assert_eq!(reply["changed"], changed);
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), word);
    }
    assert!(ask("0.1").is_err());
    assert!(pace(&language, Some("Phonon"), "slow").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "normal\n");
    assert_eq!(std::fs::read_to_string(&voice).unwrap(), "Brian\n");
    assert!(pace(&voice.join("language"), None, "slow").is_err());
}

/// A consent folder of its own, and the file an old setup kept in it.
struct Files(PathBuf);
impl Files {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        Self(folder)
    }
    fn setup(&self) -> PathBuf {
        self.0.join("progress.json")
    }
    /// The old setup's steps, each with its outcome and time.
    fn kept(&self, steps: &[(&str, &str, u64)]) {
        let steps: serde_json::Map<_, _> = steps
            .iter()
            .map(|(step, outcome, at)| {
                let kept = serde_json::json!({"outcome": outcome, "at_unix_s": at});
                ((*step).to_owned(), kept)
            })
            .collect();
        let whole = serde_json::json!({"steps": steps, "owner": "Name A"});
        std::fs::write(self.setup(), whole.to_string()).unwrap();
    }
    fn start(&self, by_default: bool) {
        ready(&self.0, &self.setup(), by_default);
    }
    fn at(&self, key: &str) -> PathBuf {
        file_in(&self.0, key).unwrap()
    }
    fn done(&self) -> bool {
        self.0.join(OLD_NOS_DONE).exists()
    }
}
impl Files {
    fn yes(&self, key: &str, at: u64) {
        let held = consent::hold(&self.0).unwrap();
        held.keep_yes(key, at, BY_VOICE).unwrap();
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A kept file's bytes with its revision taken out (#5500): every held write adds a fresh one, so the rest is
/// compared byte for byte.
fn sans_rev(path: &Path) -> Vec<u8> {
    let mut kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(kept["rev"].as_str().is_some(), "{kept}");
    kept.as_object_mut().unwrap().remove("rev");
    serde_json::to_vec(&kept).unwrap()
}

/// A start puts the consent folder's revisions in place while none are there, so the app's first `consent.get`
/// gives one a set can match, never `unknown`.
#[test]
fn a_start_keeps_the_consent_revisions() {
    let files = Files::new("revs");
    let rev = || {
        pai_msgs::consent::rev(
            &files.0,
            FACE_EXPRESSIONS,
            &pai_msgs::consent::Revs::read(&files.0),
        )
    };
    assert_eq!(rev(), pai_msgs::consent::REV_UNKNOWN);
    files.start(false);
    let first = rev();
    assert!(first.starts_with(pai_msgs::consent::GONE), "{first}");
    // A later start leaves them as they are.
    files.start(false);
    assert_eq!(rev(), first);
}

/// A yes said by voice lasts until its no, with or without the file the old setup kept, and whatever that file says.
#[test]
fn a_yes_said_by_voice_is_there_after_a_restart() {
    for by_default in [false, true] {
        let files = Files::new("restart");
        for key in [ROOM_SOUNDS, FACE_EXPRESSIONS, SEEN_ACTIVITY] {
            files.yes(key, 60);
        }
        for old in [None, Some("later"), Some("skipped")] {
            if let Some(outcome) = old {
                files.kept(&[(ROOM_SOUNDS, outcome, 40), (FACE_EXPRESSIONS, outcome, 40)]);
            }
            files.start(by_default);
            for key in [ROOM_SOUNDS, FACE_EXPRESSIONS, SEEN_ACTIVITY] {
                assert_eq!(sans_rev(&files.at(key)), bytes(key, 60, BY_VOICE), "{key}");
            }
        }
    }
}

/// The first builder's ruling c7002724376 on #7767: a "no" in an old setup, said while a "no" removed the file, is
/// kept as a no on the first start with the switch on, at the "no"'s time; once, so a later yes stays a yes; and
/// never over a file already there.
#[test]
fn with_the_switch_on_an_old_no_is_kept_as_a_no_once() {
    for (step, other) in [
        (FACE_EXPRESSIONS, ROOM_SOUNDS),
        (ROOM_SOUNDS, FACE_EXPRESSIONS),
    ] {
        let files = Files::new(step);
        files.kept(&[(step, "skipped", 40)]);
        files.start(false);
        assert!(!files.at(step).exists());
        assert!(!files.done(), "off: nothing written");
        files.start(true);
        assert!(!allowed(&files.at(step), step, true), "{step} reads as on");
        assert_eq!(sans_rev(&files.at(step)), no_bytes(step, 40, BY_VOICE));
        assert!(
            !files.at(other).exists(),
            "a step not declined stays the default"
        );
        assert!(files.done());
        files.yes(step, 60);
        for _ in 0..2 {
            files.start(true);
            assert!(
                allowed(&files.at(step), step, true),
                "{step}'s later yes undone"
            );
        }
        // Never over a file already there: an app's yes stands.
        let files = Files::new(step);
        files.kept(&[(step, "skipped", 40)]);
        let app = bytes(step, 70, BY_APP);
        std::fs::write(files.at(step), &app).unwrap();
        files.start(true);
        assert_eq!(std::fs::read(files.at(step)).unwrap(), app);
    }
}

/// The first builder's c7003588081 on #7767: the app's mark beside no seen-activity yes (a stop, an app's off or a
/// forget from before the default) is a no, kept once at the mark's time; a yes there is left.
#[test]
fn with_the_switch_on_a_mark_beside_no_seen_activity_yes_keeps_a_no() {
    const MARK: &[u8] = br#"{"version":1,"after_unix_ms":9000}"#;
    let files = Files::new("mark");
    let seen = files.at(SEEN_ACTIVITY);
    std::fs::write(mark_in(&files.0), MARK).unwrap();
    files.start(false);
    assert!(!seen.exists(), "off: nothing written");
    files.start(true);
    assert_eq!(sans_rev(&seen), no_bytes(SEEN_ACTIVITY, 9, BY_VOICE));
    assert!(!allowed(&seen, SEEN_ACTIVITY, true));
    // An app's yes beside its mark stands.
    let files = Files::new("mark");
    let seen = files.at(SEEN_ACTIVITY);
    std::fs::write(mark_in(&files.0), MARK).unwrap();
    let yes = bytes(SEEN_ACTIVITY, 9, BY_APP);
    std::fs::write(&seen, &yes).unwrap();
    files.start(true);
    assert_eq!(std::fs::read(&seen).unwrap(), yes);
    // No mark and no yes: nothing to keep, the default once done.
    let files = Files::new("mark");
    let seen = files.at(SEEN_ACTIVITY);
    assert!(!allowed(&seen, SEEN_ACTIVITY, true), "before the migration");
    files.start(true);
    assert!(!seen.exists());
    assert!(allowed(&seen, SEEN_ACTIVITY, true), "after it");
}

/// Heron's P3s on #7940: a lock not taken, or a file that can't be read, writes nothing and no done mark; a no not
/// kept leaves no done mark and is kept at the next start; a "no" kept with no time (0) is kept at now.
#[test]
fn a_failed_migration_writes_no_done_mark_and_is_tried_again() {
    let files = Files::new("failed");
    let (face, room) = (files.at(FACE_EXPRESSIONS), files.at(ROOM_SOUNDS));
    std::fs::write(files.setup(), "{").unwrap();
    files.start(true);
    assert!(!files.done());
    files.kept(&[
        (FACE_EXPRESSIONS, "skipped", 0),
        (ROOM_SOUNDS, "skipped", 41),
    ]);
    // The lock can't be taken (a folder in its place): nothing written.
    let lock = files.0.join(SEEN_ACTIVITY_LOCK);
    let _ = std::fs::remove_file(&lock);
    std::fs::create_dir(&lock).unwrap();
    files.start(true);
    assert!(!face.exists() && !room.exists() && !files.done());
    std::fs::remove_dir(&lock).unwrap();
    // The face no can't be written (a folder where it is written beside): room sounds kept, no done mark.
    let next = face.with_extension("change-next");
    std::fs::create_dir(&next).unwrap();
    files.start(true);
    assert!(!face.exists() && kept_no(&room, ROOM_SOUNDS) && !files.done());
    // The next start keeps it, at now for a "no" kept at 0.
    std::fs::remove_dir(&next).unwrap();
    let before = pai_msgs::consent::now_unix_ms() / 1000;
    files.start(true);
    let kept = read(&face, FACE_EXPRESSIONS);
    assert!(kept.no && kept.at_unix_s.is_some_and(|at| at >= before));
    assert!(files.done());
}

/// A stop is a no given by voice for what they do and for their faces both, and the lamp's own answer
/// is the only word on it; looking again is said by pai-seen itself. Asked twice, nothing changes and
/// it says so.
#[test]
fn looking_is_stopped_and_begun_again_by_asking() {
    let files = Files::new("asked");
    files.start(true);
    let was = RefCell::new(String::new());
    let told = |on| {
        let kept = watch(&files.0, true, on).unwrap();
        assert_eq!(kept.value, if on { "on" } else { "off" });
        for key in [SEEN_ACTIVITY, FACE_EXPRESSIONS] {
            assert_eq!(allowed(&files.at(key), key, true), on, "{key}");
        }
        was.replace(kept.was.unwrap());
        if on {
            let note = kept.note.as_deref().unwrap();
            assert!(note.contains("now and then"));
            assert!(note.contains("meals, drinks"));
            assert!(note.contains("keep none of the pictures"));
        } else {
            // What "off" leaves is said too.
            assert!(kept.note.is_some());
        }
        kept.changed
    };
    // On by default: nothing to begin, and no file is written for it.
    assert!(!told(true));
    assert!(!files.at(SEEN_ACTIVITY).exists());
    assert!(told(false));
    let no = read(&files.at(SEEN_ACTIVITY), SEEN_ACTIVITY);
    assert!(no.no && no.by.as_deref() == Some(BY_VOICE));
    assert!(!told(false));
    assert!(told(true));
    // Their face alone was off: it is on again, with nothing new for pai-seen to say.
    let held = consent::hold(&files.0).unwrap();
    held.keep_no(FACE_EXPRESSIONS, 70, BY_APP).unwrap();
    drop(held);
    assert!(told(true));
    assert_eq!(was.take(), "on for what they do, off for their faces");
}

/// A stop is newer than every yes the app sent before it, and one that can't be kept is told as not kept.
#[test]
fn a_stop_raises_the_apps_mark_and_a_failed_one_is_told() {
    let files = Files::new("mark-raised");
    files.start(true);
    let before = consent::now_unix_ms();
    watch(&files.0, true, false).unwrap();
    assert!(consent::read_mark(&mark_in(&files.0)).is_some_and(|mark| mark >= before));
    assert_eq!(
        watch(&files.0.join("gone"), true, false).unwrap_err(),
        "not_kept"
    );
}

#[test]
fn an_ask_is_kept_as_asked_and_answered_with_what_came_of_it() {
    let asked = RefCell::new(None);
    let keep = |name: &str, value: &str| {
        asked.replace(Some((name.to_owned(), value.to_owned())));
        Ok(VoiceSetReply {
            value: value.to_owned(),
            was: None,
            changed: true,
            note: None,
        })
    };
    for (name, value) in [
        ("watching_desk", "off"),
        ("language", "es"),
        ("voice", "Brian"),
        ("speech_speed", "slow"),
    ] {
        let ask = json!({"line": "l-1", "name": name, "value": value});
        let kept = json!({"value": value, "changed": true});
        assert_eq!(answered(&ask, &keep), Ok(kept));
        assert_eq!(asked.take(), Some((name.to_owned(), value.to_owned())));
    }
    // Nothing but these settings, at a value they take, is ever kept.
    for wrong in [
        json!({"line": "l-1", "name": "watching_desk"}),
        json!({"line": "", "name": "watching_desk", "value": "on"}),
        json!({"line": "l-1", "name": "watching_desk", "value": "maybe"}),
        json!({"line": "l-1", "name": "volume", "value": "louder"}),
        json!({"line": "l-1", "name": "language", "value": "Klingon"}),
    ] {
        assert_eq!(answered(&wrong, &keep), Err("bad_request".into()));
        assert_eq!(asked.take(), None, "{wrong}");
    }
    // One that could not be kept is never told as done.
    let ask = json!({"line": "l-1", "name": "watching_desk", "value": "off"});
    assert_eq!(
        answered(&ask, &|_, _| Err("not_kept")),
        Err("not_kept".into())
    );
}

#[test]
fn put_back_keeps_the_two_slots_separate_and_rejects_stale_values() {
    let files = Files::new("put-back");
    let language = files.0.join("language");
    let voice = RefCell::new("Brian".to_string());
    let current = |name: &str| {
        Some(if name == pai_msgs::VOICE {
            voice.borrow().clone()
        } else {
            crate::voice_topic::speed(&language).into()
        })
    };
    let keep = |name: &str, value: &str| {
        if name == pai_msgs::SPEECH_SPEED {
            return pace(&language, None, value);
        }
        let was = voice.replace(value.to_string());
        Ok(VoiceSetReply {
            value: value.into(),
            changed: was != value,
            was: Some(was),
            note: None,
        })
    };
    let mut previous = PreviousVoice::default();
    let pace_ask = json!({"name":"speech_speed","value":"fast","line":"a"});
    let voice_ask = json!({"name":"voice","value":"Brianna","line":"b"});
    let undo_speed = json!({"put_back":{"setting":"pace","original":"one"}});
    let undo_voice = json!({"put_back":{"setting":"voice","original":"two"}});
    previous.answer("one", &pace_ask, current, &keep).unwrap();
    previous.answer("two", &voice_ask, current, &keep).unwrap();
    assert_eq!(
        previous
            .answer("three", &undo_speed, current, &keep)
            .unwrap()["value"],
        "normal"
    );
    assert_eq!(voice.borrow().as_str(), "Brianna");
    assert!(
        previous
            .answer("four", &undo_speed, current, &keep)
            .is_err()
    );
    assert_eq!(
        previous
            .answer("five", &undo_voice, current, &keep)
            .unwrap()["value"],
        "Brian"
    );
    voice.replace("Brianna".into());
    assert!(
        previous
            .answer(
                "six",
                &json!({"put_back":{"setting":"voice","original":"five"}}),
                current,
                &keep
            )
            .is_err()
    );
    assert!(
        PreviousVoice::default()
            .answer("seven", &undo_voice, current, &keep)
            .is_err()
    );
}
