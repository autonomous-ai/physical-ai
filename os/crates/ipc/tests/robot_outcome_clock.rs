//! The teller on a bus's own clocks (`robot_outcome::start_on_bus_clock`):
//! a process on a scene's clock says every outcome on that clock, its time
//! and its header's boot, so a reader on the scene judges it by the scene
//! (`docs/brain-v3-contract.md`, "On a scene's clock"). Its own test binary:
//! the teller is one per process.
use pai_bus::Bus;
use pai_msgs::{Actor, RobotOutcome, Went};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A scene's clock far behind the host's, moving at its pace.
const SCENE_START_US: u64 = 5_000_000;

#[test]
fn on_the_bus_clock_every_outcome_is_the_scenes_time_and_boot() {
    let root = PathBuf::from("/tmp").join(format!("ipc-oc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let began = Instant::now();
    let scene_us = move || SCENE_START_US + began.elapsed().as_micros() as u64;
    let bus = Bus::new(&root)
        .unwrap()
        .clocks(move || 1_700_000_000_000 + scene_us() / 1_000, scene_us)
        .boot_id(Some("scene-test"));
    let mut outcomes = bus.subscribe(RobotOutcome::TOPIC, "check").unwrap();
    pai_ipc::robot_outcome::start_on_bus_clock(&bus, Actor::Skills, "skills").unwrap();
    assert!(pai_ipc::robot_outcome::now_us() < SCENE_START_US + 60_000_000);

    let act = pai_ipc::robot_outcome::begin("say.reminders", Some("ask-1"), None);
    std::thread::sleep(Duration::from_millis(20));
    act.end(Went::Did, None, None);

    let message = outcomes
        .recv(Duration::from_secs(5))
        .unwrap()
        .expect("the outcome");
    assert_eq!(message.header.clock.as_deref(), Some("scene-test"));
    let outcome: RobotOutcome = message.parse().unwrap();
    assert_eq!(outcome.ask, "ask-1");
    assert_eq!(outcome.what, "say.reminders");
    // On the scene's clock, which started at 5 s: never the host's.
    let host_now = pai_bus::monotonic_us();
    for at in [message.header.at_us, outcome.at_us] {
        assert!(
            (SCENE_START_US..SCENE_START_US + 60_000_000).contains(&at),
            "{at} is not the scene's (host {host_now})"
        );
    }
    // Its length is counted on the same clock.
    assert!(outcome.took_ms >= 20, "{}", outcome.took_ms);
    let _ = std::fs::remove_dir_all(&root);
}
