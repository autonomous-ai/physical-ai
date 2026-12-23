//! What the model is told of the functions it was given, and the journal's
//! line for them.
#[cfg(test)]
use crate::tools::CATALOG_FILE;
use crate::tools::Settings;
use pai_gemini::Tool;
use std::collections::BTreeSet;

/// The functions' names, and for `use_skill` a name for each skill it
/// reaches, so a skill installed or removed behind it is a change too
/// (#1668).
pub fn names(tools: &[Tool]) -> BTreeSet<String> {
    tools
        .iter()
        .flat_map(|tool| std::iter::once(tool.name.clone()).chain(crate::use_skill::reached(tool)))
        .collect()
}

/// What a session given none of the light's functions is told, so that it
/// never says it changed the light: a session opened while the ring was
/// down said "your light is all set to orange now" five times and made no
/// call (the first builder's lamp run on #1495, lamp-4ace, 18 Oct 13:57).
pub const NO_LIGHT: &str = "\n\nYour light\nYou cannot change your light right now: it is not ready. If someone asks you to change it, say so in a few words of your own, not the same way twice. Never say you changed it.";

/// What a session given `tools` is told it can't do right now, while the
/// voice takes an executive's: the things the character says it can do for
/// people that it has no function for, the light, the voice's volume and,
/// with the reminder tools switched on, timers and reminders. The light
/// alone is [`NO_LIGHT`]. With `pai-actions` down, a session given none of
/// them said "I've turned my voice down just a little bit" for "turn your
/// light down a little", having no function at all (the first builder's
/// lamp run on #1513, 18 Oct 16:27–16:32). None when it has them all.
pub fn not_ready(tools: &[Tool], settings: &Settings) -> Option<String> {
    let missing: Vec<&str> = missing(&names(tools), settings)
        .into_iter()
        .map(Kind::cannot)
        .collect();
    let (are, them) = if missing.len() == 1 {
        ("it is", "it")
    } else {
        ("they are", "any of them")
    };
    match missing.as_slice() {
        [] => None,
        ["change your light"] => Some(NO_LIGHT.to_owned()),
        _ => Some(format!(
            "\n\nWhat you can't do right now\nYou cannot {} right now: {are} not ready. If someone asks for {them}, say so in a few words of your own, not the same way twice. Never say you did it.",
            listed(&missing)
        )),
    }
}

/// What a session is told after its instruction: what it can't do right
/// now ([`not_ready`]), with `use_skill` its skills' lines
/// ([`crate::use_skill::section`], #1668), and how to put it to sleep or
/// be unplugged when it has no function for it ([`crate::without_a_tool`],
/// #4595). None when there is none of them.
#[cfg(test)]
pub fn told_after(tools: &[Tool], settings: &Settings) -> Option<String> {
    let mut told = not_ready(tools, settings).unwrap_or_default();
    if tools.iter().any(|tool| tool.name == crate::use_skill::NAME) {
        told.push_str(&crate::use_skill::section_told(
            crate::use_skill::offered(&crate::tools::skill_tools(settings)),
            &crate::tools::core_skills(settings),
            &crate::tools::skill_whens(settings),
        ));
    }
    told.push_str(&crate::without_a_tool::for_declared(
        tools,
        settings.shutdown_from_app,
        settings.head,
    ));
    (!told.is_empty()).then_some(told)
}

/// What the character says the lamp can do for people, each by functions
/// of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Light,
    Volume,
    Reminders,
}

impl Kind {
    /// What a session without it is told it cannot do.
    fn cannot(self) -> &'static str {
        match self {
            Self::Light => "change your light",
            Self::Volume => "change how loud your voice is",
            Self::Reminders => "set, list or change timers and reminders",
        }
    }

    fn offered_by(self, name: &str) -> bool {
        match self {
            Self::Light => name.starts_with("light_"),
            Self::Volume => name.starts_with("volume_"),
            Self::Reminders => crate::tools::is_schedule_tool(name),
        }
    }
}

