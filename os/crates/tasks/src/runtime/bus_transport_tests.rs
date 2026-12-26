use super::*;

const WAIT: Duration = Duration::from_secs(3);

fn voice() -> service::Caller {
    caller(VOICE)
}

fn caller(unit: &str) -> service::Caller {
    service::Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(unit.into()),
    }
}

fn fixture(bus: &Bus) -> (Bridge, Mutex<Report>) {
    fixture_for(bus, voice(), &writers("confirm"))
}

fn fixture_for(bus: &Bus, who: service::Caller, allowed: &[Writer]) -> (Bridge, Mutex<Report>) {
    let server = service::Server::bind_private_for_test(
        bus,
        "tasks/status",
        &stem("status"),
        "tasks",
        &writers("status"),
        who.clone(),
    )
    .unwrap();
    let run = action::Server::bind_private_for_test(
        bus,
        "tasks/run",
        "pai_msgs/TasksRun",
        "tasks",
        allowed,
        who,
    )
    .unwrap();
    let bridge = Bridge {
        services: vec![Endpoint {
            op: "status",
            server,
        }],
        run,
        watch: true,
        port: None,
        calls: vec![],
        confirmations: vec![],
        active: BTreeMap::new(),
        answers: VecDeque::new(),
        outcomes: ActEnds::on(bus, "tasks").ok(),
        asks: BTreeMap::new(),
        yeses: yes::Yeses::none(),
        starts: starts(bus),
        scheduled: None,
    };
    let current = Mutex::new(Report {
        actions: BTreeMap::from([
            (3, ("question", Some(9), None)),
            (4, ("answered", Some(10), None)),
        ]),
        updated: Instant::now(),
        summary: json!({"store_id":"store","revision":2}),
        requests: 0,
        cli_busy: false,
        status: None,
        reads: None,
        set_up: None,
        sign_in: Default::default(),
    });
    (bridge, current)
}

#[test]
fn private_calls_retry_once_and_goal_tracks_question_then_confirmed_stop() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(1);
    let client = thread::spawn(move || {
        let mut status =
            service::Client::new_private(&bus, "tasks/status", &stem("status"), "voice").unwrap();
        for _ in 0..2 {
            assert_eq!(
                status.call("read", &json!({}), WAIT).unwrap()["session_id"],
                "private-session"
            );
        }
        let mut action =
            action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "voice").unwrap();
        let goal = json!({"op":"confirm","id":3,"guard":{"store_id":"store","revision":1,"request_id":"confirm"},"prepared_digest":"digest","session_id":"private-session"});
        let key = action.goal("start", &goal, WAIT).unwrap().unwrap();
        let feedback = action.feedback(WAIT).unwrap().unwrap();
        assert_eq!(feedback.goal_id, key);
        assert_eq!(
            feedback.body,
            json!({"id":3,"state":"question","observation_id":9,"changes":null,"working_s":null})
        );
        assert!(action.cancel("first", &key, WAIT).is_err());
        assert!(action.status().unwrap().contains(&key));
        action.cancel("again", &key, WAIT).unwrap();
        let result = action.result(WAIT).unwrap().unwrap();
        assert_eq!(result.goal_id, key);
        assert!(matches!(result.outcome, Outcome::Cancelled));
        assert!(!action.status().unwrap().contains(&key));
        assert!(action.result(Duration::from_millis(20)).unwrap().is_none());
        let mut next = goal;
        next["id"] = json!(4);
        next["guard"]["request_id"] = json!("second");
        let key = action.goal("second", &next, WAIT).unwrap().unwrap();
        let result = action.result(WAIT).unwrap().unwrap();
        assert_eq!(result.goal_id, key);
        assert_eq!(result.outcome, Outcome::Succeeded);
        assert_eq!(
            result.body,
            json!({"id":4,"state":"answered","observation_id":10,"changes":null,"working_s":null})
        );
    });
    let mut operations = Vec::new();
    while !client.is_finished() {
        bridge.tick(&owner, &current);
        if let Ok(work) = rx.try_recv() {
            operations.push(work.request.name());
            let reply = match work.request {
                Request::Status {} => json!({"ok":true,"session_id":"private-session"}),
                Request::Confirm { id, .. } => {
                    assert_eq!(work.route, Route::Voice);
                    json!({"ok":true,"id":id})
                }
                Request::Stop { id: 3, .. } => {
                    assert_eq!(work.route, Route::Voice);
                    if operations.len() == 3 {
                        json!({"stop":"unconfirmed"})
                    } else {
                        json!({"stop":"stopped"})
                    }
                }
                other => panic!("unexpected {}", other.name()),
            };
            work.response.send(Ok(reply)).unwrap();
        }
        thread::sleep(Duration::from_millis(2));
    }
    client.join().unwrap();
    assert_eq!(operations, ["status", "confirm", "stop", "stop", "confirm"]);
    assert!(bridge.active.is_empty());
}

