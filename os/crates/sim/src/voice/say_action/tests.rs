use super::*;
use pai_msgs::{ActProgress, LineBy};

/// A claim as `pai-mind` makes one for its own line at an opening: `skill`, on the host's clock.
fn minds_claim(priority: &str, until_in_us: u64) -> Value {
    json!({"source": "pai-mind", "priority": priority, "clock_id": host_clock(),
        "until_us": pai_ipc::monotonic_us() + until_in_us})
}

/// What the mind asks of the voice at a moment: its words, caused by its decision.
fn minds_words(cause: &str, claim: Value, start_within_us: u64) -> Value {
    json!({"skill": "mind", "text": "Nice to see you.", "exact": true, "expires_in_ms": 10_000,
        "start_before_us": pai_ipc::monotonic_us() + start_within_us,
        "cause": cause, "claim": claim})
}

/// The first goal of a door just started: asked again while the door isn't bound yet. The client
/// opens before the stand-in's thread has bound `voice/say`, and on a loaded machine (the full
/// suite, 8x5090) the first ask then found no server (`NotConnected`).
fn first_goal(
    mind: &mut pai_bus::action::Client,
    call_id: &str,
    body: &Value,
) -> Result<String, String> {
    let began = std::time::Instant::now();
    loop {
        match mind.goal(call_id, body, Duration::from_secs(3)) {
            Err(error)
                if error.kind() == std::io::ErrorKind::NotConnected
                    && began.elapsed() < Duration::from_secs(10) =>
            {
                thread::sleep(Duration::from_millis(20));
            }
            answered => return answered.unwrap(),
        }
    }
}

#[test]
fn an_ask_is_checked_at_the_door_as_the_real_voice_checks_it() {
    let now = pai_ipc::monotonic_us();
    // Today's: neither a cause nor a claim.
    assert_eq!(admit("c-1", &json!({"text": "Hi."}), now), Ok(None));
    let taken = admit(
        "d-1-s1",
        &minds_words("d-1", minds_claim("skill", 10_000_000), 0),
        now,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (taken.id.as_str(), taken.cause.as_deref()),
        ("d-1-s1", Some("d-1"))
    );
    let refused = |call_id: &str, body: Value| admit(call_id, &body, now).unwrap_err();
    assert_eq!(
        refused("d-1-s1", json!({"cause": "not an id"})),
        "invalid_cause"
    );
    assert_eq!(
        refused("not an id", json!({"cause": "d-1"})),
        "invalid_ask_id"
    );
    assert_eq!(
        refused("d-1-s1", json!({"claim": {"source": "pai-mind"}})),
        "invalid_claim"
    );
    assert_eq!(
        refused(
            "d-1-s1",
            json!({"claim": minds_claim("person", 10_000_000)})
        ),
        "person_needs_cause"
    );
    let mut other = minds_claim("skill", 10_000_000);
    other["clock_id"] = json!("pai-sim-scene");
    assert_eq!(
        refused("d-1-s1", json!({"cause": "d-1", "claim": other})),
        "claim_other_clock"
    );
    let mut lapsed = minds_claim("skill", 0);
    lapsed["until_us"] = json!(now);
    assert_eq!(
        refused("d-1-s1", json!({"cause": "d-1", "claim": lapsed})),
        "claim_expired"
    );
    assert_eq!(
        refused(
            "d-1-s1",
            json!({"cause": "d-1", "claim": minds_claim("skill", 60_000_000)})
        ),
        "claim_too_long"
    );
}

#[test]
fn a_say_ends_as_the_real_voice_tells_it() {
    let ask = Ask {
        id: "d-1-s1".into(),
        cause: Some("d-1".into()),
        claim: serde_json::from_value(minds_claim("skill", 10_000_000)).ok(),
    };
    let ended = |begun, stopped| {
        went(
            Ended {
                begun,
                stopped,
                heard: None,
            },
            &ask,
        )
    };
    assert_eq!(ended(true, None), (Went::Did, None, None));
    let by = Some("pai-mind".to_owned());
    assert_eq!(
        ended(true, Some("cancelled")),
        (Went::Cut, Some("cancelled".into()), by.clone())
    );
    assert_eq!(
        ended(false, Some("cancelled")),
        (Went::Dropped, Some("cancelled".into()), by)
    );
    assert_eq!(
        ended(false, Some("expired")),
        (Went::Dropped, Some("expired".into()), None)
    );
}

/// The stand-in voice's door on a scratch bus, and a client of it as the mind's.
fn door(name: &str) -> (std::path::PathBuf, Bus, pai_bus::action::Client) {
    let (dir, bus, client, _) = door_and_voice(name);
    (dir, bus, client)
}

/// [`door`], and the voice behind it, which a stop reaches.
fn door_and_voice(
    name: &str,
) -> (
    std::path::PathBuf,
    Bus,
    pai_bus::action::Client,
    Arc<Mutex<State>>,
) {
    let dir = crate::test_root().join(format!("lsa-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(dir.join("b")).unwrap();
    let lines = Arc::new(Mutex::new(
        bus.publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
            .unwrap(),
    ));
    let state = super::super::standing(&bus, false, None, false).unwrap();
    {
        let (bus, state) = (bus.clone(), Arc::clone(&state));
        thread::spawn(move || {
            // Named, as on a virtual lamp the parts' table names it: who asked may cancel.
            let unit = "pai-mind.service";
            let caller = pai_bus::service::Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.into()),
            };
            let allowed = [Writer::new(unit, "root")];
            let server =
                Server::bind_private_for_test(&bus, NAME, TYPE, "voice", &allowed, caller).unwrap();
            serve_on(server, &bus, lines, state, None)
        });
    }
    let client = (0..100)
        .find_map(|_| {
            pai_bus::action::Client::new_private(&bus, NAME, TYPE, "mind")
                .ok()
                .or_else(|| {
                    thread::sleep(Duration::from_millis(20));
                    None
                })
        })
        .unwrap();
    (dir, bus, client, state)
}

