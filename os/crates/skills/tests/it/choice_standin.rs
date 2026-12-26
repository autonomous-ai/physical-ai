//! A stand-in for the stream (`pai-thought`, through `pai-choice`) in the program's tests:
//! each moment a skill's own trigger told (`triggered` then `asked` on `skills/events`,
//! as a trigger's run with a question is) is asked for on `skills/run` as soon as nothing else
//! is under way, one at a time, once for each moment (its `triggered` line: an item's names
//! the item), so a test of what a skill does still sees it done. Since the Dec 22 design a skill's
//! trigger starts nothing by itself: without this, nothing comes of it.
//!
//! The program it asks for runs with `LAMPOS_CONTAINER=1` ([`ENV`]):
//! no unit names a test's processes, so `skills/run` takes pai-skills' own
//! user, on Linux too, as in the virtual lamp's container.
use pai_bus::Bus;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// What a program the stand-in lets through needs in its environment.
pub const ENV: (&str, &str) = ("LAMPOS_CONTAINER", "1");

/// The stand-in, letting impulses through until it is dropped.
pub struct Choice {
    stop: Arc<AtomicBool>,
    /// The step to ask for, of a skill with several: the stream names it (`args.on`).
    pub step: Arc<Mutex<Option<String>>>,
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

/// Asks for the runs offered on the bus at `bus_root`, as the stream does: one at a time
/// (the next only once the last run's own outcome, by its ask, has come, or 30 s), the
/// newest offer of a skill at its turn, and a refusal not asked again until it is offered anew.
pub fn let_through(bus_root: &Path) -> Choice {
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let root = bus_root.to_path_buf();
    let step = Arc::new(Mutex::new(None::<String>));
    let named = step.clone();
    let thread = thread::spawn(move || {
        let bus = Bus::new(&root).unwrap();
        let mut events = bus.subscribe("skills/events", "choice").unwrap();
        let mut outcomes = bus.subscribe("robot/outcome", "choice").unwrap();
        let mut client = None;
        // Each offer by its skill and its trigger's line, oldest first.
        let mut offered: Vec<(String, String)> = Vec::new();
        let mut triggered: std::collections::HashMap<String, String> = Default::default();
        let mut under_way: Option<(String, Instant)> = None;
        let mut calls = 0u64;
        while !stopping.load(Ordering::SeqCst) {
            while let Ok(Some(message)) = events.recv(Duration::from_millis(20)) {
                let Ok(said) = serde_json::from_slice::<Value>(&message.payload) else {
                    continue;
                };
                let (Some(skill), Some(why)) = (said["skill"].as_str(), said["why"].as_str())
                else {
                    continue;
                };
                if said["stage"] == "triggered" {
                    triggered.insert(skill.to_owned(), why.to_owned());
                } else if said["stage"] == "asked" {
                    let offer = (
                        skill.to_owned(),
                        triggered.get(skill).cloned().unwrap_or_default(),
                    );
                    offered.retain(|waiting| *waiting != offer);
                    offered.push(offer);
                }
            }
            while let Ok(Some(message)) = outcomes.recv(Duration::ZERO) {
                if let Ok(told) = serde_json::from_slice::<Value>(&message.payload)
                    && under_way
                        .as_ref()
                        .is_some_and(|(id, _)| told["ask"] == id.as_str())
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
            if under_way.is_some() || offered.is_empty() {
                continue;
            }
            let (skill, _) = offered.remove(0);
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
            let call = format!("stream-standin-{calls}");
            let claim = json!({"source": "policy", "priority": "skill",
                "clock_id": pai_bus::kernel_boot_id().unwrap_or("host"),
                "until_us": pai_bus::monotonic_us() + 10_000_000});
            let args = match named.lock().unwrap().as_deref() {
                Some(step) => json!({ "on": step }),
                None => json!({}),
            };
            let body = json!({"id": call, "cause": call, "claim": claim, "skill": skill,
                "impulse": null, "args": args});
            if let Ok(reply) = client.call(&call, &body, Duration::from_secs(3))
                && reply["accepted"] == true
            {
                under_way = Some((call, Instant::now()));
            }
        }
    });
    Choice {
        stop,
        step,
        thread: Some(thread),
    }
}
