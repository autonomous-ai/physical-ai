//! The lamp's voice on a developer's computer (`pai-sim run DIR --real-voice=second --microphone`, or `--page`): the programs a lamp
//! has for it, `pai-sound`, `pai-speak` and `pai-hear`, beside `pai-mind`, on the developer's own keys when all are there, else on the team's
//! one relay key. pai-sim's microphone is theirs
//! (`bus:mic1`, which `mic.rs` or the page feeds), and their speaker is the host's or the page's.
//!
//! The key goes into one private copy (`$XDG_RUNTIME_DIR` when that is a private folder, memory-backed; else `DIR/voice/keep`), beside
//! the settings that name it (`second.json`, the product's own with the copy's path in it), and both are removed when the run ends. It
//! is never in an argument, in the environment or in a log. With no key one line says so, and the stand-in voice speaks.
use crate::{keys::Key, kit_parts::Part};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

/// The flag, and the same with the word every bundle gives it.
pub const FLAG: &str = "--real-voice";
pub const FLAG_SECOND: &str = "--real-voice=second";
/// The programs of the voice, in the order they start: the sound before those that use it.
pub const PROGRAMS: [&str; 3] = ["pai-sound", "pai-speak", "pai-hear"];
/// Where the voice plays on the host, an ALSA device or `bus:speaker1` (bus_speaker.rs); the host's default unless this names another.
pub const SPEAKER_ENVIRONMENT: &str = "PAI_SIM_VOICE_SPEAKER";
/// The product's settings for the services, whose address and key this lamp's own take the place of.
const SETTINGS: &str = include_str!("../../../deploy/product/settings/second.json");
/// The company relay's address: the one place a team's relay key goes unless `relay.url` names another.
pub const RELAY_URL: &str = "https://campaign-api.autonomous.ai/api/v1/ai";

/// Whether `pai-sim run` was asked for the lamp's voice.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == FLAG || arg == FLAG_SECOND)
}

/// Why the voice can't run here, before anything starts: no microphone, or a program that isn't in `bin`.
pub fn check(args: &[String], bin: &Path) -> Result<(), String> {
    let heard = ["--microphone", "--page", "--page-audio"];
    if !(args.iter()).any(|arg| heard.contains(&arg.as_str()) || arg.starts_with("--page=")) {
        return Err(format!(
            "{FLAG_SECOND} needs --microphone (this computer's) or --page (the browser's)"
        ));
    }
    match PROGRAMS.iter().find(|name| !bin.join(name).is_file()) {
        Some(name) => Err(format!(
            "{FLAG_SECOND} needs {name} in {} (build it: cargo build --release -p {name} --features pai-bus/sim-paths)",
            bin.display()
        )),
        None => Ok(()),
    }
}

/// Whose keys the voice runs on. Each key goes to its own service alone.
#[derive(Debug)]
pub enum Services<'a> {
    Own(Own<'a>),
    Relay(Relay<'a>),
}

/// The developer's own keys: DeepSeek for the answers (at an address of their own when they gave one), Deepgram to hear, and
/// ElevenLabs or OpenAI to speak.
#[derive(Debug)]
pub struct Own<'a> {
    pub deepseek: &'a Key,
    pub deepseek_url: &'a str,
    pub deepgram: &'a Key,
    pub speech: Speech,
    pub speech_key: &'a Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    ElevenLabs,
    OpenAi,
}

/// DeepSeek's own address, and the name its fast model has there.
const DEEPSEEK_URL: &str = "https://api.deepseek.com";
const DEEPSEEK_MODEL: &str = "deepseek-flash";
const OPENAI_URL: &str = "https://api.openai.com/v1";

