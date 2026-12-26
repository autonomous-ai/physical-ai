//! The virtual lamp's table of its parts (#11774; the PM's pick, 20 Dec):
//! every part pai-sim starts is written there with the lamp unit and user it
//! stands for, so a `sim-paths` build of `pai-bus` names its callers as a
//! lamp's kernel would (`pai_bus::sim_units`, `docs/bus.md`, "On a
//! developer's machine"). A part's own children (a shell's part, the voice's
//! reminder consumer) are named through it, as a lamp's cgroup holds a
//! service's children.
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
        "pai-same-voice",
        include_str!("../../../deploy/product/pai-same-voice.service"),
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

/// A part another launcher started itself, `pid` running `program` (the
/// container's entry script, `pai-sim units started BUS PID PROGRAM`, for
/// pai-schedule, pai-actions, pai-skills, pai-expression, pai-tasks and
/// pai-memory), or a pai-sim of its own standing for one (the stand-in
/// scene's `remind`, for pai-voice): its row in the table in the bus root `bus_root`, with the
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
    /// [`Command::spawn`], and the child, if it is a part ([`part_of`]),
    /// written in the parts' table by its pid.
    fn spawn_part(&mut self) -> io::Result<Child>;
}

impl SpawnPart for Command {
    fn spawn_part(&mut self) -> io::Result<Child> {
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
                    None,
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
