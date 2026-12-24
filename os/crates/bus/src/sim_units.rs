//! The virtual lamp's names for its own parts (#11774; the PM's pick, 20
//! Dec 12:12; `docs/bus.md`, "On a developer's machine").
//!
//! On a lamp the kernel names a caller's unit by its cgroup
//! ([`crate::caller::unit_of`]). The virtual lamp (`pai-sim`) runs the same
//! parts with no systemd: in its container the kernel names a sender's pid
//! and uid but no unit, and on a Mac no sender at all. So pai-sim, which
//! starts every part, writes a table of them: each part's pid, the start
//! time of that process, and the lamp unit and user it stands for. A build
//! of this crate with the `sim-paths` feature (the virtual lamp's builds
//! alone, never a lamp's) reads the table when the kernel names no unit:
//! a sender pai-sim started, or a child of one, is named as that part.
//! Nobody is taken for being the same user, and a process pai-sim didn't
//! start is in no row and is refused, as on a lamp.
//!
//! The table ([`Table`]) and the facts of a process ([`process`]) are built
//! in every configuration, so pai-sim can write it whatever this crate is
//! built with; only the lookup the checks use ([`named`]) is `sim-paths`'.
use std::io;
use std::path::{Path, PathBuf};

/// Whether this build is the virtual lamp's (`sim-paths`): its own flag, the one the bundle turns on (`pai-bus/sim-paths`), for
/// a program that must know without the lookup (pai-sim's refusal of `--brain` on a build that names no caller).
pub const SIM_PATHS: bool = cfg!(feature = "sim-paths");

/// The table's name in the bus root (`<bus root>/sim-units.tsv`): the root
/// every part is given already fixes where the table is, so no part needs
/// to be told (the PM's ruling of 20 Dec 13:00: no new setting).
pub const TABLE_FILE: &str = "sim-units.tsv";

/// How many parents up a process is still a part's: a lamp's cgroup holds a
/// service's children (the voice's reminder consumer, its workers) too.
#[cfg(feature = "sim-paths")]
const ANCESTORS: usize = 16;

/// A process's start time (an opaque count, the same for the same process
/// and different for a later one with its pid) and its parent's pid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub start: u64,
    pub parent: u32,
}

/// `pid`'s start time and parent, now; none if it isn't running or can't
/// be read. Linux: `/proc/<pid>/stat`'s `starttime` and `ppid`. macOS:
/// `proc_pidinfo`'s BSD info.
pub fn process(pid: u32) -> Option<Process> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The name, in parentheses, may hold spaces and parentheses: the
        // fields start after its last `)`. There `state` is first, `ppid`
        // second, and `starttime` (field 22 of the line) the twentieth.
        let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
        Some(Process {
            parent: fields.get(1)?.parse().ok()?,
            start: fields.get(19)?.parse().ok()?,
        })
    }
    #[cfg(target_os = "macos")]
    {
        macos::process(pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::Process;

    /// The only unsafe call here: `proc_pidinfo` fills a struct it is given.
    #[allow(unsafe_code)]
    pub(super) fn process(pid: u32) -> Option<Process> {
        let pid = libc::c_int::try_from(pid).ok()?;
        // SAFETY: `proc_bsdinfo` is plain integers and arrays of them, for
        // which all zeroes is a valid value.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
        // SAFETY: `info` is a valid, exclusively borrowed `proc_bsdinfo`
        // of `size` bytes, the most the call writes.
        let read = unsafe {
            libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size)
        };
        (read == size).then(|| Process {
            start: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
            parent: info.pbi_ppid,
        })
    }
}

/// One part pai-sim started: its pid and start time, and the lamp unit and
/// user it stands for; with `only`, that process alone and none of its
/// children (pai-sim itself standing in for a part, whose every other child
/// is something else).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub pid: u32,
    pub start: u64,
    pub unit: String,
    pub user: String,
    pub only: bool,
}

