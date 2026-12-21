//! A stand-in for the choice (pai-choice) in the program's tests: every
//! impulse `pai-skills` raises on `skills/impulses` is let through at once on
//! `skills/run`, as the choice lets one through at an opening, so a test of
//! what a skill does still sees it done. What a skill starts by itself is
//! never done unweighed (Brain v3): without this, a triggered run only waits.
//!
//! The program it lets through for runs with `LAMPOS_CONTAINER=1` ([`ENV`]):
//! no unit names a test's processes, so `skills/run` takes pai-skills' own
//! user, on Linux too, as in the virtual lamp's container.
use pai_bus::Bus;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// What a program the stand-in lets through needs in its environment.
pub const ENV: (&str, &str) = ("LAMPOS_CONTAINER", "1");

/// The stand-in, letting impulses through until it is dropped.
pub struct Choice {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for Choice {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Lets every impulse on the bus at `bus_root` through, each once.
pub fn let_through(bus_root: &Path) -> Choice {
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let root = bus_root.to_path_buf();
    let thread = thread::spawn(move || {
        let bus = Bus::new(&root).unwrap();
        let mut impulses = bus.subscribe("skills/impulses", "choice").unwrap();
        let mut client = None;
        let mut asked = BTreeSet::new();
        let mut calls = 0u64;
        while !stopping.load(Ordering::SeqCst) {
            let Ok(Some(message)) = impulses.recv(Duration::from_millis(50)) else {
                continue;
            };
            let Ok(said) = serde_json::from_slice::<Value>(&message.payload) else {
                continue;
            };
            for impulse in said["impulses"].as_array().cloned().unwrap_or_default() {
                let (Some(id), Some(skill)) = (impulse["id"].as_str(), impulse["skill"].as_str())
                else {
                    continue;
                };
                if !asked.insert(id.to_owned()) {
                    continue;
                }
                if client.is_none() {
                    client = pai_bus::service::Client::new_private(
                        &bus,
                        "skills/run",
                        "pai_msgs/SkillsRun",
                        "choice",
                    )
                    .ok();
                }
                let Some(client) = client.as_mut() else {
                    continue;
                };
                calls += 1;
                let call = format!("choice-standin-{calls}");
                // Owed with a plain way: its skill says its own words, as
                // the choice runs it plain when the mind leaves it.
                let plain = impulse["kind"] == "owed" && impulse["plain"] == true;
                let claim = json!({"source": "policy", "priority": "skill",
                    "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                    "until_us": pai_bus::monotonic_us() + 10_000_000});
                let body = json!({"id": call, "cause": id, "claim": claim, "skill": skill,
                    "impulse": id, "args": if plain { json!({"plain": true}) } else { json!({}) }});
                let _ = client.call(&call, &body, Duration::from_secs(3));
            }
        }
    });
    Choice {
        stop,
        thread: Some(thread),
    }
}
