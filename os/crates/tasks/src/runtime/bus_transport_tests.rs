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
        outcomes: bus
            .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "tasks")
            .ok(),
        asks: BTreeMap::new(),
        yeses: yes::Yeses::none(),
    };
    let current = Mutex::new(Report {
        actions: BTreeMap::from([(3, ("question", Some(9))), (4, ("answered", Some(10)))]),
        updated: Instant::now(),
        summary: json!({"store_id":"store","revision":2}),
        requests: 0,
        cli_busy: false,
        status: None,
        reads: None,
        set_up: None,
        watched: vec![],
        prompts: BTreeMap::new(),
        brain: Vec::new(),
        sign_in: Default::default(),
    });
    (bridge, current)
}

/// [`fixture`] asked by the action layer. It runs as `pai`, a user a developer's machine has none
/// of: here it is root.
fn act_fixture(bus: &Bus) -> (Bridge, Mutex<Report>) {
    let allowed: Vec<Writer> = writers("confirm")
        .into_iter()
        .map(|w| {
            if w == Writer::new(ACT, "pai") {
                Writer::new(ACT, "root")
            } else {
                w
            }
        })
        .collect();
    fixture_for(bus, caller(ACT), &allowed)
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
        READS.len() + VOICE_OPS.len() + SIGN_IN.len() + APP.len()
    );
    assert!(Bridge::bind(&bus, true, true, None).is_err());
    drop(bridge);
    let without_app = Bridge::bind(&bus, false, true, None).unwrap();
    assert_eq!(
        without_app.services.len(),
        READS.len() + VOICE_OPS.len() + SIGN_IN.len()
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
    bridge.goal(&owner, &current, goal).unwrap();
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
        report.actions.insert(5, ("failed", None));
        report.actions.insert(6, ("cancelled", None));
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
                assert!(matches!(work.request, Request::Confirm { .. }));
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
        // The confirm's cause, carried to its outcome.
        assert_eq!((told.cause.as_deref(), told.by), (Some("l-7"), None));
    }
}

/// The action layer's confirm starts work only on a person's yes, checked by pai-tasks itself
/// (Reviewer 4's and Reviewer 1's HOLD on #12545): with none, the goal is refused and the owner
/// is never asked; with a new line called for the lamp after the offer, it is confirmed and runs.
#[test]
fn the_action_layers_confirm_is_refused_without_a_yes_and_taken_with_one() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = act_fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(1);
    let goal = json!({"op":"confirm","id":4,"guard":{"store_id":"store","revision":2,"request_id":"r"},
        "prepared_digest":"d4","session_id":"sess","cause":"line-9"});
    let refused = {
        let goal = goal.clone();
        let bus = Bus::new(dir.path()).unwrap();
        thread::spawn(move || {
            let mut run =
                action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "act").unwrap();
            run.goal("first", &goal, WAIT)
        })
    };
    while !refused.is_finished() {
        bridge.tick(&owner, &current);
        assert!(
            rx.try_recv().is_err(),
            "the owner is never asked without a yes"
        );
        thread::sleep(Duration::from_millis(2));
    }
    let answer = refused.join().unwrap().unwrap();
    assert_eq!(answer, Err("not_offered".to_owned()));
    // The offer, prepared on line 7; then line 9, called for the lamp: the yes.
    let now = Instant::now();
    bridge.yeses.prepared(4, Some("line-7".into()), now);
    bridge
        .yeses
        .called("line-9".into(), true, now + Duration::from_millis(1));
    let taken = {
        let bus = Bus::new(dir.path()).unwrap();
        thread::spawn(move || {
            let mut run =
                action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "act").unwrap();
            let key = run.goal("second", &goal, WAIT).unwrap().unwrap();
            let result = run.result(WAIT).unwrap().unwrap();
            (key, result)
        })
    };
    let mut asked = Vec::new();
    while !taken.is_finished() {
        bridge.tick(&owner, &current);
        if let Ok(work) = rx.try_recv() {
            asked.push(work.request.name());
            let Request::Confirm { id, cause, .. } = work.request else {
                panic!("unexpected {}", work.request.name())
            };
            assert_eq!((id, cause.as_deref()), (4, Some("line-9")));
            work.response.send(Ok(json!({"ok":true,"id":id}))).unwrap();
        }
        thread::sleep(Duration::from_millis(2));
    }
    let (key, result) = taken.join().unwrap();
    assert_eq!(result.goal_id, key);
    assert_eq!(result.outcome, Outcome::Succeeded);
    assert_eq!(asked, ["confirm"]);
}