#[test]
fn all_endpoints_bind_beside_the_existing_status_publisher() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let _out = bus
        .publisher_declared(TaskStatus::TOPIC, &TaskStatus::declaration(), "tasks")
        .unwrap();
    let bridge = Bridge::bind(&bus, true, true, None).unwrap();
    assert_eq!(
        bridge.services.len(),
        READS.len()
            + VOICE_OPS.len()
            + SIGN_IN.len()
            + PERSON_ASK.len()
            + MIND_TELLS.len()
            + APP.len()
            + 1
    );
    assert!(Bridge::bind(&bus, true, true, None).is_err());
    drop(bridge);
    let without_app = Bridge::bind(&bus, false, true, None).unwrap();
    assert_eq!(
        without_app.services.len(),
        READS.len() + VOICE_OPS.len() + SIGN_IN.len() + PERSON_ASK.len() + MIND_TELLS.len() + 1
    );
}

#[test]
fn queued_goal_expires_before_the_owner_starts() {
    delayed_confirmation(false);
}

#[test]
fn late_commit_replays_its_live_goal_after_client_timeout() {
    delayed_confirmation(true);
}

fn delayed_confirmation(started: bool) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(1);
    let mut client =
        action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "voice").unwrap();
    let body = json!({"op":"confirm","id":3,"guard":{"store_id":"store","revision":1,"request_id":"confirm"},"prepared_digest":"digest","session_id":"private-session"});
    let limit = Duration::from_millis(400);
    let calling = thread::spawn(move || {
        let sent = Instant::now();
        let err = client.goal("confirm", &body, limit).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        (client, body, sent)
    });
    let goal = bridge.run.recv_goal(WAIT).unwrap().unwrap();
    let deadline = goal.deadline;
    // Time in the adapter must also count against the original call.
    thread::sleep(Duration::from_millis(25));
    bridge.goal(&owner, goal).unwrap();
    let work = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(work.deadline, deadline);
    if started {
        work.check_deadline().unwrap();
    }
    let (mut client, body, sent) = calling.join().unwrap();
    assert!(deadline <= sent + limit + Duration::from_millis(10));
    thread::sleep(deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(2));
    bridge.tick(&owner, &current);
    assert_eq!(
        bridge.confirmations.len(),
        1,
        "a timeout cannot decide a commit"
    );
    assert!(bridge.active.is_empty());
    let reply = if started {
        // The owner admitted the confirm before the deadline, then waited
        // for its durable write. The result must still reach the goal.
        Ok(json!({"ok":true,"id":3}))
    } else {
        // The queued request reaches the owner's existing deadline gate.
        Err(work.check_deadline().unwrap_err())
    };
    work.response.send(reply).unwrap();
    bridge.tick(&owner, &current);
    let retry = thread::spawn(move || client.goal("confirm", &body, WAIT).unwrap());
    while !retry.is_finished() {
        bridge.tick(&owner, &current);
        thread::sleep(Duration::from_millis(2));
    }
    let outcome = retry.join().unwrap();
    assert!(
        rx.try_recv().is_err(),
        "retry submitted a second confirmation"
    );
    assert!(bridge.confirmations.is_empty());
    if started {
        assert_eq!(bridge.active.len(), 1);
        assert!(bridge.active.contains_key(&outcome.unwrap()));
    } else {
        assert_eq!(outcome.unwrap_err(), "timeout");
        assert!(bridge.active.is_empty());
    }
}