/// The developer's own keys when all three services have one, as a person's own key goes before the lamp's; else the relay's.
/// Or why there is neither, in one line that holds no value. An address of theirs that can't be right is said and never worked
/// around: what they say was meant for their own service.
pub fn services(keys: &crate::keys::Keys) -> Result<Services<'_>, String> {
    let deepseek_url = (keys.deepseek_url.as_ref()).map_or(DEEPSEEK_URL, |url| url.expose().trim());
    if !service_url_ok(deepseek_url) {
        return Err(
            "own.deepseek_url must be an https:// address with a host and no ? # or @ (your DeepSeek key is sent there)"
                .to_owned(),
        );
    }
    let elevenlabs = (keys.elevenlabs.as_ref()).map(|key| (Speech::ElevenLabs, key));
    let speech = elevenlabs.or((keys.openai.as_ref()).map(|key| (Speech::OpenAi, key)));
    if let (Some(deepseek), Some(deepgram), Some((speech, speech_key))) =
        (&keys.deepseek, &keys.deepgram, speech)
    {
        return Ok(Services::Own(Own {
            deepseek,
            deepseek_url,
            deepgram,
            speech,
            speech_key,
        }));
    }
    let missing: Vec<&str> = [
        ("own.deepseek", keys.deepseek.is_none()),
        ("own.deepgram", keys.deepgram.is_none()),
        ("own.elevenlabs or own.openai", speech.is_none()),
    ]
    .into_iter()
    .filter_map(|(name, missing)| missing.then_some(name))
    .collect();
    relay(keys).map(Services::Relay).map_err(|why| {
        if missing.len() == 3 {
            why
        } else {
            format!(
                "{why}; of your own keys {} is missing",
                missing.join(" and ")
            )
        }
    })
}

/// What the voice's programs and `pai-mind` are started with.
#[derive(Debug)]
pub struct Ready {
    /// The settings they all read, which name the key files.
    pub settings: PathBuf,
    /// `pai-mind`'s route for its question, whom a line was said to (`--models`): on the developer's own keys, as the lamp's own
    /// line for it names the relay.
    pub door: Option<PathBuf>,
    /// The folder with the developer's Deepgram key, as `pai-hear` is given a person's own.
    own: Option<PathBuf>,
    /// The voice isn't ElevenLabs', so the lamp's model for it isn't asked for.
    openai: bool,
    pub told: &'static str,
}

impl Ready {
    /// On the relay, by the settings at `settings`.
    pub fn on_the_relay(settings: PathBuf) -> Self {
        Self {
            settings,
            door: None,
            own: None,
            openai: false,
            told: "the relay's, on your relay key",
        }
    }
}

/// The team's one key for the relay, which a product lamp's listening, speech and models all go through.
#[derive(Debug)]
pub struct Relay<'a> {
    pub key: &'a Key,
    pub url: &'a str,
}

/// The relay's key and address, or why there is none, in one line that holds no value.
pub fn relay(keys: &crate::keys::Keys) -> Result<Relay<'_>, String> {
    let key =
        (keys.relay.as_ref()).ok_or("no relay key: put the team's in .env (PAI_RELAY_KEY=...)")?;
    let url = (keys.relay_url.as_ref()).map_or(RELAY_URL, |url| url.expose().trim());
    if !service_url_ok(url) {
        return Err(
            "relay.url must be an https:// address with a host and no ? # or @ (your relay key is sent there)"
                .to_owned(),
        );
    }
    Ok(Relay { key, url })
}

/// Where the key's one copy lives for the run: the programs read it only from a file, so there is one, in memory-backed storage
/// (`$XDG_RUNTIME_DIR`, a tmpfs the user owns) when there is any, and removed when pai-sim ends. Without one it is on the disk, in
/// `DIR/voice/keep`, and pai-sim says so.
#[derive(Debug, PartialEq, Eq)]
pub struct KeyHome {
    pub path: PathBuf,
    /// In the runtime folder (memory), not under the lamp's folder.
    pub in_memory: bool,
}

