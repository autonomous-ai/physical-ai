//! The parts another build left on this lamp (#13392): units that start a
//! program of the product which the build now going on does not carry.
//!
//! A lamp that goes to a newer build and back keeps what it had and nothing
//! beside it, both ways. [`crate::install::RETIRED`] can only name what an
//! older build had; what a newer one added is known by comparing the lamp
//! with the build's own list. So a round compares it with the signed
//! manifest, and `install` with the units it writes, and each takes off
//! what is left over: stopped before anything of the build starts, so that
//! no store is held twice, and nothing a program kept in `/var/lib` removed.
use crate::{
    companion::{self, Kind},
    install,
    manifest::{self, Manifest},
    unit,
};
use std::{collections::BTreeMap, fs, io, path::Path};

/// The unit every product build carries, since a lamp can't be set up
/// without it. A build without it lists some parts only, and so says
/// nothing about the others.
const WHOLE: &str = "pai-setup.service";

/// Where the product's programs are, each in a folder of its own.
const PARTS: &str = "/opt/pai/";

/// A unit left behind, as it is on the lamp.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Left {
    pub name: String,
    pub text: String,
}

/// Whether `manifest` lists the whole product, so that a unit it doesn't
/// name is one the product doesn't have.
pub(crate) fn whole(manifest: &Manifest) -> bool {
    manifest
        .units
        .iter()
        .any(|unit| unit.lamp == manifest::PRODUCT_LAMP && unit.unit == WHOLE)
}

/// Whether a file of this name is a product part's unit: its service, or
/// its template, socket or timer.
pub(crate) fn named(name: &str) -> bool {
    name.starts_with("pai-") && (manifest::is_unit_name(name) || companion::kind(name).is_some())
}

/// The units in `folder` that start a program of the product and are not
/// `carried`, in the order they are to be stopped: what starts others
/// (sockets, timers) before the services, templates last. A unit that
/// starts anything else (a program outside `/opt/pai`, lamp-update itself)
/// is not the product's to take off, nor is a linked file.
/// [`install::RETIRED`]'s are left to their own list, which names more
/// folders.
pub(crate) fn units(folder: &Path, carried: impl Fn(&str) -> bool) -> io::Result<Vec<Left>> {
    let texts = texts(folder)?;
    let mut left: Vec<Left> = texts
        .iter()
        .filter(|(name, _)| {
            let name = name.as_str();
            !carried(name)
                && !install::LEFT_OUT.contains(&name)
                && !install::RETIRED.iter().any(|(retired, _)| *retired == name)
                && starts_a_part(name, &texts)
        })
        .map(|(name, text)| Left {
            name: name.clone(),
            text: text.clone(),
        })
        .collect();
    left.sort_by_key(|left| match companion::kind(&left.name) {
        Some(Kind::Socket | Kind::Timer) => 0,
        None => 1,
        Some(Kind::Template) => 2,
    });
    Ok(left)
}

/// What `systemctl stop` is asked for a unit: a template is no unit of its
/// own, so its instances.
pub(crate) fn to_stop(name: &str) -> String {
    match name.strip_suffix("@.service") {
        Some(stem) => format!("{stem}@*.service"),
        None => name.to_owned(),
    }
}

/// The folder of the program a unit taken off started, `/opt/pai/act`,
/// unless something else still wants it: another unit in `folder`, or the
/// build (`used`, by the folder and the binary).
pub(crate) fn program_folder(
    folder: &Path,
    text: &str,
    used: impl Fn(&str, &str) -> bool,
) -> Option<String> {
    let (builds, binary) = unit::linked(text)?;
    let others = texts(folder).ok()?;
    let shared = others
        .values()
        .any(|text| unit::linked(text).is_some_and(|(other, _)| other == builds));
    (builds.starts_with(PARTS) && !shared && !used(&builds, &binary))
        .then(|| builds.trim_end_matches('/').to_owned())
}

