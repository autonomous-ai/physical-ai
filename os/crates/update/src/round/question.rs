//! Prove the candidate's digital voice before changing a live link.
//! The guest has its own PID, mount and cgroup namespaces. The candidate
//! runs under the same unit names as on a lamp, so no bus check changes.
use super::{Change, Config, Manifest, checks, file_sha256};
use crate::world::Unproved;
use std::{
    collections::BTreeMap,
    fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub(super) const PARTS: [&str; 7] = ["sound", "hear", "speak", "mind", "act", "world", "name"];
const TOOLS: [&str; 2] = [
    "/usr/bin/systemd-nspawn",
    "/usr/bin/pocketsphinx_continuous",
];
const QUESTION: &str = "private voice question";
/// How often the room is looked at while the guest runs.
const ASKED_EVERY: Duration = Duration::from_millis(100);
/// The credentials the candidate's units declare, carried here because this
/// updater is built without those units. The parity test holds them to the
/// units wherever the units are.
const HEAR: &str = r"
LoadCredential=second:/etc/pai/voice/second.json
LoadCredential=key:/etc/pai/voice/credential
SetCredential=own_deepgram.key:\n
LoadCredential=own_deepgram.key:/etc/pai/voice/own/deepgram.key
";
const SPEAK: &str = r"
LoadCredential=second:/etc/pai/voice/second.json
LoadCredential=key:/etc/pai/voice/credential
LoadCredential=own:/etc/pai/voice/own
SetCredential=region:\n
SetCredential=care-lines:\n
LoadCredential=care-lines:/etc/pai/voice/care-lines.json
";
const MIND: &str = r"
SetCredential=second:\n
LoadCredential=second:/etc/pai/voice/second.json
SetCredential=key:\n
LoadCredential=key:/etc/pai/voice/credential
SetCredential=openai_compatible.key:\n
LoadCredential=openai_compatible.key:/etc/pai/voice/own/openai_compatible.key
SetCredential=openai_compatible.url:\n
LoadCredential=openai_compatible.url:/etc/pai/voice/own/openai_compatible.url
SetCredential=openai_compatible.model:\n
LoadCredential=openai_compatible.model:/etc/pai/voice/own/openai_compatible.model
SetCredential=openrouter.key:\n
LoadCredential=openrouter.key:/etc/pai/voice/own/openrouter.key
SetCredential=openrouter.model:\n
LoadCredential=openrouter.model:/etc/pai/voice/own/openrouter.model
SetCredential=gemini.key:\n
LoadCredential=gemini.key:/etc/pai/voice/own/gemini.key
SetCredential=gemini.model:\n
LoadCredential=gemini.model:/etc/pai/voice/own/gemini.model
SetCredential=anthropic.key:\n
LoadCredential=anthropic.key:/etc/pai/voice/own/anthropic.key
SetCredential=anthropic.model:\n
LoadCredential=anthropic.model:/etc/pai/voice/own/anthropic.model
SetCredential=deepseek.key:\n
LoadCredential=deepseek.key:/etc/pai/voice/own/deepseek.key
SetCredential=deepseek.url:\n
LoadCredential=deepseek.url:/etc/pai/voice/own/deepseek.url
SetCredential=region:\n
SetCredential=care-lines:\n
LoadCredential=care-lines:/etc/pai/voice/care-lines.json
";
pub(super) fn essential(unit: &str) -> bool {
    unit.strip_prefix("pai-")
        .and_then(|p| p.strip_suffix(".service"))
        .is_some_and(|p| PARTS.contains(&p))
}

pub(super) fn needed(manifest: &Manifest) -> bool {
    // A complete release of the split voice. Older manifests may carry
    // mind alone beside the former voice. No lamp is asked to test that.
    manifest
        .files
        .iter()
        .any(|f| matches!(f.name.as_str(), "pai-hear" | "pai-sound"))
}

pub(super) type Folders = BTreeMap<&'static str, PathBuf>;
pub(super) fn folders(
    config: &Config,
    manifest: &Manifest,
    changes: &[Change],
) -> Result<Folders, String> {
    let mut folders = Folders::new();
    for part in PARTS.into_iter().chain(["selftest"]) {
        let binary = format!("pai-{part}");
        let unit = format!("{binary}.service");
        let folder = changes
            .iter()
            .find(|c| c.unit == unit)
            .map(|c| c.new_folder.clone())
            .unwrap_or_else(|| format!("/opt/pai/{part}/current"));
        let path = config
            .on(&folder)
            .canonicalize()
            .map_err(|_| format!("{QUESTION}: missing {part}"))?;
        let file = manifest
            .files
            .iter()
            .find(|f| f.name == binary)
            .ok_or_else(|| format!("{QUESTION}: absent {part}"))?;
        if file_sha256(&path.join(&binary)).as_ref().ok() != Some(&file.sha256) {
            return Err(format!("{QUESTION}: unverified {part}"));
        }
        folders.insert(part, path);
    }
    Ok(folders)
}

fn service(run: &str, prepare: &str, extra: &str) -> String {
    format!(
        "[Unit]\nDefaultDependencies=no\n{prepare}\n[Service]\nUser=pai\nGroup=pai\nPrivateDevices=yes\nNoNewPrivileges=yes\nCapabilityBoundingSet=\nNice=19\nIOSchedulingClass=idle\nLimitCORE=0\nStandardOutput=null\nStandardError=null\n{extra}\nExecStart={run}\n"
    )
}

fn units(root: &Path, sequence: u64, attempt: u64) -> io::Result<()> {
    let dir = root.join("etc/systemd/system");
    fs::create_dir_all(&dir)?;
    let mut start = String::new();
    for (part, args, template) in [
        ("sound", "--microphone bus:mic1 --speaker bus:speaker1", ""),
        (
            "hear",
            "--second-config %d/second --key-file %d/key --own-keys %d --turn-end /candidate/hear",
            HEAR,
        ),
        (
            "speak",
            "--config %d/second --key %d/key --model eleven_v4_turbo --kept /run/private-speak",
            SPEAK,
        ),
        (
            "mind",
            "--bus-only --second-config %d/second --key-file %d/key --own-keys %d --judge talk",
            MIND,
        ),
        ("world", "--zone system", ""),
        (
            "name",
            "--models /opt/pai/name/models --microphone mic2 --least 0.5 --step-ms 10",
            "",
        ),
        ("act", "", ""),
    ] {
        let mut extra = template.trim().to_owned();
        if part == "speak" {
            extra.push_str("\nRuntimeDirectory=private-speak");
        }
        let command = format!("/candidate/{part}/pai-{part} --bus-root /run/question {args}");
        let unit = format!("pai-{part}.service");
        fs::write(
            dir.join(&unit),
            service(&command, "After=question-bus.service", &extra),
        )?;
        start.push_str(&format!(" {unit}"));
    }
    fs::write(
        dir.join("question-bus.service"),
        "[Unit]\nDefaultDependencies=no\n[Service]\nType=oneshot\nUser=pai\nGroup=pai\nRemainAfterExit=yes\nRuntimeDirectory=question\nRuntimeDirectoryMode=0700\nExecStart=/usr/bin/true\n",
    )?;
    let gate = format!("/candidate/selftest/pai-selftest --private-question {sequence} {attempt}");
    let prepare = format!(
        "Requires=question-bus.service{start}\nAfter=question-bus.service{start}\nSuccessAction=poweroff\nFailureAction=poweroff"
    );
    fs::write(dir.join("pai-gate.service"), service(&gate, &prepare, ""))
}

fn prepare(root: &Path, sequence: u64, attempt: u64) -> io::Result<()> {
    for dir in [
        "etc",
        "usr/lib",
        "usr/bin",
        "usr/sbin",
        "usr/share",
        "var",
        "run",
        "proc",
        "sys",
        "tmp",
        "dev",
        "candidate",
        "result",
    ] {
        fs::create_dir_all(root.join(dir))?;
    }
    for dir in ["lib", "bin", "sbin"] {
        symlink(format!("usr/{dir}"), root.join(dir))?;
    }
    fs::write(root.join("etc/os-release"), "ID=pai\nNAME=Question\n")?;
    fs::write(
        root.join("etc/passwd"),
        "root:x:0:0::/:/bin/false\npai:x:1000:1000::/:/bin/false\n",
    )?;
    fs::write(root.join("etc/group"), "root:x:0:\npai:x:1000:\n")?;
    fs::write(root.join("etc/machine-id"), "")?;
    fs::write(
        root.join("etc/hosts"),
        "127.0.0.1 localhost\n::1 localhost\n",
    )?;
    units(root, sequence, attempt)
}

fn verdict(value: &str, sequence: u64, attempt: u64) -> bool {
    value == format!("{sequence} {attempt} answer whole\n")
}

/// The guest's reader ran to its end and read other words than were asked.
fn mismatch(value: &str, sequence: u64, attempt: u64) -> bool {
    value == format!("{sequence} {attempt} answer mismatch\n")
}

pub(crate) fn run(
    folders: &BTreeMap<&str, PathBuf>,
    sequence: u64,
    quiet: &mut dyn FnMut() -> bool,
) -> Result<(), Unproved> {
    use ring::rand::{SecureRandom, SystemRandom};
    for (part, folder) in folders {
        if !PARTS.contains(part) && *part != "selftest"
            || !folder.starts_with(format!("/opt/pai/{part}"))
            || !crate::unit::is_build_folder(&format!("{}/", folder.display()))
        {
            return Err("private guest: invalid candidate directory".into());
        }
    }
    for tool in TOOLS {
        if !Path::new(tool).is_file() {
            return Err(format!("{QUESTION}: missing {tool}").into());
        }
    }
    let mut random = [0u8; 8];
    SystemRandom::new()
        .fill(&mut random)
        .map_err(|_| "private question unavailable")?;
    let attempt = u64::from_le_bytes(random);
    let guest = tempfile::tempdir().map_err(|_| "private guest unavailable")?;
    let root = guest.path().join("root");
    let result = guest.path().join("result");
    // The outer directory stays 0700. The guest user sees only the inner
    // mount. The root holds unit text alone. Runtime state is on tmpfs.
    prepare(&root, sequence, attempt)
        .and_then(|()| fs::create_dir(&result))
        .and_then(|()| fs::set_permissions(&result, fs::Permissions::from_mode(0o733)))
        .map_err(|_| "private guest setup failed")?;
    let mut command = Command::new(TOOLS[0]);
    command
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin")
        .args([
            "--boot",
            "--settings=no",
            "--register=no",
            "--link-journal=no",
            "--console=pipe",
            "--quiet",
            "--timezone=off",
            "--resolv-conf=copy-host",
            "--directory",
        ])
        .arg(&root)
        .arg(format!("--machine=question-{attempt}"))
        .arg(format!("--bind={}:/result", result.display()));
    for path in [
        "/usr/bin",
        "/usr/sbin",
        "/usr/lib",
        "/usr/share",
        "/etc/ssl/certs",
        "/etc/pai/models",
        "/etc/pai/voice/second.json",
        "/etc/pai/voice/credential",
        "/etc/pai/voice/own",
        "/opt/pai/name/models",
    ] {
        if Path::new(path).exists() {
            command.arg(format!("--bind-ro={path}"));
        }
    }
    for (part, path) in folders {
        command.arg(format!("--bind-ro={}:/candidate/{part}", path.display()));
    }
    command.args([
        "--tmpfs=/var",
        "--tmpfs=/tmp",
        "systemd.unit=pai-gate.service",
        "systemd.show_status=no",
    ]);
    let mut next = Instant::now();
    let done = crate::world::query::output_while(
        &mut command,
        Instant::now() + crate::world::RESTART_WITHIN,
        &mut || {
            if Instant::now() < next {
                return true;
            }
            next = Instant::now() + ASKED_EVERY;
            quiet()
                && crate::hermes_install::available_kb(Path::new("/"))
                    .is_some_and(|free| free >= crate::hermes_install::NEEDS_AVAILABLE_KB)
        },
    );
    if done
        .as_ref()
        .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted)
    {
        return Err(format!("{QUESTION}: yielded to activity or low memory").into());
    }
    let reply = result.join("verdict");
    let receipt = reply
        .symlink_metadata()
        .ok()
        .filter(|m| m.is_file() && m.len() < 128)
        .and_then(|_| fs::read_to_string(reply).ok())
        .unwrap_or_default();
    judged(done.is_ok(), &receipt, sequence, attempt)
}