/// Each `tasks/run` ask ends with one `robot/outcome` whose `ask` is the
/// goal's call id: refused by the owner is `dropped` with its code (never
/// its words); taken, it is `did`, `failed` or `cut` as the task ends.
#[test]
fn each_run_ask_ends_with_one_outcome() {
    let confirm = |id: u64| json!({"op":"confirm","id":id,"guard":{"store_id":"store","revision":1,"request_id":"r"},"prepared_digest":"digest","session_id":"private-session","cause":"l-7"});
    let outcome = |outcomes: &mut pai_bus::Subscriber| {
        let message = outcomes.recv(WAIT).unwrap().expect("an outcome");
        let outcome: RobotOutcome = serde_json::from_value(message.json().unwrap()).unwrap();
        outcome.check().unwrap();
        assert!(
            outcomes.recv(Duration::from_millis(50)).unwrap().is_none(),
            "one"
        );
        outcome
    };
    // (the task, the owner's refusal, how it ends, why)
    for (id, refused, went, why) in [
        (4, Some("stale_guard"), Went::Dropped, Some("stale_guard")),
        (4, Some("storage"), Went::Failed, Some("uncertain")),
        (4, Some("uncertain"), Went::Failed, Some("uncertain")),
        (4, None, Went::Did, None),
        (5, None, Went::Failed, Some("failed")),
        (6, None, Went::Cut, Some("cancelled")),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut outcomes = bus
            .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
            .unwrap();
        let (mut bridge, current) = fixture(&bus);
        let mut report = current.lock().unwrap();
        report.actions.insert(5, ("failed", None, None));
        report.actions.insert(6, ("cancelled", None, None));
        drop(report);
        let (owner, rx) = mpsc::sync_channel(1);
        let client = thread::spawn(move || {
            let mut run =
                action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "mind")
                    .unwrap();
            let taken = run.goal("mind-1-d-1-t0", &confirm(id), WAIT).unwrap();
            assert_eq!(taken.is_ok(), refused.is_none());
            if refused.is_none() {
                run.result(WAIT).unwrap().expect("a result");
            }
        });
        while !client.is_finished() {
            bridge.tick(&owner, &current);
            if let Ok(work) = rx.try_recv() {
                // The work is told by the ask that started it.
                assert!(
                    matches!(&work.request, Request::Confirm { ask: Some(ask), .. } if ask == "mind-1-d-1-t0")
                );
                let answer = match refused {
                    Some(code) => Err(EngineError {
                        code,
                        message: "private words",
                    }),
                    None => Ok(json!({"ok":true,"id":id})),
                };
                work.response.send(answer).unwrap();
            }
            thread::sleep(Duration::from_millis(2));
        }
        client.join().unwrap();
        let told = outcome(&mut outcomes);
        assert_eq!(
            (
                told.ask.as_str(),
                told.who,
                told.what.as_str(),
                told.outcome,
                told.why.as_deref()
            ),
            ("mind-1-d-1-t0", Actor::Tasks, "run", went, why),
        );
        assert_eq!(
            told.effect,
            (went == Went::Did).then_some(pai_msgs::Effect::Changed)
        );
        // The confirm's cause, carried to its outcome.
        assert_eq!((told.cause.as_deref(), told.by), (Some("l-7"), None));
    }
}

