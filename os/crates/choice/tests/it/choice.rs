//! The choice on a bus, replayed (`pai_choice::run`): each scene in
//! `tests/fixtures/choice` is played on a fresh bus at its own times, with
//! a stand-in for pai-skills' `skills/run` and no mind, and what the choice
//! decided on `policy/decisions` and asked of the skill must be what each
//! test says.

use pai_bus::{Bus, Declaration, Kind, Writer, caller::Caller, service::Server};
use pai_choice::{self as choice, RobotOutcome, SkillImpulses, run::SKILLS_RUN};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// What a scene left behind: each decision as (impulse, choice, why, to),
/// and each `skills/run` ask as (skill, impulse, plain).
struct Played {
    decisions: Vec<(String, String, String, Option<String>)>,
    runs: Vec<(String, String, bool)>,
}

fn play(scene: &str) -> Played {
    play_on(scene, false)
}

/// The scene clock's boot id, as `pai-sim scene-clock` names it.
const SCENE_BOOT: &str = "pai-sim-scene";

/// [`play`], with `on_scene_clock` on another clock, as the virtual lamp's
/// scene clock gives one: a file of `MONOTONIC_US WALL_MS` that starts at
/// 5 s and runs with real time. The scene's topics are stamped as its; the
/// skills' stand-in stays on the host's clock, as every actor does.
fn play_on(scene: &str, on_scene_clock: bool) -> Played {
    let root = PathBuf::from(format!(
        "/tmp/lpc-{scene}-{}{}",
        std::process::id(),
        if on_scene_clock { "-sc" } else { "" }
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let host = Bus::new(&root)
        .unwrap()
        .rescan_every(Duration::from_millis(5));
    let stop = Arc::new(AtomicBool::new(false));
    let clock_file = root.join("scene-clock");
    let began = Instant::now();
    let tick = move |file: &Path| {
        let elapsed = began.elapsed();
        let line = format!(
            "{} {}\n",
            5_000_000 + elapsed.as_micros() as u64,
            1_797_000_000_000 + elapsed.as_millis() as u64
        );
        let next = file.with_extension("next");
        fs::write(&next, line).unwrap();
        fs::rename(&next, file).unwrap();
    };
    let ticker = on_scene_clock.then(|| {
        tick(&clock_file);
        let (file, stop) = (clock_file.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                tick(&file);
                thread::sleep(Duration::from_millis(10));
            }
        })
    });
    let reading = on_scene_clock.then(|| choice::clock::Reading::attach(&clock_file).unwrap());
    let now = {
        let reading = reading.clone();
        move || {
            reading
                .as_ref()
                .map_or_else(pai_ipc::monotonic_us, |clock| clock.now().0)
        }
    };
    let bus = match &reading {
        None => host.clone(),
        Some(reading) => {
            let (wall, monotonic) = (Arc::clone(reading), Arc::clone(reading));
            host.clone()
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(SCENE_BOOT))
        }
    };
    let lines: Vec<Value> = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/choice/{scene}.jsonl")),
    )
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();

    // The readers first, so nothing the choice says is missed.
    let mut decisions = bus.subscribe("policy/decisions", "test_choice").unwrap();
    let mut skills = Server::bind_private_for_test(
        &host,
        SKILLS_RUN.0,
        SKILLS_RUN.1,
        "skills",
        &[Writer::new("pai-test.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-test.service".into()),
        },
    )
    .unwrap();
    let mut impulses = bus
        .publisher_declared(
            SkillImpulses::TOPIC,
            &Declaration::new(SkillImpulses::TYPE, 0, Kind::Latest),
            "skills",
        )
        .unwrap();
    // The lamp's own needs, from pai-mood, as `skills/impulses`' type.
    let mut moods = bus
        .publisher_declared(
            choice::run::MOOD_IMPULSES,
            &Declaration::new(SkillImpulses::TYPE, 0, Kind::Latest),
            "mood",
        )
        .unwrap();
    let mut world = bus
        .publisher_declared(
            "world/state",
            &Declaration::new("pai_msgs/WorldState", 1, Kind::Latest),
            "world",
        )
        .unwrap();
    let mut outcomes = bus
        .publisher_declared(
            RobotOutcome::TOPIC,
            &Declaration::new("pai_msgs/RobotOutcome", 0, Kind::Event),
            "skills",
        )
        .unwrap();
    if on_scene_clock {
        for publisher in [&mut impulses, &mut moods, &mut world, &mut outcomes] {
            publisher.stamp_monotonic_clock();
        }
    }
    // The gate, open and holding nothing, said again as pai-gate says it.
    let gate = {
        let (bus, stop, now) = (bus.clone(), stop.clone(), now.clone());
        thread::spawn(move || {
            let mut senses = bus
                .publisher_declared(
                    pai_msgs::GateSenses::TOPIC,
                    &pai_msgs::GateSenses::declaration(),
                    "gate",
                )
                .unwrap();
            let mut hold = bus
                .publisher_declared(
                    pai_msgs::GateHold::TOPIC,
                    &pai_msgs::GateHold::declaration(),
                    "gate",
                )
                .unwrap();
            if on_scene_clock {
                senses.stamp_monotonic_clock();
                hold.stamp_monotonic_clock();
            }
            while !stop.load(Ordering::Relaxed) {
                let now = now();
                senses.publish_json(now, &json!({"open": true})).unwrap();
                hold.publish_json(now, &json!({"scopes": []})).unwrap();
                thread::sleep(Duration::from_millis(300));
            }
        })
    };
    // The choice starts once the gate has spoken, as on a lamp where
    // pai-gate runs: a scene is about the choice, not the gate's start.
    let heard = Instant::now() + Duration::from_secs(5);
    while bus
        .latest(pai_msgs::GateHold::TOPIC)
        .ok()
        .flatten()
        .is_none()
    {
        assert!(Instant::now() < heard, "the gate stand-in never spoke");
        thread::sleep(Duration::from_millis(20));
    }
    let chooser = {
        let (bus, host, stop, reading) = (bus.clone(), host.clone(), stop.clone(), reading.clone());
        thread::spawn(move || {
            let time = match reading {
                None => choice::run::Time::host(),
                Some(reading) => {
                    let wall = Arc::clone(&reading);
                    choice::run::Time {
                        monotonic_us: Box::new(move || reading.now().0),
                        wall_ms: Box::new(move || wall.now().1),
                        other: true,
                    }
                }
            };
            let stopped = || stop.load(Ordering::Relaxed);
            choice::run::run_on(&bus, &host, None, &|_| {}, &stopped, &time).unwrap();
        })
    };
    let runs = Arc::new(Mutex::new(Vec::new()));
    let server = {
        let (runs, stop) = (runs.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if let Ok(Some(request)) = skills.recv(Duration::from_millis(10)) {
                    let body = &request.body;
                    runs.lock().unwrap().push((
                        body["skill"].as_str().unwrap().to_owned(),
                        body["impulse"].as_str().unwrap().to_owned(),
                        body["args"]["plain"] == true,
                    ));
                    skills
                        .reply(request, Ok(json!({"accepted": true})))
                        .unwrap();
                }
            }
        })
    };
    // Give the choice a moment to subscribe and hear the gate before the
    // scene starts.
    thread::sleep(Duration::from_millis(1_000));

    let start = Instant::now();
    let start_us = now();
    for line in &lines {
        let at = Duration::from_millis(line["at_ms"].as_u64().unwrap());
        thread::sleep(at.saturating_sub(start.elapsed()));
        let mut payload = line["payload"].clone();
        let now = now();
        match line["topic"].as_str().unwrap() {
            topic @ ("skills/impulses" | "mood/impulses") => {
                for impulse in payload["impulses"].as_array_mut().unwrap() {
                    for field in ["since_us", "until_us"] {
                        impulse[field] = json!(start_us + impulse[field].as_u64().unwrap());
                    }
                }
                if topic == "mood/impulses" {
                    moods.publish_json(now, &payload).unwrap();
                } else {
                    impulses.publish_json(now, &payload).unwrap();
                }
            }
            "world/state" => {
                world.publish_json(now, &payload).unwrap();
            }
            "robot/outcome" => {
                outcomes.publish_json(now, &payload).unwrap();
            }
            other => panic!("a scene's topic the test doesn't play: {other}"),
        }
    }
    // Past the mind's deadline, so a mind that never answers has been
    // given up on, however slowly its failed call came back.
    thread::sleep(Duration::from_millis(2_500));
    stop.store(true, Ordering::Relaxed);
    chooser.join().unwrap();
    server.join().unwrap();
    gate.join().unwrap();
    if let Some(ticker) = ticker {
        ticker.join().unwrap();
    }

    let mut told = Vec::new();
    while let Ok(Some(message)) = decisions.recv(Duration::ZERO) {
        let decision: Value = serde_json::from_slice(&message.payload).unwrap();
        // Today's decision type, so today's readers take it.
        let today: pai_msgs::Decision = serde_json::from_value(decision.clone()).unwrap();
        assert_eq!(today.about, "impulse");
        // A wait for the gate before the choice first heard the stand-in is
        // the start, not the scene (a loaded machine can be that slow).
        if decision["why"] == "gate_unheard" {
            continue;
        }
        told.push((
            decision["impulse"].as_str().unwrap().to_owned(),
            decision["choice"].as_str().unwrap().to_owned(),
            decision["why"].as_str().unwrap().to_owned(),
            decision["to"].as_str().map(str::to_owned),
        ));
    }
    let _ = fs::remove_dir_all(&root);
    let runs = runs.lock().unwrap().clone();
    Played {
        decisions: told,
        runs,
    }
}

