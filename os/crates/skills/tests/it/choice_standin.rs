//! A stand-in for the choice (pai-choice) in the program's tests: each
//! impulse `pai-skills` raises on `skills/impulses` is let through on
//! `skills/run` as soon as nothing else is under way, as the choice lets one
//! through at an opening, one at a time, so a test of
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
use std::time::{Duration, Instant};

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

/// Lets the impulses on the bus at `bus_root` through, as the choice does:
/// each once, one at a time (the next only once the last run's outcome, its
/// cause the impulse, has come, or 30 s), the newest of a skill's at its turn,
/// and a refusal never asked again.
pub fn let_through(bus_root: &Path) -> Choice {
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let root = bus_root.to_path_buf();
    let thread = thread::spawn(move || {
        let bus = Bus::new(&root).unwrap();
        let mut impulses = bus.subscribe("skills/impulses", "choice").unwrap();
        let mut outcomes = bus.subscribe("robot/outcome", "choice").unwrap();
        let mut client = None;
        let mut asked = BTreeSet::new();
        let mut standing: Vec<Value> = Vec::new();
        let mut under_way: Option<(String, Instant)> = None;
        let mut calls = 0u64;
        while !stopping.load(Ordering::SeqCst) {
            if let Ok(Some(message)) = impulses.recv(Duration::from_millis(20))
                && let Ok(said) = serde_json::from_slice::<Value>(&message.payload)
            {
                standing = said["impulses"].as_array().cloned().unwrap_or_default();
            }
            while let Ok(Some(message)) = outcomes.recv(Duration::ZERO) {
                if let Ok(told) = serde_json::from_slice::<Value>(&message.payload)
                    && under_way
                        .as_ref()
                        .is_some_and(|(id, _)| told["cause"] == id.as_str())
                {
                    under_way = None;
                }
            }
            if under_way
                .as_ref()
                .is_some_and(|(_, since)| since.elapsed() > Duration::from_secs(30))
            {
                under_way = None;
            }
            if under_way.is_some() {
                continue;
            }
            let Some(impulse) = standing
                .iter()
                .find(|impulse| impulse["id"].as_str().is_some_and(|id| !asked.contains(id)))
                .cloned()
            else {
                continue;
            };
            let (Some(id), Some(skill)) = (impulse["id"].as_str(), impulse["skill"].as_str())
            else {
                continue;
            };
            asked.insert(id.to_owned());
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
            // Owed with a plain way: its skill says its own words, as the
            // choice runs it plain when the mind leaves it.
            let plain = impulse["kind"] == "owed" && impulse["plain"] == true;
            let claim = json!({"source": "policy", "priority": "skill",
                "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                "until_us": pai_bus::monotonic_us() + 10_000_000});
            let body = json!({"id": call, "cause": id, "claim": claim, "skill": skill,
                "impulse": id, "args": if plain { json!({"plain": true}) } else { json!({}) }});
            if let Ok(reply) = client.call(&call, &body, Duration::from_secs(3))
                && reply["accepted"] == true
            {
                under_way = Some((id.to_owned(), Instant::now()));
            }
        }
    });
    Choice {
        stop,
        thread: Some(thread),
    }
}
