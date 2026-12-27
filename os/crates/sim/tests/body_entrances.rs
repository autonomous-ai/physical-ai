//! The body's safety net (Brain v3, the PM's 14:50 piece): one test for each
//! entrance the body has today, on the virtual lamp, so that the claim and
//! outcome work beside it cannot change who may ask or what wins without a
//! test saying so.
//!
//! It runs the real `pai-sim run` (the real `pai-body` on the simulated servo
//! bus), drives each entrance as its own caller does, and reads what the body
//! tells on its bus (`body/gesture`) and in the lease door's lines. What it
//! pins is what the product unit does today: the body runs without
//! `--arbitration`, so the newest ask wins and a stamped `priority` is read
//! and not weighed. When the claim work turns that on, these tests are the
//! ones that must change, in the same pull request, on purpose.
//!
//! It needs `pai-sim`, `pai-body` and `pai-control` built into one folder
//! (`cargo build -p pai-sim -p pai-body -p pai-control`), as the virtual
//! lamp's own runs do; it says so if one is missing.
#![cfg(target_os = "linux")]

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixDatagram, UnixStream},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use pai_msgs::{BodyGesture, GestureState};

/// How long a lamp has to start, and how long a told thing has to arrive.
const START: Duration = Duration::from_secs(60);
const TOLD: Duration = Duration::from_secs(20);

/// The running lamp's folder and group, for [`name_a_sigterm`].
static RUNNING: std::sync::Mutex<Option<(PathBuf, u32)>> = std::sync::Mutex::new(None);

