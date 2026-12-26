//! The virtual lamp's table of its parts (#11774; the PM's pick, 20 Dec):
//! every part pai-sim starts is written there with the lamp unit and user it
//! stands for, so a `sim-paths` build of `pai-bus` names its callers as a
//! lamp's kernel would (`pai_bus::sim_units`, `docs/bus.md`, "On a
//! developer's machine"). A part's own children (a shell's part, the voice's
//! reminder consumer) are named through it, as a lamp's cgroup holds a
//! service's children.
//!
//! A part is started with what its product unit gives it, too ([`complete`]): the launchers here say only
//! where this lamp has its folders. The options stood in the unit, here and in the container's script, and
//! went three ways: the virtual lamp's pai-tasks had no `--close-told`, so "stop my computer" was counted on
//! another lamp (#12964, 26 Dec). What a virtual lamp has otherwise is in [`OTHERWISE`], with its why.
use pai_bus::sim_units::{TABLE_FILE, Table};
use std::io;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Mutex, PoisonError};

/// Each part pai-sim starts, by its program's name, with its product unit's
/// file (`deploy/product/<program>.service`), whose `User=` is the user it
/// stands for: read from the very file a lamp installs, so the two can't
/// drift.
const PARTS: &[(&str, &str)] = &[
    (
        "pai-actions",
        include_str!("../../../deploy/product/pai-actions.service"),
    ),
    // The developer kit's door (`--kit`, the container): a program's asks reach the other parts from this unit,
    // and the body lets a program's move play on through a hold by it, as on a lamp.
    (
        "pai-bridge",
        include_str!("../../../deploy/product/pai-bridge.service"),
    ),
    (
        "pai-body",
        include_str!("../../../deploy/product/pai-body.service"),
    ),
    (
        "pai-control",
        include_str!("../../../deploy/product/pai-control.service"),
    ),
    (
        "pai-controls",
        include_str!("../../../deploy/product/pai-controls.service"),
    ),
    (
        "pai-ears",
        include_str!("../../../deploy/product/pai-ears.service"),
    ),
    (
        "pai-expression",
        include_str!("../../../deploy/product/pai-expression.service"),
    ),
    (
        "pai-eyes",
        include_str!("../../../deploy/product/pai-eyes.service"),
    ),
    (
        "pai-memory",
        include_str!("../../../deploy/product/pai-memory.service"),
    ),
    (
        "pai-name",
        include_str!("../../../deploy/product/pai-name.service"),
    ),
    (
        "pai-npu",
        include_str!("../../../deploy/product/pai-npu.service"),
    ),
    (
        "pai-schedule",
        include_str!("../../../deploy/product/pai-schedule.service"),
    ),
    (
        "pai-seen",
        include_str!("../../../deploy/product/pai-seen.service"),
    ),
    (
        "pai-skills",
        include_str!("../../../deploy/product/pai-skills.service"),
    ),
    (
        "pai-tasks",
        include_str!("../../../deploy/product/pai-tasks.service"),
    ),
    // The old voice, which scenes of it still start (docs/hear-and-speak.md).
    ("pai-voice", include_str!("../../voice/pai-voice.service")),
    (
        "pai-sound",
        include_str!("../../../deploy/product/pai-sound.service"),
    ),
    (
        "pai-hear",
        include_str!("../../../deploy/product/pai-hear.service"),
    ),
    (
        "pai-speak",
        include_str!("../../../deploy/product/pai-speak.service"),
    ),
    (
        "pai-world",
        include_str!("../../../deploy/product/pai-world.service"),
    ),
    (
        "pai-posture",
        include_str!("../../../deploy/product/pai-posture.service"),
    ),
    (
        "pai-gate",
        include_str!("../../../deploy/product/pai-gate.service"),
    ),
    (
        "pai-light",
        include_str!("../../../deploy/product/pai-light.service"),
    ),
    (
        "pai-attention",
        include_str!("../../../deploy/product/pai-attention.service"),
    ),
    // Brain v3's mind, in the product list since ruling 1 of 23 Dec 2026; the
    // virtual lamp starts it with `--brain`.
    (
        "pai-mind",
        include_str!("../../../deploy/product/pai-mind.service"),
    ),
    // The stream (Dec 22); `thought/step` has its unit as its one writer.
    (
        "pai-thought",
        include_str!("../../../deploy/product/pai-thought.service"),
    ),
    // What the lamp learns, and its nights: memory answers it by its unit (`--learn`).
    (
        "pai-learn",
        include_str!("../../../deploy/product/pai-learn.service"),
    ),
    // The shared action layer: the parts take its asks by its name.
    (
        "pai-act",
        include_str!("../../../deploy/product/pai-act.service"),
    ),
    // The mind's web look-ups: it takes `search/ask` answers from this unit alone.
    (
        "pai-search",
        include_str!("../../../deploy/product/pai-search.service"),
    ),
];