fn row(
    impulse: &str,
    choice: &str,
    why: &str,
    to: Option<&str>,
) -> (String, String, String, Option<String>) {
    (
        impulse.into(),
        choice.into(),
        why.into(),
        to.map(Into::into),
    )
}

#[test]
fn a_due_reminder_with_no_mind_is_said_in_its_plain_words_once() {
    let played = play("reminder-said-plain");
    assert_eq!(
        played.decisions,
        [row("reminders-r1", "go", "open", Some("mind"))]
    );
    // Asked of its skill once, for its plain words; renewed after it was
    // said, it is not asked again.
    assert_eq!(
        played.runs,
        [("reminders".into(), "reminders-r1".into(), true)]
    );
}

#[test]
fn the_hello_waits_while_the_person_talks_to_the_lamp_and_is_dropped_when_they_go() {
    let played = play("hello-waits-for-talk");
    assert_eq!(
        played.decisions,
        [
            row("welcome-back-h1", "wait", "talking", None),
            row("welcome-back-h1", "dropped", "left", None),
        ]
    );
    assert!(played.runs.is_empty());
}

#[test]
fn at_an_arrival_with_no_mind_the_hello_goes_to_its_skill_and_the_reminder_waits_its_turn() {
    let played = play("hello-and-reminder-at-arrival");
    assert_eq!(
        played.decisions[..2],
        [
            row("welcome-back-h1", "go", "open", Some("mind")),
            row("reminders-r1", "go", "open", Some("mind")),
        ]
    );
    // One go each, and one run at a time: the hello's run is still with its
    // skill (the stand-in tells no outcome), so the reminder waits its turn.
    assert_eq!(
        played
            .decisions
            .iter()
            .filter(|(_, choice, ..)| choice == "go")
            .count(),
        2
    );
    assert_eq!(
        played.runs,
        [("welcome-back".into(), "welcome-back-h1".into(), false)]
    );
}