/// The mind's words at a moment are said, told on `voice/line` under their ask, and ended with one
/// `did` outcome that names the decision: the scenes' `said-once`.
#[test]
fn the_minds_caused_words_are_said_and_end_with_one_outcome_naming_its_cause() {
    let (dir, bus, mut mind) = door("said");
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let mut heard = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    // The windows and waits are wide, for a busy machine (21 Dec).
    let mut asked = minds_words("d-1", minds_claim("skill", 25_000_000), 20_000_000);
    // Its own expiry too, which `speak` judges from the take whatever the start window allows
    // (Reviewer 4 on #12195).
    asked["expires_in_ms"] = json!(25_000);
    asked["answers_line"] = json!("line-9");
    let goal = first_goal(&mut mind, "d-1-s1", &asked);
    assert!(goal.is_ok(), "{goal:?}");
    let line: SaidLine = heard
        .recv(Duration::from_secs(25))
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        (line.by, line.ask.as_deref(), line.answers.as_deref()),
        (LineBy::Skill, Some("d-1-s1"), Some("line-9"))
    );
    let outcome: RobotOutcome = outcomes
        .recv(Duration::from_secs(30))
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        (
            outcome.ask.as_str(),
            outcome.cause.as_deref(),
            outcome.who,
            outcome.what.as_str()
        ),
        ("d-1-s1", Some("d-1"), Actor::Voice, "say")
    );
    assert_eq!((outcome.outcome, outcome.why.as_deref()), (Went::Did, None));
    assert!(outcome.check().is_ok());
    // Words whose time to start is past when their turn comes are not said: `dropped`, `expired`.
    let late = minds_words("d-2", minds_claim("skill", 10_000_000), 0);
    assert!(
        mind.goal("d-2-s1", &late, Duration::from_secs(3))
            .unwrap()
            .is_ok()
    );
    let outcome: RobotOutcome = outcomes
        .recv(Duration::from_secs(25))
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        (
            outcome.ask.as_str(),
            outcome.outcome,
            outcome.why.as_deref()
        ),
        ("d-2-s1", Went::Dropped, Some("expired"))
    );
    // A claim on another clock is refused at the door, which tells that end (contract 0.336).
    let mut other = minds_words("d-3", minds_claim("skill", 10_000_000), 3_000_000);
    other["claim"]["clock_id"] = json!("pai-sim-scene");
    assert_eq!(
        mind.goal("d-3-s1", &other, Duration::from_secs(3)).unwrap(),
        Err("claim_other_clock".to_owned())
    );
    let end = outcomes.recv(Duration::from_secs(5)).unwrap().unwrap();
    let end: RobotOutcome = end.parse().unwrap();
    assert_eq!(
        (end.ask.as_str(), end.outcome, end.why.as_deref()),
        ("d-3-s1", Went::Dropped, Some("claim_other_clock"))
    );
    // Today's say, with neither a cause nor a claim, is said as before and tells no outcome.
    let today = json!({"skill": "mind", "text": "Hi.", "exact": true});
    assert!(
        mind.goal("c-1", &today, Duration::from_secs(3))
            .unwrap()
            .is_ok()
    );
    assert!(mind.result(Duration::from_secs(10)).unwrap().is_some());
    assert!(outcomes.recv(Duration::from_millis(500)).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A line tells that it begins as its first word sounds, to its asker and on `act/progress`, as `pai-speak` does: a skill moves
/// and lights then. One that is never begun tells none.
#[test]
fn a_line_tells_that_it_begins_and_one_never_begun_doesnt() {
    let (dir, bus, mut skills) = door("begins");
    let mut acts = bus
        .subscribe_typed(ActProgress::TOPIC, "t", ActProgress::TYPE)
        .unwrap();
    let mut next = || -> ActProgress {
        let told = acts.recv(Duration::from_secs(25)).unwrap().unwrap();
        told.parse().unwrap()
    };
    let asked = minds_words("fits-1", minds_claim("skill", 25_000_000), 20_000_000);
    first_goal(&mut skills, "skill-1", &asked).unwrap();
    let began = next();
    assert_eq!(began.status, pai_msgs::ActStatus::Started);
    assert_eq!(
        (
            began.id.as_str(),
            began.cause.as_deref(),
            began.what.as_str()
        ),
        ("skill-1", Some("fits-1"), "say")
    );
    let told = skills.feedback(Duration::from_secs(5)).unwrap().unwrap();
    assert_eq!(told.body["event"], "begun");
    assert_eq!(told.body["at_us"], began.at_us);
    let end = next();
    assert_eq!(
        (end.id.as_str(), end.status),
        ("skill-1", pai_msgs::ActStatus::Done)
    );
    assert!(end.at_us >= began.at_us);
    let late = minds_words("fits-2", minds_claim("skill", 10_000_000), 0);
    first_goal(&mut skills, "skill-2", &late).unwrap();
    let end = next();
    assert_eq!(
        (end.id.as_str(), end.status, end.began),
        ("skill-2", pai_msgs::ActStatus::Stopped, false)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The mind's own line is never said over a person: it begins once nobody is heard, or not at all
/// when its time to start is over by then. Its answer to a line doesn't wait for the room.
#[test]
fn the_minds_own_line_waits_while_someone_talks() {
    let (dir, bus, mut mind) = door("waits");
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let mut heard = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut world = bus
        .publisher("world/state", pai_bus::Kind::Latest, "world")
        .unwrap();
    let mut talking = |talks: bool| {
        world
            .publish_json(pai_bus::monotonic_us(), &json!({"someone_talking": talks}))
            .unwrap();
    };
    let mut ask = |id: &str, within_us: u64, answers: Option<&str>| {
        let mut asked = minds_words("d-1", minds_claim("skill", 25_000_000), within_us);
        asked["expires_in_ms"] = json!(25_000);
        asked["answers_line"] = json!(answers);
        assert!(first_goal(&mut mind, id, &asked).is_ok());
    };
    let mut ended = || -> (String, Went, Option<String>) {
        let outcome: RobotOutcome = outcomes
            .recv(Duration::from_secs(25))
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        (outcome.ask, outcome.outcome, outcome.why)
    };
    talking(true);
    ask("d-1-s1", 20_000_000, None);
    assert!(heard.recv(Duration::from_millis(500)).unwrap().is_none());
    ask("d-1-s2", 20_000_000, Some("line-9"));
    assert_eq!(ended(), ("d-1-s2".into(), Went::Did, None));
    talking(false);
    assert_eq!(ended(), ("d-1-s1".into(), Went::Did, None));
    talking(true);
    ask("d-1-s3", 300_000, None);
    let expired = Some("expired".to_owned());
    assert_eq!(ended(), ("d-1-s3".into(), Went::Dropped, expired));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A skill's line is never said over somebody's, as the real voice has it; a warning is, at once (27 Dec).
#[test]
fn a_skills_line_waits_for_whoever_says_one() {
    let (dir, bus, mut act) = door("skill-waits");
    let mut heard = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "t")
        .unwrap();
    let mut turn = |state, words| {
        let now = pai_bus::monotonic_us();
        let turn = HearingTurn {
            line: "l-1".into(),
            state,
            since_us: now,
            request: None,
            words,
            began_after: false,
        };
        turns.publish_json(now, &turn).unwrap();
    };
    // Said again for as long as they speak, as the real voice says it.
    let line = json!({"skill": "stuffy-air", "text": "Stuffy.", "exact": true, "cause": "s-1",
        "claim": minds_claim("skill", 25_000_000), "expires_in_ms": 25_000});
    turn(TurnState::Speaking, None);
    assert!(first_goal(&mut act, "s-1", &line).is_ok());
    for _ in 0..10 {
        turn(TurnState::Speaking, None);
        assert!(heard.recv(Duration::from_millis(50)).unwrap().is_none());
    }
    let mut smoke = line.clone();
    smoke["text"] = json!("Smoke.");
    smoke[ActRequest::WARNS] = json!(true);
    assert!(first_goal(&mut act, "s-2", &smoke).is_ok());
    let said = heard.recv(Duration::from_secs(5)).unwrap().unwrap();
    assert_eq!(said.parse::<SaidLine>().unwrap().text, "Smoke.");
    // A cough or a noise in the end keeps back nothing.
    turn(TurnState::Ended, Some(false));
    assert!(heard.recv(Duration::from_secs(10)).unwrap().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a person asked to be told of, as a reminder that is due, starts in a pause of the talk and
/// not in the middle of their words.
/// So does the same as a talk of one piece (0.209), and past its time it never begins.
#[test]
fn what_a_person_asked_to_be_told_starts_in_a_pause_of_the_talk() {
    starts_in_a_pause("due", false);
    starts_in_a_pause("due-talk", true);
}

fn starts_in_a_pause(name: &str, talk: bool) {
    let (dir, bus, mut mind) = door(name);
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    // Told as its words begin; its outcome comes seconds later, once they are said.
    // A talk's line comes at its end, and the phrase of its first word as it begins.
    let mut begun = if talk {
        bus.subscribe_typed(VoicePhrase::TOPIC, "t", VoicePhrase::TYPE)
    } else {
        bus.subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
    }
    .unwrap();
    let latest = |topic| bus.publisher(topic, pai_bus::Kind::Latest, "t").unwrap();
    let (mut world, mut eyes) = (latest("world/state"), latest("humans/faces/tracked"));
    let mut speaks = |speaking: bool| {
        // As the eyes say it: with a shape of the test's own, the stand-in spoke over the person
        // in every scene and passed here.
        let faces = pai_msgs::Faces {
            faces: vec![pai_msgs::Face {
                id: "f1".into(),
                xmin: 0.3,
                ymin: 0.2,
                xmax: 0.7,
                ymax: 0.8,
                confidence: 0.99,
                yaw: None,
                facing: Some(true),
                pitch: None,
                looking: None,
                speaking: Some(pai_msgs::Speaking {
                    state: if speaking {
                        pai_msgs::SpeakingState::Yes
                    } else {
                        pai_msgs::SpeakingState::No
                    },
                    score: 0.0,
                    from: None,
                    lips: None,
                }),
                follows: None,
            }],
        };
        eyes.publish_json(pai_bus::monotonic_us(), &faces).unwrap();
    };
    world
        .publish_json(pai_bus::monotonic_us(), &json!({"someone_talking": true}))
        .unwrap();
    speaks(true);
    let mut asked = minds_words("d-1", minds_claim("person", 25_000_000), 20_000_000);
    asked["expires_in_ms"] = json!(25_000);
    if talk {
        let piece = |id: &str, begins_in_us: u64| {
            json!({"talk": id, "n": 1, "text": "Hm.", "ended": "whole",
                "marks": [{"id": "m1", "at": 0}], "cause": "d-1",
                "start_before_us": pai_bus::monotonic_us() + begins_in_us,
                "claim": minds_claim("person", 25_000_000)})
        };
        first_goal(&mut mind, "d-0-s1", &piece("d-0-s1", 200_000)).unwrap();
        let late: RobotOutcome = (outcomes.recv(Duration::from_secs(5)).unwrap().unwrap())
            .parse()
            .unwrap();
        assert_eq!(
            (late.why.as_deref(), late.heard),
            (Some("expired"), Some(0))
        );
        asked = piece("d-1-s1", 20_000_000);
    }
    assert!(first_goal(&mut mind, "d-1-s1", &asked).is_ok());
    assert!(begun.recv(Duration::from_secs(1)).unwrap().is_none());
    speaks(false);
    assert!(begun.recv(Duration::from_secs(25)).unwrap().is_some());
    let outcome: RobotOutcome = (outcomes.recv(Duration::from_secs(25)).unwrap().unwrap())
        .parse()
        .unwrap();
    assert_eq!(
        (outcome.ask.as_str(), outcome.outcome),
        ("d-1-s1", Went::Did)
    );
    assert_eq!(outcome.heard, talk.then_some(3));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The mind asks on the host's clock while the stand-in voice speaks on a scene's (contract 0.12).
/// A scene's wall clock set an hour ahead (`pai-sim scene-clock --at`) left the mind's say judged
/// stale and dropped unseen, so the moment read `quiet: late` (Bench M2 (b), scenes 5 and 7 at
/// `1acbb2edeb`). The goal is taken on the host's clock, and the line is said on the scene's.
#[test]
fn the_minds_say_on_the_hosts_clock_is_taken_while_the_voice_speaks_on_a_scenes() {
    let dir = crate::test_root().join(format!("lsa-clock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let host = Bus::new(dir.join("b")).unwrap();
    let hour_us = 3_600_000_000;
    let now = host.now();
    let clock = crate::scene::Clock::create(
        &dir.join("scene-clock"),
        now.monotonic_us + hour_us,
        now.unix_ms + hour_us / 1_000,
    )
    .unwrap();
    let scene = clock.bus(&dir.join("b")).unwrap();
    let lines = Arc::new(Mutex::new(
        scene
            .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
            .unwrap(),
    ));
    let state = super::super::standing(&scene, false, None, false).unwrap();
    {
        let (asks, scene) = (Bus::new(dir.join("b")).unwrap(), scene.clone());
        thread::spawn(move || serve(&asks, &scene, lines, state, None));
    }
    let mut heard = scene
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut mind = (0..100)
        .find_map(|_| {
            pai_bus::action::Client::new_private(&host, NAME, TYPE, "mind")
                .ok()
                .or_else(|| {
                    thread::sleep(Duration::from_millis(20));
                    None
                })
        })
        .unwrap();
    // Its start window and the wait for it are wide, for a busy machine (21 Dec): what it tests
    // is the two clocks, not how soon.
    let mut asked = minds_words("d-9", minds_claim("skill", 25_000_000), 20_000_000);
    // Its own expiry too, which `speak` judges from the take whatever the start window allows
    // (Reviewer 4 on #12195).
    asked["expires_in_ms"] = json!(25_000);
    let goal = first_goal(&mut mind, "d-9-s1", &asked);
    assert!(goal.is_ok(), "{goal:?}");
    let line: SaidLine = heard
        .recv(Duration::from_secs(25))
        .unwrap()
        .expect("said on the scene's clock")
        .parse()
        .unwrap();
    assert_eq!(line.ask.as_deref(), Some("d-9-s1"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A talk comes in pieces and is said once, with what was heard on its one outcome.
#[test]
fn a_talk_in_pieces_is_said_whole_and_ends_with_one_outcome() {
    let (root, bus, mut mind) = door("talk");
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let wait = Duration::from_secs(10);
    let first = json!({"talk": "t-1", "n": 1, "text": "Hi", "answers_line": "h-1",
        "cause": "h-1", "claim": minds_claim("person", 20_000_000)});
    first_goal(&mut mind, "t-1-1", &first).unwrap();
    let mut more = |id: &str, body: Value| mind.goal(id, &body, wait).unwrap();
    let gap = more("t-1-3", json!({"talk": "t-1", "n": 3, "text": "?"}));
    assert_eq!(gap.unwrap_err(), "piece_missing");
    more(
        "t-1-2",
        json!({"talk": "t-1", "n": 2, "text": " you.", "ended": "whole"}),
    )
    .unwrap();

    let line: SaidLine = lines.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!(line.text, "Hi you.");
    assert_eq!(line.ask.as_deref(), Some("t-1-1"));
    assert_eq!(line.answers.as_deref(), Some("h-1"));
    let told: RobotOutcome = outcomes.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!((told.ask.as_str(), told.outcome), ("t-1-1", Went::Did));
    assert_eq!(told.heard, Some(6));
    assert!(outcomes.recv(Duration::from_millis(200)).unwrap().is_none());
    // Over: more of it is refused.
    let late = more("t-1-4", json!({"talk": "t-1", "n": 3, "text": " Bye."}));
    assert_eq!(late.unwrap_err(), "cut");
    let _ = std::fs::remove_dir_all(root);
}

/// What somebody spoke over is told on `voice/line` only once their own line is over, with that time.
#[test]
fn a_line_spoken_over_is_told_once_theirs_is_over() {
    let (root, bus, _mind) = door("over");
    let mut heard = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let publisher = bus.publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice");
    let voices = Voices {
        lines: Arc::new(Mutex::new(publisher.unwrap())),
        state: super::super::standing(&bus, false, None, false).unwrap(),
        bus: bus.clone(),
        phonon: None,
        talks: Arc::new(talk_topics(&bus).unwrap()),
        answer: Arc::default(),
        begun: mpsc::channel().0,
    };
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let cut_us = bus.now().monotonic_us;
    let mut turn = |state, since_us| {
        let turn = HearingTurn {
            line: "h-5".into(),
            state,
            since_us,
            request: None,
            words: None,
            began_after: false,
        };
        turns.publish_json(bus.now().monotonic_us, &turn).unwrap();
    };
    // An older line's end is none of it.
    turn(TurnState::Ended, cut_us - 1);
    let line: SaidLine = serde_json::from_value(json!({"text": "Once upon", "by": "lamp",
        "source": "reply", "cut": true}))
    .unwrap();
    told_once_they_are_done(&voices, line, cut_us);
    turn(TurnState::Speaking, cut_us + 1);
    assert!(heard.recv(Duration::from_millis(300)).unwrap().is_none());
    let over_us = bus.now().monotonic_us;
    turn(TurnState::Ended, over_us);
    let told = heard.recv(Duration::from_secs(10)).unwrap().unwrap();
    assert!(told.header.at_us >= over_us);
    assert!(told.parse::<SaidLine>().unwrap().cut);
    let _ = std::fs::remove_dir_all(root);
}

/// A talk stopped before its last piece is never said.
#[test]
fn a_talk_cancelled_half_written_is_not_said() {
    let (root, bus, mut mind) = door("talk-cut");
    let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let wait = Duration::from_secs(10);
    let first = json!({"talk": "t-2", "n": 1, "text": "Well,", "answers_line": "h-2",
        "cause": "h-2", "claim": minds_claim("person", 20_000_000)});
    let goal = first_goal(&mut mind, "t-2-1", &first).unwrap();
    mind.cancel("stop", &goal, wait).unwrap();
    let told: RobotOutcome = outcomes.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!((told.outcome, told.heard), (Went::Dropped, Some(0)));
    let _ = std::fs::remove_dir_all(root);
}

/// A remark answers no line: its reply names none, and its phrases go under its own name.
#[test]
fn a_talk_that_answers_no_line_is_a_remark() {
    let (root, bus, mut mind) = door("remark");
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let mut phrases = bus
        .subscribe_typed(VoicePhrase::TOPIC, "test", VoicePhrase::TYPE)
        .unwrap();
    let wait = Duration::from_secs(10);
    let talk = json!({"talk": "t-3", "n": 1, "text": "Hm.", "ended": "whole", "cause": "d-3",
        "marks": [{"id": "m1", "at": 0}], "claim": minds_claim("skill", 20_000_000)});
    first_goal(&mut mind, "t-3-1", &talk).unwrap();
    let phrase: VoicePhrase = phrases.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!(phrase.of, "t-3");
    let line: SaidLine = lines.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!((line.text.as_str(), line.answers), ("Hm.", None));
    let _ = std::fs::remove_dir_all(root);
}

/// "Hi!" and a wiggle, as the mind asks for a remark: a line said as written. Its marked phrase is told under its own ask as that word
/// begins, and then how it ended, as `pai-speak` has it (`Ask::speech`): `pai-act` plays the wiggle by it. Without a mark nothing is told.
#[test]
fn a_mark_in_a_line_said_as_written_is_told_at_its_word() {
    let (root, bus, mut mind) = door("marked-line");
    let mut phrases = bus
        .subscribe_typed(VoicePhrase::TOPIC, "test", VoicePhrase::TYPE)
        .unwrap();
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let wait = Duration::from_secs(10);
    let plain = minds_words("d-3", minds_claim("skill", 20_000_000), 8_000_000);
    first_goal(&mut mind, "d-3-s1", &plain).unwrap();
    assert!(lines.recv(wait).unwrap().is_some());
    let mut marked = minds_words("d-4", minds_claim("skill", 20_000_000), 8_000_000);
    marked["marks"] = json!([{"id": "d-4-s1-m1", "at": 8}]);
    first_goal(&mut mind, "d-4-s1", &marked).unwrap();
    let mut told = || -> VoicePhrase { phrases.recv(wait).unwrap().unwrap().parse().unwrap() };
    let (its, over) = (told(), told());
    assert_eq!(
        (its.of.as_str(), its.mark.as_deref(), its.ended),
        ("d-4-s1", Some("d-4-s1-m1"), None)
    );
    assert_eq!(
        (over.of.as_str(), over.mark, over.ended),
        ("d-4-s1", None, Some(pai_msgs::PhrasesEnd::Done))
    );
    assert!(its.at_us < over.at_us);
    let _ = std::fs::remove_dir_all(root);
}

/// `voice/now` names a line from its settled verdict until its talk ends.
#[test]
fn the_line_answered_is_told_from_its_verdict_to_its_talks_end() {
    let (root, bus, mut mind) = door("now");
    let mut told = bus
        .subscribe_typed(VoiceNow::TOPIC, "test", VoiceNow::TYPE)
        .unwrap();
    let mut call = bus
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let mut until = |answers: Option<&str>| {
        let by = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < by, "never {answers:?}");
            if let Some(now) = told.recv(Duration::from_millis(200)).unwrap()
                && now.parse::<VoiceNow>().unwrap().answers.as_deref() == answers
            {
                return;
            }
        }
    };
    until(None);
    let verdict = json!({"line": "h-4", "called": {"open": true, "why": "name"}, "waited_ms": 9,
        "at_us": 9, "settled": true});
    call.publish_json(bus.now().monotonic_us, &verdict).unwrap();
    until(Some("h-4"));
    let talk = json!({"talk": "t-4", "n": 1, "text": "Yes.", "ended": "whole",
        "answers_line": "h-4", "cause": "d-4"});
    first_goal(&mut mind, "t-4-1", &talk).unwrap();
    until(None);
    let _ = std::fs::remove_dir_all(root);
}

/// A line said to the lamp ends what is due and hasn't begun, and none is taken until that line has its answer: the two
/// orders of `pai-speak`'s `what_is_owed_never_goes_before_an_answer_whichever_comes_first`.
#[test]
fn what_is_due_never_goes_before_an_answer() {
    let (root, bus, mut mind) = door("owed");
    let wait = Duration::from_secs(10);
    let mut acts = bus
        .subscribe_typed(ActProgress::TOPIC, "test", ActProgress::TYPE)
        .unwrap();
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let mut told = bus
        .subscribe_typed(VoiceNow::TOPIC, "test", VoiceNow::TYPE)
        .unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let mut call = bus
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let due = |talk: &str| {
        json!({"talk": talk, "n": 1, "text": "Your call is due.", "ended": "whole", "answers": false,
            "cause": "due-1", "claim": minds_claim("person", 20_000_000)})
    };
    let now_us = || bus.now().monotonic_us;
    let turn = json!({"line": "h-6", "state": "speaking", "since_us": now_us()});
    turns.publish_json(now_us(), &turn).unwrap();
    first_goal(&mut mind, "due-a", &due("t-6")).unwrap();
    let verdict = json!({"line": "h-6", "called": {"open": true, "why": "name"}, "waited_ms": 9,
        "at_us": 9, "settled": true});
    call.publish_json(now_us(), &verdict).unwrap();
    let told_end = acts.recv(wait).unwrap().unwrap();
    let end = told_end.parse::<ActProgress>().unwrap().end().unwrap();
    assert_eq!((end.ask.as_str(), end.outcome), ("due-a", Went::Dropped));
    assert_eq!(
        (end.why.as_deref(), end.by.as_deref()),
        (Some(INTERRUPTED), Some("person"))
    );
    while !(told
        .recv(wait)
        .unwrap()
        .unwrap()
        .parse::<VoiceNow>()
        .unwrap())
    .owed
    {}
    let again = mind.goal("due-b", &due("t-7"), wait).unwrap();
    assert_eq!(again.unwrap_err(), VoiceNow::ANSWER_FIRST);
    let answer = json!({"talk": "t-8", "n": 1, "text": "Yes, it is.", "ended": "whole",
        "answers_line": "h-6", "cause": "d-6"});
    mind.goal("ans", &answer, wait).unwrap().unwrap();
    let line: SaidLine = lines.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!(line.text, "Yes, it is.");
    let _ = std::fs::remove_dir_all(root);
}

/// "Careful, the curtain!", as the mind asks for it: at `skill`, and it answers nobody. It is said at once, though people talk, an
/// answer is owed and what a person asked to be told of waits: `pai-speak`'s `Desk::may` and `Desk::quiet`. A remark isn't.
#[test]
fn the_minds_warning_waits_for_nobody() {
    let wait = Duration::from_secs(10);
    for warns in [true, false] {
        let (root, bus, mut mind) = door(if warns { "warns" } else { "remarks" });
        let mut lines = bus
            .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
            .unwrap();
        let mut world = bus
            .publisher("world/state", pai_bus::Kind::Latest, "world")
            .unwrap();
        world
            .publish_json(pai_bus::monotonic_us(), &json!({"someone_talking": true}))
            .unwrap();
        let mut asks = |id: &str, more: &[(&str, Value)]| {
            let mut body = minds_words("d-1", minds_claim("skill", 20_000_000), 8_000_000);
            body["answers"] = json!(false);
            for (what, value) in more {
                body[*what] = value.clone();
            }
            first_goal(&mut mind, id, &body)
        };
        let the_warning = [
            ("text", json!("Careful, the curtain!")),
            (ActRequest::WARNS, json!(warns)),
        ];
        // They talk.
        assert!(asks("d-1-s1", &the_warning).is_ok());
        let said = lines.recv(Duration::from_millis(1_500)).unwrap();
        assert_eq!(said.is_some(), warns, "while they talk");
        // What a person asked to be told of waits for them, at a higher rank.
        let due = [
            ("text", json!("Your train leaves.")),
            ("claim", minds_claim("person", 20_000_000)),
        ];
        assert!(asks("due-1", &due).is_ok());
        let answered = asks("d-1-s2", &the_warning);
        assert_eq!(answered.is_ok(), warns, "{answered:?}");
        // An answer is owed.
        let mut told = bus
            .subscribe_typed(VoiceNow::TOPIC, "test", VoiceNow::TYPE)
            .unwrap();
        let now_us = || bus.now().monotonic_us;
        let verdict = json!({"line": "h-6", "called": {"open": true, "why": "name"}, "waited_ms": 9,
            "at_us": 9, "settled": true});
        bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap()
            .publish_json(now_us(), &verdict)
            .unwrap();
        while !(told.recv(wait).unwrap().unwrap())
            .parse::<VoiceNow>()
            .unwrap()
            .owed
        {}
        let answered = asks("d-1-s3", &the_warning);
        if warns {
            assert!(answered.is_ok(), "{answered:?}");
        } else {
            assert_eq!(answered.unwrap_err(), VoiceNow::ANSWER_FIRST);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A stop ends a talk whose words are still being written, though nothing sounds: `pai-speak`'s `Desk::stop`. What is asked
/// after it is said. Beginning to speak is no stop.
#[test]
fn a_stop_ends_what_was_asked_before_it_and_had_not_begun() {
    let (root, bus, mut mind, voice) = door_and_voice("stopped");
    let wait = Duration::from_secs(10);
    let mut acts = bus
        .subscribe_typed(ActProgress::TOPIC, "test", ActProgress::TYPE)
        .unwrap();
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    let first = json!({"talk": "t-1", "n": 1, "text": "Just a look.", "answers_line": "h-1", "cause": "d-1",
        "claim": minds_claim("skill", 20_000_000)});
    first_goal(&mut mind, "say-1", &first).unwrap();
    assert!(!locked(&voice).stop(true));
    let more = json!({"talk": "t-1", "n": 2, "text": " It is"});
    mind.goal("say-1b", &more, wait).unwrap().unwrap();
    assert!(!locked(&voice).stop(false));
    let end = loop {
        let told = acts.recv(wait).unwrap().expect("its end is told");
        if let Some(end) = told.parse::<ActProgress>().unwrap().end() {
            break end;
        }
    };
    assert_eq!((end.ask.as_str(), end.outcome), ("say-1", Went::Dropped));
    assert_eq!(
        (end.why.as_deref(), end.by.as_deref()),
        (Some(INTERRUPTED), Some("person"))
    );
    let next = json!({"talk": "t-2", "n": 1, "text": "Hello.", "ended": "whole", "answers_line": "h-2", "cause": "d-2",
        "claim": minds_claim("skill", 20_000_000)});
    mind.goal("say-2", &next, wait).unwrap().unwrap();
    let line: SaidLine = lines.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!(line.text, "Hello.");
    let _ = std::fs::remove_dir_all(root);
}

/// Under a mute a talk ends as `pai-speak` ends it, though its asker takes it back in the same moment: `shut`, by the person who
/// asked for less, begun or not. What is asked after it, or was on its way, never begins, and is theirs too. What rings on a sleeping lamp is said.
#[test]
fn a_mute_ends_a_talk_by_the_person_and_lets_none_begin() {
    let (root, bus, mut mind, voice) = door_and_voice("muted");
    let wait = Duration::from_secs(10);
    let mut acts = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let mut gate = bus
        .publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate")
        .unwrap();
    let mut says = |may: pai_msgs::MaySay, asked: bool| {
        let now = bus.now().monotonic_us;
        let ends_before_us = asked.then_some(now);
        let may = GateMaySay {
            may,
            ends_before_us,
        };
        gate.publish_json(now, &may).unwrap();
    };
    let talk = |n: u32, text: &str, ended: Option<&str>| {
        json!({"talk": format!("t-{n}"), "n": 1, "text": text, "ended": ended, "answers_line": format!("h-{n}"),
            "cause": format!("d-{n}"), "claim": minds_claim("skill", 20_000_000)})
    };
    let mut end = || {
        let told: RobotOutcome = acts.recv(wait).unwrap().unwrap().parse().unwrap();
        (told.ask, told.outcome, told.why, told.by)
    };
    let shut = |ask: &str, went: Went, by: &str| {
        (
            ask.to_owned(),
            went,
            Some(SHUT.to_owned()),
            Some(by.to_owned()),
        )
    };

    // Its turn had come, and no word of it: the ten of `made-mutes`.
    let goal = first_goal(&mut mind, "say-1", &talk(1, "Just a", None)).unwrap();
    says(pai_msgs::MaySay::Nothing, true);
    let _ = mind.cancel("say-1-back", &goal, wait);
    assert_eq!(end(), shut("say-1", Went::Dropped, "person"));

    let after = talk(2, "Hello.", Some("whole"));
    mind.goal("say-2", &after, wait).unwrap().unwrap();
    assert_eq!(end(), shut("say-2", Went::Dropped, PERSON));
    // An act's words and its sound wait for no turn, and begin as little (Results on #13006).
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "test", SaidLine::TYPE)
        .unwrap();
    for (id, what) in [
        ("act-1", json!({"text": "Prr."})),
        ("act-2", json!({"sound": "hm"})),
    ] {
        let mut body = json!({"act": true, "exact": true, "cause": "d-2", "claim": minds_claim("skill", 20_000_000)});
        body.as_object_mut()
            .unwrap()
            .extend(what.as_object().unwrap().clone());
        mind.goal(id, &body, wait).unwrap().unwrap();
        assert_eq!(end(), shut(id, Went::Dropped, PERSON));
    }
    // In a fault nobody asked for quiet.
    says(pai_msgs::MaySay::Nothing, false);
    thread::sleep(Duration::from_millis(200));
    let fault = talk(5, "Hello.", Some("whole"));
    mind.goal("say-5", &fault, wait).unwrap().unwrap();
    assert_eq!(end(), shut("say-5", Went::Dropped, "pai-gate"));
    assert!(lines.recv(Duration::from_millis(100)).unwrap().is_none());

    says(pai_msgs::MaySay::All, false);
    thread::sleep(Duration::from_millis(200));
    let long = "One two three four five six seven eight nine ten. ".repeat(8);
    let story = talk(3, &long, Some("whole"));
    mind.goal("say-3", &story, wait).unwrap().unwrap();
    let begun = Instant::now();
    while locked(&voice).now.state != pai_msgs::Voice::Speaking {
        assert!(begun.elapsed() < wait, "never begun");
        thread::sleep(Duration::from_millis(5));
    }
    says(pai_msgs::MaySay::Set, true);
    assert_eq!(end(), shut("say-3", Went::Cut, "person"));

    let rings = json!({"text": "Your tea timer is done.", "exact": true, "rings": true, "cause": "d-4",
        "claim": minds_claim("skill", 20_000_000)});
    mind.goal("say-4", &rings, wait).unwrap().unwrap();
    let rang = end();
    assert_eq!((rang.0.as_str(), rang.1), ("say-4", Went::Did));

    // On the phone it rings and says nothing, and its end says that no word was heard.
    let alone = json!({"rings": true, "ring": "timer", "answers": false, "cause": "d-5",
        "claim": minds_claim("skill", 20_000_000)});
    mind.goal("say-7", &alone, wait).unwrap().unwrap();
    let rang: RobotOutcome = acts.recv(wait).unwrap().unwrap().parse().unwrap();
    assert_eq!(
        (rang.ask.as_str(), rang.outcome, rang.heard),
        ("say-7", Went::Did, Some(0))
    );
    let _ = std::fs::remove_dir_all(root);
}

/// Words the mind takes back for a stop, a hand's too, a "wait" or a newer line said to the lamp are ended by whoever said that, begun or
/// not, as `pai-speak` ends them; for a line that was for somebody else it is the mind's own.
#[test]
fn words_taken_back_for_what_a_person_said_end_by_the_person() {
    let (root, bus, mut mind, voice) = door_and_voice("taken");
    let wait = Duration::from_secs(10);
    let mut acts = pai_ipc::act_ends::ends(&bus, "test").unwrap();
    let mut call = bus
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let mut gate = bus
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
        .unwrap();
    let long = "One two three four five six seven eight nine ten. ".repeat(8);
    for (n, (kind, open, settled, end)) in [
        (Some("pause"), false, true, (INTERRUPTED, PERSON)),
        (Some("stop"), false, false, (INTERRUPTED, PERSON)),
        (Some("touch"), false, false, (INTERRUPTED, PERSON)),
        (None, true, true, (INTERRUPTED, PERSON)),
        (None, false, true, ("cancelled", "pai-mind")),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("say-{n}");
        let story = json!({"talk": format!("t-{n}"), "n": 1, "text": long, "ended": "whole", "answers_line": format!("h-{n}"),
            "cause": format!("d-{n}"), "claim": minds_claim("skill", 20_000_000)});
        let goal = first_goal(&mut mind, &id, &story).unwrap();
        let begun = Instant::now();
        while locked(&voice).now.state != pai_msgs::Voice::Speaking {
            assert!(begun.elapsed() < wait, "never begun");
            thread::sleep(Duration::from_millis(5));
        }
        let now = bus.now().monotonic_us;
        let why = open.then_some("name");
        let verdict = json!({"line": format!("l-{n}"), "called": {"open": open, "why": why}, "waited_ms": 0,
            "at_us": now, "kind": kind, "settled": settled, "ended_us": settled.then_some(now)});
        if kind == Some("touch") {
            let stop = GateStop {
                id: "touch-1".into(),
                by: pai_msgs::StopBy::Touch,
                at_us: now,
                said_us: None,
            };
            gate.publish_json(now, &stop.asks()).unwrap();
        } else {
            call.publish_json(now, &verdict).unwrap();
        }
        let _ = mind.cancel(&format!("{id}-stop"), &goal, wait);
        let told: RobotOutcome = acts.recv(wait).unwrap().unwrap().parse().unwrap();
        assert_eq!((told.ask.as_str(), told.outcome), (id.as_str(), Went::Cut));
        let said = (told.why.as_deref(), told.by.as_deref());
        assert_eq!(said, (Some(end.0), Some(end.1)), "{kind:?} {open}");
        while locked(&voice).now.state == pai_msgs::Voice::Speaking {
            thread::sleep(Duration::from_millis(5));
        }
    }
    let _ = std::fs::remove_dir_all(root);
}

/// An act's own sound (contract 0.256) is said now, or not at all: told in its words without the tags, left out
/// while somebody talks, and over the moment it is cancelled.
#[test]
fn an_acts_sound_is_said_now_or_not_at_all() {
    let (dir, bus, mut act) = door("act");
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut ends = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let mut end = || -> (String, Went, Option<String>) {
        let end = ends.recv(Duration::from_secs(25)).unwrap().unwrap();
        let end: RobotOutcome = end.parse().unwrap();
        (end.ask, end.outcome, end.why)
    };
    let sound = |text: &str| {
        let claim = minds_claim("skill", 10_000_000);
        json!({"skill": "act", "text": text, "exact": true, "act": true, "cause": "a1", "claim": claim})
    };
    let long = format!("[sleepy, soft] {}", "Mrrrow? ".repeat(20));
    let goal = first_goal(&mut act, "s1", &sound(&long)).unwrap();
    let line = lines.recv(Duration::from_secs(25)).unwrap().unwrap();
    let line: SaidLine = line.parse().unwrap();
    assert_eq!(
        (line.text.as_str(), line.by),
        (long[15..].trim(), LineBy::Lamp)
    );
    // Another one's moment is over while this one is heard.
    let wait = Duration::from_secs(3);
    assert!(act.goal("s2", &sound("Prr."), wait).unwrap().is_ok());
    assert_eq!(end(), ("s2".into(), Went::Dropped, Some("speaking".into())));
    act.cancel("stop", &goal, wait).unwrap();
    let (ask, went, _) = end();
    assert_eq!((ask.as_str(), went), ("s1", Went::Cut));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lamp's own sound (contract 0.304) is made and told as done, with no words: refused here as
/// `no_text`, no hand ever heard its "hm" on the virtual lamp. It is no speech, and it can be cut.
#[test]
fn its_own_sound_is_made_and_is_no_speech() {
    let (dir, bus, mut act, voice) = door_and_voice("own");
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut ends = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let mut end = || -> (String, Went) {
        let end = ends.recv(Duration::from_secs(25)).unwrap().unwrap();
        let end: RobotOutcome = end.parse().unwrap();
        (end.ask, end.outcome)
    };
    let sound = |what: &str| {
        let claim = minds_claim("skill", 10_000_000);
        json!({"skill": "act", "sound": what, "act": true, "cause": "a1", "claim": claim})
    };
    first_goal(&mut act, "h1", &sound("hm")).unwrap();
    assert_eq!(end(), ("h1".into(), Went::Did));
    let breath = first_goal(&mut act, "h2", &sound("breath")).unwrap();
    let asked = Instant::now();
    while locked(&voice).saying.is_empty() {
        assert!(asked.elapsed() < Duration::from_secs(1), "never begun");
        thread::sleep(Duration::from_millis(2));
    }
    act.cancel("stop", &breath, Duration::from_secs(3)).unwrap();
    assert_eq!(end(), ("h2".into(), Went::Cut));
    let other = first_goal(&mut act, "h3", &sound("moo"));
    assert_eq!(other, Err("no_text".into()));
    assert!(lines.recv(Duration::from_millis(200)).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recording is played by its file and told as no line of the lamp's; one that isn't there is refused at once.
#[test]
fn a_recording_is_played_by_its_file() {
    let (dir, bus, mut act) = door("file");
    let mut lines = bus
        .subscribe_typed(SaidLine::TOPIC, "t", SaidLine::TYPE)
        .unwrap();
    let mut ends = pai_ipc::act_ends::ends(&bus, "t").unwrap();
    let recording = |file: &std::path::Path| {
        let claim = minds_claim("skill", 10_000_000);
        json!({"skill": "wifi", "file": file, "cause": "a1", "claim": claim, "expires_in_ms": 9_000})
    };
    let file = dir.join("lost.wav");
    let missing = first_goal(&mut act, "r1", &recording(&file));
    assert_eq!(missing, Err("not_played".into()));
    // Nothing a player can play: over at once, or after the silent wait.
    std::fs::write(&file, "no sound").unwrap();
    assert!(first_goal(&mut act, "r2", &recording(&file)).is_ok());
    let end = ends.recv(Duration::from_secs(25)).unwrap().unwrap();
    let end: RobotOutcome = end.parse().unwrap();
    assert_eq!((end.ask.as_str(), end.outcome), ("r2", Went::Did));
    assert!(lines.recv(Duration::from_millis(200)).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
