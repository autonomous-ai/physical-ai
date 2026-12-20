//! The virtual lamp's table of its parts (#11774; the PM's pick, 20 Dec):
//! every part pai-sim starts is written there with the lamp unit and user it
//! stands for, so a `sim-paths` build of `pai-bus` names its callers as a
//! lamp's kernel would (`pai_bus::sim_units`, `docs/bus.md`, "On a
//! developer's machine"). A part's own children (a shell's part, the voice's
//! reminder consumer) are named through it, as a lamp's cgroup holds a
//! service's children.
use pai_bus::sim_units::{TABLE_VARIABLE, Table};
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
    (
        "pai-voice",
        include_str!("../../../deploy/product/pai-voice.service"),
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

/// The table at `dir/units.tsv`, made now (empty): every part started from
/// here on with [`SpawnPart::spawn_part`] is written there, and given its
/// path ([`TABLE_VARIABLE`]).
pub fn open(dir: &Path) -> io::Result<()> {
    let table = Table::at(dir.join("units.tsv"))?;
    // pai-sim's own stand-ins answer from this process: it reads the table too.
    pai_bus::sim_units::this_process_reads(Some(table.path().to_path_buf()));
    *TABLE.lock().unwrap_or_else(PoisonError::into_inner) = Some(table);
    Ok(())
}

/// pai-sim itself stands in for the part `unit` run as `user` (its
/// pai-tasks stand-in, `tasks.rs`): its own pid's row, naming it alone and
/// never one of its children (every part is one).
pub fn standing_in(unit: &str, user: &str) {
    if let Some(table) = TABLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        && let Err(error) = table.standing_in(std::process::id(), unit, user)
    {
        eprintln!("pai-sim: {unit}'s stand-in is not in the parts' table: {error}");
    }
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
    /// [`Command::spawn`], the child given the parts' table and, if it is a
    /// part ([`part_of`]), written in it by its pid.
    fn spawn_part(&mut self) -> io::Result<Child>;
}

impl SpawnPart for Command {
    fn spawn_part(&mut self) -> io::Result<Child> {
        let mut table = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(table) = table.as_ref() {
            self.env(TABLE_VARIABLE, table.path());
        }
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
        assert!(users.contains(&("pai-memory", "pai-memory")), "{users:?}");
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
        command.args([
            "-c",
            "printf %s \"$PAI_SIM_UNITS\"; sleep 1",
            "lamp-part",
            "pai-control",
        ]);
        command.stdout(std::process::Stdio::piped());
        let child = command.spawn_part().unwrap();
        let pid = child.id();
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join("units.tsv")).unwrap());
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            dir.join("units.tsv").display().to_string()
        );
        assert!(
            rows.iter().any(|row| row.pid == pid
                && row.unit == "pai-control.service"
                && row.user == "pai"),
            "{rows:?}"
        );
        ended(pid);
        let rows =
            pai_bus::sim_units::parse(&std::fs::read_to_string(dir.join("units.tsv")).unwrap());
        assert!(rows.iter().all(|row| row.pid != pid));
        *TABLE.lock().unwrap() = None;
        pai_bus::sim_units::this_process_reads(None);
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
        open(&dir).unwrap();
        let root = dir.join("b");
        let bus = pai_bus::Bus::new(&root).unwrap();
        {
            let (folder, bus) = (dir.join("tasks"), bus.clone());
            std::thread::spawn(move || {
                let _ = crate::tasks::serve(&folder, &bus);
            });
        }
        let served = root.join("tasks/status/request/subs/service.sock");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !served.exists() {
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
                .env(TABLE_VARIABLE, dir.join("units.tsv"))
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
        let (Some(root), Some(table)) = (
            std::env::var_os("SIM_TEST_BUS"),
            std::env::var_os(TABLE_VARIABLE),
        ) else {
            return;
        };
        let go = Path::new(&table).with_file_name(format!("go-{}", std::process::id()));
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