/// The exit note `install` put beside a unit taken off, and its folder once
/// empty. A drop-in somebody laid there stays, as `/var/lib` does: it does
/// nothing without the unit, and is there when the unit comes back.
pub(crate) fn remove_note(folder: &Path, name: &str) -> io::Result<()> {
    let drop_ins = folder.join(format!("{name}.d"));
    match fs::remove_file(drop_ins.join("exit-note.conf")) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let _ = fs::remove_dir(drop_ins);
    Ok(())
}

/// Each product part's unit in `folder` that can be read, by name.
fn texts(folder: &Path) -> io::Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !named(&name) || !entry.file_type()?.is_file() {
            continue;
        }
        if let Ok(text) = fs::read_to_string(entry.path()) {
            found.insert(name, text);
        }
    }
    Ok(found)
}

fn starts_a_part(name: &str, texts: &BTreeMap<String, String>) -> bool {
    let Some(text) = texts.get(name) else {
        return false;
    };
    let part = if companion::kind(name).is_some() {
        companion::part(name, text, |unit| texts.get(unit).map(String::as_str))
    } else {
        unit::linked(text)
    };
    part.is_some_and(|(builds, _)| builds.starts_with(PARTS))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay(folder: &Path, units: &[(&str, &str)]) {
        for (name, text) in units {
            fs::write(folder.join(name), text).unwrap();
        }
    }

    const ACT: &str = "[Service]\nExecStart=/opt/pai/act/current/pai-act serve\n";
    const RUN: &str = "[Service]\nExecStart=/opt/pai/act/current/pai-act --play-act\n";
    const SOCKET: &str = "[Socket]\nListenStream=/run/pai-act-run/run.sock\nAccept=yes\n";

    #[test]
    fn only_a_product_parts_units_the_build_lacks_are_left_behind_and_what_starts_others_is_first()
    {
        let dir = tempfile::tempdir().unwrap();
        lay(
            dir.path(),
            &[
                ("pai-act.service", ACT),
                ("pai-act-run@.service", RUN),
                ("pai-act-run.socket", SOCKET),
                (
                    "pai-eyes.service",
                    "[Service]\nExecStart=/opt/pai/eyes/current/pai-eyes\n",
                ),
                // Not the product's to take off: a fixed path, the updater's
                // own program, another maker's unit, one of the fixed list.
                (
                    "pai-cmedia-speaker.service",
                    "[Service]\nExecStart=/usr/bin/amixer\n",
                ),
                (
                    "pai-region.service",
                    "[Service]\nExecStart=/opt/lampOS/update/current/lamp-update region\n",
                ),
                (
                    "somebodys.service",
                    "[Service]\nExecStart=/opt/pai/act/current/pai-act\n",
                ),
                (
                    "pai-voice.service",
                    "[Service]\nExecStart=/opt/pai/voice/current/pai-voice serve\n",
                ),
            ],
        );
        let names: Vec<String> = units(dir.path(), |name| name == "pai-eyes.service")
            .unwrap()
            .into_iter()
            .map(|left| left.name)
            .collect();
        assert_eq!(
            names,
            [
                "pai-act-run.socket",
                "pai-act.service",
                "pai-act-run@.service"
            ]
        );
        assert_eq!(to_stop("pai-act-run@.service"), "pai-act-run@*.service");
        assert_eq!(to_stop("pai-act.service"), "pai-act.service");
    }

    #[test]
    fn a_programs_folder_goes_only_once_nothing_starts_it() {
        let dir = tempfile::tempdir().unwrap();
        lay(dir.path(), &[("pai-act-run@.service", RUN)]);
        assert_eq!(program_folder(dir.path(), ACT, |_, _| false), None);
        fs::remove_file(dir.path().join("pai-act-run@.service")).unwrap();
        assert_eq!(
            program_folder(dir.path(), ACT, |_, _| false).as_deref(),
            Some("/opt/pai/act")
        );
        assert_eq!(
            program_folder(dir.path(), ACT, |_, binary| binary == "pai-act"),
            None
        );
        // A socket names no program.
        assert_eq!(program_folder(dir.path(), SOCKET, |_, _| false), None);
    }
}