/// The virtual lamp's table of its parts, at `path`: written whole on each
/// change (a new file renamed over the old one), readable by its user alone.
/// More than one launcher writes it (pai-sim for the parts it starts, the
/// container's entry script through `pai-sim units started` for the ones it
/// starts itself), so each change reads the file, changes it and writes it
/// back holding a lock (`flock` on [`LOCK_FILE`] beside it): no launcher's
/// row is lost to another's write.
#[derive(Debug)]
pub struct Table {
    path: PathBuf,
    rows: Vec<Row>,
}

/// The lock beside the table that each change holds.
pub const LOCK_FILE: &str = "sim-units.lock";

impl Table {
    /// The table at `path`: made now, empty, when there is none (so a part
    /// started before any row finds a table that names nobody, not none),
    /// and kept as it is when another launcher has written it already.
    pub fn at(path: PathBuf) -> io::Result<Self> {
        let mut table = Self {
            path,
            rows: Vec::new(),
        };
        table.change(|_| ())?;
        Ok(table)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The part `pid` was just started as `unit` run as `user`: its row,
    /// with its start time read now. A pid that has already ended is not
    /// written (`NotFound`).
    pub fn started(&mut self, pid: u32, unit: &str, user: &str) -> io::Result<()> {
        self.put(pid, unit, user, false)
    }

    /// `pid` stands in for the part `unit` run as `user` (pai-sim's own
    /// stand-in for pai-tasks): its row names that process alone, never
    /// its children.
    pub fn standing_in(&mut self, pid: u32, unit: &str, user: &str) -> io::Result<()> {
        self.put(pid, unit, user, true)
    }

    /// `pid` stands in for one more part, beside the rows it has: a scene's
    /// player says the voice's topics and the stop model's from one process.
    pub fn standing_in_too(&mut self, pid: u32, unit: &str, user: &str) -> io::Result<()> {
        let start = process(pid).ok_or(io::ErrorKind::NotFound)?.start;
        self.change(|rows| {
            rows.retain(|row| row.pid != pid || (row.start == start && row.unit != unit));
            rows.push(Row {
                pid,
                start,
                unit: unit.to_owned(),
                user: user.to_owned(),
                only: true,
            });
        })
    }

    fn put(&mut self, pid: u32, unit: &str, user: &str, only: bool) -> io::Result<()> {
        let start = process(pid).ok_or(io::ErrorKind::NotFound)?.start;
        self.change(|rows| {
            // This pid's old row, and every row whose process has ended (a
            // part restarted leaves its last one), go.
            rows.retain(|row| {
                row.pid != pid && process(row.pid).is_some_and(|now| now.start == row.start)
            });
            rows.push(Row {
                pid,
                start,
                unit: unit.to_owned(),
                user: user.to_owned(),
                only,
            });
        })
    }

    /// The part `pid` ended: its row goes.
    pub fn ended(&mut self, pid: u32) -> io::Result<()> {
        self.change(|rows| rows.retain(|row| row.pid != pid))
    }

    /// The rows as this launcher last wrote or read them.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The table read, changed by `change` and written back, holding the
    /// lock throughout.
    fn change(&mut self, change: impl FnOnce(&mut Vec<Row>)) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let lock = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.path.with_file_name(LOCK_FILE))?;
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::LockExclusive)?;
        let mut rows = match std::fs::File::open(&self.path) {
            Ok(file) => {
                let mut text = String::new();
                std::io::Read::read_to_string(&mut std::io::Read::take(file, 1 << 20), &mut text)?;
                parse(&text)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        change(&mut rows);
        write(&self.path, &rows)?;
        self.rows = rows;
        // The lock goes with `lock`.
        Ok(())
    }
}

/// `rows` written whole at `path`: a new file, the launcher's user's alone,
/// renamed over the old one.
fn write(path: &Path, rows: &[Row]) -> io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let text: String = rows
        .iter()
        .map(|row| {
            let only = if row.only { "\tonly" } else { "" };
            format!(
                "{}\t{}\t{}\t{}{only}\n",
                row.pid, row.start, row.unit, row.user
            )
        })
        .collect();
    let new = path.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&new, path)
}