/// What the guest's receipt says of this build and attempt. `ended_well` is
/// whether the guest ended with success.
fn judged(ended_well: bool, receipt: &str, sequence: u64, attempt: u64) -> Result<(), Unproved> {
    if ended_well && verdict(receipt, sequence, attempt) {
        return Ok(());
    }
    // Whatever the guest's end: it fails on a mismatch. The line ends as the
    // reading step's failure does, for the way back.
    if mismatch(receipt, sequence, attempt) {
        return Err(Unproved {
            why: format!(
                "{QUESTION}: build {sequence} attempt {attempt} heard other words, failed at verification"
            ),
            wrong: true,
        });
    }
    // Report a closed stage name only, never output from a child.
    let stage = [
        "fixture",
        "startup",
        "hearing",
        "reply",
        "playback",
        "verification",
    ]
    .into_iter()
    .find(|name| receipt == format!("{sequence} {attempt} {name} failed\n"))
    .unwrap_or("guest");
    Err(format!("{QUESTION}: build {sequence} attempt {attempt} failed at {stage}").into())
}

pub(super) const FORMER: &str = "pai-voice.service";

impl super::Run<'_, '_> {
    pub(super) fn prove_voice(
        &mut self,
        manifest: &Manifest,
        changes: &[Change],
    ) -> Result<(), String> {
        let former = self
            .one_runs(&[FORMER])
            .ok_or("the previous voice is unknown")?;
        self.check_voice(former, 0)?;
        if changes
            .iter()
            .any(|c| essential(&c.unit) && (c.was_held || (!c.was_active && c.added.is_none())))
        {
            return Err(format!(
                "{QUESTION}: a required voice service is held or disabled"
            ));
        }
        let programs = folders(self.config, manifest, changes)?;
        let build = manifest.sequence;
        // The change from the old voice: two right answers before two wrong
        // ones, asked one after the other. A later build of the new voice:
        // one right answer, and after a wrong one another round asks again.
        // Each question in a fresh guest.
        let needed = if former { checks::NEEDED } else { 1 };
        let folder = self.records.folder().to_owned();
        let mut count = match checks::read(&folder, build) {
            Ok(count) => count,
            Err(used_up) => {
                self.say("the count of private questions cannot be read; this build waits");
                // Written over, so that a newer build starts from nothing.
                used_up
                    .save(&folder)
                    .map_err(|_| format!("{QUESTION}: the count cannot be written"))?;
                used_up
            }
        };
        let waits = format!("{QUESTION}: build {build} was answered wrong twice and waits");
        if former && count.wrong >= checks::NEEDED {
            return Err(waits);
        }
        let unkept = |_| format!("{QUESTION}: the count cannot be written");
        while count.right < needed {
            if count.asked >= checks::MOST {
                return Err(format!(
                    "{QUESTION}: build {build} has had its six questions and waits"
                ));
            }
            // Before the paid question: a count that cannot be kept is no limit.
            count.asked += 1;
            count.save(&folder).map_err(unkept)?;
            let answer = self.ask(&programs, build);
            match &answer {
                Ok(()) => count.right += 1,
                Err(unproved) if unproved.wrong => count.wrong += 1,
                Err(_) => {}
            }
            count.save(&folder).map_err(unkept)?;
            if let Err(unproved) = answer {
                if !unproved.wrong || !former {
                    return Err(unproved.why);
                }
                if count.wrong >= checks::NEEDED {
                    self.say(&waits);
                    return Err(waits);
                }
            }
        }
        self.former_voice = Some(former);
        Ok(())
    }

