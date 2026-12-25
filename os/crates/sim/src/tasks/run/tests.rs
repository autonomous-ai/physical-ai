//! The stand-in's ops played against the action layer's own client
//! (`pai_act::tasks::Work`): offered, run on a yes, and the run told on
//! `robot/outcome` as pai-tasks tells it.
use super::super::{Doors, RUN, RUN_TYPE, Store};
use pai_act::tasks::{TaskAsk, Work};
use pai_act::turns::Which;
use pai_bus::service::Caller;
use pai_bus::{Bus, action, service};
use pai_msgs::{Actor, Claim, Priority, RobotOutcome, TaskStatus, TaskStep, Went};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The caller each door is told it has, in the kernel's place.
fn act() -> Caller {
    Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-act.service".into()),
    }
}

/// `callers` with the action layer as root, as [`act`] names it: a host that builds
/// this has no `pai`.
fn rooted(callers: &[pai_bus::Writer]) -> Vec<pai_bus::Writer> {
    let root = |writer: &pai_bus::Writer| match writer.unit == "pai-act.service" {
        true => pai_bus::Writer::new("pai-act.service", "root"),
        false => *writer,
    };
    callers.iter().map(root).collect()
}

/// One ask about work by one known person: its id, the line it answers, a claim at the
/// person's priority.
fn ask(id: &str, line: &str) -> TaskAsk {
    TaskAsk {
        id: id.to_owned(),
        cause: Some(line.to_owned()),
        line_us: Some(pai_bus::monotonic_us()),
        person: Some("p-00000000000000aa".to_owned()),
        on: None,
        claim: Claim {
            source: "pai-act".to_owned(),
            priority: Priority::Person,
            clock_id: "boot".to_owned(),
            until_us: pai_bus::monotonic_us() + 3_000_000,
        },
    }
}

