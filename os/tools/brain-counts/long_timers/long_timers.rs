//! Local test only. No lamp files, system clock changes or external services.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::ScheduleDue;
use pai_schedule::{
    runtime::{self, Clock, Config},
    time::ClockSample,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const DAY: i64 = 86400000;
const H: i64 = 3600000;
const BASE: i64 = 2082758400000; // 2036-01-01 UTC

fn ms() -> i64 {
    (monotonic_us() / 1000) as i64
}

struct Bench(PathBuf);

impl Clock for Bench {
    fn sample(&self) -> io::Result<ClockSample> {
        let offset = fs::read_to_string(&self.0)?.parse::<i64>().unwrap();
        let delta = ms() + offset;
        Ok(ClockSample {
            unix_ms: BASE + delta,
            boot_ms: (delta + 10000) as u64,
            boot_id: "bench-boot".into(),
            wall_trusted: true,
        })
    }
}

#[test]
fn worker() {
    let Some(root) = std::env::var_os("SCHEDULE_BENCH_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    thread::spawn(move || {
        let _ = io::stdin().read(&mut [0]);
        quit.store(true, Ordering::Release);
    });
    let config = Config {
        enabled: true,
        dir: root.join("data"),
        socket: root.join("run/s.sock"),
        bus_root: root.join("b"),
        zone: "Etc/UTC".into(),
        utc_offset_minutes: None,
        run_for: None,
        report_every: runtime::REPORT_EVERY,
        request_deadline: runtime::REQUEST_DEADLINE,
        topics_clock: None,
    };
    runtime::serve(config, Bench(root.join("clock")), stop).unwrap();
}

fn exchange(root: &Path, v: Value) -> Value {
    let mut c = UnixStream::connect(root.join("run/s.sock")).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    writeln!(c, "{v}").unwrap();
    let mut l = String::new();
    BufReader::new(c).read_line(&mut l).unwrap();
    let reply: Value = serde_json::from_str(&l).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    reply
}

fn guarded(root: &Path, mut v: Value) -> Value {
    let s = exchange(root, json!({"op":"status"}));
    v["guard"] = json!({
        "store_id": s["store_id"],
        "revision": s["revision"],
        "request_id": format!("b{}", s["revision"])
    });
    exchange(root, v)
}

fn shift(root: &Path, offset: i64) {
    fs::write(root.join("next"), offset.to_string()).unwrap();
    fs::rename(root.join("next"), root.join("clock")).unwrap();
}

fn start(root: &Path) -> Child {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "worker", "--nocapture"])
        .env("SCHEDULE_BENCH_ROOT", root)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let begin = Instant::now();
    while UnixStream::connect(root.join("run/s.sock")).is_err() {
        assert!(begin.elapsed() < Duration::from_secs(5) && child.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(exchange(root, json!({"op":"status"}))["pending"], 0);
    child
}

fn stop(mut child: Child) {
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
}

#[test]
fn long_timers() {
    let trials = std::env::var("BENCH_TRIALS")
        .unwrap_or("12".into())
        .parse::<usize>()
        .unwrap();
    for n in 0..trials {
        let dir = tempfile::Builder::new()
            .prefix("long-")
            .tempdir_in("/tmp")
            .unwrap();
        let root = dir.path();
        let initial = -ms();
        shift(root, initial);
        let mut child = start(root);
        let restarted = n % 2 != 0;
        let hours = 1 + (n / 2) % 6;

        let set = |when: Value, label: &str| {
            let before = ms();
            let receipt = guarded(root, json!({"op":"set","when":when,"text":label}));
            if let Some(seconds) = when["seconds"].as_i64() {
                let set_ms =
                    receipt["due_unix_ms"].as_i64().unwrap() - seconds * 1000 - BASE - initial;
                assert!((before..=ms()).contains(&set_ms), "wrong timer length");
            }
            receipt
        };
        let short = set(json!({"kind":"after","seconds":hours*3600}), "hour");
        let cancelled = set(json!({"kind":"after","seconds":2700}), "cancel");
        let fixed = set(
            json!({"kind":"at","time":format!("{:02}:15",7+hours)}),
            "clock",
        );
        let daily = set(json!({"kind":"daily","time":"16:30"}), "daily");
        let day = set(json!({"kind":"after","seconds":86400}), "day");
        guarded(root, json!({"op":"cancel","id":cancelled["id"]}));
        for (kind, r, target) in [
            ("hour", &short, short["due_unix_ms"].as_i64().unwrap()),
            ("clock", &fixed, BASE + (7 + hours as i64) * H + 900000),
            ("daily1", &daily, BASE + 16 * H + 1800000),
            ("day", &day, day["due_unix_ms"].as_i64().unwrap()),
            ("daily2", &daily, BASE + DAY + 16 * H + 1800000),
        ] {
            if restarted {
                stop(child);
                child = start(root);
            }
            let bus = Bus::new(root.join("b")).unwrap();
            let mut sub = bus
                .subscribe_typed(ScheduleDue::TOPIC, "bench", ScheduleDue::TYPE)
                .unwrap();
            // After this jump the test clock and subscriber advance at the same rate.
            let wall_due = ms() + 1300;
            shift(root, target - BASE - wall_due);
            let mut before = false;
            let (delay, stamp, item) = loop {
                assert!(ms() < wall_due + 4000, "missing {kind}");
                let Some(msg) = sub.recv(Duration::from_millis(50)).unwrap() else {
                    continue;
                };
                let delay = ms() - wall_due;
                let stamp = (msg.header.at_us / 1000) as i64 - wall_due;
                let d: ScheduleDue = msg.parse().unwrap();
                d.check().unwrap();
                if !d.ready {
                    continue;
                }
                assert_eq!(d.store_id, r["store_id"].as_str().unwrap());
                if d.pending == 0 {
                    if delay < 0 {
                        before = true;
                    }
                    continue;
                }
                assert_eq!(d.pending, 1);
                let item = d.oldest.unwrap();
                assert_eq!(item.id, r["id"].as_u64().unwrap(), "{kind}");
                assert_eq!(item.due_unix_ms, target);
                assert!(before);
                assert!(!msg.expired);
                assert!(stamp <= delay);
                assert_eq!(item.delivery, if kind == "daily2" { 2 } else { 1 });
                break (delay, stamp, item);
            };
            println!(
                "MEASURE {n} {kind} {restarted} {delay} {stamp} {}",
                item.late_by_ms.unwrap()
            );
            guarded(
                root,
                json!({"op":"ack","id":item.id,"delivery":item.delivery}),
            );
            assert_eq!(exchange(root, json!({"op":"status"}))["pending"], 0);
        }
        stop(child);
    }
}