/// The user a unit file runs its service as: its `User=`, or root without
/// one, as systemd runs it.
pub fn user_of(unit: &str) -> &str {
    unit.lines()
        .find_map(|line| line.trim().strip_prefix("User="))
        .map(str::trim)
        .filter(|user| !user.is_empty())
        .unwrap_or("root")
}

/// The part a command starts: the first of its program and arguments whose
/// file name is a part's (a part run through a watching shell is its
/// argument), as its unit and user.
pub fn part_of(command: &Command) -> Option<(String, &'static str)> {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .filter_map(|word| Path::new(word).file_name()?.to_str())
        .find_map(|name| {
            PARTS
                .iter()
                .find(|(program, _)| *program == name)
                .map(|(program, unit)| (format!("{program}.service"), user_of(unit)))
        })
}

/// What a virtual lamp's part is not given, or is given another way than by its product unit: the part, the
/// options and switches, and why. A new one of a unit is given to the part as it stands, or, where it names a
/// place on a lamp, is said at the start until it is placed or stands here.
const OTHERWISE: &[(&str, &[&str], &str)] = &[
    (
        "pai-act",
        &["--acts-socket", "PAI_STALLS_DIR"],
        "no systemd starts an act here, pai-act does",
    ),
    (
        "pai-act",
        &["PAI_REGION_FILE", "PAI_CARE_LINES_FILE"],
        "root's files on a lamp: the time zone and the shipped lines stand",
    ),
    (
        "pai-mind",
        &["PAI_REGION_FILE", "PAI_CARE_LINES_FILE"],
        "root's files on a lamp: the time zone and the shipped lines stand",
    ),
    (
        "pai-speak",
        &["PAI_REGION_FILE", "PAI_CARE_LINES_FILE"],
        "root's files on a lamp: the time zone and the shipped lines stand",
    ),
    (
        "pai-mind",
        &["--listen", "--second-config", "--key-file", "--own-keys"],
        "a free port, and a scripted model or none: no lamp's key is here",
    ),
    (
        "pai-body",
        &["--reach", "--speed", "--servo-acceleration", "--gaze-reach"],
        "the simulated arm's own reach and pace",
    ),
    (
        "pai-body",
        &["--recover-force", "--recover-load", "--recover-speed"],
        "the simulated servos can't be held too hard",
    ),
    (
        "pai-body",
        &["--look-at-name"],
        "only where a name is heard or a scene says one (`--called-looks`)",
    ),
    (
        "pai-control",
        &[
            "--actions-socket",
            "--manage-socket",
            "--apps-manage-socket",
        ],
        "their programs are not here, or `--kit` gives them",
    ),
    (
        "pai-control",
        &["PAI_CONTROL_RUN_SOCKET_USER"],
        "every part is this one user's",
    ),
    (
        "pai-control",
        &["PAI_MADE_CODE_ON_AT_ONCE"],
        "nothing fences a skill's code on a developer's computer: made code waits for its yes",
    ),
    (
        "pai-controls",
        &["--touch", "--config", "--pins", "PAI_PRIVACY_CONTROLS"],
        "no pins: `--controls` and `--pads` say what is touched, and there is no slide",
    ),
    (
        "pai-ears",
        &["--device", "PAI_PRIVACY_CONTROLS"],
        "the page's or the computer's microphone, by the bus, and there is no slide",
    ),
    (
        "pai-ears",
        &["PAI_NOTICING_BY_DEFAULT"],
        "hearing the room's sounds waits for the microphone's own yes",
    ),
    (
        "pai-ears",
        &["PAI_BUS_AUDIO"],
        "it reads `mic1/audio` here, so it must not say it too",
    ),
    (
        "pai-light",
        &[
            "--draws",
            "PAI_RING_EYE",
            "PAI_RING_ASLEEP",
            "PAI_RING_UPDATE",
            "PAI_HEAD_TOUCH",
            "PAI_LIGHT_REQUESTS",
            "PAI_LIGHT_KEEP",
            "PAI_OUTPUT_CAPS",
            "PAI_PRIVACY_CONTROLS",
            "PAI_PRIVACY_LIGHT",
            "PAI_SHUTDOWN",
            "PAI_RESET_OPENS_SETUP",
            "PAI_UNPLUG",
        ],
        "no ring is here for it to draw, and what else they ask for is drawn with it",
    ),
    (
        "pai-name",
        &["--microphone"],
        "there is one microphone here, `mic1`",
    ),
    (
        "pai-expression",
        &["--kernel-clock"],
        "off Linux no kernel says whether the clock is set",
    ),
    (
        "pai-schedule",
        &["--zone"],
        "this computer's zone, no lamp's setting",
    ),
    (
        "pai-memory",
        &["--forget-socket", "--forget-group"],
        "the app's own door, for a group this computer has not",
    ),
    (
        "pai-memory",
        &[
            "PAI_MEMORY_SEMANTIC",
            "PAI_MEMORY_SEMANTIC_MODEL",
            "PAI_MEMORY_SEMANTIC_MODEL_SHA256",
            "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256",
        ],
        "its model is on a lamp's disk: here it finds by words alone",
    ),
    (
        "pai-skills",
        &["PAI_SKILLS_TASKS_SOCKET"],
        "no skill's script runs on a developer's computer; the container says it itself",
    ),
    ("pai-skills", &["PAI_SKILLS_DEV_DIR"], "`--dev-dir` says it"),
    (
        "pai-skills",
        &["PAI_UNPLUG_OFF_SOCKET"],
        "pai-setup is not here to turn this computer off",
    ),
    (
        "pai-sound",
        &[
            "PAI_OUTPUT_CAPS_DIR",
            "PAI_OUTPUT_CAPS",
            "PAI_MIXER_CARD",
            "PAI_MIXER_CONTROL",
        ],
        "no speaker card is here to set: it plays to the bus",
    ),
    (
        "pai-speak",
        &["--key", "--recordings", "--kept"],
        "no lamp's key, no lamp's recordings and none of its kept lines are here",
    ),
    (
        "pai-hear",
        &["--key-file", "--own-keys"],
        "no lamp's key and no person's own is here",
    ),
    (
        "pai-tasks",
        &["HOME", "PATH"],
        "the agent's own home and programs here",
    ),
    (
        "pai-bridge",
        &["--app-namespaces", "PAI_BRIDGE_APPS"],
        "a program of a developer's runs as they do: `--apps` says where, or why not",
    ),
];

