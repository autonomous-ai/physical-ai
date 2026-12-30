//! The logs the image keeps past a restart (`pai-journal-keep`, `docs/install.md`): a first-time setup's
//! (#5144), the last two boots' (#2602) and a fault's last lines (#8713, `fault/`). Their lines can hold
//! what a person said, so "forget everything about me" of the one who set the lamp up deletes them all
//! (contract 0.297; the PM's privacy calls on #5342 and #5358). They also go by themselves after 72 hours,
//! and with a reset. The old voice did this, and goes.
//!
//! The old voice's session traces (`/var/lib/pai/voice/sessions`, root's) go with them: what it heard
//! and said was written there, nothing on this build writes or reads them, and since the voice and its
//! cleaner were retired nothing else removes them (#13092). The folder itself stays for a put-back.
//!
//! The mind asks for it at `pai-setup change`. The helper's own unit may not write there, and is not made
//! wider for it: `pai-setup forget-journal` runs as a unit of its own (`change::forget_journal`).
//!
//! The copies go, and so do their links where journalctl reads. Two marks are left for the keep:
//! `.forgotten` in the setup's folder, so nothing more of that walk is copied, and `.forgotten-boot` with
//! this boot's id, so the shutdown of this boot keeps nothing of it.
use serde_json::{Value, json};
use std::{io, path::Path};

/// Where the keep links them for journalctl.
pub const LINKS: &str = "/run/log/journal";
/// The old voice's session traces, one folder per run of it.
pub const VOICE_SESSIONS: &str = "/var/lib/pai/voice/sessions";
/// This boot's id, as the keep reads it.
pub const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";
/// The setup's folder among them, and its mark.
const SETUP: &str = "setup";
const FORGOTTEN: &str = ".forgotten";
/// The boots' folders: kept, the keep's own in-between ones, and a fault's last lines, removed whole.
const BOOTS: [&str; 5] = ["last", "previous", ".old", ".new", "fault"];
/// The mark for the keep at this boot's shutdown.
const FORGOTTEN_BOOT: &str = ".forgotten-boot";
/// The keep's links' names begin so: the setup's and the boots'.
const LINK_PREFIXES: [&str; 6] = [
    "lamp-kept-setup-",
    "lamp-kept-last-",
    "lamp-kept-previous-",
    "pai-kept-setup-",
    "pai-kept-last-",
    "pai-kept-previous-",
];

/// Whether `line` asks for them to go.
pub fn asked(line: &str) -> bool {
    serde_json::from_str::<Value>(line.trim_end_matches(['\n', '\r']))
        .is_ok_and(|value| value == json!({"kept_logs": null}))
}

/// The answer once `forget` was tried: done only when all of them are gone.
pub fn answer(forget: Result<(), String>) -> Value {
    match forget {
        Ok(()) => json!({"done": {"kept_logs": "gone"}}),
        Err(_) => json!({"refused": "the kept logs could not all be removed"}),
    }
}

/// Removes every copy under `kept` and their links in `links`, leaving the
/// keep's marks, and all in the old voice's `sessions`. Whether any was
/// there; no folder is nothing to forget.
pub fn forget(kept: &Path, links: &Path, boot_id: &Path, sessions: &Path) -> io::Result<bool> {
    // During a layout change both copies can exist. Try both even on a
    // partial failure. Never create a second tree or follow a redirected root.
    let primary = match std::fs::symlink_metadata(kept) {
        Ok(meta) if meta.is_dir() => wipe_copies(kept, boot_id),
        Err(error) if error.kind() == io::ErrorKind::NotFound => wipe_copies(kept, boot_id),
        _ => Err(io::Error::other("invalid primary journal directory")),
    };
    let other = kept.with_file_name(if kept.ends_with("pai-journal") {
        "lamp-journal"
    } else {
        "pai-journal"
    });
    let copied = match std::fs::symlink_metadata(&other) {
        Ok(meta) if meta.is_dir() => wipe_copies(&other, boot_id),
        Ok(_) => Err(io::Error::other("invalid journal directory")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    };
    let traces = empty_sessions(sessions);
    // The links go whatever else failed: none is left pointing at a copy gone.
    let mut linked = false;
    if let Ok(entries) = std::fs::read_dir(links) {
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if LINK_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
                std::fs::remove_file(entry.path())?;
                linked = true;
            }
        }
    }
    Ok(primary? | copied? | traces? | linked)
}