/// The rows of the table's text; a line that isn't one is passed over.
pub fn parse(text: &str) -> Vec<Row> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let mut row = Row {
                pid: fields.next()?.parse().ok()?,
                start: fields.next()?.parse().ok()?,
                unit: fields.next().filter(|unit| !unit.is_empty())?.to_owned(),
                user: fields.next().filter(|user| !user.is_empty())?.to_owned(),
                only: false,
            };
            match fields.next() {
                None => {}
                Some("only") => row.only = true,
                Some(_) => return None,
            }
            fields.next().is_none().then_some(row)
        })
        .collect()
}

/// The table at `root` ([`TABLE_FILE`]): its rows, if the file is this
/// user's own and nobody else's to write. Read anew each time, so a part
/// that ended is never named.
#[cfg(feature = "sim-paths")]
fn given(root: &Path) -> Option<Vec<Row>> {
    use std::os::unix::fs::MetadataExt as _;
    let file = std::fs::File::open(root.join(TABLE_FILE)).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o022 != 0
    {
        return None;
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(file, 1 << 20), &mut text).ok()?;
    Some(parse(&text))
}

/// The part `pid` is, as pai-sim's table names it: `pid`'s own row, or the
/// nearest of its parents', each only while that very process still runs
/// (its start time the row's). `sim-paths` builds only.
#[cfg(feature = "sim-paths")]
pub(crate) fn named(root: &Path, pid: u32) -> Option<(String, String)> {
    let rows = given(root)?;
    named_in(&rows, pid, process)
}

/// The unit the virtual lamp's table gives `pid`, for a part that judges a datagram's sender (the kernel names it no unit there).
/// Always `None` in a lamp's build.
pub fn unit_of_part(root: &Path, pid: u32) -> Option<String> {
    #[cfg(feature = "sim-paths")]
    return named(root, pid).map(|(unit, _)| unit);
    #[cfg(not(feature = "sim-paths"))]
    {
        let _ = (root, pid);
        None
    }
}

/// [`named`] over `rows`, with `process` for each process's facts.
#[cfg(any(feature = "sim-paths", test))]
fn named_in(
    rows: &[Row],
    pid: u32,
    process: impl Fn(u32) -> Option<Process>,
) -> Option<(String, String)> {
    let mut at = pid;
    for _ in 0..=ANCESTORS_OR_TEST {
        let now = process(at)?;
        // A row marked `only` names its own process, never a child of it.
        if let Some(row) = rows
            .iter()
            .find(|row| row.pid == at && row.start == now.start && (at == pid || !row.only))
        {
            return Some((row.unit.clone(), row.user.clone()));
        }
        if now.parent <= 1 {
            return None;
        }
        at = now.parent;
    }
    None
}

/// Whether `pid`'s own rows name it as `unit` run as `user`: a process that
/// stands in for more than one part has a row for each, and [`named`] gives
/// only the first. `sim-paths` builds only.
#[cfg(feature = "sim-paths")]
pub(crate) fn stands_for(root: &Path, pid: u32, unit: &str, user: &str) -> bool {
    given(root).is_some_and(|rows| stands_for_in(&rows, pid, unit, user, process))
}

/// [`stands_for`] over `rows`, with `process` for the process's facts.
#[cfg(any(feature = "sim-paths", test))]
fn stands_for_in(
    rows: &[Row],
    pid: u32,
    unit: &str,
    user: &str,
    process: impl Fn(u32) -> Option<Process>,
) -> bool {
    process(pid).is_some_and(|now| {
        rows.iter().any(|row| {
            row.pid == pid && row.start == now.start && row.unit == unit && row.user == user
        })
    })
}

