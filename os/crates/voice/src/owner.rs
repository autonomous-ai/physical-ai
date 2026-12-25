//! Who the lamp's owner is: the name their face is kept under. It is one field of the file the old
//! spoken setup kept, still read and written there, with every other field left as it is.
use serde_json::{Map, Value};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The file. Its folder is the voice's alone (0700) and a factory reset empties it.
pub const FILE: &str = "/var/lib/pai/voice/onboarding/progress.json";
const FIELD: &str = "owner";
/// The most the file may hold.
const MOST: u64 = 16 * 1024;
/// The longest name kept, in bytes.
const LONGEST: usize = 64;

/// The owner kept in `file`: none without the file or the field, or when it can't be read.
pub fn of(file: &Path) -> Option<String> {
    Some(read(file).ok()??.get(FIELD)?.as_str()?.to_owned())
}

/// The owner's face is kept under `to` now: moved only while the owner is still `from`.
pub fn renamed(file: &Path, from: &str, to: &str) {
    let to = to.trim();
    if to.is_empty() || to.len() > LONGEST {
        return;
    }
    if let Err(error) = change(file, from, Some(to)) {
        eprintln!("pai-voice: owner: the owner's face renamed, not kept: {error}");
    }
}

/// The eyes no longer know `owner`: let go, unless the owner is somebody else by now.
pub fn gone(file: &Path, owner: &str) {
    if let Err(error) = change(file, owner, None) {
        eprintln!("pai-voice: owner: a face forgotten, not kept: {error}");
    }
}

fn read(file: &Path) -> io::Result<Option<Map<String, Value>>> {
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
    Ok(Some(serde_json::from_slice(&bytes)?))
}

/// The owner `from` (any case, as the eyes match a name) made `to`, whole or not at all. More than one of
/// the voice's processes does this, so the folder is held over the read and the write.
fn change(file: &Path, from: &str, to: Option<&str>) -> io::Result<()> {
    let folder = file
        .parent()
        .ok_or_else(|| io::Error::other("the owner's file has no folder"))?;
    let held = std::fs::File::open(folder)?;
    rustix::fs::flock(&held, rustix::fs::FlockOperation::LockExclusive)?;
    let Some(mut kept) = read(file)? else {
        return Ok(());
    };
    let still = kept
        .get(FIELD)
        .and_then(Value::as_str)
        .is_some_and(|owner| owner.to_lowercase() == from.to_lowercase());
    if !still {
        return Ok(());
    }
    match to {
        Some(to) => kept.insert(FIELD.to_owned(), to.into()),
        None => kept.remove(FIELD),
    };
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
    result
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
}