/// The key's folder for the lamp in `dir`: `$XDG_RUNTIME_DIR/lamp-sim-voice-<name>-<hash>` when that
/// variable names an absolute folder that is the user's own and mode 0700; else `dir/voice/keep`.
pub fn key_home(dir: &Path, runtime: Option<&OsStr>) -> KeyHome {
    match runtime_folder(dir, runtime, "lamp-sim-voice", 32) {
        Some(path) => KeyHome {
            path,
            in_memory: true,
        },
        None => KeyHome {
            path: dir.join("voice").join("keep"),
            in_memory: false,
        },
    }
}

/// `$XDG_RUNTIME_DIR/<prefix>-<name>-<hash>` for the lamp in `dir`, when that variable names an absolute folder that is the
/// user's own and mode 0700 (memory-backed storage on a lamp's computer); else none.
fn runtime_folder(
    dir: &Path,
    runtime: Option<&OsStr>,
    prefix: &str,
    name_chars: usize,
) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let runtime = runtime
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .filter(|path| {
            fs::metadata(path).is_ok_and(|info| {
                info.is_dir()
                    && info.uid() == rustix::process::geteuid().as_raw()
                    && info.mode() & 0o077 == 0
            })
        })?;
    let name: String = dir
        .file_name()
        .map_or_else(|| "lamp".to_owned(), |n| n.to_string_lossy().into_owned())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(name_chars)
        .collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    dir.hash(&mut hasher);
    let name = if name.is_empty() {
        String::new()
    } else {
        format!("{name}-")
    };
    Some(runtime.join(format!("{prefix}-{name}{:08x}", hasher.finish() as u32)))
}

/// Where the lamp's bus lives for the run: `$XDG_RUNTIME_DIR/lamp-sim-bus-<name>-<hash>` (memory) when there is one, else `DIR/bus`.
/// A lamp's bus is on tmpfs (`/run/pai-bus`); on a disk the bus's own filesystem work inside every publish (the presence file
/// rewritten once a second: truncate and rename, and a scan of the subscribers) stalls for 70-120 ms when the disk is busy, which
/// stalled pai-controls' loop past the privacy reading's 50 ms and the real voice with it.
pub fn bus_root(dir: &Path, runtime: Option<&OsStr>) -> PathBuf {
    // No lamp name in it, and a runtime folder whose own path is long is not used: a Unix socket's address holds 103 bytes and the
    // socket suffix under the bus (`<topic>/subs/<subscriber>.<pid>.<n>.sock`) can use
    // about 56 of them, so a root of up to 44 leaves room.
    runtime_folder(dir, runtime, "lamp-sim-bus", 0)
        .filter(|path| path.as_os_str().len() <= 44)
        .unwrap_or_else(|| dir.join("bus"))
}

/// Removes the run's bus folder when it is dropped, on every way out of `run` (an error, a signal's end, the normal end): the bus is in
/// the runtime folder's memory, where a run's leftovers stay until logout, not in the lamp's own folder that the caller removes.
pub struct BusGuard(PathBuf);

impl BusGuard {
    pub fn new(path: &Path) -> Self {
        Self(path.to_owned())
    }
}

impl Drop for BusGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The line said when the key's copy is on the disk.
pub fn on_disk_line(home: &KeyHome) -> String {
    format!(
        "the key's copy is on disk in {} until pai-sim ends (no private runtime folder: XDG_RUNTIME_DIR)",
        home.path.display()
    )
}