/// What a unit gives its program: the options of its `ExecStart=`, each with its values, and its switches.
struct Given {
    options: Vec<(String, Vec<String>)>,
    switches: Vec<(String, String)>,
}

fn given(unit: &str) -> Given {
    let unit = unit.replace("\\\n", " ");
    let of = |key: &str| -> Vec<&str> {
        let lines = unit.lines().filter_map(|line| line.strip_prefix(key));
        lines.flat_map(str::split_whitespace).collect()
    };
    let words = of("ExecStart=");
    let mut options: Vec<(String, Vec<String>)> = Vec::new();
    for word in words.iter().skip(1) {
        // What an `EnvironmentFile=` fills in (`$BODY_POSES`) is one lamp's own.
        if word.starts_with('$') {
            continue;
        }
        match (word.starts_with("--"), options.last_mut()) {
            (true, _) => options.push(((*word).to_owned(), Vec::new())),
            (false, Some((_, values))) => values.push((*word).to_owned()),
            // A word before any option (`serve`) is what the launcher starts.
            (false, None) => {}
        }
    }
    let switches = of("Environment=")
        .into_iter()
        .filter_map(|word| word.trim_matches('"').split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    Given { options, switches }
}

/// Whether a value is a place on a lamp, or one systemd fills in: no use here as it stands.
fn placed(value: &str) -> bool {
    value.starts_with(['/', '%', '$'])
}

/// The switches the product's unit gives `program` that hold on any computer.
pub fn switches_of(program: &str) -> Vec<(String, String)> {
    let Some((_, unit)) = PARTS.iter().find(|(part, _)| *part == program) else {
        return Vec::new();
    };
    let mut switches = given(unit).switches;
    switches.retain(|(name, value)| !placed(value) && otherwise(program, name).is_none());
    switches
}

fn otherwise(program: &str, name: &str) -> Option<&'static str> {
    OTHERWISE
        .iter()
        .find(|(part, names, _)| *part == program && names.contains(&name))
        .map(|(_, _, why)| *why)
}