/// Work begun before the tasks part began again ends its ask as it ends, once, under the ask's own id.
/// An ask that never became work ends as the part begins.
#[test]
fn work_from_before_a_restart_ends_its_ask() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let mut acts = pai_ipc::act_ends::subscribe(&bus, "test").unwrap();
    let (mut bridge, current) = fixture(&bus);
    let (owner, begun) = mpsc::sync_channel(1);
    let left = ["d-0", "d-1"].map(|id| pai_msgs::ActHeldAsk {
        id: id.into(),
        cause: Some("l-7".into()),
        who: Actor::Tasks,
        what: "run".into(),
        at_us: 4,
    });
    let open = vec![crate::engine::OpenAsk {
        ask: "d-1".into(),
        cause: Some("l-7".into()),
        task: 7,
        line_us: 5,
    }];
    let received = left[1].at_us;
    bridge.take_up(open, left.into());
    assert_eq!(bridge.asks["tasks/request/d-1"].began_us, received);
    let end: pai_msgs::ActProgress = acts.recv(WAIT).unwrap().unwrap().parse().unwrap();
    assert_eq!(
        (end.id.as_str(), end.status, end.why.as_deref()),
        ("d-0", pai_msgs::ActStatus::Failed, Some("not_known"))
    );
    assert_eq!(end.effect, None);
    let never = end;
    let is = |state| {
        let mut report = current.lock().unwrap();
        report.actions.insert(7, (state, None, None));
    };
    is("working");
    bridge.tick(&owner, &current);
    assert!(acts.recv(Duration::from_millis(20)).unwrap().is_none());
    is("answered");
    bridge.tick(&owner, &current);
    bridge.tick(&owner, &current);
    let end: pai_msgs::ActProgress = acts.recv(WAIT).unwrap().unwrap().parse().unwrap();
    assert_eq!(
        (end.id.as_str(), end.cause.as_deref(), end.task, end.status),
        ("d-1", Some("l-7"), Some(7), pai_msgs::ActStatus::Done)
    );
    assert!(acts.recv(Duration::from_millis(20)).unwrap().is_none());
    assert_eq!(end.effect, Some(pai_msgs::Effect::Changed));
    // Asked again after its end, under its own number: it is told that end again, and nothing is begun.
    let mut around = Around::on(&bus);
    around.gate(&[]);
    around.ask("d-0", "talk", Some("l-7"));
    bridge.tick(&owner, &current);
    let again: pai_msgs::ActProgress = acts.recv(WAIT).unwrap().unwrap().parse().unwrap();
    assert_eq!(again, never);
    assert!(begun.try_recv().is_err());
}

/// What a start is weighed by, said as its writers say it.
struct Around {
    verdicts: Publisher,
    senses: Publisher,
    hold: Publisher,
    asks: Publisher,
}

impl Around {
    fn on(bus: &Bus) -> Self {
        use pai_msgs::{CallVerdict, GateHold, GateSenses};
        let open = |topic, declared| bus.publisher_declared(topic, &declared, "test").unwrap();
        Self {
            verdicts: open(CallVerdict::TOPIC, CallVerdict::declaration()),
            senses: open(GateSenses::TOPIC, GateSenses::declaration()),
            hold: open(GateHold::TOPIC, GateHold::declaration()),
            asks: open(TasksRequest::TOPIC, TasksRequest::declaration()),
        }
    }

    fn gate(&mut self, scopes: &[&str]) {
        let now = pai_bus::monotonic_us();
        let why = (!scopes.is_empty()).then_some("asleep");
        let hold = json!({"scopes": scopes, "why": why});
        self.senses
            .publish_json(now, &json!({"open": true}))
            .unwrap();
        self.hold.publish_json(now, &hold).unwrap();
    }

    fn judged(&mut self, line: &str, called: bool) {
        let open = match called {
            true => json!({"open": true, "why": "name"}),
            false => json!({"open": false}),
        };
        let verdict = json!({"line": line, "called": open, "waited_ms": 250, "at_us": 5,
            "settled": true, "ended_us": 4});
        self.verdicts
            .publish_json(pai_bus::monotonic_us(), &verdict)
            .unwrap();
    }

    fn ask(&mut self, id: &str, from: &str, cause: Option<&str>) {
        let ask = json!({"id": id, "at_us": 9, "from": from, "skill": "look-for-things",
            "words": "Where are my keys?", "cause": cause, "because":"After lunch"});
        let sent = self.asks.publish_json(pai_bus::monotonic_us(), &ask);
        assert_eq!(sent.unwrap().delivered, 1);
    }
}

