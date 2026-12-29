//! One private voice question, asked by hand
//! (`lamp-update private-question [--wrong]`, docs/updates.md). The programs
//! as installed run in a guest with their own PID, mount and cgroup
//! namespaces and no devices. It switches and retires nothing, and nothing on
//! a lamp starts it. Each question costs money, so one build is asked
//! [`MOST`] times at most over all calls.
use crate::records::{Records, write_whole};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

/// The most questions one build is asked, however they end.
pub const MOST: u8 = 6;
const COUNT: &str = "voice-checks.json";

pub type Folders = BTreeMap<&'static str, PathBuf>;

/// A question that was not answered right. `wrong`: the guest's reader ran to
/// its end and read other words than were asked.
#[derive(Debug)]
pub struct Unproved {
    pub why: String,
    pub wrong: bool,
}

impl From<&str> for Unproved {
    fn from(why: &str) -> Self {
        why.to_owned().into()
    }
}

impl From<String> for Unproved {
    fn from(why: String) -> Self {
        Self { why, wrong: false }
    }
}

/// What has been asked of one build. `asked` is written before a question, so
/// that a call broken off keeps what it asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub build: u64,
    pub asked: u8,
    pub right: u8,
    pub wrong: u8,
}

impl Asked {
    /// Beside what every other build has had: a build that returns gets no
    /// new questions. A file that cannot be parsed is begun again.
    fn save(&self, folder: &Path) -> io::Result<()> {
        let path = folder.join(COUNT);
        let mut all: Vec<Asked> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        all.retain(|other| other.build != self.build);
        all.push(*self);
        write_whole(&path, &serde_json::to_vec(&all)?, 0o600)
    }
}

