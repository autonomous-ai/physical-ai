//! Which files the pair is, by name, size and SHA-256: this program loads those and no others.

use std::path::Path;

/// A file: its name, size and SHA-256.
pub type Pinned = (&'static str, u64, &'static str);

/// The small model, the larger one and their marks. None: this build has no pair, and the ear hears alone.
pub const FILES: Option<[Pinned; 3]> = None;

/// For one night's trial: the SHA-256 of a sheet that stands for the files, so that the program carries none
/// of their sums. Given by the unit, with the folder.
pub const SHEET: &str = "PAIR_SHEET";
/// The sheet, as `sha256sum` writes it: its first three lines are the small model, the larger one and
/// their marks.
const SHEET_FILE: &str = "SHA256SUMS";

/// Each file's name, size and SHA-256.
pub type Known = (String, u64, String);

/// The three files, by this build's pins or by `sheet`.
pub fn files(folder: &Path, sheet: Option<&str>) -> Result<[Known; 3], String> {
    let Some(sheet) = sheet else {
        let files = FILES.ok_or("files of this build's")?;
        return Ok(files.map(|(name, bytes, sha256)| (name.into(), bytes, sha256.into())));
    };
    let said = |why: std::io::Error, name: &str| format!("{}: {why}", folder.join(name).display());
    let lines = std::fs::read(folder.join(SHEET_FILE)).map_err(|why| said(why, SHEET_FILE))?;
    crate::hear::has_sha256(&lines, sheet, "the sheet's")?;
    let lines = String::from_utf8(lines).map_err(|_| "the sheet is no text")?;
    let known = |line: &str| {
        let (sha256, name) = line.split_once("  ").ok_or("the sheet has another form")?;
        if name.contains('/') || name.starts_with('.') {
            return Err("the sheet names a file outside its folder".into());
        }
        let file = folder
            .join(name)
            .metadata()
            .map_err(|why| said(why, name))?;
        Ok((name.to_owned(), file.len(), sha256.to_owned()))
    };
    let files: Vec<Known> = lines
        .lines()
        .take(3)
        .map(known)
        .collect::<Result<_, String>>()?;
    files
        .try_into()
        .map_err(|_| "the sheet names fewer than three files".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sum(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn the_files_are_the_first_three_of_the_sheet_whose_sum_is_given() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        assert!(files(folder, None).is_err() || FILES.is_some());
        for name in ["a", "b", "c", "d"] {
            std::fs::write(folder.join(name), name.repeat(3)).unwrap();
        }
        let line = |name: &str| format!("{}  {name}\n", sum(name.repeat(3).as_bytes()));
        let sheet = ["b", "a", "c", "d"].map(line).concat();
        std::fs::write(folder.join(SHEET_FILE), &sheet).unwrap();
        let known = files(folder, Some(&sum(sheet.as_bytes()))).unwrap();
        assert_eq!(
            known.each_ref().map(|(name, ..)| name.as_str()),
            ["b", "a", "c"]
        );
        assert_eq!((known[0].1, &known[0].2), (3, &sum(b"bbb")));
        // Another sheet, and one that leads out of the folder.
        assert!(files(folder, Some(&sum(b"another"))).is_err());
        let sheet = format!("{}  ../b\n", sum(b"bbb")).repeat(3);
        std::fs::write(folder.join(SHEET_FILE), &sheet).unwrap();
        assert!(files(folder, Some(&sum(sheet.as_bytes()))).is_err());
        let sheet = line("a");
        std::fs::write(folder.join(SHEET_FILE), &sheet).unwrap();
        assert!(files(folder, Some(&sum(sheet.as_bytes()))).is_err());
    }
}