/// Gives `command` what its product unit gives the part and the command doesn't say itself. What the command
/// says stands: the launchers say where this lamp has its folders, and a developer may try a switch another
/// way in pai-sim's own environment. Gives back what is otherwise than on a lamp with no why in [`OTHERWISE`].
pub fn complete(command: &mut Command) -> Vec<String> {
    let Some((unit_name, _)) = part_of(command) else {
        return Vec::new();
    };
    let program = unit_name.trim_end_matches(".service");
    // The old voice's own launcher reads its unit switch by switch (`real_voice.rs`), and goes with it.
    if program == "pai-voice" {
        return Vec::new();
    }
    let Some((_, unit)) = PARTS.iter().find(|(part, _)| *part == program) else {
        return Vec::new();
    };
    let Given { options, switches } = given(unit);
    let said: Vec<String> = (command.get_args())
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let set: Vec<(String, Option<String>)> = (command.get_envs())
        .map(|(name, value)| {
            let value = value.map(|value| value.to_string_lossy().into_owned());
            (name.to_string_lossy().into_owned(), value)
        })
        .collect();
    let mut unsaid = Vec::new();
    for (name, values) in options {
        let here = said.iter().position(|word| *word == name);
        let known = otherwise(program, &name).is_some();
        match here {
            Some(at) => {
                let same = said[at + 1..].iter().take(values.len()).eq(values.iter());
                if !(same || known || values.iter().any(|value| placed(value))) {
                    unsaid.push(format!("{name} is not {}", values.join(" ")));
                }
            }
            None if known => {}
            None if values.iter().any(|value| placed(value)) => {
                unsaid.push(format!("{name} {} has no place", values.join(" ")));
            }
            None => {
                command.arg(name).args(values);
            }
        }
    }
    for (name, value) in switches {
        let known = otherwise(program, &name).is_some();
        match set.iter().find(|(set, _)| *set == name) {
            Some((_, here)) if known || placed(&value) || here.as_ref() == Some(&value) => {}
            Some(_) => unsaid.push(format!("{name} is not {value}")),
            None if known => {}
            // A switch tried another way in the environment stands too, and is said.
            None if pai_env::var_os(&name).is_some() => {
                if !placed(&value) && pai_env::var_os(&name).is_some_and(|here| *here != *value) {
                    unsaid.push(format!("{name} is not {value}"));
                }
            }
            None if placed(&value) => unsaid.push(format!("{name}={value} has no place")),
            None => {
                command.env(name, value);
            }
        }
    }
    (unsaid.into_iter())
        .map(|what| format!("{program} is otherwise than on a lamp: {what}"))
        .collect()
}

/// Becomes the part `program`, started as its product unit starts it with `args` for this lamp's own places,
/// and written in the table in the bus root at `bus_root`: how the container's script starts one. Comes back
/// only with what went wrong.
pub fn become_part(bus_root: &Path, program: &Path, args: &[String]) -> io::Error {
    use std::os::unix::process::CommandExt as _;
    let mut command = crate::keys::command(program);
    command.args(args);
    for line in complete(&mut command) {
        eprintln!("pai-sim: {line}");
    }
    let name = program.file_name().and_then(|name| name.to_str());
    if let Err(error) = started_outside(bus_root, std::process::id(), name.unwrap_or_default()) {
        eprintln!("pai-sim: {error}: its private bus calls may be refused");
    }
    command.exec()
}

static TABLE: Mutex<Option<Table>> = Mutex::new(None);