/// Either mind asks for a skill on `tasks/request`. The talk's is the person's at once. The
/// thinking's waits for the verdict on its line: called, it is that person's; else the lamp's own,
/// as one that names no line is.
#[test]
fn a_skill_asked_for_is_a_persons_or_the_lamps_own_by_the_verdict_on_its_line() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(8);
    let mut around = Around::on(&bus);
    around.gate(&[]);
    let began = |bridge: &mut Bridge| {
        bridge.tick(&owner, &current);
        let mut all = Vec::new();
        while let Ok(work) = rx.try_recv() {
            let Request::Start {
                guard,
                occasion,
                skill,
                cause,
                line_us,
                ..
            } = work.request
            else {
                panic!("no start")
            };
            assert_eq!(work.route, Route::Voice);
            assert_eq!(
                (guard.store_id.as_str(), skill.as_deref()),
                ("store", Some("look-for-things"))
            );
            let prompt = occasion.unwrap().prompt("Find the keys", &[]);
            assert_eq!(prompt.contains("A person at the lamp"), cause.is_some());
            assert_eq!(prompt.contains("After lunch"), guard.request_id != "s-3");
            all.push((guard.request_id, cause, line_us));
        }
        all
    };
    let start = |id: &str, cause: Option<&str>, line_us: u64| {
        (id.to_owned(), cause.map(str::to_owned), Some(line_us))
    };
    around.ask("d-1", "talk", Some("l-1"));
    around.ask("s-1", "thought", None);
    around.ask("s-2", "thought", Some("l-2"));
    around.ask("s-3", "thought", Some("l-3"));
    // Nobody said when the line of the talk's ended: when it was asked for stands for it.
    let first = began(&mut bridge);
    assert_eq!(first, [start("d-1", Some("l-1"), 9), start("s-1", None, 9)]);
    around.judged("l-2", true);
    around.judged("l-3", false);
    let then = began(&mut bridge);
    assert_eq!(then, [start("s-2", Some("l-2"), 4), start("s-3", None, 9)]);
}

/// A start of the lamp's own is refused while the gate holds its moves, and one while nothing says
/// what the gate holds. A person's goes. Each refusal is the ask's one end.
#[test]
fn a_hold_refuses_the_lamps_own_start_and_never_a_persons() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let mut outcomes = bus
        .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
        .unwrap();
    let (mut bridge, current) = fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(8);
    let mut around = Around::on(&bus);
    around.ask("s-1", "thought", None);
    bridge.tick(&owner, &current);
    around.gate(&["move"]);
    around.ask("s-2", "thought", None);
    around.ask("d-1", "talk", Some("l-1"));
    bridge.tick(&owner, &current);
    let begun: Vec<_> = rx.try_iter().map(|work| work.request.name()).collect();
    assert_eq!(begun, ["start"], "the person's");
    for ask in ["s-1", "s-2"] {
        let end: RobotOutcome = outcomes.recv(WAIT).unwrap().unwrap().parse().unwrap();
        assert_eq!((end.ask.as_str(), end.what.as_str()), (ask, "run"));
        assert_eq!(
            (end.outcome, end.why.as_deref()),
            (Went::Dropped, Some("held"))
        );
    }
    assert!(outcomes.recv(Duration::from_millis(20)).unwrap().is_none());
}