#[cfg(feature = "sim-paths")]
const ANCESTORS_OR_TEST: usize = ANCESTORS;
#[cfg(all(test, not(feature = "sim-paths")))]
const ANCESTORS_OR_TEST: usize = 16;

/// Whether the table names a running part as `unit` run as `user`. A
/// caller sends to such a part's service socket, which on the virtual lamp
/// is its own user's. Off Linux, where no kernel names a datagram's sender,
/// a reply or message from a listed writer is taken while that writer runs:
/// a guess compiled only off Linux, as `docs/bus.md` allows (the same as a
/// private service's guess of its caller by its reply socket).
/// `sim-paths` builds only.
#[cfg(feature = "sim-paths")]
pub(crate) fn running(root: &Path, unit: &str, user: &str) -> bool {
    given(root).is_some_and(|rows| {
        rows.iter().any(|row| {
            row.unit == unit
                && row.user == user
                && process(row.pid).is_some_and(|now| now.start == row.start)
        })
    })
}

/// Said once, the first time a `sim-paths` build opens a bus: this binary
/// names callers by pai-sim's table and is never a lamp's.
#[cfg(feature = "sim-paths")]
pub(crate) fn say_once() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        eprintln!(
            "pai-bus: built for the virtual lamp (sim-paths): a caller pai-sim's table names (<bus root>/{TABLE_FILE}) is that part, never named by its user; never a lamp's build"
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, start: u64, unit: &str) -> Row {
        Row {
            pid,
            start,
            unit: unit.into(),
            user: "pai".into(),
            only: false,
        }
    }

    #[test]
    fn a_stand_in_row_names_its_own_process_and_none_of_its_children() {
        let mut sim = row(50, 3, "pai-tasks.service");
        sim.only = true;
        let rows = [sim, row(60, 4, "pai-control.service")];
        // 60 (a part) and 70 (anything else) are pai-sim's children.
        let facts = |pid: u32| match pid {
            50 => Some(Process {
                start: 3,
                parent: 1,
            }),
            60 => Some(Process {
                start: 4,
                parent: 50,
            }),
            70 => Some(Process {
                start: 5,
                parent: 50,
            }),
            _ => None,
        };
        assert_eq!(
            named_in(&rows, 50, facts),
            Some(("pai-tasks.service".into(), "pai".into()))
        );
        assert_eq!(
            named_in(&rows, 60, facts),
            Some(("pai-control.service".into(), "pai".into()))
        );
        assert_eq!(named_in(&rows, 70, facts), None, "a child of the stand-in");
        assert!(parse("50\t3\tpai-tasks.service\tpai\tonly\n")[0].only);
    }

    #[test]
    fn a_process_standing_in_for_two_parts_is_each_and_no_other() {
        let mut stop = row(50, 3, "pai-stop.service");
        stop.only = true;
        let rows = [row(50, 3, "pai-voice.service"), stop];
        let facts = |start| move |_: u32| Some(Process { start, parent: 1 });
        let is = |unit, user, start| stands_for_in(&rows, 50, unit, user, facts(start));
        assert!(is("pai-voice.service", "pai", 3));
        assert!(is("pai-stop.service", "pai", 3));
        assert!(
            !is("pai-body.service", "pai", 3),
            "a part it has no row for"
        );
        assert!(!is("pai-stop.service", "root", 3), "another user");
        assert!(
            !is("pai-stop.service", "pai", 4),
            "a later process with its pid"
        );
        assert_eq!(
            named_in(&rows, 50, facts(3)),
            Some(("pai-voice.service".into(), "pai".into())),
            "its first row is still its name"
        );
    }

    #[test]
    fn a_part_and_its_children_are_named_while_that_process_runs() {
        let rows = [
            row(100, 7, "pai-voice.service"),
            row(200, 9, "pai-control.service"),
        ];
        // 300 is a child of 100 (its reminder consumer); 400 of nobody listed.
        let facts = |pid: u32| match pid {
            100 => Some(Process {
                start: 7,
                parent: 1,
            }),
            200 => Some(Process {
                start: 9,
                parent: 1,
            }),
            300 => Some(Process {
                start: 11,
                parent: 100,
            }),
            400 => Some(Process {
                start: 12,
                parent: 1,
            }),
            _ => None,
        };
        let named = |pid| named_in(&rows, pid, facts);
        assert_eq!(named(100), Some(("pai-voice.service".into(), "pai".into())));
        assert_eq!(named(300), Some(("pai-voice.service".into(), "pai".into())));
        assert_eq!(
            named(200),
            Some(("pai-control.service".into(), "pai".into()))
        );
        assert_eq!(named(400), None, "a process pai-sim didn't start");
        assert_eq!(named(999), None, "a process that isn't running");
        // 100 ended and its pid went to another process: never the part.
        let reused = |pid: u32| match pid {
            100 => Some(Process {
                start: 8,
                parent: 1,
            }),
            _ => facts(pid),
        };
        assert_eq!(named_in(&rows, 100, reused), None);
        assert_eq!(named_in(&rows, 300, reused), None);
    }

    #[test]
    fn the_table_is_written_whole_and_read_back_and_a_bad_line_is_passed_over() {
        let dir = std::env::temp_dir().join(format!("sim-units-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut table = Table::at(dir.join(TABLE_FILE)).unwrap();
        assert_eq!(std::fs::read_to_string(table.path()).unwrap(), "");
        let me = std::process::id();
        table.started(me, "pai-control.service", "pai").unwrap();
        let text = std::fs::read_to_string(table.path()).unwrap();
        assert_eq!(parse(&text), table.rows());
        assert_eq!(parse(&text)[0].unit, "pai-control.service");
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(table.path())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        table.ended(me).unwrap();
        assert_eq!(std::fs::read_to_string(table.path()).unwrap(), "");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            parse("1\t2\tpai-voice.service\troot\n\tx\n3\t4\t\tpai\n5\t6\tu.service\tpai\textra\n"),
            [Row {
                pid: 1,
                start: 2,
                unit: "pai-voice.service".into(),
                user: "root".into(),
                only: false,
            }]
        );
    }

    /// Two launchers (pai-sim and the container's entry script) write one
    /// table: each change reads it under the lock, so neither's row is lost
    /// to the other's write, and a table already there is kept, not emptied.
    #[test]
    fn two_launchers_keep_each_others_rows() {
        if !cfg!(any(target_os = "linux", target_os = "macos")) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sim-units-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut sim = Table::at(dir.join(TABLE_FILE)).unwrap();
        let mut sleeper = std::process::Command::new("sleep")
            .arg("5")
            .spawn()
            .unwrap();
        sim.started(std::process::id(), "pai-control.service", "pai")
            .unwrap();
        // The entry script's, opened after pai-sim's first row.
        let mut script = Table::at(dir.join(TABLE_FILE)).unwrap();
        assert_eq!(script.rows().len(), 1, "a table there is kept");
        script
            .started(sleeper.id(), "pai-schedule.service", "pai")
            .unwrap();
        // pai-sim's next change keeps the script's row.
        sim.standing_in(std::process::id(), "pai-tasks.service", "pai")
            .unwrap();
        let rows = parse(&std::fs::read_to_string(dir.join(TABLE_FILE)).unwrap());
        let units: Vec<&str> = rows.iter().map(|row| row.unit.as_str()).collect();
        assert_eq!(
            units,
            ["pai-schedule.service", "pai-tasks.service"],
            "{rows:?}"
        );
        assert!(dir.join(LOCK_FILE).is_file());
        let _ = sleeper.kill();
        let _ = sleeper.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn this_process_is_read_with_its_parent() {
        if !cfg!(any(target_os = "linux", target_os = "macos")) {
            return;
        }
        let me = process(std::process::id()).expect("this process");
        assert_eq!(
            process(std::process::id()),
            Some(me),
            "the same start each time"
        );
        assert!(me.parent > 0);
    }
}
