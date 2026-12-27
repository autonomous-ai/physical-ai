//! Whether the lamp can hear and speak as it starts: `pai-hear` and `pai-speak` are handed their files by systemd
//! (`LoadCredential=`), and one that is missing keeps the program from starting. That's the settings (`second`), every
//! key file they name, and every other file the unit loads. So this part names what is missing: a lamp whose voice
//! cannot start says why. One the unit has a fallback for (`SetCredential=`) keeps nothing from starting.
//!
//! A key is never read: a key file is only looked at, as there, a regular
//! file and not empty. The configuration is read for its key paths when it
//! can be. Run as `lampos` (the timer's), root's configuration is not
//! readable, and then the key it names is taken as the product's, the relay
//! key install places ([`RELAY_KEY`]).
//!
//! A file that cannot be looked at at all, as on a lamp whose
//! `/etc/pai/voice` is root's alone (lamp-06c1, 21 Oct), is not seen,
//! not missing: systemd reads it as root and may well have it. With nothing
//! else wrong the part is not checked, never failed, so the lamp's health
//! is not made `error` (and "Not feeling well" does not droop) for what
//! this user cannot see.
use crate::Check;
use pai_msgs::{PartResult, Verdict};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Instant,
};

/// The part's name in the report.
pub const PART: &str = "voice_route";
/// The units as install writes them, each with its drop-ins beside it.
pub const UNITS: [&str; 2] = [
    "/etc/systemd/system/pai-hear.service",
    "/etc/systemd/system/pai-speak.service",
];
/// The key the product's configuration names for every service: the relay
/// key `provider.json` names too (`lamp-update`'s `CREDENTIAL_PATH`).
pub const RELAY_KEY: &str = "/etc/pai/voice/credential";
/// The most of the settings read: more than any has.
const MOST_CONFIG_BYTES: u64 = 16_384;

/// What a unit and its drop-ins say, in systemd's order: the credentials
/// it loads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unit {
    /// `(id, path)` of each `LoadCredential=`.
    pub credentials: Vec<(String, String)>,
    /// The id of each `SetCredential=`: what systemd hands the program when the file of that id can't be
    /// loaded, so that file keeps nothing from starting.
    pub fallbacks: Vec<String>,
    /// Each `ConfigurationDirectory=`, under `/etc`: systemd makes it before
    /// it loads credentials, so a credential's folder named here need not
    /// be there yet (the own keys').
    pub configuration_directories: Vec<String>,
}

impl Unit {
    /// The unit's text, then each drop-in's, in the order systemd reads
    /// them: a later assignment goes over an earlier, and an empty
    /// `LoadCredential=` clears those before it.
    pub fn read(texts: &[String]) -> Self {
        let mut unit = Self::default();
        for text in texts {
            for line in text.lines().map(str::trim) {
                if let Some(folders) = line.strip_prefix("ConfigurationDirectory=") {
                    if folders.is_empty() {
                        unit.configuration_directories.clear();
                    }
                    unit.configuration_directories
                        .extend(folders.split_whitespace().map(str::to_owned));
                } else if let Some(credential) = line.strip_prefix("LoadCredential=") {
                    match credential.split_once(':') {
                        Some((id, path)) => unit.credentials.push((id.into(), path.into())),
                        None if credential.is_empty() => unit.credentials.clear(),
                        None => {}
                    }
                } else if let Some(credential) = line.strip_prefix("SetCredential=") {
                    match credential.split_once(':') {
                        Some((id, _)) => unit.fallbacks.push(id.into()),
                        None if credential.is_empty() => unit.fallbacks.clear(),
                        None => {}
                    }
                }
            }
        }
        unit
    }

    /// Whether systemd makes the folder `path` at the unit's start, as one of
    /// its `ConfigurationDirectory=`.
    pub fn made_at_start(&self, path: &str) -> bool {
        path.strip_prefix("/etc/").is_some_and(|under| {
            let under = under.trim_end_matches('/');
            self.configuration_directories
                .iter()
                .any(|folder| folder.trim_matches('/') == under)
        })
    }

    /// Where its settings lie.
    pub fn settings(&self) -> Option<&str> {
        let handed = self.credentials.iter().rev().find(|(id, _)| id == "second");
        handed.map(|(_, path)| path.as_str())
    }
}