/// The count for `build`, from nothing for one not asked yet. A count that is
/// there and cannot be read leaves nothing to ask of this build.
fn counted(folder: &Path, build: u64) -> Asked {
    let none = Asked {
        build,
        asked: 0,
        right: 0,
        wrong: 0,
    };
    let used_up = Asked {
        asked: MOST,
        ..none
    };
    match fs::read(folder.join(COUNT)) {
        Ok(bytes) => match serde_json::from_slice::<Vec<Asked>>(&bytes) {
            Ok(all) => all
                .into_iter()
                .find(|count| count.build == build)
                .unwrap_or(none),
            Err(_) => {
                // Written over, so that a newer build starts from nothing.
                // Where it cannot be, nothing is asked all the same.
                let _ = used_up.save(folder);
                used_up
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => none,
        Err(_) => used_up,
    }
}

/// The installed programs the guest runs, and what it needs on the lamp: all
/// looked for before anything is asked or counted.
fn installed(root: &Path) -> Result<Folders, String> {
    for tool in TOOLS {
        if !root.join(tool.trim_start_matches('/')).is_file() {
            return Err(format!("{QUESTION}: missing {tool}"));
        }
    }
    let mut folders = Folders::new();
    for part in PARTS.into_iter().chain(["selftest"]) {
        let path = root
            .join(format!("opt/pai/{part}/current"))
            .canonicalize()
            .ok()
            .filter(|path| path.join(format!("pai-{part}")).is_file())
            .ok_or_else(|| format!("{QUESTION}: missing pai-{part}"))?;
        folders.insert(part, path);
    }
    Ok(folders)
}

/// One call: one question at most.
pub fn by_hand(
    root: &Path,
    records: &Records,
    wrong: bool,
    say: &mut dyn FnMut(&str),
    ask: &mut dyn FnMut(&Folders, u64, bool) -> Result<(), Unproved>,
) -> Result<(), String> {
    // Held to the end: no round switches under the guest, and no second call
    // reads the same count.
    let _lock = records.lock().map_err(|why| why.to_string())?;
    let build = records
        .state(say)
        .map_err(|why| why.to_string())?
        .installed
        .ok_or("no installed build is recorded")?
        .sequence;
    let folders = installed(root)?;
    let mut count = counted(records.folder(), build);
    if count.asked >= MOST {
        return Err(format!(
            "{QUESTION}: build {build} has had its {MOST} questions and waits for a newer one"
        ));
    }
    say(&format!(
        "this call asks 1 paid question at most; build {build} has been asked {} of {MOST}",
        count.asked
    ));
    count.asked += 1;
    count
        .save(records.folder())
        .map_err(|_| format!("{QUESTION}: the count cannot be written, so nothing is asked"))?;
    let began = Instant::now();
    let answer = ask(&folders, build, wrong);
    let took = began.elapsed().as_millis();
    let (heard, result) = match answer {
        Ok(()) => {
            count.right += 1;
            let result = if wrong {
                Err(format!(
                    "{QUESTION}: a changed digit was taken for the right one"
                ))
            } else {
                Ok(())
            };
            ("right", result)
        }
        Err(unproved) if unproved.wrong => {
            count.wrong += 1;
            let result = if wrong { Ok(()) } else { Err(unproved.why) };
            ("wrong", result)
        }
        Err(unproved) => ("not finished", Err(unproved.why)),
    };
    count
        .save(records.folder())
        .map_err(|_| format!("{QUESTION}: the answer cannot be written"))?;
    say(&format!(
        "{heard} after {took} ms; build {build}: asked {} of {MOST}, right {}, wrong {}",
        count.asked, count.right, count.wrong
    ));
    result
}

/// [`by_hand`] on the lamp itself.
pub fn on_the_lamp(wrong: bool) -> Result<(), String> {
    let records = Records::new(PathBuf::from("/var/lib/lampos-update"));
    by_hand(
        Path::new("/"),
        &records,
        wrong,
        &mut |line| println!("{line}"),
        &mut guest,
    )
}

const PARTS: [&str; 7] = ["sound", "hear", "speak", "mind", "act", "world", "name"];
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
fn service(run: &str, prepare: &str, extra: &str) -> String {
    format!(
        "[Unit]\nDefaultDependencies=no\n{prepare}\n[Service]\nUser=pai\nGroup=pai\nPrivateDevices=yes\nNoNewPrivileges=yes\nCapabilityBoundingSet=\nNice=19\nIOSchedulingClass=idle\nLimitCORE=0\nStandardOutput=null\nStandardError=null\n{extra}\nExecStart={run}\n"
    )
}

fn units(root: &Path, sequence: u64, attempt: u64, wrong: bool) -> io::Result<()> {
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
    let wrong = if wrong { " --wrong" } else { "" };
    let gate =
        format!("/candidate/selftest/pai-selftest --private-question {sequence} {attempt}{wrong}");
    let prepare = format!(
        "Requires=question-bus.service{start}\nAfter=question-bus.service{start}\nSuccessAction=poweroff\nFailureAction=poweroff"
    );
    fs::write(dir.join("pai-gate.service"), service(&gate, &prepare, ""))
}

fn prepare(root: &Path, sequence: u64, attempt: u64, wrong: bool) -> io::Result<()> {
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
    units(root, sequence, attempt, wrong)
}

fn verdict(value: &str, sequence: u64, attempt: u64) -> bool {
    value == format!("{sequence} {attempt} answer whole\n")
}

/// The guest's reader ran to its end and read other words than were asked.
fn mismatch(value: &str, sequence: u64, attempt: u64) -> bool {
    value == format!("{sequence} {attempt} answer mismatch\n")
}

/// One question in a fresh guest with no devices. With `wrong`, the guest
/// changes one digit its reader heard before comparing.
fn guest(folders: &Folders, sequence: u64, wrong: bool) -> Result<(), Unproved> {
    use ring::rand::{SecureRandom, SystemRandom};
    for (part, folder) in folders {
        if !PARTS.contains(part) && *part != "selftest"
            || !folder.starts_with(format!("/opt/pai/{part}"))
            || !crate::unit::is_build_folder(&format!("{}/", folder.display()))
        {
            return Err("private guest: invalid candidate directory".into());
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
    prepare(&root, sequence, attempt, wrong)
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
            crate::hermes_install::available_kb(Path::new("/"))
                .is_some_and(|free| free >= crate::hermes_install::NEEDS_AVAILABLE_KB)
        },
    );
    if done
        .as_ref()
        .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted)
    {
        return Err(format!("{QUESTION}: stopped, the lamp is short of memory").into());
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

#[cfg(test)]
#[path = "private_question/tests.rs"]
mod tests;
