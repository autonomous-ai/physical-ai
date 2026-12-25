//! Who the lamp's owner is: the name their face is kept under. It is one field of the file the old
//! spoken setup kept, still read and written there, with every other field left as it is.
use serde_json::{Map, Value};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The file. Its folder is the voice's alone (0700) and a factory reset empties it.
pub const FILE: &str = "/var/lib/pai/voice/onboarding/progress.json";
const FIELD: &str = "owner";
/// The most the file may hold, and what was left beside it.
const MOST: u64 = 16 * 1024;
/// The longest name kept, in bytes: as long as the eyes keep a face's name.
const LONGEST: usize = 160;

/// The owner kept in `file`: none without the file or the field, or when it can't be read.
pub fn of(file: &Path) -> Option<String> {
    Some(read(file).ok()??.get(FIELD)?.as_str()?.to_owned())
}

/// The owner's face is kept under `to` now: moved only while the owner is still `from`.
pub fn renamed(file: &Path, from: &str, to: &str) {
    if let Err(error) = change(file, false, |kept| moved(kept, from, to)) {
        eprintln!("pai-voice: owner: the owner's face renamed, not kept: {error}");
    }
}

/// The eyes no longer know `owner`: let go, unless the owner is somebody else by now.
pub fn gone(file: &Path, owner: &str) {
    if let Err(error) = change(file, false, |kept| let_go(kept, Some(owner))) {
        eprintln!("pai-voice: owner: a face forgotten, not kept: {error}");
    }
}

/// `name` is the owner from now, only while nobody is: whether they were made it. The file is made if there is none.
pub fn first(file: &Path, name: &str) -> bool {
    match change(file, true, |kept| made(kept, name)) {
        Ok(changed) => changed,
        Err(error) => {
            eprintln!(
                "pai-voice: owner: the first face remembered, not kept as the owner: {error}"
            );
            false
        }
    }
}

/// What the voice before this one left to be done to the owner, in a file beside this one, done once, in the order it
/// was left. Its other lines were for the setup that is gone, and go with it.
pub fn take_left(file: &Path) {
    for left in ["json.storage-taking", "json.told"] {
        let left = file.with_extension(left);
        let bytes = match bounded(&left) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue,
            Err(error) => {
                eprintln!("pai-voice: owner: what was left for the owner can't be read: {error}");
                Vec::new()
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines = text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok());
        let done = change(file, false, |kept| {
            lines.fold(false, |changed, line| {
                let told = if line["face_forgotten"] == true {
                    let_go(kept, line["owner"].as_str())
                } else if let (Some(from), Some(to)) = (
                    line["owner_renamed"]["from"].as_str(),
                    line["owner_renamed"]["to"].as_str(),
                ) {
                    moved(kept, from, to)
                } else if let Some(name) = line["owner_linked"].as_str() {
                    made(kept, name)
                } else {
                    false
                };
                changed || told
            })
        });
        if let Err(error) = done.and_then(|_| std::fs::remove_file(&left)) {
            eprintln!("pai-voice: owner: what was left for the owner is not done: {error}");
        }
    }
}

type Kept = Map<String, Value>;

/// Whether `name` (any case, as the eyes match a name) is the owner in `kept`.
fn is(kept: &Kept, name: &str) -> bool {
    kept.get(FIELD)
        .and_then(Value::as_str)
        .is_some_and(|owner| owner.to_lowercase() == name.to_lowercase())
}

/// A name as it is kept: with no space around it, and not too long.
fn fit(name: &str) -> Option<&str> {
    Some(name.trim()).filter(|name| !name.is_empty() && name.len() <= LONGEST)
}

fn moved(kept: &mut Kept, from: &str, to: &str) -> bool {
    let Some(to) = fit(to).filter(|_| is(kept, from)) else {
        return false;
    };
    kept.insert(FIELD.to_owned(), to.into());
    true
}

/// The owner let go: whoever it is, or only `owner`.
fn let_go(kept: &mut Kept, owner: Option<&str>) -> bool {
    owner.is_none_or(|owner| is(kept, owner)) && kept.remove(FIELD).is_some()
}

fn made(kept: &mut Kept, name: &str) -> bool {
    let nobody = kept.get(FIELD).is_none_or(Value::is_null);
    let Some(name) = fit(name).filter(|_| nobody) else {
        return false;
    };
    kept.insert(FIELD.to_owned(), name.into());
    true
}

/// All that is kept in `file`: null without it.
pub(crate) fn kept_whole(file: &Path) -> io::Result<Value> {
    Ok(read(file)?.map_or(Value::Null, Value::Object))
}