/// How a file looked, never its contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looked {
    Ok,
    Missing,
    Empty,
    /// A folder: never a key, but a unit's credential may be one, which
    /// systemd loads file by file (the own keys, #2094).
    Folder,
    /// Not a regular file nor a folder.
    NotAFile,
    /// It could not be looked at (its folder is closed to this user).
    Closed,
}

/// How the file at `path` looks.
pub fn look(path: &Path) -> Looked {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Looked::Folder,
        Ok(meta) if !meta.is_file() => Looked::NotAFile,
        Ok(meta) if meta.len() == 0 => Looked::Empty,
        Ok(_) => Looked::Ok,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Looked::Missing,
        Err(_) => Looked::Closed,
    }
}

/// The key paths a configuration names (each `*_credential_file`), from
/// its text; `None` when it is not a JSON object.
pub fn named_keys(config: &str) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_str(config).ok()?;
    let mut keys: Vec<String> = value
        .as_object()?
        .iter()
        .filter(|(field, _)| field.ends_with("_credential_file"))
        .filter_map(|(_, path)| path.as_str().filter(|path| !path.is_empty()))
        .map(str::to_owned)
        .collect();
    keys.sort();
    keys.dedup();
    Some(keys)
}

/// The configuration's text, or why it was not read: `Err(true)` when it
/// was closed to this user, `Err(false)` when it could not be read at all.
fn read_config(path: &Path) -> Result<String, bool> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() > MOST_CONFIG_BYTES => return Err(false),
        Ok(_) => {}
        Err(error) => return Err(error.kind() == io::ErrorKind::PermissionDenied),
    }
    fs::read_to_string(path).map_err(|error| error.kind() == io::ErrorKind::PermissionDenied)
}

/// What is wrong with the file at `path`, called `what`, as it `looked`.
fn fault(path: &str, what: &str, looked: Looked) -> Option<String> {
    let wrong = match looked {
        Looked::Ok => return None,
        Looked::Missing => "is missing",
        Looked::Empty => "is empty",
        Looked::Folder | Looked::NotAFile => "is not a file",
        Looked::Closed => "cannot be looked at",
    };
    Some(format!("{what} {path} {wrong}"))
}

