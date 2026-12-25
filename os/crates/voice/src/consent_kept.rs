//! The yeses and nos a person gives at the lamp, kept in the consent folder, where [`crate::consent_out`]
//! reads them.
use std::io;
use std::path::{Path, PathBuf};

/// In the consent folder, the voice's and root's helper's own store
/// (`deploy/product/pai.conf` makes it 0750 root:pai, for pai-cloud's
/// answer to the app's `consent.get`): every reader of a yes takes it on
/// `consent/state` instead.
pub const ROOM_SOUNDS_PATH: &str = "/var/lib/pai/consent/room-sounds.json";
/// The group, by name in `/etc/group`, that may read [`ROOM_SOUNDS_PATH`].
pub const ROOM_SOUNDS_GROUP: &str = "pai";
/// The face expressions yes's file, beside [`ROOM_SOUNDS_PATH`]: said to
/// pai-eyes and pai-skills on `consent/state`.
pub const FACE_EXPRESSIONS_PATH: &str = "/var/lib/pai/consent/face-expressions.json";
/// [`FACE_EXPRESSIONS_PATH`] for a voice whose room sounds yes is at
/// `room_sounds`: its sibling, so a test's folder keeps both.
pub fn face_expressions_beside(room_sounds: &Path) -> PathBuf {
    room_sounds.with_file_name("face-expressions.json")
}
/// The owner's yes to seen activity for pai-seen (#6543,
/// `pai_msgs::consent::SEEN_ACTIVITY`) beside `room_sounds`: kept the same
/// way, but given by voice at any time ([`crate::seen_yes`]), never asked
/// at onboarding.
pub fn seen_activity_beside(room_sounds: &Path) -> PathBuf {
    room_sounds.with_file_name("seen-activity.json")
}
/// [`ROOM_SOUNDS_GROUP`]'s id, from `/etc/group`. Not known: a yes kept is
/// root's alone (0600), which its reader takes as no, said once here.
pub(crate) fn consent_group() -> Option<u32> {
    let name = ROOM_SOUNDS_GROUP;
    let id = std::fs::read_to_string("/etc/group")
        .ok()
        .and_then(|groups| crate::say::group_id(&groups, name));
    if id.is_none() {
        eprintln!("pai-voice: the group {name:?} is not known; a room sounds yes is root's alone");
    }
    id
}

/// `key`'s yes kept at `path`, whole, as given by voice at `at`:
/// `{"version":1,KEY:"yes","at_unix_s":AT,"by":"voice","rev":REV}`, written beside
/// it and renamed into place, 0640 and `group`'s (0600 with no group). The
/// onboarding steps' yeses ([`consent`]) and seen activity's
/// (`crate::seen_yes`, #6543) alike. A write that fails leaves no yes.
///
/// Kept holding the consent folder, a fresh revision first and the yes
/// with it (`pai_msgs::consent::keep_yes_holding`, #5500), so the app's
/// `consent.set` made before it is stale after. A caller holding the mark's
/// lock takes it first.
pub(crate) fn keep_yes(path: &Path, key: &str, at: u64, group: Option<u32>) -> io::Result<()> {
    pai_msgs::consent::keep_yes_holding(path, key, at, pai_msgs::consent::BY_VOICE, group)
        .map(|_| ())
}

/// `key`'s no kept at `path` as [`keep_yes`] keeps a yes, given by voice at
/// `at`: `{"version":1,KEY:"no","at_unix_s":AT,"by":"voice"}`
/// (`pai_msgs::consent::no_bytes`, #7767), so that with
/// `PAI_NOTICING_BY_DEFAULT` on a stop is never read as the default.
/// Kept as [`keep_yes`] keeps a yes: holding the folder, a fresh revision
/// first (`pai_msgs::consent::keep_no_holding`, #5500).
pub(crate) fn keep_no(path: &Path, key: &str, at: u64, group: Option<u32>) -> io::Result<()> {
    pai_msgs::consent::keep_no_holding(path, key, at, pai_msgs::consent::BY_VOICE, group)
        .map(|_| ())
}

