//! The stand-in's ops played against the action layer's own client
//! (`pai_act::tasks::Work`) and a mind's asks: run, stopped, and each run's end told
//! as pai-tasks tells it.
use super::super::{Doors, Store};
use pai_act::tasks::{TaskAsk, Work};
use pai_act::turns::Which;
use pai_bus::service::Caller;
use pai_bus::{Bus, service};
use pai_msgs::{Actor, AgentStep, RobotOutcome, TaskStatus, Went};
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

/// One ask about work by one known person: its id and the line it answers.
fn ask(id: &str, line: &str) -> TaskAsk {
    TaskAsk {
        id: id.to_owned(),
        cause: Some(line.to_owned()),
        line_us: Some(5),
        person: Some("p-00000000000000aa".to_owned()),
    }
}

#[test]
fn a_job_address_never_starts_new_work_in_the_stand_in() {
    use pai_msgs::{ContinueJob, TaskDestination};
    let store = Mutex::new(Store::default());
    let address = TaskDestination::Job(ContinueJob {
        store_id: super::super::STORE.into(),
        id: 1,
    });
    assert_eq!(
        super::super::place(&store, Some(&address)),
        Err("session_unavailable")
    );
    let place = TaskDestination::Place("robot".into());
    assert_eq!(super::super::place(&store, Some(&place)).unwrap(), "robot");
}

#[test]
fn work_asked_for_runs_and_is_told_once_as_pai_tasks_tells_it() {
    // A short root of its own under /tmp: a bus socket's path must fit a Unix socket name.
    let dir = std::path::Path::new("/tmp").join(format!("strun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(&dir).unwrap();
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "world").unwrap();
    let mut doors = Doors::bind(&bus, |name, type_name, callers| {
        service::Server::bind_private_for_test(
            &bus,
            name,
            type_name,
            "tasks",
            &rooted(callers),
            act(),
        )
    });
    assert_eq!((doors.reads.len(), doors.runs.is_some()), (9, true));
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
    let steps = publisher(AgentStep::TOPIC, AgentStep::declaration());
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
    let (mind_bus, mind_store) = (bus.clone(), Arc::clone(&store));
    let asking = bus.clone();
    let asker = std::thread::spawn(move || {
        let work = Work::new(asking);
        let topic = pai_msgs::TasksRequest::TOPIC;
        let declared = pai_msgs::TasksRequest::declaration();
        let mut starts = mind_bus
            .publisher_declared(topic, &declared, "mind")
            .unwrap();
        // How much work there is once `ask` was taken.
        let mut start = |ask: serde_json::Value| {
            let there = || mind_store.lock().unwrap().started.len();
            let before = there();
            let id = ask["id"].as_str().unwrap();
            let sent_us = pai_bus::monotonic_us();
            starts.publish_json(sent_us, &ask).unwrap();
            // A retry while the agent has it is still one job.
            starts.publish_json(pai_bus::monotonic_us(), &ask).unwrap();
            let begun = Instant::now() + Duration::from_secs(3);
            while there() == before && Instant::now() < begun {
                std::thread::sleep(Duration::from_millis(2));
            }
            let list = pai_ipc::act_ends::held(&mind_bus, "tasks")
                .unwrap()
                .unwrap();
            let receipt = list.asks.iter().find(|one| one.id == id).unwrap();
            assert!(receipt.at_us >= sent_us);
            assert_eq!(there(), before + 1);
        };
        let to = work.goes_to("d-0-a1", "claude on office")?;
        assert_eq!(to["value"], "claude on office");
        // Work asked for starts where the person's work goes.
        start(
            serde_json::json!({"id": "d-2-a1", "at_us": 9, "from": "talk", "words": "tidy my notes",
            "cause": "l-2", "person": "p-00000000000000aa"}),
        );
        assert_eq!(work.goes_to("d-0-a2", "robot")?["value"], "robot");
        // Whoever asked for this one isn't known.
        start(
            serde_json::json!({"id": "d-4-a1", "at_us": 9, "from": "talk", "on": "robot",
            "words": "water the plants", "cause": "l-4"}),
        );
        let places = |store: &Store| -> Vec<_> {
            store.started.values().map(|work| work.on.clone()).collect()
        };
        let places = places(&mind_store.lock().unwrap());
        assert_eq!(
            places,
            [Some("office".to_owned()), Some("robot".to_owned())]
        );
        // Two going and none named: neither is stopped. Named, that one is.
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
        // A skill asked for by name starts too, and a stop ends it. It is the third work here.
        start(
            serde_json::json!({"id": "d-7-a1", "at_us": 9, "from": "talk", "skill": "act-it-out",
            "words": "be a cat waking up", "cause": "l-7", "person": "p-00000000000000aa"}),
        );
        let stopped = work
            .stop(&ask("d-8-a1", "l-8"), Which::Task(3))
            .map_err(|not| not.why)?;
        assert_eq!(stopped["work"], "be a cat waking up");
        Ok::<_, String>(())
    });
    while !asker.is_finished() {
        gate();
        doors.tick(&store, &steps, &status);
        std::thread::sleep(Duration::from_millis(2));
    }
    asker.join().unwrap().expect("started");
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
    let list = pai_ipc::act_ends::held(&bus, "tasks").unwrap().unwrap();
    assert!(list.asks.is_empty());
    for outcome in &told {
        let held = list.end_of(&outcome.ask).unwrap();
        assert_eq!(held.at_us, outcome.at_us);
        assert!(held.task.is_some());
        assert_eq!(held.effect, outcome.effect);
        assert_eq!(
            held.effect,
            (outcome.outcome == Went::Did).then_some(pai_msgs::Effect::Changed)
        );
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