/// The part's verdict for the unit at `at`, looking at files with `look` and
/// reading the settings with `read` (both given, for the tests).
pub fn judge(
    at: &Path,
    unit: Option<&Unit>,
    look: impl Fn(&Path) -> Looked,
    read: impl Fn(&Path) -> Result<String, bool>,
) -> PartResult {
    let name = at.file_stem().unwrap_or_default().to_string_lossy();
    let Some(unit) = unit else {
        let why = format!("{name}'s unit cannot be read at {}", at.display());
        return PartResult::new(PART, Verdict::NotChecked, &why);
    };
    let Some(config) = unit.settings() else {
        let why = format!("{name}'s unit is handed no settings: it does not start");
        return PartResult::new(PART, Verdict::Fail, &why);
    };
    let config_path = Path::new(config);
    let mut wrong: Vec<String> = Vec::new();
    // Each file that could not be looked at as this user, said apart.
    let mut unseen: Vec<String> = Vec::new();
    let mut keys: Vec<(String, String)> = Vec::new();
    let mut note = String::new();
    let config_looked = look(config_path);
    let config_fault = fault(config, "its settings", config_looked);
    let config_there = config_fault.is_none();
    if config_looked == Looked::Closed {
        unseen.extend(config_fault);
        // Its key is the relay key the product names, as when it is
        // root's to read.
        keys.push((RELAY_KEY.into(), "its key".into()));
    } else {
        wrong.extend(config_fault);
    }
    if config_there {
        match read(config_path) {
            Ok(text) => match named_keys(&text) {
                Some(named) => keys.extend(named.into_iter().map(|path| (path, "its key".into()))),
                None => wrong.push(format!("its settings {config} are none it can read")),
            },
            Err(true) => {
                note = format!(
                    " (the settings are root's: their key taken as the relay key, {RELAY_KEY})"
                );
                keys.push((RELAY_KEY.into(), "its key".into()));
            }
            Err(false) => wrong.push(format!("its settings {config} cannot be read")),
        }
    }
    let named = keys.len();
    // The settings are looked at already, and one with a fallback may be missing.
    let needed = |(id, path): &&(String, String)| path != config && !unit.fallbacks.contains(id);
    for (id, path) in unit.credentials.iter().filter(needed) {
        keys.push((path.clone(), format!("the unit's credential {id}")));
    }
    let checked = keys.len();
    for (at, (path, what)) in keys.iter().enumerate() {
        let looked = look(Path::new(path));
        // A credential's folder is loaded file by file, an empty one as
        // none: the person's own keys (#2094), there or not. One the unit's
        // `ConfigurationDirectory=` names systemd makes at start, so not
        // there yet is none either; the voice then uses the relay's key.
        if at >= named
            && (looked == Looked::Folder || (looked == Looked::Missing && unit.made_at_start(path)))
        {
            continue;
        }
        let found = fault(path, what, looked);
        if looked == Looked::Closed {
            unseen.extend(found);
        } else {
            wrong.extend(found);
        }
    }
    if wrong.is_empty() && !unseen.is_empty() {
        PartResult::new(
            PART,
            Verdict::NotChecked,
            &format!(
                "{name}: {}: not checked as this user (systemd may have them){note}",
                unseen.join("; ")
            ),
        )
    } else if wrong.is_empty() {
        PartResult::new(
            PART,
            Verdict::Pass,
            &format!(
                "{name}: its settings and {checked} key file{} are there{note}",
                if checked == 1 { "" } else { "s" }
            ),
        )
    } else {
        PartResult::new(
            PART,
            Verdict::Fail,
            &format!(
                "{name} does not start: {}{note}",
                wrong
                    .iter()
                    .chain(&unseen)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    }
}

/// The unit at `at`, with the drop-ins in `at.d`.
fn unit_at(at: &Path) -> Option<Unit> {
    let mut texts = vec![fs::read_to_string(at).ok()?];
    let mut drop_ins: Vec<PathBuf> = fs::read_dir(at.with_extension("service.d"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().is_some_and(|ext| ext == "conf"))
                .collect()
        })
        .unwrap_or_default();
    drop_ins.sort();
    texts.extend(
        drop_ins
            .iter()
            .filter_map(|path| fs::read_to_string(path).ok()),
    );
    Some(Unit::read(&texts))
}

/// The check, of each unit in `units`: the first that is not well, else the last.
pub struct VoiceRoute {
    pub units: Vec<PathBuf>,
}

impl Check for VoiceRoute {
    fn part(&self) -> &str {
        PART
    }

    fn run(&mut self, _deadline: Instant) -> PartResult {
        let mut last = PartResult::new(PART, Verdict::NotChecked, "no unit is looked at");
        for at in &self.units {
            last = judge(at, unit_at(at).as_ref(), look, read_config);
            if last.verdict != Verdict::Pass {
                break;
            }
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn unit(text: &str) -> Unit {
        Unit::read(&[text.to_owned()])
    }

    const PRODUCT: &str = include_str!("../../../deploy/product/pai-speak.service");
    const SETTINGS: &str = "/etc/pai/voice/second.json";
    const AT: &str = "/etc/systemd/system/pai-speak.service";

    /// Files as `look` and `read` see them: the configuration's text, or
    /// closed, and the rest by how they look.
    fn judged(unit: &Unit, files: &[(&str, Looked)], config: Result<&str, bool>) -> PartResult {
        let files: HashMap<String, Looked> = files
            .iter()
            .map(|(path, looked)| ((*path).into(), *looked))
            .collect();
        judge(
            Path::new(AT),
            Some(unit),
            |path| {
                *files
                    .get(path.to_str().unwrap())
                    .unwrap_or(&Looked::Missing)
            },
            |_| config.map(str::to_owned),
        )
    }

    #[test]
    fn a_units_files_are_read_in_systemds_order() {
        let product = unit(PRODUCT);
        assert_eq!(product.settings(), Some(SETTINGS));
        assert!(product.made_at_start("/etc/pai/voice/own"));
        let read = Unit::read(&[
            PRODUCT.into(),
            "[Service]\nLoadCredential=\nLoadCredential=second:/k\n".into(),
        ]);
        assert_eq!(read.credentials, [("second".into(), "/k".into())]);
        assert_eq!(read.settings(), Some("/k"));
        // Both programs that are handed keys.
        let hears = include_str!("../../../deploy/product/pai-hear.service");
        assert_eq!(unit(hears).settings(), Some(SETTINGS));
    }

    #[test]
    fn a_product_lamp_with_its_two_files_passes_and_names_each_one_missing() {
        let product = unit(PRODUCT);
        let config = r#"{"llm_base_url":"https://relay.example.invalid/v1","llm_model":"m","llm_credential_file":"/etc/pai/voice/credential"}"#;
        let both = [
            ("/etc/pai/voice/second.json", Looked::Ok),
            (RELAY_KEY, Looked::Ok),
        ];
        let passed = judged(&product, &both, Ok(config));
        assert_eq!(passed.verdict, Verdict::Pass, "{passed:?}");
        // No configuration: said, and the voice does not start.
        let none = judged(&product, &[(RELAY_KEY, Looked::Ok)], Ok(config));
        assert_eq!(none.verdict, Verdict::Fail);
        assert!(
            none.reason.contains(
                "pai-speak does not start: its settings /etc/pai/voice/second.json is missing"
            ),
            "{none:?}"
        );
        // No key: named.
        let keyless = judged(
            &product,
            &[
                ("/etc/pai/voice/second.json", Looked::Ok),
                (RELAY_KEY, Looked::Empty),
            ],
            Ok(config),
        );
        assert_eq!(keyless.verdict, Verdict::Fail);
        assert!(
            keyless
                .reason
                .contains("its key /etc/pai/voice/credential is empty")
        );
    }

    /// #2094: the own keys are a folder, which passes, empty or
    /// not; a key a configuration names that is a folder still fails.
    #[test]
    fn a_credentials_folder_passes_and_a_key_that_is_a_folder_does_not() {
        let with = unit(PRODUCT);
        let config = r#"{"llm_base_url":"https://relay.example.invalid/v1","llm_model":"m","llm_credential_file":"/etc/pai/voice/credential"}"#;
        let files = [
            ("/etc/pai/voice/second.json", Looked::Ok),
            (RELAY_KEY, Looked::Ok),
            ("/etc/pai/voice/own", Looked::Folder),
        ];
        let passed = judged(&with, &files, Ok(config));
        assert_eq!(passed.verdict, Verdict::Pass, "{passed:?}");
        let folder_key = judged(
            &with,
            &[
                ("/etc/pai/voice/second.json", Looked::Ok),
                (RELAY_KEY, Looked::Folder),
                ("/etc/pai/voice/own", Looked::Folder),
            ],
            Ok(config),
        );
        assert_eq!(folder_key.verdict, Verdict::Fail, "{folder_key:?}");
    }

    #[test]
    fn run_as_lampos_the_relay_key_is_looked_at_and_the_units_credentials_too() {
        let with = Unit::read(&[format!(
            "{PRODUCT}LoadCredential=deepseek.key:/etc/pai/voice/deepseek.key\n"
        )]);
        let result = judged(
            &with,
            &[
                ("/etc/pai/voice/second.json", Looked::Ok),
                (RELAY_KEY, Looked::Ok),
            ],
            Err(true),
        );
        assert_eq!(result.verdict, Verdict::Fail);
        assert!(
            result.reason.contains(
                "the unit's credential deepseek.key /etc/pai/voice/deepseek.key is missing"
            )
        );
        assert!(result.reason.contains("the settings are root's"));
    }

    /// lamp-06c1, 21 Oct: `/etc/pai/voice` root's alone (0700), so run
    /// as `lampos` nothing in it can be looked at, while the voice, root,
    /// runs the second route. Not seen is not missing: not checked, never
    /// a fail. A key the self-test can look at that is wrong still fails.
    #[test]
    fn a_closed_voice_folder_is_not_checked_and_a_missing_key_outside_it_still_fails() {
        let with = unit(PRODUCT);
        let closed = [
            ("/etc/pai/voice/second.json", Looked::Closed),
            (RELAY_KEY, Looked::Closed),
            ("/etc/pai/voice/own", Looked::Closed),
        ];
        let result = judged(&with, &closed, Err(true));
        assert_eq!(result.verdict, Verdict::NotChecked, "{result:?}");
        assert!(
            result
                .reason
                .contains("/etc/pai/voice/second.json cannot be looked at"),
            "{result:?}"
        );
        let elsewhere = Unit::read(&[format!(
            "{PRODUCT}LoadCredential=deepseek.key:/etc/keys/deepseek.key\n"
        )]);
        let missing = judged(
            &elsewhere,
            &[("/etc/pai/voice/second.json", Looked::Closed)],
            Err(true),
        );
        assert_eq!(missing.verdict, Verdict::Fail, "{missing:?}");
        assert!(
            missing
                .reason
                .contains("the unit's credential deepseek.key /etc/keys/deepseek.key is missing"),
            "{missing:?}"
        );
    }

    #[test]
    fn a_unit_handed_no_settings_or_other_ones_fails() {
        let bare = judged(&unit("LoadCredential=key:/k\n"), &[], Ok("{}"));
        assert_eq!(bare.verdict, Verdict::Fail);
        assert!(bare.reason.contains("is handed no settings"), "{bare:?}");
        let unread = judge(Path::new(AT), None, |_| Looked::Ok, |_| Ok(String::new()));
        assert_eq!(unread.verdict, Verdict::NotChecked);
        let odd = judged(&unit(PRODUCT), &[(SETTINGS, Looked::Ok)], Ok("[1, 2]"));
        assert!(odd.reason.contains("are none it can read"), "{odd:?}");
    }

    /// The product's unit in `root`, its settings and the relay's key there too (each a regular file, never a real key),
    /// and the own keys at `own`.
    fn lamp(root: &Path, own: &Path) -> VoiceRoute {
        let _ = fs::remove_dir_all(root);
        let at = root.join("pai-speak.service");
        fs::create_dir_all(at.with_extension("service.d")).unwrap();
        let (config, key) = (root.join("second.json"), root.join("credential"));
        let settings = format!(
            r#"{{"llm_model":"m","llm_credential_file":"{}"}}"#,
            key.display()
        );
        fs::write(&config, settings).unwrap();
        fs::write(&key, "x").unwrap();
        let text = PRODUCT
            .replace(SETTINGS, config.to_str().unwrap())
            .replace(RELAY_KEY, key.to_str().unwrap())
            .replace("/etc/pai/voice/own", own.to_str().unwrap());
        fs::write(&at, text).unwrap();
        VoiceRoute { units: vec![at] }
    }

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lamp-selftest-route-{name}-{}", std::process::id()))
    }

    /// lamp-06c1, 21 Oct, its voice folder opened to 0755: the unit
    /// loads the folder `own`, empty (no person's keys, the relay's
    /// used). systemd takes a folder for `LoadCredential=`, so it passes.
    #[test]
    fn the_own_keys_empty_folder_passes_as_on_lamp_06c1() {
        let root = scratch("own-empty");
        let own = root.join("own");
        let mut check = lamp(&root, &own);
        fs::create_dir_all(&own).unwrap();
        let result = check.run(Instant::now());
        assert_eq!(result.verdict, Verdict::Pass, "{result:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_own_keys_folder_holding_keys_passes() {
        let root = scratch("own-keys");
        let own = root.join("own");
        let mut check = lamp(&root, &own);
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("deepseek.key"), "x").unwrap();
        fs::write(own.join("deepgram.key"), "x").unwrap();
        let result = check.run(Instant::now());
        assert_eq!(result.verdict, Verdict::Pass, "{result:?}");
        fs::remove_dir_all(&root).unwrap();
    }

    /// The own keys are optional, and the unit's
    /// `ConfigurationDirectory=` has systemd make the folder before it
    /// loads it: not there yet is no fault.
    #[test]
    fn the_own_keys_folder_not_made_yet_passes() {
        let root = scratch("own-unmade");
        let mut check = lamp(&root, Path::new("/etc/pai/voice/own"));
        let unit = unit_at(&check.units[0]).unwrap();
        assert_eq!(unit.configuration_directories, ["pai/voice/own"]);
        let result = judge(
            &check.units[0],
            Some(&unit),
            |path| match path.to_str().unwrap() {
                "/etc/pai/voice/own" => Looked::Missing,
                _ => look(path),
            },
            read_config,
        );
        assert_eq!(result.verdict, Verdict::Pass, "{result:?}");
        let _ = check.run(Instant::now());
        fs::remove_dir_all(&root).unwrap();
    }

    /// An empty `ConfigurationDirectory=` in a later drop-in clears those
    /// before it: systemd no longer makes the own keys' folder, so its
    /// being missing is a fault again.
    #[test]
    fn the_own_keys_folder_not_made_fails_once_a_later_drop_in_clears_it() {
        let root = scratch("own-cleared");
        let check = lamp(&root, Path::new("/etc/pai/voice/own"));
        fs::write(
            check.units[0]
                .with_extension("service.d")
                .join("zz-clear.conf"),
            "[Service]\nConfigurationDirectory=\n",
        )
        .unwrap();
        let unit = unit_at(&check.units[0]).unwrap();
        assert!(unit.configuration_directories.is_empty(), "{unit:?}");
        let result = judge(
            &check.units[0],
            Some(&unit),
            |path| match path.to_str().unwrap() {
                "/etc/pai/voice/own" => Looked::Missing,
                _ => look(path),
            },
            read_config,
        );
        assert_eq!(result.verdict, Verdict::Fail, "{result:?}");
        assert!(
            result
                .reason
                .contains("the unit's credential own /etc/pai/voice/own is missing"),
            "{result:?}"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_credential_file_that_is_missing_still_fails() {
        let root = scratch("cred-missing");
        let own = root.join("own");
        let mut check = lamp(&root, &own);
        fs::create_dir_all(&own).unwrap();
        let gone = root.join("deepseek.key");
        fs::write(
            check.units[0]
                .with_extension("service.d")
                .join("deepseek.conf"),
            format!(
                "[Service]\nLoadCredential=deepseek.key:{}\n",
                gone.display()
            ),
        )
        .unwrap();
        let result = check.run(Instant::now());
        assert_eq!(result.verdict, Verdict::Fail, "{result:?}");
        assert!(
            result.reason.contains(&format!(
                "the unit's credential deepseek.key {} is missing",
                gone.display()
            )),
            "{result:?}"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// The product's unit has a fallback for the region and the lines of who to call: missing, or closed to this
    /// user, they keep `pai-speak` from nothing. The same file with no fallback, or one a drop-in cleared, does.
    #[test]
    fn a_file_the_unit_has_a_fallback_for_may_be_missing() {
        const REGION: &str = "/var/lib/pai-cloud/region";
        let product = unit(PRODUCT);
        for id in ["region", "care-lines"] {
            assert!(product.fallbacks.contains(&id.to_owned()), "{id}");
        }
        let config = Ok(r#"{"llm_credential_file":"/etc/pai/voice/credential"}"#);
        for looked in [Looked::Missing, Looked::Closed, Looked::Empty] {
            let files = [
                (SETTINGS, Looked::Ok),
                (RELAY_KEY, Looked::Ok),
                (REGION, looked),
            ];
            let judged = |unit: &Unit| judged(unit, &files, config).verdict;
            assert_eq!(judged(&product), Verdict::Pass, "{looked:?}");
            let needed = format!("{PRODUCT}\nSetCredential=\n");
            assert_ne!(judged(&unit(&needed)), Verdict::Pass, "{looked:?}");
        }
    }

    /// A key is only looked at, never read: the real look on files.
    #[test]
    fn a_file_is_looked_at_without_its_contents() {
        let directory =
            std::env::temp_dir().join(format!("lamp-selftest-route-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let key = directory.join("credential");
        fs::write(&key, "secret").unwrap();
        let empty = directory.join("empty");
        fs::write(&empty, "").unwrap();
        assert_eq!(look(&key), Looked::Ok);
        assert_eq!(look(&empty), Looked::Empty);
        assert_eq!(look(&directory), Looked::Folder);
        assert_eq!(look(&directory.join("gone")), Looked::Missing);
        assert_eq!(
            named_keys(
                r#"{"llm_credential_file":"/a","stt_credential_file":"/a","tts_credential_file":"","llm_model":"m"}"#
            ),
            Some(vec!["/a".to_owned()])
        );
        fs::remove_dir_all(&directory).unwrap();
    }
}