/// The consent folder made ready as the voice starts, before any of its readers takes a default: the nos an earlier
/// setup kept in `kept`, and the folder's revisions put in place if missing (the voice starts at boot, as root), so the
/// app's first `consent.get` gives a real one (#5500). Revisions not kept leave the app's sets stale, the safe side.
pub(crate) fn start(folder: &Path, kept: &Path, by_default: bool, group: Option<u32>) {
    if by_default {
        keep_old_nos(folder, kept, group);
    }
    if let Err(error) = pai_msgs::consent::hold(folder).and_then(|held| held.revs())
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("pai-voice: the consent revisions were not kept: {error}");
    }
}

/// The nos a person gave before `PAI_NOTICING_BY_DEFAULT`, kept as nos (#7767), at each start until done
/// (`pai_msgs::consent::read_or` reads a missing file as no until the done mark is there).
///
/// - Room sounds and face expressions, when `setup`, the file the old spoken setup kept, holds the "no" (`skipped`)
///   from a build that removed the yes's file: a no at the "no"'s time, or now when it kept none (0).
/// - Seen activity, when the app's mark stands beside no yes file: the mark is raised only by an app's yes or off, the
///   lamp's stop or a forget, so with no yes it is a no; at the mark's time, or now.
///
/// Each is written by [`keep_no`] under the mark's lock the stop and root's helper hold, and never over a file already
/// there (an app's yes, a stop's no). A lock not taken, or a `setup` that can't be read, writes nothing. The done mark
/// is written only after every no is kept, so a no not kept is tried again at the next start, and once it is there a
/// later yes is never turned back into a no. One journal line, the keys only.
fn keep_old_nos(folder: &Path, setup: &Path, group: Option<u32>) {
    use pai_msgs::consent::{
        FACE_EXPRESSIONS, OLD_NOS_DONE, ROOM_SOUNDS, SEEN_ACTIVITY, file_in, keep_with_group,
        lock_mark, mark_in,
    };
    let done = folder.join(OLD_NOS_DONE);
    if std::fs::symlink_metadata(&done).is_ok() {
        return;
    }
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    };
    let mut kept = Vec::new();
    let result = (|| {
        let setup = crate::owner::kept_whole(setup)?;
        let lock = lock_mark(folder)?;
        let mut nos: Vec<(&str, u64)> = [ROOM_SOUNDS, FACE_EXPRESSIONS]
            .into_iter()
            .filter(|key| setup["steps"][key]["outcome"] == "skipped")
            .map(|key| (key, setup["steps"][key]["at_unix_s"].as_u64().unwrap_or(0)))
            .collect();
        if std::fs::symlink_metadata(mark_in(folder)).is_ok() {
            nos.push((SEEN_ACTIVITY, lock.read().unwrap_or(0) / 1000));
        }
        let mut result = Ok(());
        for (key, at) in nos {
            let Some(path) = file_in(folder, key) else {
                continue;
            };
            if std::fs::symlink_metadata(&path).is_ok() {
                continue;
            }
            match keep_no(&path, key, if at == 0 { now() } else { at }, group) {
                Ok(()) => kept.push(key),
                Err(error) => result = result.and(Err(error)),
            }
        }
        result?;
        let mark = format!("{{\"version\":1,\"at_unix_s\":{}}}", now());
        keep_with_group(&done, mark.as_bytes(), group)
    })();
    match result {
        Ok(()) => eprintln!(
            "pai-voice: the earlier nos are kept as nos, once, before PAI_NOTICING_BY_DEFAULT: [{}]",
            kept.join(", ")
        ),
        Err(error) => eprintln!(
            "pai-voice: the earlier nos were not all kept, tried again at the next start: {error}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::consent::{
        BY_APP, BY_VOICE, FACE_EXPRESSIONS, OLD_NOS_DONE, ROOM_SOUNDS, SEEN_ACTIVITY,
        SEEN_ACTIVITY_LOCK, allowed, bytes, file_in, kept_no, mark_in, no_bytes, read,
    };

    /// A consent folder of its own, and the file an old setup kept in it.
    struct Files(PathBuf);
    impl Files {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("consent-kept-{name}-{}", std::process::id()));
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
            start(&self.0, &self.setup(), by_default, None);
        }
        fn at(&self, key: &str) -> PathBuf {
            file_in(&self.0, key).unwrap()
        }
        fn done(&self) -> bool {
            self.0.join(OLD_NOS_DONE).exists()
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
                keep_yes(&files.at(key), key, 60, None).unwrap();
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
            keep_yes(&files.at(step), step, 60, None).unwrap();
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
}