#[test]
fn a_task_is_offered_run_on_its_yes_and_told_once_as_pai_tasks_tells_it() {
    // A short root of its own under /tmp: a bus socket's path must fit a Unix socket name.
    let dir = std::path::Path::new("/tmp").join(format!("strun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(&dir).unwrap();
    let mut outcomes = bus
        .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
        .unwrap();
    let mut doors = Doors::bind(
        &bus,
        &bus,
        |name, type_name, callers| {
            service::Server::bind_private_for_test(
                &bus,
                name,
                type_name,
                "tasks",
                &rooted(callers),
                act(),
            )
        },
        |callers| {
            action::Server::bind_private_for_test(
                &bus,
                RUN,
                RUN_TYPE,
                "tasks",
                &rooted(callers),
                act(),
            )
        },
    );
    assert_eq!((doors.reads.len(), doors.runs.is_some()), (8, true));
    let store = Arc::new(Mutex::new(Store {
        next: 1,
        ..Store::default()
    }));
    let publisher = |topic, declaration| {
        Arc::new(Mutex::new(
            bus.publisher_declared(topic, &declaration, "tasks")
                .unwrap(),
        ))
    };
    let steps = publisher(TaskStep::TOPIC, TaskStep::declaration());
    let status = publisher(TaskStatus::TOPIC, TaskStatus::declaration());
    // As the gate says it: a kept topic gone stale holds even what a person asked for.
    use pai_msgs::{GateHold, GateSenses};
    let open = |topic, declared| bus.publisher_declared(topic, &declared, "gate").unwrap();
    let mut senses = open(GateSenses::TOPIC, GateSenses::declaration());
    let mut hold = open(GateHold::TOPIC, GateHold::declaration());
    let mut gate = || {
        let now = pai_bus::monotonic_us();
        let (open, held) = (
            serde_json::json!({"open": true}),
            serde_json::json!({"scopes": []}),
        );
        senses.publish_json(now, &open).unwrap();
        hold.publish_json(now, &held).unwrap();
    };
    let (skill_bus, skill_store) = (bus.clone(), Arc::clone(&store));
    let asking = bus.clone();
    let asker = std::thread::spawn(move || {
        let mut work = Work::new(asking);
        // The offer: prepared, nothing started, where the person's work goes.
        let to = work.goes_to("d-0-a1", "claude on office")?;
        assert_eq!(to["value"], "claude on office");
        let on = work.offer(&ask("d-1-a1", "l-1"), "tidy my notes")?;
        assert_eq!(on, "office");
        assert_eq!(work.goes_to("d-0-a2", "robot")?["value"], "robot");
        let nobody_known = TaskAsk {
            person: None,
            ..ask("d-1-a2", "l-1")
        };
        work.offer(&nobody_known, "water the plants")?;
        // The yes: run, and the same work again is never asked, as its offer is spent.
        let ran = work.start(&ask("d-2-a1", "l-2"), "d-1-a1");
        let again = work.start(&ask("d-3-a1", "l-3"), "d-1-a1");
        // Two going and none named: neither is stopped. Named, that one is.
        work.start(&ask("d-4-a1", "l-4"), "d-1-a2")
            .map_err(|not| not.why)?;
        let which = work.stop(&ask("d-5-a1", "l-5"), Which::Only).unwrap_err();
        let going = which.going.ok_or(which.why)?;
        // Its words only to the person who asked for it.
        assert_eq!(going[0]["work"], "tidy my notes");
        assert_eq!(going[1]["asked_by"], "somebody");
        assert!(going[1]["work"].is_null());
        let named = Which::Task(going[1]["task"].as_u64().unwrap());
        let stopped = work.stop(&ask("d-6-a1", "l-6"), named).unwrap();
        assert_eq!(stopped["stop"], "stopped");
        assert!(stopped["work"].is_null());
        // A skill asked for by name starts with no offer before it, and a stop ends it. It is the third work here.
        let topic = pai_msgs::TasksRequest::TOPIC;
        let declared = pai_msgs::TasksRequest::declaration();
        let mut skills = skill_bus
            .publisher_declared(topic, &declared, "mind")
            .unwrap();
        let skill = serde_json::json!({"id": "d-7-a1", "at_us": 9, "from": "talk", "skill": "act-it-out",
            "words": "be a cat waking up", "cause": "l-7", "person": "p-00000000000000aa"});
        skills
            .publish_json(pai_bus::monotonic_us(), &skill)
            .unwrap();
        let begun = Instant::now() + Duration::from_secs(3);
        while skill_store.lock().unwrap().started.len() < 3 && Instant::now() < begun {
            std::thread::sleep(Duration::from_millis(2));
        }
        let stopped = work
            .stop(&ask("d-8-a1", "l-8"), Which::Task(3))
            .map_err(|not| not.why)?;
        assert_eq!(stopped["work"], "be a cat waking up");
        Ok::<_, String>((ran, again))
    });
    while !asker.is_finished() {
        gate();
        doors.tick(&store, &steps, &status);
        std::thread::sleep(Duration::from_millis(2));
    }
    let (ran, again) = asker.join().unwrap().expect("prepared");
    assert_eq!(ran, Ok(()));
    let again = again.unwrap_err();
    assert_eq!((again.why.as_str(), again.sent), ("not_offered", false));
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
    assert_eq!(
        ends,
        vec![
            (
                "d-4-a1",
                Some("l-4"),
                Actor::Tasks,
                "run",
                Went::Cut,
                Some("cancelled")
            ),
            (
                "d-7-a1",
                Some("l-7"),
                Actor::Tasks,
                "run",
                Went::Cut,
                Some("cancelled")
            ),
            ("d-2-a1", Some("l-2"), Actor::Tasks, "run", Went::Did, None),
        ],
        "what was started ends once: the two stopped at once, the other by itself"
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
        &bus,
        |name, type_name, callers| {
            service::Server::bind_private_for_test(
                &bus,
                name,
                type_name,
                "tasks",
                &rooted(callers),
                act(),
            )
        },
        |callers| {
            action::Server::bind_private_for_test(
                &bus,
                RUN,
                RUN_TYPE,
                "tasks",
                &rooted(callers),
                act(),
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
