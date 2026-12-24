//! The stand-in's mind ops played against Brain v3's mind's own client
//! (`pai_mind::tasks::BusTasks`, its replies named as pai-tasks' by the bus's
//! test seam, so Linux runs the lamp's path): offered, run on a yes, and the
//! run told on `robot/outcome` as pai-tasks tells it.
use super::super::{Doors, RUN, RUN_TYPE, Store};
use pai_bus::service::Caller;
use pai_bus::{Bus, action, service};
use pai_mind::tasks::{BusTasks, Prepared, TaskAsk, Tasks};
use pai_msgs::{Actor, Claim, Priority, RobotOutcome, TaskStatus, TaskStep, Went};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The caller each door is told it has, in the kernel's place.
fn mind() -> Caller {
    Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-mind.service".into()),
    }
}

/// `callers` with the mind as root, as [`mind`] names it: a host that builds
/// this has no `pai`.
fn rooted(callers: &[pai_bus::Writer]) -> Vec<pai_bus::Writer> {
    let root = |writer: &pai_bus::Writer| match writer.unit == "pai-mind.service" {
        true => pai_bus::Writer::new("pai-mind.service", "root"),
        false => *writer,
    };
    callers.iter().map(root).collect()
}

/// One of the mind's asks: its id, the line it answers, a claim at the
/// person's priority.
fn ask(id: &str, line: &str) -> TaskAsk {
    TaskAsk {
        id: id.to_owned(),
        cause: Some(line.to_owned()),
        claim: Claim {
            source: "pai-mind".to_owned(),
            priority: Priority::Person,
            clock_id: "boot".to_owned(),
            until_us: pai_bus::monotonic_us() + 3_000_000,
        },
    }
}

#[test]
fn the_minds_task_is_offered_run_on_its_yes_and_told_once_as_pai_tasks_tells_it() {
    // A short root of its own under /tmp: a bus socket's path must fit a Unix socket name.
    let dir = std::path::Path::new("/tmp").join(format!("strun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(&dir).unwrap();
    let mut outcomes = bus
        .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
        .unwrap();
    let mut doors = Doors::bind(
        &bus,
        |name, type_name, callers| {
            service::Server::bind_private_for_test(
                &bus,
                name,
                type_name,
                "tasks",
                &rooted(callers),
                mind(),
            )
        },
        |callers| {
            action::Server::bind_private_for_test(
                &bus,
                RUN,
                RUN_TYPE,
                "tasks",
                &rooted(callers),
                mind(),
            )
        },
    );
    assert_eq!((doors.reads.len(), doors.runs.is_some()), (3, true));
    let store = Mutex::new(Store {
        next: 1,
        ..Store::default()
    });
    let publisher = |topic, declaration| {
        Arc::new(Mutex::new(
            bus.publisher_declared(topic, &declaration, "tasks")
                .unwrap(),
        ))
    };
    let steps = publisher(TaskStep::TOPIC, TaskStep::declaration());
    let status = publisher(TaskStatus::TOPIC, TaskStatus::declaration());
    let asking = bus.clone();
    let mind = std::thread::spawn(move || {
        let tasks = BusTasks::named_for_test(asking);
        // The offer: prepared, nothing started.
        let prepared = tasks.prepare(&ask("d-1-a1", "l-1"), "tidy my notes")?;
        // The yes: run, and the same work again refused, as its digest is spent.
        let ran = tasks.run(&ask("d-2-a1", "l-2"), &prepared);
        let again = tasks.run(&ask("d-3-a1", "l-3"), &prepared);
        let unknown = Prepared {
            id: 99,
            digest: "other".to_owned(),
        };
        let stale = tasks.run(&ask("d-4-a1", "l-4"), &unknown);
        Ok::<_, String>((ran, again, stale))
    });
    while !mind.is_finished() {
        doors.tick(&store, &steps, &status);
        std::thread::sleep(Duration::from_millis(2));
    }
    let (ran, again, stale) = mind.join().unwrap().expect("prepared");
    assert_eq!(ran, Ok(()));
    assert_eq!(again, Err("stale_confirmation".to_owned()));
    assert_eq!(stale, Err("stale_confirmation".to_owned()));
    // Each run ask ends once; the run that was taken once its news has ended.
    let mut told = Vec::new();
    let until = Instant::now() + Duration::from_secs(8);
    while told.len() < 3 && Instant::now() < until {
        doors.tick(&store, &steps, &status);
        if let Some(message) = outcomes.recv(Duration::from_millis(20)).unwrap() {
            let outcome: RobotOutcome = message.parse().unwrap();
            outcome.check().unwrap();
            told.push(outcome);
        }
    }
    let ends: Vec<_> = told
        .iter()
        .map(|o| {
            (
                o.ask.as_str(),
                o.cause.as_deref(),
                o.who,
                o.what.as_str(),
                o.outcome,
                o.why.as_deref(),
            )
        })
        .collect();
    let dropped = |ask, line| {
        (
            ask,
            Some(line),
            Actor::Tasks,
            "run",
            Went::Dropped,
            Some("stale_confirmation"),
        )
    };
    assert_eq!(
        ends,
        vec![
            dropped("d-3-a1", "l-3"),
            dropped("d-4-a1", "l-4"),
            ("d-2-a1", Some("l-2"), Actor::Tasks, "run", Went::Did, None),
        ],
        "the offer is no act: only the runs end, each once"
    );
    assert!(outcomes.recv(Duration::from_millis(100)).unwrap().is_none());
    drop((doors, outcomes, bus));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_goal_that_is_no_confirm_is_dropped_naming_no_cause_as_pai_tasks_drops_it() {
    let dir = std::path::Path::new("/tmp").join(format!("strun2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(&dir).unwrap();
    let mut outcomes = bus
        .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
        .unwrap();
    let mut doors = Doors::bind(
        &bus,
        |name, type_name, callers| {
            service::Server::bind_private_for_test(
                &bus,
                name,
                type_name,
                "tasks",
                &rooted(callers),
                mind(),
            )
        },
        |callers| {
            action::Server::bind_private_for_test(
                &bus,
                RUN,
                RUN_TYPE,
                "tasks",
                &rooted(callers),
                mind(),
            )
        },
    );
    let store = Mutex::new(Store {
        next: 1,
        ..Store::default()
    });
    let publisher = |topic, declaration| {
        Arc::new(Mutex::new(
            bus.publisher_declared(topic, &declaration, "tasks")
                .unwrap(),
        ))
    };
    let steps = publisher(TaskStep::TOPIC, TaskStep::declaration());
    let status = publisher(TaskStatus::TOPIC, TaskStatus::declaration());
    let asking = bus.clone();
    let client = std::thread::spawn(move || {
        let mut run = action::Client::new_private(&asking, RUN, RUN_TYPE, "mind").unwrap();
        run.goal(
            "d-1-a1",
            &serde_json::json!({"op": "prepare", "cause": "l-1"}),
            Duration::from_secs(3),
        )
        .unwrap()
    });
    while !client.is_finished() {
        doors.tick(&store, &steps, &status);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(client.join().unwrap(), Err("wrong_operation".to_owned()));
    let message = outcomes.recv(Duration::from_secs(3)).unwrap().expect("one");
    let outcome: RobotOutcome = message.parse().unwrap();
    assert_eq!(
        (
            outcome.ask.as_str(),
            outcome.cause,
            outcome.outcome,
            outcome.why.as_deref()
        ),
        ("d-1-a1", None, Went::Dropped, Some("wrong_operation"))
    );
    drop((doors, outcomes, bus));
    let _ = std::fs::remove_dir_all(&dir);
}