/// The lamp's own needs come on `mood/impulses` (pai-mood), not only the
/// skills' (contract 0.10: the choice reads both). Company's lean, raised
/// there alone, goes to its skill at a settled opening, and an empty set of
/// the skills' own never takes it away.
#[test]
fn the_lamps_own_need_on_mood_impulses_reaches_a_go_and_its_skills_run() {
    let played = play("mood-lean-at-settled");
    assert_eq!(
        played.decisions[..1],
        [row("mood-lean-1", "go", "open", Some("skill"))]
    );
    assert_eq!(
        played.runs,
        [("company-lean".into(), "mood-lean-1".into(), false)]
    );
}

/// On the virtual lamp's scene clock (`--clock-file`, `--boot-id`): the
/// scene's topics are that clock's, and the choice judges by it. The lean
/// lives a minute of scene time from 5 s; by the host's clock it would long
/// be past and dropped. The skill's ask stays on the host's clock.
#[test]
fn on_the_scene_clock_the_choice_judges_by_the_scenes_time() {
    let played = play_on("mood-lean-at-settled", true);
    assert_eq!(
        played.decisions[..1],
        [row("mood-lean-1", "go", "open", Some("skill"))]
    );
    assert_eq!(
        played.runs,
        [("company-lean".into(), "mood-lean-1".into(), false)]
    );
}