/// The table in the bus root at `bus_root` ([`TABLE_FILE`]), made now
/// (empty, as the bus root is new: `run` removes an earlier one first): every
/// part started from here on with [`SpawnPart::spawn_part`] is written there,
/// and the container's entry script writes the parts it starts itself
/// ([`started_outside`]). Every part, and pai-sim's own stand-ins, find it by
/// the bus root they have already: nobody is told where it is.
pub fn open(bus_root: &Path) -> io::Result<()> {
    std::fs::create_dir_all(bus_root)?;
    let table = Table::at(bus_root.join(TABLE_FILE))?;
    *TABLE.lock().unwrap_or_else(PoisonError::into_inner) = Some(table);
    Ok(())
}

/// A part another launcher started itself, `pid` running `program` (`pai-sim units started BUS PID PROGRAM`), or
/// one that becomes the part itself ([`become_part`]: the container's entry script), or a pai-sim of its own standing
/// for one (the stand-in scene's `remind`, for pai-voice): its row in the table in the bus root `bus_root`, with the
/// unit and user its product unit names, as pai-sim's own parts have.
pub fn started_outside(bus_root: &Path, pid: u32, program: &str) -> io::Result<()> {
    if !bus_root.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the bus root must be absolute",
        ));
    }
    let (unit, user) = PARTS
        .iter()
        .find(|(part, _)| *part == program)
        .map(|(part, unit)| (format!("{part}.service"), user_of(unit)))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{program} is not one of the lamp's parts"),
            )
        })?;
    Table::at(bus_root.join(TABLE_FILE))?.started(pid, &unit, user)
}

/// pai-sim itself stands in for the part `unit` run as `user` (its
/// pai-tasks stand-in, `tasks.rs`; the stand-in voice, `main.rs`): a row of
/// its own pid beside those it has, since one process is both, naming it
/// alone and never one of its children (every part is one).
pub fn standing_in(unit: &str, user: &str) {
    if let Some(table) = TABLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        && let Err(error) = table.standing_in_too(std::process::id(), unit, user)
    {
        eprintln!("pai-sim: {unit}'s stand-in is not in the parts' table: {error}");
    }
}

/// This process, already named as one part or none, says one more part's
/// topics (a scene's stop sound, for pai-stop): a row beside its own in the
/// table in the bus root `bus_root`.
pub fn standing_in_too(bus_root: &Path, unit: &str, user: &str) -> io::Result<()> {
    Table::at(bus_root.join(TABLE_FILE))?.standing_in_too(std::process::id(), unit, user)
}

/// The part `pid` ended: its row goes.
pub fn ended(pid: u32) {
    if let Some(table) = TABLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        && let Err(error) = table.ended(pid)
    {
        eprintln!("pai-sim: the parts' table could not be written: {error}");
    }
}

/// Starting a part of the virtual lamp.
pub trait SpawnPart {
    /// [`Command::spawn`], given what its product unit gives it
    /// ([`complete`]), and the child, if it is a part ([`part_of`]),
    /// written in the parts' table by its pid.
    fn spawn_part(&mut self) -> io::Result<Child>;
}