/// The kinds a session `given` these functions has none of, while the
/// voice takes an executive's (none without one); the reminders only with
/// their switch.
fn missing(given: &BTreeSet<String>, settings: &Settings) -> Vec<Kind> {
    if settings.exec.is_none() {
        return Vec::new();
    }
    [Kind::Light, Kind::Volume, Kind::Reminders]
        .into_iter()
        .filter(|kind| *kind != Kind::Reminders || settings.schedule_tools)
        .filter(|kind| !given.iter().any(|name| kind.offered_by(name)))
        .collect()
}

/// "a or b", "a, b or c".
fn listed(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// The journal's line for a session's setup: how many functions it was
/// given, the executive's among them by kind, and, when it has none of
/// the light's, that the ring is not up (#1472).
#[cfg(test)]
pub fn setup_line(tools: &[Tool], settings: &Settings) -> String {
    let mut line = format!("pai-voice: session functions: {} declared", tools.len());
    let Some(directory) = &settings.exec else {
        return line;
    };
    if !directory.join(CATALOG_FILE).exists() {
        line.push_str("; the executive's catalog is not there");
        line.push_str(&skills_note(tools, settings));
        return line;
    }
    let executive = read_names(&directory.join(CATALOG_FILE));
    let given = names(tools);
    let mine: Vec<&String> = executive
        .iter()
        .filter(|name| given.contains(*name))
        .collect();
    let light = mine
        .iter()
        .filter(|name| name.starts_with("light_"))
        .count();
    let volume = mine
        .iter()
        .filter(|name| name.starts_with("volume_"))
        .count();
    line.push_str(&format!(
        "; the executive's {} (light {light}, volume {volume}, other {})",
        mine.len(),
        mine.len() - light - volume
    ));
    if light == 0 {
        line.push_str("; no light functions: the ring is not up");
    }
    line.push_str(&skills_note(tools, settings));
    line
}

/// The setup line's word on the skills (#1668, the reviewer on #1696): how
/// many `use_skill` reaches, the skills a session is not given (past the 32
/// without it, or past its own bound with it), and those its lines name
/// alone or leave out.
#[cfg(test)]
fn skills_note(tools: &[Tool], settings: &Settings) -> String {
    let mut note = String::new();
    let given = names(tools);
    let skills = crate::tools::skill_tools(settings);
    let reach = tools
        .iter()
        .find(|tool| tool.name == crate::use_skill::NAME);
    if let Some(reach) = reach {
        note.push_str(&format!(
            "; {} skills through use_skill",
            crate::use_skill::reached(reach).len()
        ));
    }
    let not_given: Vec<&str> = skills
        .iter()
        .map(|skill| skill.name.as_str())
        .filter(|name| {
            !given.contains(*name) && !given.contains(&format!("{}:{name}", crate::use_skill::NAME))
        })
        .collect();
    if !not_given.is_empty() {
        note.push_str(&format!(
            "; skills not given: {}{}",
            not_given.join(", "),
            if reach.is_some() {
                " (past use_skill's bound)"
            } else {
                " (past 32: PAI_USE_SKILL=on reaches them)"
            }
        ));
    }
    if reach.is_some() {
        let cut = crate::use_skill::cut_told(
            crate::use_skill::offered(&skills),
            &crate::tools::core_skills(settings),
            &crate::tools::skill_whens(settings),
        );
        if !cut.is_empty() {
            note.push_str(&format!(
                "; use_skill's lines: {} shortened, {} named alone, {} left out",
                cut.shortened.len(),
                cut.named_alone.len(),
                cut.left_out.len()
            ));
        }
    }
    note
}

/// The names in a catalog file, none if it cannot be read.
#[cfg(test)]
fn read_names(path: &std::path::Path) -> BTreeSet<String> {
    #[derive(serde::Deserialize)]
    struct Catalog {
        tools: Vec<Named>,
    }
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
    }
    // As one regular file in the tools' folder, of at most 64 KiB (`others_file`), as the catalog is read.
    crate::others_file::read_text(path, 65_536)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str::<Catalog>(&text).ok())
        .map(|catalog| catalog.tools.into_iter().map(|tool| tool.name).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::declared;
    use serde_json::json;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("lv-st-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tool(name: &str) -> serde_json::Value {
        json!({"name": name, "description": format!("Do {name}.")})
    }

    /// The executive's catalog as pai-actions writes it, at a time of its
    /// own so a rewrite inside the same second is still seen.
    fn write(folder: &Folder, names: &[&str], seconds: u64) {
        let path = folder.0.join(CATALOG_FILE);
        let tools: Vec<_> = names.iter().map(|name| tool(name)).collect();
        std::fs::write(&path, json!({"tools": tools}).to_string()).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds))
            .unwrap();
    }

    fn settings(folder: &Folder) -> Settings {
        Settings {
            decline: true,
            exec: Some(folder.0.clone()),
            ..Default::default()
        }
    }

    const SOUND: [&str; 3] = ["volume_up", "volume_down", "volume_mute"];

    #[test]
    fn the_setup_line_counts_the_executives_functions_and_says_when_the_light_is_missing() {
        let folder = Folder::new("line");
        let settings = settings(&folder);
        assert_eq!(
            setup_line(&declared(&settings), &settings),
            "pai-voice: session functions: 1 declared; the executive's catalog is not there"
        );
        write(
            &folder,
            &["volume_up", "volume_down", "light_on", "weather_now"],
            0,
        );
        assert_eq!(
            setup_line(&declared(&settings), &settings),
            "pai-voice: session functions: 5 declared; the executive's 4 (light 1, volume 2, other 1)"
        );
        write(&folder, &SOUND, 1);
        assert_eq!(
            setup_line(&declared(&settings), &settings),
            "pai-voice: session functions: 4 declared; the executive's 3 (light 0, volume 3, other 0); no light functions: the ring is not up"
        );
        let plain = Settings::default();
        assert_eq!(
            setup_line(&declared(&plain), &plain),
            "pai-voice: session functions: 0 declared"
        );
    }

    /// #1513's follow-up: what a session is told it can't do follows what
    /// it lacks of the light's, the volume's and, with their switch, the
    /// reminders' functions; the light alone is #1513's own words; nothing
    /// for a session with them all, or a voice without an executive.
    #[test]
    fn a_session_is_told_each_thing_it_cannot_do_right_now() {
        let folder = Folder::new("not-ready");
        let declared = |names: &[&str]| -> Vec<Tool> {
            names
                .iter()
                .map(|name| serde_json::from_value(tool(name)).unwrap())
                .collect()
        };
        let exec = Settings {
            exec: Some(folder.0.clone()),
            ..Default::default()
        };
        let reminders = Settings {
            schedule_tools: true,
            ..exec.clone()
        };
        assert_eq!(
            not_ready(&declared(&["light_on", "volume_up"]), &exec),
            None
        );
        assert_eq!(
            not_ready(&declared(&["volume_up"]), &exec).as_deref(),
            Some(NO_LIGHT)
        );
        let volume = not_ready(&declared(&["light_on"]), &exec).unwrap();
        assert!(volume.contains("You cannot change how loud your voice is right now: it is not ready. If someone asks for it,"), "{volume}");
        let none = not_ready(&[], &reminders).unwrap();
        assert!(none.contains("You cannot change your light, change how loud your voice is or set, list or change timers and reminders right now: they are not ready."), "{none}");
        assert_eq!(
            not_ready(
                &declared(&["light_on", "volume_up", "set_timer"]),
                &reminders
            ),
            None
        );
        // Reminders switched off are not something it was told it can do.
        assert_eq!(
            not_ready(&declared(&["light_on", "volume_up"]), &exec),
            None
        );
        assert_eq!(not_ready(&[], &Settings::default()), None);
    }
}