/// Removes the key's copy (the folder and what it holds); absent is fine.
pub fn remove_key_home(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

/// Removes the key's folder when it is dropped, on every way out of `run`.
pub struct KeyGuard(PathBuf);

impl KeyGuard {
    pub fn new(path: &Path) -> Self {
        Self(path.to_owned())
    }
}

impl Drop for KeyGuard {
    fn drop(&mut self) {
        remove_key_home(&self.0);
    }
}

/// The keys' copies and the settings that name them, in a folder made anew. Nothing is left behind when it fails.
pub fn prepare(home: &KeyHome, services: &Services) -> io::Result<Ready> {
    remove_key_home(&home.path);
    let made = keep(home, services);
    if made.is_err() {
        remove_key_home(&home.path);
    }
    made
}

fn keep(home: &KeyHome, services: &Services) -> io::Result<Ready> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&home.path)?;
    let private = |name: &str, text: &str| {
        let path = home.path.join(name);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(text.as_bytes())?;
        Ok::<_, io::Error>(path)
    };
    let of = |path: PathBuf| path.display().to_string();
    let own = match services {
        Services::Own(own) => own,
        Services::Relay(relay) => {
            let key = private("relay.key", relay.key.expose())?;
            let mut settings: serde_json::Value = serde_json::from_str(SETTINGS)?;
            settings["llm_base_url"] = relay.url.into();
            settings["llm_credential_file"] = of(key).into();
            return private("second.json", &settings.to_string()).map(Ready::on_the_relay);
        }
    };
    let deepseek = of(private("deepseek.key", own.deepseek.expose())?);
    // By the name `pai-hear` looks for: with it all speech goes to Deepgram's own address.
    private("own_deepgram.key", own.deepgram.expose())?;
    let speech = of(private("speech.key", own.speech_key.expose())?);
    let (provider, speech_url) = match own.speech {
        Speech::ElevenLabs => ("elevenlabs", pai_msgs::own_voice::ELEVENLABS_API),
        Speech::OpenAi => ("openai", OPENAI_URL),
    };
    let settings = serde_json::json!({
        "llm_base_url": own.deepseek_url,
        "llm_model": DEEPSEEK_MODEL,
        "llm_credential_file": deepseek,
        // The same address, so that `pai-mind` asks it as DeepSeek, without its thinking, as on a lamp.
        "deepseek_base_url": own.deepseek_url,
        "deepseek_model": DEEPSEEK_MODEL,
        "tts_provider": provider,
        "tts_base_url": speech_url,
        "tts_credential_file": speech,
    });
    // With no address of its own the line is asked at the settings', so at DeepSeek too.
    let door = format!("{} {DEEPSEEK_MODEL}\n", crate::brain::THOUGHT_PROGRAM);
    Ok(Ready {
        settings: private("second.json", &settings.to_string())?,
        door: Some(private("models", &door)?),
        own: Some(home.path.clone()),
        openai: own.speech == Speech::OpenAi,
        told: "DeepSeek, on your own key",
    })
}

/// The three programs as their product units start them, on the lamp's bus and its settings: what is heard comes from pai-sim's
/// microphone, what is said goes to `speaker`, and what the lamp keeps of its speech is in `dir`.
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    dir: &Path,
    ready: &Ready,
    speaker: &str,
) -> io::Result<Vec<Part>> {
    let settings = &ready.settings;
    let kept = dir.join("speak");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&kept)?;
    let of = |path: &Path| path.display().to_string();
    let mut given: [Vec<String>; 3] = [
        vec![
            "--microphone".into(),
            "bus:mic1".into(),
            "--speaker".into(),
            speaker.into(),
        ],
        vec![
            "--config".into(),
            of(settings),
            "--recordings".into(),
            of(&dir.join("skills")),
            // The clips a computer gave the lamp, where pai-control keeps them.
            "--recordings".into(),
            of(&dir.join("state/sounds")),
            "--kept".into(),
            of(&kept),
        ],
        vec![
            "--second-config".into(),
            of(settings),
            "--turn-end".into(),
            of(bin),
        ],
    ];
    if !ready.openai {
        given[1].extend(["--model".into(), "eleven_v4_turbo".into()]);
    }
    if let Some(own) = &ready.own {
        given[2].extend(["--own-keys".into(), of(own)]);
    }
    let part = |(name, mut args): (&'static str, Vec<String>)| {
        args.extend(["--bus-root".to_owned(), of(bus_root)]);
        Part {
            name,
            program: bin.join(name),
            args,
            env: &[],
        }
    };
    Ok(PROGRAMS.into_iter().zip(given).map(part).collect())
}