/// A skill begun is followed to its end, and its asker is told of it once: a report older than its
/// start doesn't end it. One the owner refuses never began.
#[test]
fn a_skill_asked_for_ends_once_as_its_work_does() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let mut outcomes = bus
        .subscribe_typed(RobotOutcome::TOPIC, "world", RobotOutcome::TYPE)
        .unwrap();
    let mut acts = pai_ipc::act_ends::subscribe(&bus, "test").unwrap();
    let mut end = |within: Duration| {
        let message = outcomes.recv(within).unwrap()?;
        let end: RobotOutcome = message.parse().unwrap();
        Some((end.ask, end.outcome, end.why))
    };
    let (mut bridge, current) = fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(8);
    let mut around = Around::on(&bus);
    around.gate(&[]);
    around.ask("d-1", "talk", Some("l-1"));
    around.ask("d-2", "talk", Some("l-2"));
    bridge.tick(&owner, &current);
    // Taken and recorded before the owner answers. A replay before
    // confirmation, and one afterwards, both leave one run to follow.
    let receipts = || pai_ipc::act_ends::held(&bus, "tasks").unwrap().unwrap();
    let taken = receipts();
    assert!(taken.has("d-1") && taken.has("d-2"));
    around.ask("d-1", "talk", Some("l-1"));
    bridge.tick(&owner, &current);
    assert_eq!(receipts(), taken);
    let began = json!({"ok": true, "id": 12, "revision": 3});
    rx.recv().unwrap().response.send(Ok(began)).unwrap();
    let refused = EngineError {
        code: "skill_off",
        message: "private words",
    };
    rx.recv().unwrap().response.send(Err(refused)).unwrap();
    for _ in 0..5 {
        bridge.tick(&owner, &current);
    }
    let skill_off = Some("skill_off".to_owned());
    assert_eq!(end(WAIT), Some(("d-2".into(), Went::Dropped, skill_off)));
    assert_eq!(bridge.active.len(), 1, "the report doesn't know it yet");
    around.ask("d-1", "talk", Some("l-1"));
    bridge.tick(&owner, &current);
    assert!(rx.try_recv().is_err());
    let now = receipts();
    assert!(now.has("d-1") && !now.has("d-2"));
    assert_eq!(now.end_of("d-2").unwrap().why.as_deref(), Some("skill_off"));
    {
        let mut report = current.lock().unwrap();
        report.summary["revision"] = json!(3);
        report.actions.insert(12, ("answered", Some(1), None));
    }
    bridge.tick(&owner, &current);
    bridge.tick(&owner, &current);
    assert_eq!(end(WAIT), Some(("d-1".into(), Went::Did, None)));
    assert_eq!(end(Duration::from_millis(20)), None);
    // On `act/progress` each end has the number of the work it was for: none of one that never began.
    let mut task = || -> (String, Option<u64>) {
        let act: pai_msgs::ActProgress = acts.recv(WAIT).unwrap().unwrap().parse().unwrap();
        (act.id, act.task)
    };
    assert_eq!(task(), ("d-2".to_owned(), None));
    assert_eq!(task(), ("d-1".to_owned(), Some(12)));

    // The page went away after the step saw it. The launch refusal
    // belongs on both outcomes, without the worker's private words.
    around.ask("d-3", "talk", Some("l-3"));
    bridge.tick(&owner, &current);
    let taken = json!({"ok":true,"id":13,"revision":4});
    rx.recv_timeout(WAIT)
        .unwrap()
        .response
        .send(Ok(taken))
        .unwrap();
    {
        let mut report = current.lock().unwrap();
        report.summary["revision"] = json!(4);
        report
            .actions
            .insert(13, ("failed", None, Some("no_skill".into())));
    }
    bridge.tick(&owner, &current);
    assert_eq!(
        end(WAIT),
        Some(("d-3".into(), Went::Failed, Some("no_skill".into())))
    );
    let failed = acts
        .recv(WAIT)
        .unwrap()
        .unwrap()
        .parse::<pai_msgs::ActProgress>()
        .unwrap();
    assert_eq!(failed.why.as_deref(), Some("no_skill"));
    assert_eq!(failed.task, Some(13));
}