/// A SIGTERM to this test ends it before any `Drop` runs and leaves its lamp to the runner's orphan cleanup, which says nothing of who
/// sent it. This names the sender (its pid, its command line and its parent), prints the lamp's logs, ends the lamp, and exits 1.
fn name_a_sigterm() {
    use signal_hook::{consts::SIGTERM, iterator::SignalsInfo, iterator::exfiltrator::WithOrigin};
    let mut signals = SignalsInfo::<WithOrigin>::new([SIGTERM]).expect("a SIGTERM watch");
    std::thread::spawn(move || {
        if let Some(origin) = signals.forever().next() {
            let from = origin.process.map(|process| process.pid);
            eprintln!(
                "body_entrances: SIGTERM, sent by pid {from:?}, cause {:?}",
                origin.cause
            );
            if let Some(pid) = from {
                for file in ["cmdline", "status"] {
                    let text = std::fs::read(format!("/proc/{pid}/{file}")).unwrap_or_default();
                    let text = String::from_utf8_lossy(&text).replace('\0', " ");
                    let text: String = text
                        .lines()
                        .filter(|line| {
                            file == "cmdline"
                                || line.starts_with("PPid")
                                || line.starts_with("Name")
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    eprintln!("  /proc/{pid}/{file}: {text}");
                }
            }
            if let Some((dir, group)) = RUNNING.lock().unwrap().clone() {
                for log in ["sim.log", "body.log"] {
                    let text = std::fs::read_to_string(dir.join(log)).unwrap_or_default();
                    eprintln!("--- {log}, its last lines:");
                    for line in text.lines().rev().take(40).collect::<Vec<_>>().iter().rev() {
                        eprintln!("{line}");
                    }
                }
                let ended = rustix::process::Pid::from_raw(group as i32).map(|group| {
                    rustix::process::kill_process_group(group, rustix::process::Signal::KILL)
                });
                eprintln!("body_entrances: the lamp's group {group} killed: {ended:?}");
                let _ = std::fs::remove_dir_all(&dir);
            }
            std::process::exit(1);
        }
    });
}

/// The running `pai-sim` and its folder, ended together on every way out,
/// a failed start included (it is made right after the spawn).
struct Run {
    child: Child,
    dir: PathBuf,
}

/// A virtual lamp running, and a listener on its `body/gesture`.
struct Lamp {
    run: Run,
    bus: pai_bus::Bus,
    told: pai_bus::Subscriber,
}

impl Drop for Run {
    fn drop(&mut self) {
        // The whole process group: pai-sim starts the parts as its own.
        if let Some(group) = rustix::process::Pid::from_raw(self.child.id() as i32) {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
        }
        let started = Instant::now();
        while self.child.try_wait().ok().flatten().is_none() {
            if started.elapsed() > Duration::from_secs(15) {
                let _ = self.child.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // A failing test says what the lamp said, before its folder goes.
        if std::thread::panicking() {
            for log in ["sim.log", "body.log"] {
                let text = std::fs::read_to_string(self.dir.join(log)).unwrap_or_default();
                let tail: Vec<&str> = text.lines().rev().take(40).collect();
                eprintln!("--- {log}, its last lines:");
                for line in tail.iter().rev() {
                    eprintln!("{line}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The folder the built programs are in: beside this test's own `pai-sim`.
/// A run that has not built `pai-body` and `pai-control` beside it (a test
/// archive that carries only test binaries) skips these tests and says so;
/// with `PAI_ENTRANCES_REQUIRED=1` it fails instead.
fn bin_dir() -> Option<PathBuf> {
    let sim = PathBuf::from(env!("CARGO_BIN_EXE_pai-sim"));
    let bin = sim.parent().unwrap().to_owned();
    for part in ["pai-body", "pai-control"] {
        if !bin.join(part).exists() {
            let said = format!(
                "{part} is not in {}: build it first (cargo build -p pai-sim -p pai-body -p pai-control)",
                bin.display()
            );
            assert!(
                std::env::var_os("PAI_ENTRANCES_REQUIRED").is_none(),
                "{said}"
            );
            eprintln!("body_entrances: SKIPPED, {said}");
            return None;
        }
    }
    Some(bin)
}

/// A free port on loopback, for the lamp's door. `pai-control` takes it only
/// seconds later, so it is never one the system gives out by itself (from
/// 32768 on Linux): another test's `127.0.0.1:0` took such a port meanwhile,
/// and the lamp ended under the test.
fn free_port() -> u16 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    (0..12_000)
        .map(|_| {
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            20_000 + (std::process::id().wrapping_add(n) % 12_000) as u16
        })
        .find(|&port| std::net::TcpListener::bind(("127.0.0.1", port)).is_ok())
        .expect("a free port from 20000 to 31999")
}

impl Lamp {
    /// Starts a lamp and waits until the body listens and has told it is up.
    /// The folder is private and short, where `pai-body` accepts a lock
    /// folder (not under /tmp).
    fn start(name: &str) -> Option<Lamp> {
        let bin = bin_dir()?;
        name_a_sigterm();
        let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
        let dir = home.join(format!(".lsn-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let log = std::fs::File::create(dir.join("sim.log")).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_pai-sim"));
        command
            .arg("run")
            .arg(&dir)
            .arg("--bin-dir")
            .arg(&bin)
            .arg("--listen")
            .arg(format!("127.0.0.1:{}", free_port()))
            .env("PAI_SIM_SPEAKER", "silent")
            .stdout(Stdio::null())
            .stderr(log)
            .process_group(0);
        let run = Run {
            child: command.spawn().expect("pai-sim starts"),
            dir,
        };
        let dir = run.dir.clone();
        *RUNNING.lock().unwrap() = Some((dir.clone(), run.child.id()));
        let bus_root =
            pai_sim::real_voice::bus_root(&dir, std::env::var_os("XDG_RUNTIME_DIR").as_deref());
        let started = Instant::now();
        while !dir.join("mood.sock").exists() || !bus_root.exists() {
            assert!(
                started.elapsed() < START,
                "the body did not come up; {}",
                std::fs::read_to_string(dir.join("body.log")).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let bus = pai_bus::Bus::new(&bus_root).unwrap();
        let told = bus.subscribe("body/gesture", "entrances").unwrap();
        let lamp = Lamp { run, bus, told };
        // The body takes asks only once it is up; a gesture asked of one still
        // waking waits for it, so give the first ask no special treatment, but
        // let the first stand finish before a test counts what comes.
        lamp.settle();
        Some(lamp)
    }

    /// What the body printed, for a failure to say.
    fn body_log(&self) -> String {
        std::fs::read_to_string(self.run.dir.join("body.log")).unwrap_or_default()
    }

    /// Waits until the body has been quiet for two seconds, nothing told.
    fn settle(&self) {
        let mut told = self.bus.subscribe("body/gesture", "settling").unwrap();
        let mut quiet_since = Instant::now();
        let started = Instant::now();
        while quiet_since.elapsed() < Duration::from_secs(2) {
            assert!(
                started.elapsed() < START,
                "the body never went quiet: {}",
                self.body_log()
            );
            if told.recv(Duration::from_millis(100)).unwrap().is_some() {
                quiet_since = Instant::now();
            }
        }
    }

    /// One datagram on the mood socket, as `pai-skills`, the voice and
    /// `pai-control` send theirs.
    fn mood_socket(&self, line: &str) {
        let socket = UnixDatagram::unbound().unwrap();
        socket
            .send_to(line.as_bytes(), self.run.dir.join("mood.sock"))
            .unwrap();
    }

    /// What `body/gesture` tells next, within `within`.
    fn next(&mut self, within: Duration) -> Option<BodyGesture> {
        let deadline = Instant::now() + within;
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            if let Some(message) = self
                .told
                .recv(left.min(Duration::from_millis(200)))
                .unwrap()
            {
                return Some(serde_json::from_slice(&message.payload).unwrap());
            }
        }
    }

    /// Reads what is told until `want` is, and says all it read when it is
    /// not told in time.
    fn until(&mut self, what: &str, want: impl Fn(&BodyGesture) -> bool) -> BodyGesture {
        let mut read = Vec::new();
        let deadline = Instant::now() + TOLD;
        while let Some(told) = self.next(deadline.saturating_duration_since(Instant::now())) {
            if want(&told) {
                return told;
            }
            read.push(format!("{told:?}"));
        }
        panic!(
            "never told {what}; told meanwhile: {read:?}\nbody.log: {}",
            self.body_log()
        );
    }

    /// Whether anything matching is told within `within` (and what was).
    fn told_within(
        &mut self,
        within: Duration,
        want: impl Fn(&BodyGesture) -> bool,
    ) -> Option<BodyGesture> {
        let deadline = Instant::now() + within;
        while let Some(told) = self.next(deadline.saturating_duration_since(Instant::now())) {
            if want(&told) {
                return Some(told);
            }
        }
        None
    }

    /// The lease door, as a connection with a line reader.
    fn lease(&self) -> Lease {
        let stream = UnixStream::connect(self.run.dir.join("lease.sock")).unwrap();
        stream.set_read_timeout(Some(TOLD)).unwrap();
        Lease {
            reader: BufReader::new(stream.try_clone().unwrap()),
            stream,
        }
    }
}

/// A holder's end of the lease door: one JSON line out, one line back.
struct Lease {
    stream: UnixStream,
    reader: BufReader<UnixStream>,
}

impl Lease {
    fn say(&mut self, line: &str) {
        self.stream
            .write_all(format!("{line}\n").as_bytes())
            .unwrap();
    }

    /// The next line the door says, as JSON; none when the door closed or
    /// said nothing in time.
    fn read(&mut self) -> Option<serde_json::Value> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(line.trim()).unwrap()),
        }
    }
}

fn named(name: &'static str, state: GestureState) -> impl Fn(&BodyGesture) -> bool {
    move |told| told.name == name && told.state == state
}

/// The mood socket: a gesture asked while another plays. With no
/// `--arbitration` (the product unit's) the one playing keeps the body and
/// the asked one is dropped, whatever `priority` it names: a stamped
/// `person` ask is not weighed against a `skill`'s, in either order.
#[test]
fn on_the_mood_socket_a_gesture_asked_while_another_plays_is_dropped_whatever_its_stamp() {
    let Some(mut lamp) = Lamp::start("mood-busy") else {
        return;
    };
    lamp.mood_socket(r#"{"gesture":"stretching","source":"skill:test","priority":"skill"}"#);
    lamp.until("stretching began", named("stretching", GestureState::Began));
    lamp.mood_socket(r#"{"gesture":"nod","source":"person-test","priority":"person"}"#);
    lamp.until("the nod dropped", named("nod", GestureState::Dropped));
    // The stretching was not ended for it: it plays out.
    lamp.until(
        "stretching played out",
        named("stretching", GestureState::Over),
    );
}

/// The mood socket: an ask the body has no word for is dropped, and says
/// so; one of an unknown `priority` is not read at all.
#[test]
fn on_the_mood_socket_an_unknown_priority_or_field_is_dropped_and_nothing_plays() {
    let Some(mut lamp) = Lamp::start("mood-unknown") else {
        return;
    };
    lamp.mood_socket(r#"{"gesture":"nod","priority":"king"}"#);
    lamp.mood_socket(r#"{"gesture":"nod","colour":"red"}"#);
    assert!(
        lamp.told_within(Duration::from_secs(3), |told| told.name == "nod")
            .is_none(),
        "a nod played for an ask the body has no word for"
    );
    let log = std::fs::read_to_string(lamp.run.dir.join("sim.log")).unwrap_or_default();
    assert!(
        log.contains("not a mood or a gesture this body has"),
        "the drop is not said in the journal: {log}"
    );
    // And the body still takes an ordinary ask after them.
    lamp.mood_socket(r#"{"gesture":"nod"}"#);
    lamp.until("an ordinary nod began", named("nod", GestureState::Began));
}

/// The lease door: one holder at a time. The user the virtual lamp runs as is
/// let in (`--lease-holder-uid`, as pai-sim passes it, `pai-control`'s
/// stand-in); a second connection while it holds is refused and the first
/// keeps the body.
#[test]
fn at_the_lease_door_one_holder_holds_and_a_second_is_refused() {
    let Some(lamp) = Lamp::start("lease-one") else {
        return;
    };
    let mut first = lamp.lease();
    first.say(r#"{"hold":{"for_ms":20000}}"#);
    let said = first.read().expect("the door answers a hold");
    assert_eq!(said["lease"], "held", "{said}");
    let mut second = lamp.lease();
    second.say(r#"{"hold":{"for_ms":20000}}"#);
    let refused = second.read();
    assert!(
        refused.as_ref().is_none_or(|said| said["lease"] != "held"),
        "a second holder was let hold the body: {refused:?}"
    );
    // The first still holds: it renews and is told held, not lost.
    first.say(r#"{"hold":{"for_ms":20000}}"#);
    let again = first.read().expect("the first holder is still answered");
    assert_eq!(again["lease"], "held", "{again}");
}

/// The lease door: while held, the lamp's own gestures stand back; the
/// holder gives it back and the next ask plays.
#[test]
fn at_the_lease_door_a_held_body_does_not_play_a_gesture_until_it_is_given_back() {
    let Some(mut lamp) = Lamp::start("lease-gesture") else {
        return;
    };
    let mut holder = lamp.lease();
    holder.say(r#"{"hold":{"for_ms":30000}}"#);
    assert_eq!(holder.read().expect("answered")["lease"], "held");
    lamp.mood_socket(r#"{"gesture":"nod","source":"skill:test","priority":"skill"}"#);
    assert!(
        lamp.told_within(Duration::from_secs(4), named("nod", GestureState::Began))
            .is_none(),
        "a gesture played while the body was held"
    );
    holder.say(r#"{"let_go":true}"#);
    let said = holder.read().expect("answered");
    assert_eq!(said["lease"], "free", "{said}");
    lamp.mood_socket(r#"{"gesture":"nod"}"#);
    lamp.until(
        "a nod after the lease was given back",
        named("nod", GestureState::Began),
    );
}

/// `body/mood_command` on the bus takes a mood from named senders only
/// (pai-speak, pai-skills, pai-bridge, by their units); the same mood on the
/// mood socket is taken as it always was. A test is no unit, so a mood it
/// publishes is not read, while the socket's ends a skill's unprompted
/// gesture when a conversation begins.
#[test]
fn on_the_bus_a_mood_from_an_unnamed_sender_is_not_read_and_the_socket_is() {
    let Some(mut lamp) = Lamp::start("mood-bus") else {
        return;
    };
    lamp.mood_socket(r#"{"gesture":"stretching","source":"skill:test","priority":"skill"}"#);
    lamp.until("stretching began", named("stretching", GestureState::Began));
    let mut moods = lamp
        .bus
        .publisher_declared(
            "body/mood_command",
            &pai_msgs::body_command::mood(),
            "entrances",
        )
        .unwrap();
    // Every 100 ms for 3 s, inside the 250 ms the topic lasts. The stretching
    // must outlast these 3 s: shorten that gesture and this test proves nothing.
    for _ in 0..30 {
        let at = pai_bus::monotonic_us();
        moods
            .publish_json(at, &serde_json::json!({"mood": "listening", "level": 0}))
            .unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        lamp.told_within(Duration::from_millis(100), |told| {
            told.name == "stretching" && told.state == GestureState::Dropped
        })
        .is_none(),
        "a mood from an unnamed sender on the bus ended a skill's gesture"
    );
    // The socket's mood is read: the unprompted gesture ends for the conversation.
    lamp.mood_socket(r#"{"mood":"listening","level":0}"#);
    lamp.until(
        "the gesture ended for the conversation",
        named("stretching", GestureState::Dropped),
    );
}