fn read(file: &Path) -> io::Result<Option<Kept>> {
    let Some(bytes) = bounded(file)? else {
        return Ok(None);
    };
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn bounded(file: &Path) -> io::Result<Option<Vec<u8>>> {
    let kept = match std::fs::File::open(file) {
        Ok(kept) => kept,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    kept.take(MOST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MOST {
        return Err(io::Error::other("the owner's file is too long"));
    }
    Ok(Some(bytes))
}

/// `file` as `edit` leaves it, whole or not at all: whether `edit` changed it. With no file there is nothing to change,
/// unless it may be made. More than one of the voice's processes does this, so the folder is held over the read and
/// the write.
fn change(file: &Path, make: bool, edit: impl FnOnce(&mut Kept) -> bool) -> io::Result<bool> {
    let folder = file
        .parent()
        .ok_or_else(|| io::Error::other("the owner's file has no folder"))?;
    let held = std::fs::File::open(folder)?;
    rustix::fs::flock(&held, rustix::fs::FlockOperation::LockExclusive)?;
    let mut kept = match read(file)? {
        Some(kept) => kept,
        // With the one field an older voice needs to read it.
        None if make => Map::from_iter([("steps".to_owned(), Map::new().into())]),
        None => return Ok(false),
    };
    if !edit(&mut kept) {
        return Ok(false);
    }
    let next = file.with_extension("owner-next");
    let _ = std::fs::remove_file(&next);
    let result = (|| {
        let mut out = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&next)?;
        out.write_all(&serde_json::to_vec(&kept)?)?;
        out.sync_all()?;
        std::fs::rename(&next, file)?;
        held.sync_all()
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    result.map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT: &str = r#"{"steps":{"touch":{"outcome":"done","at_unix_s":7}},"owner":"Name A","later":[1.5,null],"done_at_unix_ms":18446744073709551615}"#;

    fn kept(name: &str, text: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("voice-owner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("progress.json");
        std::fs::write(&file, text).unwrap();
        file
    }

    fn whole(file: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    #[test]
    fn the_owner_moves_and_goes_and_every_other_field_stays() {
        let file = kept("moves", KEPT);
        let mut wanted = whole(&file);
        assert_eq!(of(&file).as_deref(), Some("Name A"));
        renamed(&file, "name a", " Name B ");
        wanted["owner"] = "Name B".into();
        assert_eq!(whole(&file), wanted);
        // One read before the move: the owner is another by now.
        gone(&file, "Name A");
        renamed(&file, "Name A", "Name C");
        renamed(&file, "Name B", " ");
        renamed(&file, "Name B", &"x".repeat(LONGEST + 1));
        assert_eq!(whole(&file), wanted);
        gone(&file, "NAME B");
        wanted.as_object_mut().unwrap().remove("owner");
        assert_eq!(whole(&file), wanted);
        assert_eq!(of(&file), None);
        // Nobody to move, and nobody is made the owner.
        renamed(&file, "Name B", "Name C");
        assert_eq!(whole(&file), wanted);
        assert_eq!(
            std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn a_file_that_is_missing_or_cant_be_read_has_no_owner_and_is_left_as_it_is() {
        let file = kept("unread", KEPT);
        let none = file.with_file_name("none.json");
        renamed(&none, "Name A", "Name B");
        gone(&none, "Name A");
        assert_eq!(of(&none), None);
        assert!(!none.exists());
        for text in [
            "{",
            "[]",
            r#"{"owner":3}"#,
            &format!("{KEPT}{}", " ".repeat(MOST as usize)),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(of(&file), None);
            gone(&file, "Name A");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
    }

    #[test]
    fn the_first_is_made_the_owner_once_and_nobody_after_them() {
        let file = kept("first", KEPT);
        assert!(!first(&file, "Name B"));
        assert_eq!(of(&file).as_deref(), Some("Name A"));
        std::fs::remove_file(&file).unwrap();
        assert!(!first(&file, " "));
        assert!(!file.exists());
        assert!(first(&file, "Name B"));
        assert!(!first(&file, "Name C"));
        assert_eq!(
            whole(&file),
            serde_json::json!({"steps": {}, "owner": "Name B"})
        );
    }

    #[test]
    fn what_was_left_for_the_owner_is_done_once_in_its_order() {
        let file = kept("left", KEPT);
        let told = file.with_file_name("progress.json.told");
        let taking = file.with_file_name("progress.json.storage-taking");
        std::fs::write(
            &taking,
            "{\"owner_renamed\":{\"from\":\"Name A\",\"to\":\"Name B\"}}\n",
        )
        .unwrap();
        std::fs::write(
            &told,
            "{\"redo\":true}\nnot a line\n{\"face_forgotten\":true,\"owner\":\"Name A\"}\n",
        )
        .unwrap();
        take_left(&file);
        assert_eq!(of(&file).as_deref(), Some("Name B"));
        assert!(!told.exists() && !taking.exists());
        std::fs::write(
            &told,
            "{\"face_forgotten\":true}\n{\"owner_linked\":\"Name C\"}\n",
        )
        .unwrap();
        take_left(&file);
        assert_eq!(of(&file).as_deref(), Some("Name C"));
        let mut wanted: Value = serde_json::from_str(KEPT).unwrap();
        wanted["owner"] = "Name C".into();
        assert_eq!(whole(&file), wanted);
        take_left(&file);
        assert_eq!(whole(&file), wanted);
    }
}