#[test]
fn scheduled_skill_waits_for_the_owner_and_retries_the_same_delivery_on_a_lost_ack() {
    use pai_msgs::{ClockStamp, ScheduleDue};
    use pai_schedule::{
        client,
        engine::{Engine, Persistence},
        protocol::{Guard as ScheduleGuard, Request as Schedule},
        time::{ClockSample, When},
    };
    struct Disk;
    impl Persistence for Disk {
        fn load(&self) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn commit(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
    }
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let mut clock = ClockSample {
        unix_ms: 1_791_964_800_000,
        boot_ms: 1,
        boot_id: "boot-a".into(),
        wall_trusted: true,
    };
    let mut schedule =
        Engine::open(Disk, "Etc/UTC", &clock, "0123456789abcdef0123456789abcdef").unwrap();
    let guard = ScheduleGuard {
        store_id: schedule.store_id().into(),
        revision: schedule.revision(),
        request_id: "ask-1".into(),
    };
    schedule
        .answer(
            Schedule::SetSkill {
                guard,
                skill: "agenda".into(),
                text: "My calendar".into(),
                cause: "line-1".into(),
                when: When::After { seconds: 1800 },
                person: Some("p-0123456789abcdef".into()),
            },
            &clock,
        )
        .unwrap();
    clock.boot_ms += 1_800_000;
    clock.unix_ms += 1_800_000;
    schedule.tick(&clock).unwrap();
    let mut server = service::Server::bind_private_for_test(
        &bus,
        client::SERVICE,
        client::TYPE,
        "schedule",
        &[Writer::new("pai-tasks.service", "root")],
        caller("pai-tasks.service"),
    )
    .unwrap();
    let mut writer = bus
        .publisher_declared(ScheduleDue::TOPIC, &ScheduleDue::declaration(), "schedule")
        .unwrap();
    let (mut bridge, current) = fixture(&bus);
    bridge.scheduled = Some(scheduled::Starts::open(&bus).unwrap());
    let (owner, rx) = mpsc::sync_channel(2);
    let mut ids = Vec::new();
    for sequence in 1..=3 {
        if sequence == 2 {
            // The agent signs in at 09:00.
            clock.boot_ms += 1_800_000;
            clock.unix_ms += 1_800_000;
            schedule.tick(&clock).unwrap();
        }
        let now = pai_bus::monotonic_us();
        let due = schedule.due(
            &clock,
            ClockStamp {
                clock_id: "boot-a".into(),
                sequence,
                at_us: now,
            },
            true,
        );
        writer.publish_json(now, &due).unwrap();
        let until = Instant::now() + WAIT;
        let mut committed = false;
        loop {
            bridge.tick(&owner, &current);
            if let Ok(work) = rx.try_recv() {
                assert_eq!(work.route, Route::Scheduled);
                let Request::Start {
                    guard,
                    skill,
                    cause,
                    person,
                    words,
                    line_us,
                    ..
                } = work.request
                else {
                    panic!("expected a skill")
                };
                assert_eq!(skill.as_deref(), Some("agenda"));
                assert_eq!(cause.as_deref(), Some("line-1"));
                assert_eq!(words, "My calendar");
                assert_eq!(person.as_deref(), Some("p-0123456789abcdef"));
                assert_eq!(line_us, None);
                ids.push(guard.request_id);
                assert!(!committed);
                committed = true;
                let result = if sequence == 1 {
                    Err(EngineError {
                        code: "agent_not_signed_in",
                        message: "Sign in first.",
                    })
                } else {
                    Ok(json!({"ok":true,"revision":3,"id":17,"already_started":sequence==3}))
                };
                work.response.send(result).unwrap();
            }
            if let Some(call) = server.recv(Duration::from_millis(2)).unwrap() {
                let request: Schedule = serde_json::from_value(call.body.clone()).unwrap();
                let ack = matches!(request, Schedule::AckSkill { .. });
                let blocked = matches!(request, Schedule::SkillBlocked { .. });
                assert_eq!(ack || blocked, committed);
                assert_eq!(blocked, committed && sequence == 1);
                // The first acknowledgement never reaches the schedule store.
                let value = if ack && sequence == 2 {
                    json!({"ok":false})
                } else {
                    schedule.answer(request, &clock).unwrap()
                };
                server.reply(call, Ok(value)).unwrap();
                if blocked {
                    let store_id = schedule.store_id().to_owned();
                    let news = Schedule::SkillNews {
                        store_id: store_id.clone(),
                        after_id: 0,
                    };
                    let item = schedule.answer(news.clone(), &clock).unwrap();
                    assert_eq!(item["news"]["why"], "agent_not_signed_in");
                    let told = Schedule::SkillTold {
                        store_id,
                        id: 1,
                        delivery: 1,
                    };
                    assert_eq!(schedule.answer(told, &clock).unwrap()["changed"], true);
                    assert!(schedule.answer(news, &clock).unwrap()["news"].is_null());
                }
                if ack || blocked {
                    break;
                }
            }
            assert!(
                Instant::now() < until,
                "delivery {sequence}, accepted {committed}"
            );
        }
        // Refused, it is the schedule's still, and has no end under the id it is offered again by. Begun, it
        // is on this part's list.
        let at = pai_ipc::act_ends::find(&bus, &["tasks"], &ids[0]);
        let begun = sequence > 1;
        assert_eq!(
            at == pai_ipc::act_ends::Where::Held,
            begun,
            "{sequence}: {at:?}"
        );
        assert!(!matches!(at, pai_ipc::act_ends::Where::Ended(_)), "{at:?}");
    }
    assert_eq!(ids.len(), 3);
    assert_eq!(ids[1], ids[2]);
    assert_eq!(ids[0], ids[1]);
    assert_eq!(schedule.counts(&clock).1, 0);
}