impl SpawnPart for Command {
    fn spawn_part(&mut self) -> io::Result<Child> {
        for line in complete(self) {
            eprintln!("pai-sim: {line}");
        }
        let mut table = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
        let child = self.spawn()?;
        if let (Some(table), Some((unit, user))) = (table.as_mut(), part_of(self))
            && let Err(error) = table.started(child.id(), &unit, user)
        {
            eprintln!("pai-sim: {unit} is not in the parts' table: {error}");
        }
        Ok(child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test at a time holds the parts' table: it is the process's.
    static HOLD: Mutex<()> = Mutex::new(());

    #[test]
    fn each_part_stands_for_its_product_unit_and_user() {
        assert_eq!(user_of("[Service]\nUser=pai\nGroup=pai\n"), "pai");
        assert_eq!(user_of("[Service]\nExecStart=/x\n"), "root");
        let users: Vec<_> = PARTS.iter().map(|(p, u)| (*p, user_of(u))).collect();
        assert!(users.contains(&("pai-voice", "root")), "{users:?}");
        assert!(users.contains(&("pai-control", "pai")), "{users:?}");
        assert!(users.contains(&("pai-bridge", "pai")), "{users:?}");
        assert!(users.contains(&("pai-memory", "pai-memory")), "{users:?}");
        assert!(users.contains(&("pai-mind", "pai")), "{users:?}");
        assert!(users.contains(&("pai-thought", "root")), "{users:?}");
        // The stream's row is what the bus names as `thought/step`'s writer.
        assert_eq!(
            part_of(&Command::new("/opt/bin/pai-thought")),
            Some(("pai-thought.service".into(), "root"))
        );
        // A part run through the watching shell is its argument.
        let mut watched = Command::new("sh");
        watched.args([
            "-c",
            "\"$@\"",
            "lamp-part",
            "/opt/bin/pai-schedule",
            "serve",
        ]);
        assert_eq!(
            part_of(&watched),
            Some(("pai-schedule.service".into(), "pai"))
        );
        assert_eq!(part_of(&Command::new("/usr/bin/ffmpeg")), None);
    }

    /// The agent's program, which no lamp starts without a relay key: with the folders its launchers say it
    /// has the unit's every option, those that a computer's work is stopped by too.
    #[test]
    fn a_part_is_given_its_units_options_and_what_has_no_place_is_said() {
        let mut tasks = Command::new("/opt/bin/pai-tasks");
        tasks.args(["serve", "--socket", "/here/request.sock"]);
        let unsaid = complete(&mut tasks);
        let args: Vec<_> = tasks.get_args().filter_map(|arg| arg.to_str()).collect();
        assert_eq!(args[..3], ["serve", "--socket", "/here/request.sock"]);
        for option in ["--close-told", "--push-wait", "--folder-missing"] {
            assert!(args.contains(&option), "{option}: {args:?}");
        }
        assert!(args.ends_with(&["--sign-in-by-code"]), "{args:?}");
        assert_eq!(args.iter().filter(|arg| **arg == "--socket").count(), 1);
        assert!(unsaid.iter().any(|line| line.contains("--voice-socket")));
        assert!(!unsaid.iter().any(|line| line.contains("--socket ")));
        // What a launcher says another way stands, and is said.
        let mut other = Command::new("pai-skills");
        other.env("PAI_WATCH_HOLDS", "off");
        let unsaid = complete(&mut other);
        assert!(
            unsaid
                .iter()
                .any(|line| line.contains("PAI_WATCH_HOLDS is not on"))
        );
        assert!(complete(&mut Command::new("/usr/bin/ffmpeg")).is_empty());
    }

    /// The two that hear start only with a microphone: nothing about them is left without a why, and the ears
    /// never say the sound they read.
    #[test]
    fn the_ears_and_the_name_are_given_what_their_units_give_them() {
        let (bin, bus, models) = (Path::new("/b"), Path::new("/l/bus"), Path::new("/m"));
        let ears = crate::sounds::ears(bin, bus, models, Path::new("/l/yes"));
        for (program, launch) in [
            ("pai-ears", ears),
            ("pai-name", crate::sounds::name(bin, bus, models)),
        ] {
            let mut command = Command::new(&launch.program);
            crate::sounds::apply(&launch, &mut command);
            assert_eq!(complete(&mut command), Vec::<String>::new());
            let (_, unit) = PARTS.iter().find(|(name, _)| *name == program).unwrap();
            for (option, _) in given(unit).options {
                assert!(
                    otherwise(program, &option).is_some()
                        || command.get_args().any(|arg| arg == option.as_str()),
                    "{option}: {command:?}"
                );
            }
            for never in ["PAI_BUS_AUDIO", "PAI_NOTICING_BY_DEFAULT"] {
                assert!(!turned_on(&command, never), "{command:?}");
            }
        }
    }

    /// Whether `command` sets the switch `name`.
    fn turned_on(command: &Command, name: &str) -> bool {
        (command.get_envs()).any(|(set, value)| set == name && value.is_some())
    }

    /// No fence, no rights without a yes: said of the command as it is run, not of what a launcher asked for.
    #[test]
    fn made_code_waits_for_its_yes_on_a_developers_computer() {
        let mut command = Command::new("pai-control");
        complete(&mut command);
        assert!(turned_on(&command, "PAI_MADE_SKILL_ASKS"), "{command:?}");
        assert!(
            !turned_on(&command, "PAI_MADE_CODE_ON_AT_ONCE"),
            "{command:?}"
        );
    }

    /// Every start of the container's script (`part PROGRAM ...`), with what it exports for it: nothing its
    /// unit gives is left without a place or a why.
    #[test]
    fn the_container_starts_its_parts_as_the_product_starts_them() {
        let script = include_str!("../../../tools/virtual-lamp/entrypoint.sh").replace("\\\n", " ");
        let (mut starts, mut exported) = (Vec::new(), Vec::new());
        for line in script
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
        {
            // A start's exports stand in its own parentheses.
            if line.trim_start().starts_with("( ") {
                exported.clear();
            }
            for run in line.split(';') {
                let words: Vec<&str> = run.split_whitespace().collect();
                if let Some(at) = words.iter().position(|word| *word == "export") {
                    exported.extend(
                        words[at + 1..]
                            .iter()
                            .filter_map(|word| word.split_once('=')),
                    );
                }
                let Some(at) = words.iter().position(|word| *word == "part") else {
                    continue;
                };
                let Some(program) = words.get(at + 1).filter(|word| word.starts_with("pai-"))
                else {
                    continue;
                };
                let mut command = Command::new(program);
                command.args(
                    words[at + 2..]
                        .iter()
                        .take_while(|word| !word.starts_with(">>")),
                );
                command.envs(exported.drain(..));
                assert_eq!(complete(&mut command), Vec::<String>::new(), "{line}");
                starts.push(*program);
            }
        }
        starts.sort_unstable();
        starts.dedup();
        let parts = [
            "actions",
            "bridge",
            "expression",
            "memory",
            "schedule",
            "skills",
            "tasks",
        ];
        assert_eq!(starts, parts.map(|part| format!("pai-{part}")));
    }

    /// No reason stands for what no unit has any more.
    #[test]
    fn whatever_is_otherwise_is_still_in_its_unit() {
        for (part, names, _) in OTHERWISE {
            let (_, unit) = PARTS.iter().find(|(name, _)| name == part).unwrap();
            let Given { options, switches } = given(unit);
            for name in *names {
                let option = options.iter().any(|(option, _)| option == name);
                let switch = switches.iter().any(|(switch, _)| switch == name);
                assert!(option || switch, "{part} has no {name}");
            }
        }
    }

    #[test]
    fn a_part_started_is_written_in_the_table_and_given_its_path() {
        let _hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("sim-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        open(&dir).unwrap();
        // A shell standing in for the watching shell, run as pai-control
        // would be, alive long enough to be written.
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 1", "lamp-part", "pai-control"]);
        let child = command.spawn_part().unwrap();
        let pid = child.id();
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join(TABLE_FILE)).unwrap());
        child.wait_with_output().unwrap();
        assert!(
            rows.iter().any(|row| row.pid == pid
                && row.unit == "pai-control.service"
                && row.user == "pai"),
            "{rows:?}"
        );
        ended(pid);
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join(TABLE_FILE)).unwrap());
        assert!(rows.iter().all(|row| row.pid != pid));
        *TABLE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// pai-sim is the voice's stand-in and pai-tasks' at once: whichever
    /// starts first, both rows stay, each for this process alone.
    #[test]
    fn pai_sim_stands_in_for_the_voice_and_the_tasks_at_once() {
        let _hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("sim-both-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        open(&dir).unwrap();
        standing_in("pai-voice.service", "root");
        standing_in("pai-tasks.service", "pai");
        standing_in("pai-voice.service", "root");
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join(TABLE_FILE)).unwrap());
        let mut ours: Vec<_> = rows
            .iter()
            .filter(|row| row.pid == std::process::id())
            .map(|row| (row.unit.as_str(), row.user.as_str(), row.only))
            .collect();
        ours.sort_unstable();
        assert_eq!(
            ours,
            [
                ("pai-tasks.service", "pai", true),
                ("pai-voice.service", "root", true)
            ]
        );
        *TABLE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A part the container's entry script started itself is written with
    /// its product unit's unit and user (`pai-sim units started`), beside
    /// pai-sim's own rows; a program that is no part, or a relative bus
    /// root, is refused.
    #[test]
    fn a_part_started_outside_pai_sim_is_written_as_its_product_unit() {
        let _hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("sim-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        open(&dir).unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 2", "lamp-part", "pai-control"]);
        let ours = command.spawn_part().unwrap();
        let mut theirs = Command::new("sleep").arg("2").spawn().unwrap();
        started_outside(&dir, theirs.id(), "pai-schedule").unwrap();
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join(TABLE_FILE)).unwrap());
        assert!(
            rows.iter().any(|row| row.pid == theirs.id()
                && row.unit == "pai-schedule.service"
                && row.user == "pai"),
            "{rows:?}"
        );
        assert!(rows.iter().any(|row| row.pid == ours.id()), "{rows:?}");
        assert_eq!(
            started_outside(&dir, theirs.id(), "bash")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert!(started_outside(Path::new("b"), theirs.id(), "pai-schedule").is_err());
        let _ = theirs.kill();
        let _ = theirs.wait();
        ours.wait_with_output().unwrap();
        *TABLE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #11774, end to end across processes: pai-sim's pai-tasks stand-in
    /// answers `tasks/status` on the bus to a process its table names
    /// `pai-control.service`, as pai-tasks does on a lamp, and to nobody
    /// else (a child of pai-sim it never named).
    #[cfg(feature = "sim-paths")]
    #[test]
    fn the_pai_tasks_stand_in_answers_pai_control_on_the_bus_and_nobody_else() {
        use std::process::Stdio;
        let _hold = HOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::fs::canonicalize("/tmp")
            .unwrap()
            .join(format!("stin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let root = dir.join("b");
        open(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        {
            let (folder, bus) = (dir.join("tasks"), bus.clone());
            std::thread::spawn(move || {
                let _ = crate::tasks::serve(
                    &folder,
                    &bus,
                    &bus,
                    crate::tasks::LASTS,
                    std::time::Duration::ZERO,
                    false,
                );
            });
        }
        let served = root.join("tasks/status/request/subs/service.sock");
        // Served, and the stand-in's own row written (it writes it a moment
        // after it binds): a caller that came between would rightly be
        // refused the stand-in as a server it can't name.
        let standing = || {
            std::fs::read_to_string(root.join(TABLE_FILE))
                .is_ok_and(|table| table.contains("pai-tasks.service"))
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !served.exists() || !standing() {
            assert!(
                std::time::Instant::now() < until,
                "the stand-in's tasks/status"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let ask = |named: bool| -> String {
            let child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "units::tests::as_pai_control_ask_tasks_status",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("SIM_TEST_BUS", &root)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            if named {
                TABLE
                    .lock()
                    .unwrap()
                    .as_mut()
                    .unwrap()
                    .started(child.id(), "pai-control.service", "pai")
                    .unwrap();
            }
            std::fs::write(dir.join(format!("go-{}", child.id())), b"").unwrap();
            let out = child.wait_with_output().unwrap();
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .find_map(|line| line.split_once("ANSWER ").map(|(_, answer)| answer))
                .unwrap_or("")
                .to_owned()
        };
        let answer: serde_json::Value = serde_json::from_str(&ask(true)).expect("an answer");
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(answer["summary"]["session_id"], "virtual-lamp", "{answer}");
        assert_eq!(ask(false), "NONE", "a child pai-sim never named");
        *TABLE.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The client of the test above, run as its child: pai-control's ask of
    /// `tasks/status`, taking a reply only from pai-tasks.
    #[test]
    #[ignore = "run by the_pai_tasks_stand_in_answers_pai_control_on_the_bus_and_nobody_else"]
    fn as_pai_control_ask_tasks_status() {
        let Some(root) = std::env::var_os("SIM_TEST_BUS") else {
            return;
        };
        let go = Path::new(&root).with_file_name(format!("go-{}", std::process::id()));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !go.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        const TASKS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-tasks.service", "pai")];
        let bus = pai_bus::Bus::new(root).unwrap();
        let mut client = pai_bus::service::Client::new_private_from(
            &bus,
            "tasks/status",
            "pai_msgs/TasksStatus",
            "control",
            TASKS,
        )
        .unwrap();
        match client.call(
            "status",
            &serde_json::json!({"op": "status"}),
            std::time::Duration::from_secs(1),
        ) {
            Ok(answer) => println!("ANSWER {answer}"),
            Err(_) => println!("ANSWER NONE"),
        }
    }
}