/// Everything in `sessions` removed, the folder left. Never through a link.
fn empty_sessions(sessions: &Path) -> io::Result<bool> {
    match std::fs::symlink_metadata(sessions) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(io::Error::other("invalid voice sessions directory")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    }
    let mut any = false;
    for entry in std::fs::read_dir(sessions)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else {
            std::fs::remove_file(entry.path())?;
        }
        any = true;
    }
    Ok(any)
}

fn wipe_copies(kept: &Path, boot_id: &Path) -> io::Result<bool> {
    // The marks first, so a keep running now copies nothing after them.
    // This boot's shutdown keeps nothing of it, even with nothing kept yet:
    // the keep makes the folder at shutdown (Twelve's P3 on #5365). No id:
    // nothing to mark, and the boot's lines rotate out of the RAM disk.
    if let Ok(id) = std::fs::read_to_string(boot_id) {
        std::fs::create_dir_all(kept)?;
        std::fs::write(kept.join(FORGOTTEN_BOOT), id.trim())?;
    }
    let setup = kept.join(SETUP);
    if setup.is_dir() {
        std::fs::write(setup.join(FORGOTTEN), b"")?;
    }
    let mut any = remove_journals(&setup)?;
    for slot in BOOTS {
        let folder = kept.join(slot);
        if folder.is_dir() {
            remove_journals(&folder)?;
            std::fs::remove_dir_all(&folder)?;
            any = true;
        }
    }
    Ok(any)
}

