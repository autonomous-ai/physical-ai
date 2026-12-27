//! Isolated Schedule service for os/tools/brain-counts/timers-running.
//! Only the clock and the caller are supplied by the count.
use pai_schedule::{
    client,
    runtime::{self, Clock, Config},
    time::ClockSample,
    tools,
};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    os::unix::net::UnixStream,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Time(Arc<AtomicU64>);
impl Clock for Time {
    fn sample(&self) -> io::Result<ClockSample> {
        let ms = self.0.load(Ordering::Relaxed);
        Ok(ClockSample {
            unix_ms: 1_791_964_800_000 + ms as i64,
            boot_ms: ms + 1,
            boot_id: "count".into(),
            wall_trusted: true,
        })
    }
}

fn main() -> io::Result<()> {
    let tmp = tempfile::Builder::new().prefix("rt-").tempdir_in("/tmp")?;
    let root = tmp.path().canonicalize()?;
    let socket = root.join("r/s");
    let wait = Duration::from_secs(15);
    let config = Config {
        enabled: true,
        dir: root.join("data"),
        socket: socket.clone(),
        bus_root: root.join("b"),
        zone: "Etc/UTC".into(),
        utc_offset_minutes: None,
        run_for: None,
        report_every: runtime::REPORT_EVERY,
        request_deadline: wait,
        topics_clock: None,
    };
    let end = Arc::new(AtomicBool::new(false));
    let clock = Time(Arc::new(AtomicU64::new(0)));
    let stop = end.clone();
    let given = clock.clone();
    let worker = thread::spawn(move || runtime::serve(config, given, stop));
    let start = Instant::now();
    while UnixStream::connect(&socket).is_err() {
        if worker.is_finished() || start.elapsed() > wait {
            return Err(io::Error::other("Schedule did not start"));
        }
        thread::sleep(Duration::from_millis(5));
    }
    println!("{}", json!(tools::catalog()));
    for row in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&row?)?;
        let n = row["line"].as_u64().expect("line number");
        if n > 0 {
            clock.0.store(60_000, Ordering::Relaxed);
        }
        let request = json!({"op":"call", "name":row["name"], "args":row["args"], "cause":format!("count-{n}"),"caller":{"asker":{"owner":true}}});
        let answer = client::exchange(&socket, &request, Instant::now() + wait)
            .map_err(|e| io::Error::other(format!("{e:?}")))?;
        println!("{answer}");
    }
    end.store(true, Ordering::Release);
    worker.join().expect("Schedule thread")
}
