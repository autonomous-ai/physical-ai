//! The print of the owner's voice that the old voice kept beside the faces, for sending a mail in the
//! owner's name. Nothing makes one or goes by one since only `pai-mind` answers, and nothing that
//! forgets a person could tell of it, so it isn't kept: once this build is on the lamp to stay, it goes.
//!
//! **To stay** is `lamp-update`'s own word (`update/status`): the end of a round that came while these
//! eyes ran, with the lamp's build switched to or already right. While a new build is watched, and
//! after a switch cut short, it may still go back to one that reads the print.
use pai_bus::Bus;
use pai_msgs::UpdateStatus;
use std::io;
use std::path::{Path, PathBuf};

const NAMES: [&str; 2] = ["owner-voice.json", "owner-voice.json.new"];

/// The print and its half-written copy beside `people`, as far as they are there.
fn there(people: &Path) -> Vec<PathBuf> {
    let paths = NAMES.map(|name| people.with_file_name(name));
    let mut paths = Vec::from(paths);
    paths.retain(|path| path.symlink_metadata().is_ok());
    paths
}

/// What `lamp-update` said of its rounds since these eyes began to read it.
#[derive(Default)]
struct Rounds {
    /// When the last round before them ended; none before anything was said.
    before: Option<Option<u64>>,
}

impl Rounds {
    /// Whether the build that runs is the lamp's to stay, by `status`.
    fn stays(&mut self, status: &UpdateStatus) -> bool {
        let ended = status.last.as_ref().map(|last| last.at_unix_ms);
        let before = *self.before.get_or_insert(ended);
        let kept = |outcome: &str| ["switched", "held", "up-to-date"].contains(&outcome);
        ended != before
            && status.now == "idle"
            && (status.last.as_ref()).is_some_and(|last| kept(&last.outcome))
    }
}

/// An old print beside `people` removed once this build stays; nothing is read when there is none.
pub fn clear_once_it_stays(bus: &Bus, people: &Path) -> io::Result<()> {
    if there(people).is_empty() {
        return Ok(());
    }
    let mut rounds = bus.subscribe_typed(UpdateStatus::TOPIC, "eyes", UpdateStatus::TYPE)?;
    let people = people.to_owned();
    std::thread::Builder::new()
        .name("old-print".into())
        .spawn(move || {
            let mut said = Rounds::default();
            loop {
                match rounds.recv(UpdateStatus::EVERY) {
                    Ok(Some(message)) => {
                        let status = message.parse::<UpdateStatus>();
                        if status.is_ok_and(|status| said.stays(&status)) {
                            break;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-eyes: update/status can't be read: {}", error.kind());
                        return;
                    }
                }
            }
            match clear(&people) {
                Ok(()) => eprintln!("pai-eyes: the old print of the owner's voice is gone"),
                Err(error) => eprintln!(
                    "pai-eyes: the old print of the owner's voice could not be removed: {}",
                    error.kind()
                ),
            }
        })?;
    Ok(())
}

fn clear(people: &Path) -> io::Result<()> {
    there(people).into_iter().try_for_each(std::fs::remove_file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::UpdateResult;

    fn status(now: &str, last: Option<(&str, u64)>) -> UpdateStatus {
        let last = last.map(|(outcome, at_unix_ms)| UpdateResult {
            cause: None,
            outcome: outcome.into(),
            sequence: Some(7),
            at_unix_ms,
            reason: None,
            detail: None,
            started_at_unix_ms: None,
        });
        serde_json::from_value(serde_json::json!({"running": null, "now": now, "last": last}))
            .unwrap()
    }

    /// It started inside a switch: the build is watched, and only the end of that round, or of one
    /// after it, says that it stays.
    #[test]
    fn it_stays_once_a_round_ended_well_while_the_eyes_ran() {
        for (outcome, stays) in [
            ("switched", true),
            ("held", true),
            ("up-to-date", true),
            ("rolled-back", false),
            ("failed", false),
            ("unreachable", false),
            ("not-quiet", false),
        ] {
            let mut rounds = Rounds::default();
            let earlier = Some(("switched", 1));
            assert!(!rounds.stays(&status("watching", earlier)));
            // Read back from its records at a start, the switch cut short: said before them.
            assert!(!rounds.stays(&status("idle", earlier)));
            assert!(!rounds.stays(&status("restoring", earlier)));
            assert_eq!(
                rounds.stays(&status("idle", Some((outcome, 2)))),
                stays,
                "{outcome}"
            );
            assert!(!rounds.stays(&status("checking", Some((outcome, 2)))));
            assert!(rounds.stays(&status("idle", Some(("up-to-date", 3)))));
        }
        let mut first = Rounds::default();
        assert!(!first.stays(&status("idle", None)));
        assert!(first.stays(&status("idle", Some(("up-to-date", 3)))));
    }

    #[test]
    fn the_print_goes_with_its_copy_and_the_faces_stay() {
        let folder =
            std::env::temp_dir().join(format!("lamp-eyes-old-print-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let people = folder.join("people.json");
        clear(&people).unwrap();
        for name in ["people.json", "owner-voice.json", "owner-voice.json.new"] {
            std::fs::write(folder.join(name), "{}").unwrap();
        }
        assert_eq!(there(&people).len(), 2);
        clear(&people).unwrap();
        assert!(there(&people).is_empty() && people.exists());
        // One that can't be removed is said.
        std::fs::create_dir(folder.join("owner-voice.json")).unwrap();
        assert!(clear(&people).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