/// A good yes whose confirm the owner refuses before anything began (another task moved the store)
/// is not lost: a second yes, on a newer line, starts the work, once.
#[test]
fn a_yes_the_owner_could_not_take_leaves_the_offer_for_the_next_one() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = act_fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(1);
    let now = Instant::now();
    bridge.yeses.prepared(4, Some("line-7".into()), now);
    for (n, line) in ["line-9", "line-10", "line-11"].into_iter().enumerate() {
        let began = now + Duration::from_millis(1 + n as u64);
        bridge.yeses.called(line.into(), true, began);
    }
    let asker = thread::spawn(move || {
        let mut run =
            action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "act").unwrap();
        ["line-9", "line-10", "line-11"].map(|line| {
            let goal = json!({"op":"confirm","id":4,"guard":{"store_id":"store","revision":2,"request_id":line},
                "prepared_digest":"d4","session_id":"sess","cause":line});
            let answer = run.goal(line, &goal, WAIT).unwrap();
            // Done, so that what refuses the third yes is the spent offer and not work under way.
            answer.map(|_| run.result(WAIT).unwrap().unwrap().outcome)
        })
    });
    let mut asked = Vec::new();
    while !asker.is_finished() {
        bridge.tick(&owner, &current);
        if let Ok(work) = rx.try_recv() {
            let Request::Confirm { id, cause, .. } = work.request else {
                panic!("unexpected {}", work.request.name())
            };
            asked.push(cause.unwrap());
            let answer = if asked.len() == 1 {
                Err(EngineError {
                    code: "conflict",
                    message: "",
                })
            } else {
                Ok(json!({"ok":true,"id":id}))
            };
            work.response.send(answer).unwrap();
        }
        thread::sleep(Duration::from_millis(2));
    }
    let [first, second, third] = asker.join().unwrap();
    assert_eq!(first, Err("conflict".to_owned()));
    assert_eq!(second, Ok(Outcome::Succeeded));
    assert_eq!(third, Err("not_offered".to_owned()));
    assert_eq!(asked, ["line-9", "line-10"], "the owner is asked twice");
}

/// The action layer starts a skill by its name with no offer and no yes, and follows it to its end:
/// a report older than its start doesn't end it.
#[test]
fn the_action_layer_starts_a_skill_with_no_offer() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let (mut bridge, current) = act_fixture(&bus);
    let (owner, rx) = mpsc::sync_channel(1);
    let asker = thread::spawn(move || {
        let mut run =
            action::Client::new_private(&bus, "tasks/run", "pai_msgs/TasksRun", "act").unwrap();
        let goal = json!({"skill":"look-for-things","words":"Where are my keys?","cause":"line-9",
            "line_us":7});
        run.goal("ask-1", &goal, WAIT).unwrap().unwrap();
        let mut refused = goal;
        refused["word"] = json!("x");
        assert_eq!(
            run.goal("ask-2", &refused, WAIT).unwrap().unwrap_err(),
            "bad_request"
        );
        run.result(WAIT).unwrap().unwrap()
    });
    let mut asked = 0;
    while !asker.is_finished() {
        bridge.tick(&owner, &current);
        if let Ok(work) = rx.try_recv() {
            asked += 1;
            let Request::Skill {
                guard,
                skill,
                words,
                ..
            } = &work.request
            else {
                panic!("unexpected {}", work.request.name())
            };
            assert_eq!(work.route, Route::Voice);
            assert_eq!(
                (guard.store_id.as_str(), guard.request_id.as_str()),
                ("store", "ask-1")
            );
            assert_eq!(
                (skill.as_str(), words.as_str()),
                ("look-for-things", "Where are my keys?")
            );
            let began = json!({"ok":true,"id":12,"revision":3});
            work.response.send(Ok(began)).unwrap();
            for _ in 0..5 {
                bridge.tick(&owner, &current);
            }
            assert_eq!(bridge.active.len(), 1, "the report doesn't know it yet");
            let mut report = current.lock().unwrap();
            report.summary["revision"] = json!(3);
            report.actions.insert(12, ("answered", Some(1)));
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(asker.join().unwrap().outcome, Outcome::Succeeded);
    assert_eq!(asked, 1);
}