/// A service address a key may be sent to: `https://` and a host, at most 2048 bytes, no `?`, `#` or `@`.
pub(crate) fn service_url_ok(url: &str) -> bool {
    let host = url
        .strip_prefix("https://")
        .map(|rest| rest.split('/').next().unwrap_or(""));
    url.len() <= 2048 && !url.contains(['?', '#', '@']) && host.is_some_and(|host| !host.is_empty())
}

/// DeepSeek through the relay at `base`: `…/ai` gives `…/ai/v1/deepseek`.
pub(crate) fn relay_deepseek(base: &str) -> String {
    let base = base.trim_end_matches('/');
    if base.ends_with("/ai") {
        format!("{base}/v1/deepseek")
    } else {
        format!("{base}/deepseek")
    }
}

/// The relay's ElevenLabs service at `base`, as the voice reaches it: `…/ai` gives `…/ai/v1/elevenlabs`.
pub(crate) fn relay_elevenlabs(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.ends_with("/ai") {
        format!("{base}/v1/elevenlabs")
    } else {
        format!("{base}/elevenlabs")
    }
}

/// Whether `pai-sim run` was told the real pai-skills and pai-schedule run beside it (`--services-outside`: tools/virtual-lamp/entrypoint.sh
/// passes it when it starts them, so an image without them does not): pai-sim starts none of its own then.
pub fn services_outside(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--services-outside")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys;
    use std::os::unix::fs::PermissionsExt as _;

    fn folder(name: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("lsm-voice-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A stand-in for `$XDG_RUNTIME_DIR`: the user's own folder, mode 0700.
    fn runtime(name: &str) -> PathBuf {
        let dir = folder(name);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        dir
    }

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn keys_with(set: &[(&str, &str)]) -> keys::Keys {
        let of = |name: &str| {
            let one = set.iter().find(|(given, _)| *given == name);
            one.map(|(_, value)| (*value).into())
        };
        keys::load_in(&of, None, &[]).unwrap_or_else(|refusal| panic!("{}", refusal.0))
    }

    #[test]
    fn the_voice_needs_the_flag_a_microphone_and_its_three_programs() {
        let bin = folder("bin");
        assert!(wanted(&args(&["run", "/d", "--real-voice"])));
        assert!(wanted(&args(&["run", "/d", "--real-voice=second"])));
        assert!(!wanted(&args(&["run", "/d", "--real-voice=on"])));
        let deaf = check(&args(&["run", "/d", "--real-voice=second"]), &bin).unwrap_err();
        assert!(deaf.contains("--microphone"), "{deaf}");
        for heard in ["--microphone", "--page", "--page=7070", "--page-audio"] {
            let given = args(&["run", "/d", "--real-voice=second", heard]);
            for name in PROGRAMS {
                let _ = fs::remove_file(bin.join(name));
                let missing = check(&given, &bin).unwrap_err();
                assert!(missing.contains(&format!("needs {name} in")), "{missing}");
                fs::write(bin.join(name), "").unwrap();
            }
            assert_eq!(check(&given, &bin), Ok(()));
            for name in PROGRAMS {
                fs::remove_file(bin.join(name)).unwrap();
            }
        }
        let _ = fs::remove_dir_all(&bin);
    }

    /// One private copy of the key, named once in the product's own settings, and nothing of it in an argument.
    #[test]
    fn the_key_is_in_one_private_file_and_in_no_argument() {
        const KEY: &str = "made-up-relay-key";
        let dir = folder("prepared");
        let run = runtime("prepared-run");
        let home = key_home(&dir, Some(run.as_os_str()));
        let there = "https://relay.test-not-real.invalid/ai";
        for (set, url) in [
            (vec![("PAI_RELAY_KEY", KEY)], RELAY_URL),
            (
                vec![("PAI_RELAY_KEY", KEY), ("PAI_RELAY_URL", there)],
                there,
            ),
        ] {
            let keys = keys_with(&set);
            let ready = prepare(&home, &services(&keys).unwrap()).unwrap();
            assert!(ready.door.is_none(), "the lamp's own line names the relay");
            let settings = ready.settings.clone();
            let text = fs::read_to_string(&settings).unwrap();
            assert!(!text.contains(KEY));
            let mut given: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(given["llm_base_url"], url);
            let key = given["llm_credential_file"].as_str().unwrap().to_owned();
            assert_eq!(fs::read_to_string(&key).unwrap(), KEY);
            for file in [Path::new(&key), &settings] {
                assert_eq!(fs::metadata(file).unwrap().mode() & 0o777, 0o600);
            }
            assert_eq!(fs::metadata(&home.path).unwrap().mode() & 0o777, 0o700);
            // Else it is the product's, word for word.
            let product: serde_json::Value = serde_json::from_str(SETTINGS).unwrap();
            assert_eq!(product["llm_base_url"], RELAY_URL);
            for name in ["llm_base_url", "llm_credential_file"] {
                given[name] = product[name].clone();
            }
            assert_eq!(given, product);
            let parts = parts(
                Path::new("/bin-dir"),
                Path::new("/bus"),
                &dir,
                &ready,
                "default",
            )
            .unwrap();
            assert_eq!(
                parts.iter().map(|part| part.name).collect::<Vec<_>>(),
                PROGRAMS
            );
            for part in &parts {
                assert!(!part.args.join(" ").contains(KEY));
                assert_eq!(part.args[part.args.len() - 2..], ["--bus-root", "/bus"]);
            }
        }
        drop(KeyGuard::new(&home.path));
        assert!(!home.path.exists());
        let _ = (fs::remove_dir_all(&dir), fs::remove_dir_all(&run));
    }

    /// Each of the developer's own keys goes to its own service alone, in one private file, and nothing to the relay: the question
    /// whom a line was said to neither, though the lamp's own line for it names the relay.
    #[test]
    fn a_developers_own_keys_go_each_to_its_own_service_and_none_to_the_relay() {
        let own = [
            ("LAMPOS_VOICE_DEEPSEEK_KEY", "made-up-deepseek"),
            ("LAMPOS_VOICE_DEEPGRAM_KEY", "made-up-deepgram"),
        ];
        let relay = ("PAI_RELAY_KEY", "made-up-relay");
        let dir = folder("own");
        let run = runtime("own-run");
        let home = key_home(&dir, Some(run.as_os_str()));
        let read = |path: &Path| fs::read_to_string(path).unwrap();
        for (speaks, provider, at) in [
            (
                "LAMPOS_VOICE_ELEVENLABS_KEY",
                "elevenlabs",
                "https://api.elevenlabs.io/v1",
            ),
            (
                "LAMPOS_VOICE_OPENAI_KEY",
                "openai",
                "https://api.openai.com/v1",
            ),
        ] {
            // Before the relay's, which is there too.
            let keys = keys_with(&[own[0], own[1], (speaks, "made-up-speech"), relay]);
            let ready = prepare(&home, &services(&keys).unwrap()).unwrap();
            let text = read(&ready.settings);
            let given: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(given["llm_base_url"], DEEPSEEK_URL);
            assert_eq!(given["deepseek_base_url"], DEEPSEEK_URL);
            assert_eq!(given["tts_provider"], provider);
            assert_eq!(given["tts_base_url"], at);
            let key = |name: &str| read(Path::new(given[name].as_str().unwrap()));
            assert_eq!(key("llm_credential_file"), "made-up-deepseek");
            assert_eq!(key("tts_credential_file"), "made-up-speech");
            assert_eq!(
                read(&home.path.join("own_deepgram.key")),
                "made-up-deepgram"
            );
            // The judge's line has no address, so it goes where the settings say.
            assert_eq!(
                read(ready.door.as_ref().unwrap()),
                "pai-thought deepseek-flash\n"
            );
            for file in fs::read_dir(&home.path).unwrap() {
                let file = file.unwrap();
                assert_eq!(file.metadata().unwrap().mode() & 0o777, 0o600);
                let text = read(&file.path());
                assert!(!text.contains("made-up-relay") && !text.contains("campaign-api"));
            }
            let parts = parts(
                Path::new("/bin-dir"),
                Path::new("/bus"),
                &dir,
                &ready,
                "default",
            )
            .unwrap();
            let args = |at: usize| parts[at].args.join(" ");
            assert!(
                parts
                    .iter()
                    .all(|part| !part.args.join(" ").contains("made-up"))
            );
            assert_eq!(
                args(1).contains("eleven_v4_turbo"),
                provider == "elevenlabs"
            );
            let theirs = format!("--own-keys {}", home.path.display());
            assert!(args(2).contains(&theirs), "{}", args(2));
        }
        drop(KeyGuard::new(&home.path));
        let _ = (fs::remove_dir_all(&dir), fs::remove_dir_all(&run));
    }

    /// With one of their own missing it is the relay's key, and with none of that the line says which is missing.
    #[test]
    fn own_keys_that_are_not_all_there_give_way_to_the_relays() {
        let some = ("LAMPOS_VOICE_DEEPSEEK_KEY", "made-up-deepseek");
        let keys = keys_with(&[some, ("PAI_RELAY_KEY", "made-up-relay")]);
        assert!(matches!(services(&keys), Ok(Services::Relay(_))));
        let why = services(&keys_with(&[some])).unwrap_err();
        assert!(
            why.contains("own.deepgram and own.elevenlabs or own.openai is missing"),
            "{why}"
        );
        assert!(!why.contains("made-up"), "{why}");
        // An address that can't be right is said, with the relay's key there too.
        let bad = ("LAMPOS_VOICE_DEEPSEEK_URL", "http://plain.invalid");
        let keys = keys_with(&[some, bad, ("PAI_RELAY_KEY", "made-up-relay")]);
        let why = services(&keys).unwrap_err();
        assert!(
            why.contains("own.deepseek_url") && !why.contains("plain"),
            "{why}"
        );
    }

    #[test]
    fn no_key_or_a_bad_address_is_one_line_with_no_value_in_it() {
        let none = relay(&keys_with(&[])).unwrap_err();
        assert!(
            none.contains("PAI_RELAY_KEY") && !none.contains('\n'),
            "{none}"
        );
        for bad in [
            "http://plain.invalid",
            "https://",
            "https://a@b.invalid",
            "https://a.invalid/?x=1",
        ] {
            let keys = keys_with(&[("PAI_RELAY_KEY", "made-up"), ("PAI_RELAY_URL", bad)]);
            let why = relay(&keys).unwrap_err();
            assert!(
                why.contains("https://") && !why.contains("invalid"),
                "{why}"
            );
        }
    }

    #[test]
    fn the_keys_copy_goes_to_the_runtime_folder_when_it_is_the_users_own_and_private() {
        let dir = Path::new("/lamps/desk");
        let own = runtime("runtime-own");
        let home = key_home(dir, Some(own.as_os_str()));
        assert!(home.in_memory);
        assert!(home.path.starts_with(&own), "{}", home.path.display());
        assert!(
            home.path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("lamp-sim-voice-desk-"),
            "{}",
            home.path.display()
        );
        // The same lamp folder is the same place; another lamp folder of the same name is another.
        assert_eq!(key_home(dir, Some(own.as_os_str())), home);
        assert_ne!(
            key_home(Path::new("/other/desk"), Some(own.as_os_str())).path,
            home.path
        );
        // Not usable: unset, relative, missing, or open to others: the lamp's folder, and a line says so.
        let open = folder("runtime-open");
        fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
        for bad in [
            None,
            Some(OsStr::new("relative")),
            Some(OsStr::new("/no/such/folder")),
            Some(open.as_os_str()),
        ] {
            let fallback = key_home(dir, bad);
            assert_eq!(
                (fallback.in_memory, &fallback.path),
                (false, &dir.join("voice").join("keep")),
                "{bad:?}"
            );
            assert!(
                on_disk_line(&fallback)
                    .contains("on disk in /lamps/desk/voice/keep until pai-sim ends")
            );
        }
        let _ = (fs::remove_dir_all(&own), fs::remove_dir_all(&open));
    }

    /// The bus is in memory when the user has a private runtime folder (as a lamp's is), on the disk beside the lamp otherwise, when
    /// the folder is not private, or when its path is so long that a socket under the bus would not fit a Unix address (103 bytes);
    /// it is the same folder for the same lamp, carries no lamp name, and is not the key's.
    /// The run's bus in the runtime folder goes when the run's guard is dropped, whichever way the run ends, and only that folder.
    #[test]
    fn the_runs_bus_is_removed_when_its_guard_is_dropped() {
        let dir = folder("bus-guard");
        let run = PathBuf::from(format!("/tmp/lsg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&run);
        fs::create_dir_all(&run).unwrap();
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
        let root = bus_root(&dir, Some(run.as_os_str()));
        assert!(root.starts_with(&run), "{}", root.display());
        fs::create_dir_all(root.join("presence")).unwrap();
        fs::write(root.join("presence").join("a"), "x").unwrap();
        let other = run.join("other-lamp-bus");
        fs::create_dir_all(&other).unwrap();
        let guard = BusGuard::new(&root);
        assert!(root.exists());
        drop(guard);
        assert!(!root.exists(), "the bus is left in the runtime folder");
        assert!(other.exists(), "another run's folder is not touched");
        let _ = (fs::remove_dir_all(&dir), fs::remove_dir_all(&run));
    }

    #[test]
    fn the_bus_is_in_memory_when_there_is_a_short_private_runtime_folder() {
        let dir = folder("bus-root");
        let run = PathBuf::from(format!("/tmp/lsb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&run);
        fs::create_dir_all(&run).unwrap();
        fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
        let here = bus_root(&dir, Some(run.as_os_str()));
        assert!(here.starts_with(&run), "{}", here.display());
        assert!(
            here.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("lamp-sim-bus-"),
            "{}",
            here.display()
        );
        assert!(
            !here.to_string_lossy().contains("bus-root"),
            "no lamp name in it"
        );
        assert!(
            here.as_os_str().len() + "/speaker1/play/subs/sim_page_speaker.4194304.99.sock".len()
                < 103
        );
        assert_eq!(here, bus_root(&dir, Some(run.as_os_str())));
        assert_ne!(here, key_home(&dir, Some(run.as_os_str())).path);
        assert_eq!(bus_root(&dir, None), dir.join("bus"));
        assert_eq!(
            bus_root(&dir, Some(OsStr::new("relative"))),
            dir.join("bus")
        );
        // A runtime folder with a long path is not used.
        let long = runtime("bus-root-a-long-runtime-folder-name-that-does-not-fit");
        assert_eq!(bus_root(&dir, Some(long.as_os_str())), dir.join("bus"));
        fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(bus_root(&dir, Some(run.as_os_str())), dir.join("bus"));
        let _ = (
            fs::remove_dir_all(&dir),
            fs::remove_dir_all(&run),
            fs::remove_dir_all(&long),
        );
    }

    #[test]
    fn the_skills_and_schedule_switches_wait_for_the_services_outside() {
        let none: Vec<String> = vec!["run".into(), "--real-voice=second".into()];
        let outside: Vec<String> = vec!["run".into(), "--services-outside".into()];
        assert!(
            !services_outside(&none),
            "a plain real-voice run has no pai-skills behind it"
        );
        assert!(services_outside(&outside));
    }
}
