//! pai-learn as the lamp runs it: its names on the bus, and the program
//! itself started on a bus of its own, told of a heard line as pai-world
//! says it, and stopped as systemd stops it.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Diagnostic, Happened, WorldEventKind, WorldHappened, WorldView};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A bus of its own under a short path in `/tmp`: a subscriber's socket
/// path must fit a Unix socket address. Removed when the test ends.
fn root(prefix: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in("/tmp")
        .unwrap()
}

/// Every name pai-learn takes on the bus is one the bus takes, checked by a
/// real publisher and subscriber, so the rule is never copied here.
#[test]
fn every_name_pai_learn_takes_on_the_bus_is_one_the_bus_takes() {
    let root = root("lbn");
    let bus = Bus::new(root.path()).unwrap();
    for name in pai_learn::PUBLISHERS {
        if let Err(error) =
            bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), name)
        {
            panic!("the bus refuses publisher {name:?}: {error}");
        }
    }
    for name in pai_learn::SUBSCRIBERS {
        for (topic, type_name) in [
            (WorldView::TOPIC, WorldView::TYPE),
            // The list's learner (contract 0.100): a list made across a forget isn't written.
            (pai_msgs::MemoryForgot::TOPIC, pai_msgs::MemoryForgot::TYPE),
        ] {
            if let Err(error) = bus.subscribe_typed(topic, name, type_name) {
                panic!("the bus refuses subscriber {name:?} on {topic}: {error}");
            }
        }
    }
}

/// `world/state` with `lines` lines heard so far.
fn world(lines: u64) -> serde_json::Value {
    let entries = (1..=lines).map(|n| Happened {
        n,
        kind: WorldEventKind::Heard,
        at_us: 1,
        since_us: 1,
        r#ref: Some(format!("line-{n}")),
        face: None,
        heard: None,
        said_to: None,
        judged: None,
        said: None,
        went: None,
    });
    let happened = WorldHappened {
        task_faces: Default::default(),
        picture: None,
        n: lines,
        entries: entries.collect(),
        forgot_us: None,
    };
    serde_json::json!({ "happened": happened })
}

/// The running program, ended if a test fails before it stops it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn stderr(&mut self) -> String {
        let mut text = String::new();
        if let Some(mut stderr) = self.0.stderr.take() {
            let _ = stderr.read_to_string(&mut text);
        }
        text
    }
}

/// The program's own entry, against a bus of its own: it reads what
/// pai-world says, reports on `diagnostics` under its name, and on SIGTERM
/// says that it stops on purpose and exits with success.
#[test]
fn it_reads_the_world_reports_and_stops_cleanly() {
    let root = root("lrn");
    let bus = Bus::new(root.path()).unwrap();
    let mut reports = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let mut lines = bus
        .publisher_declared(WorldView::TOPIC, &WorldView::declaration(), "lamp_world")
        .unwrap();
    lines.publish_json(monotonic_us(), &world(0)).unwrap();
    let mut learn = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-learn"))
            .env_clear()
            .arg("--bus-root")
            .arg(root.path())
            .arg("--second-config")
            .arg(root.path().join("none.json"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(message) = reports.recv(Duration::from_millis(50)).unwrap()
            && message.header.source == pai_learn::PUBLISHER
            && let Ok(report) = message.parse::<Diagnostic>()
            && report
                .values
                .iter()
                .any(|fact| fact.key == "received" && fact.value != "0")
        {
            break;
        }
        if let Some(status) = learn.0.try_wait().unwrap() {
            panic!("pai-learn ended at its start, {status}: {}", learn.stderr());
        }
        assert!(
            Instant::now() < deadline,
            "no report from pai-learn in 20 s"
        );
    }
    let sent = Command::new("kill")
        .args(["-TERM", &learn.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -TERM: {sent}");
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = learn.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "still running 10 s after TERM");
        thread::sleep(Duration::from_millis(20));
    };
    let stderr = learn.stderr();
    assert!(status.success(), "{status}: {stderr}");
    assert!(stderr.contains("stopped on purpose"), "{stderr}");

    let mut reported = Vec::new();
    while let Some(message) = reports.recv(Duration::from_millis(200)).unwrap() {
        if message.header.source == pai_learn::PUBLISHER {
            reported.push(message.parse::<Diagnostic>().unwrap());
        }
    }
    assert!(
        reported.last().is_some_and(Diagnostic::is_stopping),
        "{reported:?}"
    );
}

/// The list is its one job, so it doesn't start without the model's settings.
#[test]
fn without_the_models_settings_it_is_refused() {
    let status = Command::new(env!("CARGO_BIN_EXE_pai-learn"))
        .env_clear()
        .args(["--bus-root", "/tmp/none"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}