    /// One private question, given up as soon as somebody speaks.
    fn ask(&mut self, programs: &Folders, build: u64) -> Result<(), Unproved> {
        let mut quiet = || {
            use crate::quiet::Heard;
            let mut free = true;
            for heard in self.world.ears.listen(Duration::ZERO) {
                self.quiet.hear(heard, self.world.clock.now_ms());
                if matches!(heard, Heard::Speech)
                    || matches!(heard,Heard::State(state) if state!=pai_msgs::Voice::Resting)
                {
                    free = false;
                }
            }
            free
        };
        let began = Instant::now();
        let result = self
            .world
            .systemd
            .private_voice(programs, build, &mut quiet);
        self.say(&format!(
            "private voice question for build {build} took {} ms",
            began.elapsed().as_millis()
        ));
        result
    }

    pub(super) fn check_voice(&mut self, former: bool, since: u64) -> Result<(), String> {
        let names = if former {
            vec![FORMER.to_owned()]
        } else {
            PARTS.iter().map(|p| format!("pai-{p}.service")).collect()
        };
        let states = self.world.systemd.states(&names)?;
        for unit in names {
            if !states
                .iter()
                .any(|s| s.unit == unit && s.active == "active" && s.sub == "running" && s.pid != 0)
            {
                return Err(format!("voice watch: {unit} is not running"));
            }
        }
        let health = self
            .world
            .ears
            .health()
            .ok_or("voice watch: no fresh health")?;
        let need: &[&str] = if former {
            &["voice"]
        } else {
            &["sound", "hear", "speak", "world", "call"]
        };
        for part in need {
            let now = pai_bus::monotonic_us();
            if !health.items.iter().any(|item| {
                item.name == *part
                    && matches!(item.level, pai_msgs::Level::Ok | pai_msgs::Level::Warn)
                    && item.age_ms.saturating_mul(1000) < now.saturating_sub(since)
            }) {
                return Err(format!("voice watch: no fresh report from {part}"));
            }
        }
        if !self.world.ears.answering(since, former) {
            return Err("voice watch: no fresh readiness".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_carried_credentials_are_those_of_the_units() {
        for (part, carried) in [("hear", HEAR), ("speak", SPEAK), ("mind", MIND)] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../deploy/product/pai-{part}.service"));
            // Built without the candidate, there is nothing to hold them to.
            let Ok(unit) = fs::read_to_string(path) else {
                continue;
            };
            let declared: Vec<&str> = unit
                .lines()
                .filter(|l| {
                    l.starts_with("SetCredential=")
                        || (l.starts_with("LoadCredential=") && l.contains(":/etc/pai/voice/"))
                })
                .collect();
            assert_eq!(
                carried.trim().lines().collect::<Vec<_>>(),
                declared,
                "{part}"
            );
        }
    }

    #[test]
    fn a_live_turn_cancels_the_guest() {
        let mut calls = 0;
        let result = crate::world::query::output_while(
            Command::new("/bin/sh").args(["-c", "sleep 30"]),
            Instant::now() + Duration::from_secs(5),
            &mut || {
                calls += 1;
                calls < 3
            },
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn only_this_build_and_this_attempt_can_pass() {
        assert!(verdict("4 17 answer whole\n", 4, 17));
        for bad in [
            "",
            "4 17 answer failed\n",
            "3 17 answer whole\n",
            "4 16 answer whole\n",
            "4 17 start whole\n",
            "4 17 answer whole\nextra",
        ] {
            assert!(!verdict(bad, 4, 17));
        }
        assert!(mismatch("4 17 answer mismatch\n", 4, 17));
        for other in [
            "3 17 answer mismatch\n",
            "4 16 answer mismatch\n",
            "4 17 verification failed\n",
        ] {
            assert!(!mismatch(other, 4, 17));
        }
    }

    #[test]
    fn a_wrong_answer_counts_though_the_guest_ends_in_failure() {
        let said = |ended_well, receipt| judged(ended_well, receipt, 4, 17);
        // The guest exits unsuccessfully on a mismatch, and that is handed on.
        for ended_well in [false, true] {
            assert!(
                said(ended_well, "4 17 answer mismatch\n")
                    .unwrap_err()
                    .wrong
            );
        }
        assert!(said(true, "4 17 answer whole\n").is_ok());
        // Only a guest that ended well can have proved the voice.
        assert!(!said(false, "4 17 answer whole\n").unwrap_err().wrong);
        for unfinished in ["", "4 17 reply failed\n", "4 16 answer mismatch\n"] {
            assert!(!said(false, unfinished).unwrap_err().wrong);
        }
    }

    #[test]
    fn guest_is_a_private_digital_path() {
        let guest = tempfile::tempdir().unwrap();
        let root = guest.path();
        prepare(root, 5, 7).unwrap();
        let dir = root.join("etc/systemd/system");
        for part in PARTS.into_iter().chain(["gate"]) {
            let unit = fs::read_to_string(dir.join(format!("pai-{part}.service"))).unwrap();
            for required in [
                "PrivateDevices=yes",
                "CapabilityBoundingSet=\n",
                "StandardOutput=null",
                "StandardError=null",
                "User=pai",
            ] {
                assert!(unit.contains(required), "{part}");
            }
            for live in [
                "/dev/snd",
                "/run/pai-bus",
                "/var/lib/",
                "amixer",
                "--listen",
                "plug:",
            ] {
                assert!(!unit.contains(live), "{part}");
            }
            if part == "mind" {
                assert!(unit.contains("--bus-only"));
            }
            if part == "sound" {
                assert!(unit.contains("--microphone bus:mic1 --speaker bus:speaker1"));
            }
            if part == "gate" {
                assert!(unit.contains("--private-question 5 7"));
            }
        }
        for missing in [
            "pai-control",
            "pai-memory",
            "pai-skills",
            "pai-tasks",
            "pai-body",
            "pai-light",
            "pai-acts",
        ] {
            assert!(!dir.join(format!("{missing}.service")).exists());
        }
    }
}