/// Removes the journal files in `folder` (a copy being written, dot-named,
/// too). Whether any was there.
fn remove_journals(folder: &Path) -> io::Result<bool> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let mut any = false;
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_string_lossy().ends_with(".journal") {
            std::fs::remove_file(entry.path())?;
            any = true;
        }
    }
    Ok(any)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A lamp's kept logs: the setup's copies, the last two boots', each linked where journalctl reads,
    /// a fault's last lines (never linked), and a folder there that isn't the keep's.
    struct Lamp {
        root: PathBuf,
        kept: PathBuf,
        links: PathBuf,
        sessions: PathBuf,
    }

    impl Lamp {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("pai-kept-logs-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let lamp = Self {
                kept: root.join("var/lib/pai-journal"),
                links: root.join("run"),
                sessions: root.join("var/lib/pai/voice/sessions"),
                root,
            };
            std::fs::create_dir_all(lamp.links.join("0123456789abcdef")).unwrap();
            std::fs::write(lamp.root.join("boot_id"), "0123-boot\n").unwrap();
            lamp.fill(&lamp.kept, "pai");
            lamp
        }

        fn fill(&self, kept: &Path, named: &str) {
            for (slot, files) in [
                ("setup", &["system@a-1.journal", ".system@a-2.journal"][..]),
                ("last", &["system@b-1.journal"][..]),
                (
                    "previous",
                    &["system@c-1.journal", "system@c-2.journal"][..],
                ),
            ] {
                let folder = kept.join(slot);
                std::fs::create_dir_all(&folder).unwrap();
                for file in files {
                    std::fs::write(folder.join(file), "what they said").unwrap();
                    if !file.starts_with('.') {
                        let link = format!("{named}-kept-{slot}-{}", file.replace('@', "."));
                        std::os::unix::fs::symlink(folder.join(file), self.links.join(link))
                            .unwrap();
                    }
                }
            }
            std::fs::write(kept.join("setup/.started"), "").unwrap();
            std::fs::create_dir_all(kept.join("fault")).unwrap();
            std::fs::write(kept.join("fault/0123-boot.1.pai-mind.service.log"), "l").unwrap();
        }

        fn forget(&self, kept: &Path) -> io::Result<bool> {
            forget(
                kept,
                &self.links,
                &self.root.join("boot_id"),
                &self.sessions,
            )
        }
    }

    impl Drop for Lamp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// All copies go with their links, and the keep has its marks: nothing more of this walk, and
    /// nothing of this boot at its shutdown.
    #[test]
    fn every_kept_log_goes_and_the_keep_is_told() {
        let lamp = Lamp::new("all");
        assert!(lamp.forget(&lamp.kept).unwrap());
        assert_eq!(names(&lamp.kept), [".forgotten-boot", "setup"]);
        assert_eq!(names(&lamp.kept.join("setup")), [".forgotten", ".started"]);
        assert_eq!(names(&lamp.links), ["0123456789abcdef"]);
        let mark = std::fs::read_to_string(lamp.kept.join(".forgotten-boot")).unwrap();
        assert_eq!(mark, "0123-boot");
        // Again: nothing was left.
        assert!(!lamp.forget(&lamp.kept).unwrap());
    }

    /// With nothing kept yet this boot is marked all the same: its shutdown would make the folder.
    #[test]
    fn this_boot_is_marked_before_anything_is_kept() {
        let lamp = Lamp::new("none");
        std::fs::remove_dir_all(&lamp.kept).unwrap();
        lamp.forget(&lamp.kept).unwrap();
        assert_eq!(names(&lamp.kept), [".forgotten-boot"]);
    }

    /// A lamp of the older image has its keep's folder under the old name, and no other is made: the
    /// switch of names refuses one that is there already. Where both are, both are emptied.
    #[test]
    fn the_older_images_folder_is_emptied_and_no_other_is_made() {
        let lamp = Lamp::new("older");
        let old = lamp.root.join("var/lib/lamp-journal");
        lamp.fill(&old, "lamp");
        lamp.forget(&lamp.kept).unwrap();
        assert_eq!(names(&old), [".forgotten-boot", "setup"]);
        assert_eq!(names(&lamp.links), ["0123456789abcdef"]);

        std::fs::remove_dir_all(&lamp.kept).unwrap();
        let keeper = lamp.root.join("usr/local/libexec/lamp-journal-keep");
        std::fs::create_dir_all(keeper.parent().unwrap()).unwrap();
        std::fs::write(keeper, "").unwrap();
        lamp.forget(&pai_env::kept_journal(&lamp.root)).unwrap();
        assert!(!lamp.kept.exists());
    }

    /// The old voice's traces of what it heard go with the kept logs, through no link, and their folder
    /// stays (#13092).
    #[test]
    fn the_old_voices_session_traces_go_and_their_folder_stays() {
        let lamp = Lamp::new("voice");
        let metadata = lamp.sessions.join("0f1e2d3c/metadata");
        std::fs::create_dir_all(&metadata).unwrap();
        let heard = r#"{"kind":"transcript","text":"my pin is 4417"}"#;
        std::fs::write(metadata.join("events-0.jsonl"), heard).unwrap();
        std::fs::write(lamp.sessions.join("stray"), "").unwrap();
        let outside = lamp.root.join("outside");
        std::fs::write(&outside, "kept").unwrap();
        std::os::unix::fs::symlink(&outside, lamp.sessions.join("link")).unwrap();
        assert!(lamp.forget(&lamp.kept).unwrap());
        assert!(names(&lamp.sessions).is_empty());
        assert_eq!(std::fs::read(&outside).unwrap(), b"kept");
        assert!(!lamp.forget(&lamp.kept).unwrap());
        // Traces alone are something forgotten.
        std::fs::create_dir_all(&metadata).unwrap();
        std::fs::write(metadata.join("events-1.jsonl"), heard).unwrap();
        assert!(lamp.forget(&lamp.kept).unwrap());
        assert!(names(&lamp.sessions).is_empty());
        // A folder put in their place through a link is never emptied.
        std::fs::remove_dir(&lamp.sessions).unwrap();
        let elsewhere = lamp.root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("kept"), "").unwrap();
        std::os::unix::fs::symlink(&elsewhere, &lamp.sessions).unwrap();
        assert!(lamp.forget(&lamp.kept).is_err());
        assert_eq!(names(&elsewhere), ["kept"]);
    }

    /// One that can't be removed is never told as gone.
    #[test]
    fn a_copy_that_cant_be_removed_is_said() {
        let lamp = Lamp::new("stuck");
        // A folder named as a copy: `remove_file` refuses it.
        std::fs::create_dir_all(lamp.kept.join("setup/stuck.journal")).unwrap();
        assert!(lamp.forget(&lamp.kept).is_err());
        assert!(answer(Err("stuck".into()))["done"].is_null());
        assert_eq!(answer(Ok(()))["done"]["kept_logs"], "gone");
    }
}
