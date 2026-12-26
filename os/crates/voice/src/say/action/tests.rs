use super::*;
use crate::say::{AS_WRITTEN, Says, Ticket};
use pai_bus::{action::Client, service::Caller as Peer};
use pai_msgs::{ActProgress, ActSort, ActStatus, Actor, GateHold, Priority, RobotOutcome, Went};
use std::{fs, path::PathBuf, time::Instant};

const WAIT: Duration = Duration::from_secs(4);
const UNIT: &str = "pai-voice.service";
const MIND: &str = "pai-mind.service";

mod talk;

struct Root(PathBuf);
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    server: Option<Endpoint>,
    client: Client,
    outcomes: pai_bus::Subscriber,
    says: Says,
    bus: Bus,
    phrases: Arc<crate::phrases::Phrases>,
    _root: Root,
}

fn goal() -> Value {
    json!({"skill":"test","text":"Synthetic line.","priority":6,"expires_in_ms":30000})
}

/// [`goal`] as a Brain v3 ask: `cause`, and a claim by `source` at
/// `priority` until `until_us` on this boot's clock.
fn claimed(cause: Option<&str>, source: &str, priority: Priority, until_us: u64) -> Value {
    let mut body = goal();
    body["cause"] = json!(cause);
    body["claim"] = json!({
        "source": source,
        "priority": priority,
        "clock_id": pai_bus::kernel_boot_id().unwrap(),
        "until_us": until_us,
    });
    body
}

/// 20 s from now, within a claim's 30.
fn soon() -> u64 {
    pai_ipc::monotonic_us() + 20_000_000
}

fn until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < deadline, "voice/say timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

impl Fixture {
    fn new() -> Self {
        Self::as_unit(UNIT)
    }

    /// The action with every goal from `unit`, as the kernel would name it.
    fn as_unit(unit: &'static str) -> Self {
        // Keep the bus subscriber socket paths below the Unix path bound.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = PathBuf::from(format!(
            "/tmp/vsay{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let root = Root(path.clone());
        let bus = Bus::new(&path).unwrap();
        let server = Server::bind_private_for_test(
            &bus,
            NAME,
            TYPE,
            crate::bus_out::SOURCE,
            &[Writer::new(unit, "root")],
            Peer {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.into()),
            },
        )
        .unwrap();
        let outcomes = bus
            .subscribe_typed(RobotOutcome::TOPIC, "observer", RobotOutcome::TYPE)
            .unwrap();
        let (says, ask) = Says::by_hand();
        let lines = Lines {
            ask,
            open: Arc::default(),
            recordings: Arc::new(Recordings::none()),
            folders: Arc::new(Folders {
                sounds: path.clone(),
                clips: path,
            }),
            phrases: Arc::default(),
        };
        let phrases = lines.phrases.clone();
        let endpoint = Endpoint::serve(&bus, server, lines).unwrap();
        let client = Client::new_private(&bus, NAME, TYPE, "test").unwrap();
        Self {
            server: Some(endpoint),
            client,
            outcomes,
            says,
            bus,
            phrases,
            _root: root,
        }
    }

    /// `gate/hold` said by `source` with `scopes`, as pai-gate says it.
    fn gate_by(&self, source: &str, scopes: &[&str]) {
        let mut gate = self
            .bus
            .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), source)
            .unwrap();
        let hold = GateHold {
            scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
            why: (!scopes.is_empty()).then(|| "asleep".to_owned()),
            word_us: None,
            told_to_wait: None,
        };
        gate.publish_json(self.bus.now().monotonic_us, &hold)
            .unwrap();
    }

    /// `gate/hold` with `scopes`, said by pai-gate.
    fn gate(&self, scopes: &[&str]) {
        self.gate_by("gate", scopes);
    }

    fn start(&mut self) -> String {
        self.start_with("one", &goal())
    }

    /// `body` asked as the goal `call_id`, taken, and waiting in the queue.
    fn start_with(&mut self, call_id: &str, body: &Value) -> String {
        let waiting = self.says.waiting();
        let id = self.client.goal(call_id, body, WAIT).unwrap().unwrap();
        until(|| {
            self.says.poll(pai_ipc::monotonic_us());
            self.says.waiting() == waiting + 1
        });
        id
    }

    fn take(&mut self) -> Ticket {
        let (turn, priority, ticket, quoted) = self.says.take(pai_ipc::monotonic_us()).unwrap();
        assert_eq!(turn, format!("{AS_WRITTEN} Synthetic line."));
        assert_eq!(priority, 6);
        assert!(!quoted);
        ticket
    }

    /// The next `robot/outcome`: the voice's, of a say, checked, and with
    /// none of the line's words.
    fn outcome(&mut self) -> RobotOutcome {
        let message = self.outcomes.recv(WAIT).unwrap().expect("an outcome");
        assert_eq!(message.header.source, crate::bus_out::SOURCE);
        let outcome: RobotOutcome = message.parse().unwrap();
        outcome.check().unwrap();
        assert_eq!((outcome.who, outcome.what.as_str()), (Actor::Voice, "say"));
        assert!(
            !serde_json::to_string(&outcome)
                .unwrap()
                .contains("Synthetic")
        );
        outcome
    }

    /// No outcome comes within a while.
    fn no_outcome(&mut self) {
        let message = self.outcomes.recv(Duration::from_millis(150)).unwrap();
        assert!(message.is_none(), "an outcome too many: {message:?}");
    }
}

/// An outcome's ask, cause, end, why and by.
fn told(outcome: &RobotOutcome) -> (&str, Option<&str>, Went, Option<&str>, Option<&str>) {
    (
        &outcome.ask,
        outcome.cause.as_deref(),
        outcome.outcome,
        outcome.why.as_deref(),
        outcome.by.as_deref(),
    )
}

#[test]
fn private_goal_uses_one_ticket_and_only_timing_and_outcome_are_public() {
    let mut f = Fixture::new();
    let id = f.start();
    assert_eq!(f.client.goal("one", &goal(), WAIT).unwrap().unwrap(), id);
    assert_eq!(f.client.status().unwrap(), vec![id.clone()]);
    let ticket = f.take();
    ticket.begun(45);
    let feedback = f.client.feedback(WAIT).unwrap().unwrap();
    assert_eq!(feedback.goal_id, id);
    assert_eq!(feedback.body, json!({"event":"begun","at_us":45}));
    ticket.answer(Outcome::Spoken);
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(result.goal_id, id);
    assert_eq!(result.outcome, ResultKind::Succeeded);
    assert_eq!(result.body, json!({"outcome":"spoken"}));
    until(|| f.client.status().unwrap().is_empty());
    f.says.poll(pai_ipc::monotonic_us());
    assert_eq!(f.says.waiting(), 0);
    assert!(
        f.client
            .result(Duration::from_millis(60))
            .unwrap()
            .is_none()
    );
}

#[test]
fn cancel_only_returns_when_the_speaker_ticket_is_retired() {
    let mut f = Fixture::new();
    let id = f.start();
    let ticket = f.take();
    ticket.begun(48);
    thread::scope(|scope| {
        let cancel = scope.spawn(|| f.client.cancel("stop", &id, WAIT));
        until(|| ticket.stopped_by_asker());
        assert!(!cancel.is_finished());
        ticket.answer(Outcome::Dropped(STOPPED_BY_ASKER.into()));
        cancel.join().unwrap().unwrap();
    });
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(result.goal_id, id);
    assert_eq!(result.outcome, ResultKind::Cancelled);
    assert_eq!(result.body, json!({"outcome":"cancelled"}));
}

#[test]
fn expiry_is_a_failure_without_a_spoken_line() {
    let mut f = Fixture::new();
    let id = f.start();
    f.says.poll(u64::MAX);
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(result.goal_id, id);
    assert_eq!(result.outcome, ResultKind::Failed);
    assert_eq!(result.body, json!({"outcome":"expired"}));
    assert_eq!(f.says.waiting(), 0);
}

#[test]
fn controls_media_and_forged_caller_fields_never_reach_the_queue() {
    let mut f = Fixture::new();
    for (i, body) in [
        json!({"skill":"control","listen":true}),
        json!({"skill":"test","sound":"/invalid","expires_in_ms":1}),
        json!({"skill":"test","text":"a","caller":"cloud","expires_in_ms":1}),
        json!({"skill":"app","text":"a","expires_in_ms":1}),
        json!({"skill":"shutdown","text":"a","expires_in_ms":1}),
        json!({"skill":"test","note":"a","expires_in_ms":0}),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            f.client
                .goal(&format!("bad{i}"), body, WAIT)
                .unwrap()
                .is_err()
        );
    }
    f.says.poll(pai_ipc::monotonic_us());
    assert_eq!(f.says.waiting(), 0);
    assert!(f.client.status().unwrap().is_empty());
}

#[test]
fn shared_capacity_and_outcomes_never_expose_the_words() {
    let open = Arc::new(AtomicUsize::new(MOST_WAITING - 1));
    let slot = Slot::take(&open).unwrap();
    assert!(Slot::take(&open).is_none());
    drop(slot);
    assert_eq!(open.load(Ordering::Acquire), MOST_WAITING - 1);
    for outcome in [
        Outcome::Refused("private".into()),
        Outcome::Dropped("private".into()),
        Outcome::Unsaid("private".into()),
    ] {
        let (kind, code) = terminal(&outcome);
        assert_eq!(kind, ResultKind::Failed);
        assert!(!code.contains("private"));
    }
}

#[test]
fn a_cancelled_waiting_line_never_gets_a_ticket() {
    let mut f = Fixture::new();
    let id = f.start();
    thread::scope(|scope| {
        let cancel = scope.spawn(|| f.client.cancel("stop", &id, WAIT));
        until(|| {
            f.says.poll(pai_ipc::monotonic_us());
            f.says.waiting() == 0
        });
        cancel.join().unwrap().unwrap();
    });
    assert!(f.says.take(pai_ipc::monotonic_us()).is_none());
    assert_eq!(
        f.client.result(WAIT).unwrap().unwrap().outcome,
        ResultKind::Cancelled
    );
}

// Brain v3: the ask's cause and claim, and its one outcome
// (`docs/brain-v3-contract.md`, "An ask, a claim, an outcome").

#[test]
fn todays_goals_carry_no_cause_or_claim_and_are_taken_and_told_as_before() {
    let mut f = Fixture::new();
    let id = f.start();
    let ticket = f.take();
    ticket.begun(45);
    assert_eq!(
        f.client.feedback(WAIT).unwrap().unwrap().body,
        json!({"event":"begun","at_us":45})
    );
    ticket.answer(Outcome::Spoken);
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(
        (result.goal_id, result.outcome, result.body),
        (id, ResultKind::Succeeded, json!({"outcome":"spoken"}))
    );
    // A null cause and claim are none, as the contract's `cause: id | null`.
    let mut nulls = goal();
    nulls["cause"] = Value::Null;
    nulls["claim"] = Value::Null;
    f.start_with("two", &nulls);
    f.says.poll(u64::MAX);
    assert_eq!(
        f.client.result(WAIT).unwrap().unwrap().body,
        json!({"outcome":"expired"})
    );
    // Refused at the door as before.
    let mut late = goal();
    late["expires_in_ms"] = json!(0);
    assert!(f.client.goal("three", &late, WAIT).unwrap().is_err());
    f.no_outcome();
}

#[test]
fn a_claimed_line_said_whole_is_one_did_under_its_call_id_with_its_cause() {
    let mut f = Fixture::as_unit(MIND);
    let body = claimed(Some("line-4"), "mind", Priority::Person, soon());
    let id = f.start_with("mind.7.say-1", &body);
    // A retry of the same call is the same goal, never a second ask.
    assert_eq!(
        f.client.goal("mind.7.say-1", &body, WAIT).unwrap(),
        Ok(id.clone())
    );
    let ticket = f.take();
    ticket.begun(45);
    ticket.answer(Outcome::Spoken);
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(
        (result.goal_id, result.outcome, result.body),
        (id, ResultKind::Succeeded, json!({"outcome":"spoken"}))
    );
    let outcome = f.outcome();
    assert_eq!(
        told(&outcome),
        ("mind.7.say-1", Some("line-4"), Went::Did, None, None)
    );
    assert!(outcome.took_ms < WAIT.as_millis() as u64);
    f.no_outcome();
}

/// A say is `started` when its first sound plays, not when its turn begins about a second before. One
/// whose sound never came is told by its end alone, and so is a line nobody asked by an id.
#[test]
fn a_say_is_started_at_its_first_sound_and_never_as_its_turn_begins() {
    let mut f = Fixture::as_unit(MIND);
    let mut acts = f.bus.subscribe(ActProgress::TOPIC, "observer").unwrap();
    let mut next = || {
        let act: ActProgress = acts.recv(WAIT).unwrap().expect("an act").parse().unwrap();
        act.check().unwrap();
        act
    };
    let ask = |cause| claimed(Some(cause), "mind", Priority::Conversation, soon());
    f.start_with("heard", &ask("line-1"));
    let ticket = f.take();
    let began_us = pai_ipc::monotonic_us();
    ticket.begun(began_us);
    thread::sleep(Duration::from_millis(30));
    let sounded_us = pai_ipc::monotonic_us();
    ticket.sounded(sounded_us);
    let started = next();
    assert_eq!(
        (started.id.as_str(), started.status, started.kind),
        ("heard", ActStatus::Started, ActSort::Speech)
    );
    assert_eq!(started.cause.as_deref(), Some("line-1"));
    assert_eq!(started.at_us, sounded_us);
    assert!(started.at_us >= began_us + 30_000 && started.took_ms >= 30);
    ticket.answer(Outcome::Spoken);
    let done = next();
    assert_eq!((done.id.as_str(), done.status), ("heard", ActStatus::Done));
    // The old topic has its end alone.
    assert_eq!(f.outcome().ask, "heard");

    f.start_with("unheard", &ask("line-2"));
    let ticket = f.take();
    ticket.begun(pai_ipc::monotonic_us());
    ticket.answer(Outcome::Dropped("user_interrupted".into()));
    let end = next();
    assert_eq!(
        (end.id.as_str(), end.status),
        ("unheard", ActStatus::Stopped)
    );
    assert_eq!(f.outcome().ask, "unheard");

    f.start();
    let ticket = f.take();
    ticket.begun(1);
    ticket.sounded(2);
    ticket.answer(Outcome::Spoken);
    let more = acts.recv(Duration::from_millis(150)).unwrap();
    assert!(more.is_none(), "{more:?}");
}

#[test]
fn each_unit_claims_only_as_the_body_takes_its_claims() {
    use Priority::{Conversation, Idle, Person, Safety, Skill};
    let refused = |why: &str| Err(why.to_owned());
    let person = refused("person_not_allowed");
    let above = refused("claim_not_allowed");
    // The body's caps (`crates/body/src/claims.rs`, `admitted`): the mind up
    // to `conversation`, or `person` with a cause; a skill up to `skill`.
    // The touch controls speak for a person. The app's bridge is not named
    // by a unit yet, and no other unit carries a claim.
    for (unit, priority, caused, taken) in [
        (MIND, Idle, false, Ok(())),
        (MIND, Conversation, false, Ok(())),
        (MIND, Safety, true, above.clone()),
        (MIND, Person, false, refused("person_needs_cause")),
        (MIND, Person, true, Ok(())),
        ("pai-skills.service", Skill, false, Ok(())),
        ("pai-skills.service", Conversation, false, above.clone()),
        ("pai-skills.service", Safety, false, above.clone()),
        ("pai-skills.service", Person, true, person.clone()),
        ("pai-controls.service", Safety, false, Ok(())),
        ("pai-controls.service", Person, false, Ok(())),
        ("pai-cloud.service", Skill, false, above.clone()),
        ("pai-cloud.service", Person, true, person.clone()),
        ("pai-bridge.service", Person, true, person.clone()),
        ("pai-voice.service", Idle, false, above.clone()),
        ("pai-control.service", Person, true, person.clone()),
    ] {
        assert_eq!(
            ask::permitted(unit, priority, caused).map_err(str::to_owned),
            taken,
            "{unit} {priority:?}"
        );
    }
    // Through the bus, as the kernel names each caller.
    for (unit, priority, cause, taken) in [
        ("pai-cloud.service", Person, Some("line-1"), person.clone()),
        ("pai-cloud.service", Skill, None, above.clone()),
        ("pai-skills.service", Conversation, None, above.clone()),
        (MIND, Safety, Some("line-1"), above.clone()),
        (MIND, Person, None, refused("person_needs_cause")),
        ("pai-skills.service", Skill, Some("impulse-1"), Ok(())),
        ("pai-controls.service", Person, None, Ok(())),
        (MIND, Person, Some("line-1"), Ok(())),
    ] {
        let mut f = Fixture::as_unit(unit);
        let asked = f
            .client
            .goal("claimed", &claimed(cause, "asker", priority, soon()), WAIT)
            .unwrap();
        assert_eq!(asked.map(|_| ()), taken, "{unit} {priority:?}");
        if let Err(why) = taken {
            f.says.poll(pai_ipc::monotonic_us());
            assert_eq!(f.says.waiting(), 0);
            let end = f.outcome();
            assert_eq!(
                told(&end),
                ("claimed", cause, Went::Dropped, Some(why.as_str()), None)
            );
            f.no_outcome();
        }
    }
    // A cause with no claim is any caller's, and is told.
    let mut f = Fixture::as_unit("pai-cloud.service");
    f.start_with("caused", &{
        let mut body = goal();
        body["cause"] = json!("impulse-9");
        body
    });
    f.take().answer(Outcome::Spoken);
    assert_eq!(
        told(&f.outcome()),
        ("caused", Some("impulse-9"), Went::Did, None, None)
    );
}

/// An act's own sound is `pai-act`'s alone to ask (contract 0.256), and one that isn't made is refused as such.
#[test]
fn an_acts_sound_is_asked_by_pai_act_alone() {
    let body = |priority| {
        let mut body = claimed(Some("a1"), "act", priority, soon());
        body["exact"] = json!(true);
        body["act"] = json!(true);
        body["made_only"] = json!(true);
        body
    };
    let mut mind = Fixture::as_unit(MIND);
    assert_eq!(
        mind.client
            .goal("s1", &body(Priority::Conversation), WAIT)
            .unwrap(),
        Err("not allowed".to_owned())
    );
    let end = mind.outcome();
    let not_allowed = (Went::Dropped, Some("not_allowed"));
    assert_eq!((end.outcome, end.why.as_deref()), not_allowed);
    let mut act = Fixture::as_unit(ask::ACT);
    let taken = act.client.goal("s2", &body(Priority::Person), WAIT);
    assert!(taken.unwrap().is_ok());
    until(|| {
        act.says.poll(pai_ipc::monotonic_us());
        act.client.result(Duration::ZERO).unwrap().is_some()
    });
    let outcome = act.outcome();
    assert_eq!(
        (outcome.ask.as_str(), outcome.outcome),
        ("s2", Went::Dropped)
    );
    assert_eq!(outcome.cause.as_deref(), Some("a1"));
}

/// A line that ends while the action waits for its next goal holds no claim
/// that goal must give way to (the review's P3 on #11909): finished says
/// are let go before a goal is taken.
#[test]
fn a_line_that_ends_while_the_action_waits_outranks_nothing() {
    let mut f = Fixture::as_unit(MIND);
    let below = claimed(Some("impulse-1"), "skill:water", Priority::Skill, soon());
    // The action waits up to POLL for a goal while a line is open: the
    // holder's end comes inside that wait, the goal soon after. Five times,
    // so a refresh before the wait alone would be caught.
    for round in 0..5 {
        let holder = format!("holder-{round}");
        f.start_with(
            &holder,
            &claimed(Some("line-1"), "mind", Priority::Person, soon()),
        );
        f.take().answer(Outcome::Spoken);
        thread::sleep(Duration::from_millis(5));
        let after = format!("after-{round}");
        assert!(
            f.client.goal(&after, &below, WAIT).unwrap().is_ok(),
            "round {round}"
        );
        assert_eq!(told(&f.outcome()).0, holder);
        until(|| {
            f.says.poll(pai_ipc::monotonic_us());
            f.says.waiting() == 1
        });
        f.take().answer(Outcome::Spoken);
        assert_eq!(told(&f.outcome()).0, after);
    }
    f.no_outcome();
}

/// Its asker may have stopped waiting, so the voice, which says no, tells the end of every ask it can
/// name (contract 0.336).
#[test]
fn an_expired_foreign_or_malformed_ask_is_refused_at_the_door_and_ends_once() {
    let mut f = Fixture::as_unit(MIND);
    let now = pai_ipc::monotonic_us();
    let mut other_clock = claimed(None, "mind", Priority::Skill, soon());
    other_clock["claim"]["clock_id"] = json!("another-boot");
    let mut spoken_source = claimed(None, "mind", Priority::Skill, soon());
    spoken_source["claim"]["source"] = json!("Say this now");
    let mut half_claim = goal();
    half_claim["claim"] = json!({"source": "mind"});
    let mut no_expiry = claimed(None, "mind", Priority::Skill, soon());
    no_expiry.as_object_mut().unwrap().remove("expires_in_ms");
    let mut number_cause = goal();
    number_cause["cause"] = json!(5);
    let mut renews = claimed(None, "mind", Priority::Skill, soon());
    renews["renews"] = json!("mind.1");
    for (call_id, body, why) in [
        (
            "at-now",
            claimed(None, "mind", Priority::Skill, now),
            "claim_expired",
        ),
        (
            "past",
            claimed(None, "mind", Priority::Skill, now - 1),
            "claim_expired",
        ),
        ("clock", other_clock, "claim_other_clock"),
        (
            "far",
            claimed(None, "mind", Priority::Skill, now + 40_000_000),
            "claim_too_long",
        ),
        ("source", spoken_source, "invalid_claim"),
        ("half", half_claim, "invalid_claim"),
        (
            "words",
            claimed(Some("two words"), "mind", Priority::Skill, soon()),
            "invalid_cause",
        ),
        ("number", number_cause, "invalid_cause"),
        (
            "a call id",
            claimed(None, "mind", Priority::Skill, soon()),
            "invalid_ask_id",
        ),
        ("line", no_expiry, "invalid say line"),
        ("renews", renews, "invalid say line"),
    ] {
        assert_eq!(
            f.client.goal(call_id, &body, WAIT).unwrap(),
            Err(why.into()),
            "{call_id}"
        );
        // Without a name of its own no end can say whose it is.
        if why == "invalid_ask_id" {
            f.no_outcome();
            continue;
        }
        let why = Some(why).filter(|why| pai_msgs::is_code(why));
        let end = f.outcome();
        assert_eq!(
            told(&end),
            (
                call_id,
                None,
                Went::Dropped,
                why.or(Some("invalid_line")),
                None
            )
        );
    }
    f.says.poll(pai_ipc::monotonic_us());
    assert_eq!(f.says.waiting(), 0);
    assert!(f.client.status().unwrap().is_empty());
    f.no_outcome();
}

/// The mind has stopped listening by the time the voice says no: the end is told all the same, at the
/// door of a line and at that of a talk.
#[test]
fn an_ask_that_comes_too_late_ends_once() {
    let line = claimed(Some("line-1"), "mind", Priority::Skill, soon());
    let mut talk = json!({"talk": "t-1", "n": 1, "text": "Synthetic words."});
    for field in ["cause", "claim"] {
        talk[field] = line[field].clone();
    }
    talk["start_before_us"] = json!(soon());
    for body in [line, talk] {
        let mut f = Fixture::as_unit(MIND);
        // One whose time runs out on its way isn't the voice's to refuse: again, until one gets there.
        let mut ended = Vec::new();
        for n in 0..100 {
            if !ended.is_empty() {
                break;
            }
            let _ = f
                .client
                .goal(&format!("late-{n}"), &body, ANSWER_MARGIN / 2);
            while let Some(end) = f.outcomes.recv(Duration::from_millis(100)).unwrap() {
                let end = end.parse::<RobotOutcome>().unwrap();
                let (id, cause, went, why, by) = told(&end);
                assert_eq!(
                    (cause, went, why, by),
                    (Some("line-1"), Went::Dropped, Some(TOO_LATE), None)
                );
                assert!(!ended.contains(&id.to_owned()), "{id} ends once");
                ended.push(id.to_owned());
            }
        }
        assert!(!ended.is_empty(), "one that got there");
        f.says.poll(pai_ipc::monotonic_us());
        assert_eq!(f.says.waiting(), 0, "nothing is said");
    }
}

#[test]
fn a_line_not_begun_before_its_claim_lapses_is_dropped_expired() {
    let mut f = Fixture::as_unit(MIND);
    let until_us = pai_ipc::monotonic_us() + 2_000_000;
    // The line itself may wait 30 s; its claim holds for 2.
    let id = f.start_with(
        "lapse",
        &claimed(Some("impulse-3"), "skill:water", Priority::Skill, until_us),
    );
    f.says.poll(until_us - 1);
    assert_eq!(f.says.waiting(), 1);
    f.says.poll(until_us);
    assert_eq!(f.says.waiting(), 0);
    let result = f.client.result(WAIT).unwrap().unwrap();
    assert_eq!(
        (result.goal_id, result.body),
        (id, json!({"outcome":"expired"}))
    );
    assert_eq!(
        told(&f.outcome()),
        (
            "lapse",
            Some("impulse-3"),
            Went::Dropped,
            Some("expired"),
            None
        )
    );
    f.no_outcome();
}

#[test]
fn each_way_a_taken_say_ends_is_one_outcome() {
    let mut f = Fixture::as_unit(MIND);
    let ask = |cause| claimed(Some(cause), "mind", Priority::Conversation, soon());
    // Cut off by the person's cut-in, once begun.
    f.start_with("cut", &ask("line-1"));
    let ticket = f.take();
    ticket.begun(10);
    ticket.answer(Outcome::Dropped("user_interrupted".into()));
    assert_eq!(
        told(&f.outcome()),
        (
            "cut",
            Some("line-1"),
            Went::Cut,
            Some("user_interrupted"),
            Some("person")
        )
    );
    // Refused after it was taken: muted, paused, the care hold while a
    // conversation goes on.
    for (call_id, why, code) in [
        ("muted", "the lamp is muted", "muted"),
        ("paused", "the lamp is paused", "paused"),
        ("care", crate::say::CARE_HELD, "held"),
        ("words", "the person's own words here", "refused"),
    ] {
        f.start_with(call_id, &ask("line-2"));
        f.take().answer(Outcome::Refused(why.into()));
        assert_eq!(
            told(&f.outcome()),
            (call_id, Some("line-2"), Went::Dropped, Some(code), None)
        );
    }
    // Let go unsaid, its moment passed.
    f.start_with("unsaid", &ask("line-3"));
    f.take()
        .answer(Outcome::Unsaid(crate::say::SOMEONE_TALKING.into()));
    assert_eq!(
        told(&f.outcome()),
        (
            "unsaid",
            Some("line-3"),
            Went::Dropped,
            Some("someone_talking"),
            None
        )
    );
    // Begun, then let go unanswered by the voice's turn.
    f.start_with("ended", &ask("line-4"));
    let ticket = f.take();
    ticket.begun(20);
    drop(ticket);
    assert_eq!(
        told(&f.outcome()),
        ("ended", Some("line-4"), Went::Cut, Some("ended"), None)
    );
    // Cancelled by its asker while it waits, and while it is said.
    let id = f.start_with("waiting", &ask("line-5"));
    thread::scope(|scope| {
        let cancel = scope.spawn(|| f.client.cancel("stop-1", &id, WAIT));
        until(|| {
            f.says.poll(pai_ipc::monotonic_us());
            f.says.waiting() == 0
        });
        cancel.join().unwrap().unwrap();
    });
    assert_eq!(
        told(&f.outcome()),
        (
            "waiting",
            Some("line-5"),
            Went::Dropped,
            Some("cancelled"),
            Some("mind")
        )
    );
    let id = f.start_with("speaking", &ask("line-6"));
    let ticket = f.take();
    ticket.begun(30);
    thread::scope(|scope| {
        let cancel = scope.spawn(|| f.client.cancel("stop-2", &id, WAIT));
        until(|| ticket.stopped_by_asker());
        ticket.answer(Outcome::Dropped(STOPPED_BY_ASKER.into()));
        cancel.join().unwrap().unwrap();
    });
    assert_eq!(
        told(&f.outcome()),
        (
            "speaking",
            Some("line-6"),
            Went::Cut,
            Some("cancelled"),
            Some("mind")
        )
    );
    f.no_outcome();
}

#[test]
fn a_claimed_ask_below_a_held_claim_is_refused_and_told_dropped_by_its_holder() {
    let mut f = Fixture::as_unit(MIND);
    f.start_with(
        "person",
        &claimed(Some("line-1"), "mind", Priority::Person, soon()),
    );
    let below = claimed(Some("impulse-2"), "skill:water", Priority::Skill, soon());
    assert_eq!(
        f.client.goal("below", &below, WAIT).unwrap(),
        Err("outranked".into())
    );
    assert_eq!(
        told(&f.outcome()),
        (
            "below",
            Some("impulse-2"),
            Went::Dropped,
            Some("outranked"),
            Some("mind")
        )
    );
    // Today's asks hold no claim and give way to none, as before; an equal
    // claim waits its turn in the queue, as any line does.
    f.start();
    f.start_with(
        "equal",
        &claimed(Some("line-3"), "mind", Priority::Person, soon()),
    );
    // In the queue's order: the person's line, today's, the equal claim.
    f.take().answer(Outcome::Spoken);
    assert_eq!(
        told(&f.outcome()),
        ("person", Some("line-1"), Went::Did, None, None)
    );
    f.take().answer(Outcome::Spoken);
    let equal = f.take();
    // `equal` still holds `person`: the skill's is refused again.
    assert_eq!(
        f.client.goal("below-2", &below, WAIT).unwrap(),
        Err("outranked".into())
    );
    assert_eq!(told(&f.outcome()).0, "below-2");
    equal.answer(Outcome::Spoken);
    assert_eq!(told(&f.outcome()).0, "equal");
    until(|| f.client.status().unwrap().is_empty());
    // With no claim held above it, the lower claim is taken.
    assert!(f.client.goal("below-3", &below, WAIT).unwrap().is_ok());
    f.no_outcome();
}

#[test]
fn stopping_the_say_action_ends_each_open_ask_once() {
    let mut f = Fixture::as_unit(MIND);
    let ask = |cause| claimed(Some(cause), "mind", Priority::Skill, soon());
    f.start_with("speaking", &ask("line-1"));
    f.start_with("waiting", &ask("line-2"));
    f.start();
    let ticket = f.take();
    ticket.begun(40);
    until(|| f.client.feedback(Duration::ZERO).unwrap().is_some());
    // The stop waits for nothing the voice holds: only the action goes.
    drop(f.server.take());
    let mut ends = [f.outcome(), f.outcome()];
    ends.sort_by(|a, b| a.ask.cmp(&b.ask));
    assert_eq!(
        told(&ends[0]),
        (
            "speaking",
            Some("line-1"),
            Went::Failed,
            Some("stopped"),
            None
        )
    );
    assert_eq!(
        told(&ends[1]),
        (
            "waiting",
            Some("line-2"),
            Went::Dropped,
            Some("stopped"),
            None
        )
    );
    // Its ticket's late answer tells nothing more.
    ticket.answer(Outcome::Spoken);
    f.no_outcome();
}

#[test]
fn an_outcome_says_only_closed_codes_and_never_a_reasons_words() {
    let private = "say hello to Ana at the door";
    for (outcome, begun, end) in [
        (Some(Outcome::Spoken), true, (Went::Did, None, None)),
        (
            Some(Outcome::Expired),
            false,
            (Went::Dropped, Some("expired"), None),
        ),
        (
            Some(Outcome::Refused(private.into())),
            false,
            (Went::Dropped, Some("refused"), None),
        ),
        (
            Some(Outcome::Unsaid(private.into())),
            false,
            (Went::Dropped, Some("unsaid"), None),
        ),
        (
            Some(Outcome::Dropped(private.into())),
            true,
            (Went::Cut, Some("interrupted"), None),
        ),
        (
            Some(Outcome::Dropped(private.into())),
            false,
            (Went::Dropped, Some("dropped"), None),
        ),
        (
            Some(Outcome::Dropped(crate::say::STREAM_REPLACED.into())),
            true,
            (Went::Cut, Some("replaced"), None),
        ),
        (
            Some(Outcome::Refused(crate::say::NOT_ALONE.into())),
            false,
            (Went::Dropped, Some("owner_not_alone"), None),
        ),
        (None, true, (Went::Failed, Some("unavailable"), None)),
        (None, false, (Went::Dropped, Some("unavailable"), None)),
    ] {
        let ask::End { outcome, why, by } = ask::End::of(outcome.as_ref(), begun, Some("mind"));
        assert_eq!((outcome, why.as_deref(), by.as_deref()), end);
    }
}

/// Rule 7: nothing on the speaking path waits on the bus. The coordinator
/// only answers a ticket, as before; the action's thread hands the outcome
/// to a bounded queue and never waits, even with the bus thread stuck.
#[test]
fn telling_an_outcome_never_waits_on_a_stuck_bus() {
    let (release, stuck) = mpsc::channel::<()>();
    let told = Arc::new(AtomicUsize::new(0));
    let counted = told.clone();
    let teller = ask::Teller::with(move |_| {
        let _ = stuck.recv();
        counted.fetch_add(1, Ordering::Relaxed);
    });
    let asked = ask::Ask::admit(
        "mind.1",
        Some("line-1".into()),
        None,
        MIND,
        pai_ipc::monotonic_us(),
    )
    .unwrap()
    .unwrap();
    let end = || ask::End::of(Some(&Outcome::Spoken), true, None);
    let mut took = Vec::new();
    for _ in 0..1_000 {
        let at = pai_ipc::monotonic_us();
        let outcome = asked.ended(end(), at, at + 1);
        let started = Instant::now();
        teller.tell(outcome);
        took.push(started.elapsed());
    }
    took.sort();
    let (median, p99, most) = (
        took[took.len() / 2],
        took[took.len() * 99 / 100],
        took[took.len() - 1],
    );
    eprintln!("tell with the bus stuck: median {median:?}, p99 {p99:?}, most {most:?} of 1000");
    // The slowest alone can be the scheduler's on a loaded machine.
    assert!(p99 < Duration::from_millis(5), "tells waited: p99 {p99:?}");
    // One in the bus thread's hands and the queue's 64 are kept; the rest
    // are lost and counted, never waited for.
    let lost = teller.lost();
    assert!(
        (1_000 - ask::QUEUE as u64 - 1..=1_000 - ask::QUEUE as u64).contains(&lost),
        "{lost}"
    );
    for _ in 0..1_000 {
        let _ = release.send(());
    }
    drop(teller);
    assert_eq!(told.load(Ordering::Relaxed) as u64, 1_000 - lost);
}

/// Rule 7: what a Brain v3 ask adds per say on the action's thread, from
/// its goal's body to its outcome handed on: split, checked, ended, told.
#[test]
fn a_brain_v3_ask_adds_microseconds_per_say() {
    let teller = ask::Teller::with(|_| {});
    let body = claimed(Some("line-1"), "mind", Priority::Person, soon());
    let mut took = Vec::new();
    for _ in 0..10_000 {
        let started = Instant::now();
        let now = pai_ipc::monotonic_us();
        let (rest, cause, claim) = ask::split(&body).unwrap();
        let asked = ask::Ask::admit("mind.1", cause, claim, MIND, now)
            .unwrap()
            .unwrap();
        assert!(asked.outranked_by(std::iter::empty(), now).is_none());
        let end = ask::End::of(Some(&Outcome::Spoken), true, asked.source());
        teller.tell(asked.ended(end, now, pai_ipc::monotonic_us()));
        took.push(started.elapsed());
        assert!(rest.get("claim").is_none());
        // Let the bus thread keep up: this measures the ask, not a full queue.
        if took.len() % 16 == 0 {
            thread::sleep(Duration::from_millis(1));
        }
    }
    took.sort();
    let at = |share: usize| took[(took.len() - 1) * share / 100];
    eprintln!(
        "a Brain v3 ask's added work per say: median {:?}, p99 {:?}, most {:?} of 10000",
        at(50),
        at(99),
        at(100)
    );
    assert!(at(99) < Duration::from_millis(1), "p99 {:?}", at(99));
}

/// A goal taken in its call's last milliseconds could be answered after its
/// caller stopped waiting: the caller would see no goal to cancel while the
/// line is said, and ask again (the coordinator's P3 on #11867).
#[test]
fn a_goal_with_too_little_time_left_is_refused_and_nothing_is_said() {
    let now = Instant::now();
    assert!(too_late(now, now));
    assert!(too_late(now + Duration::from_millis(5), now));
    assert!(too_late(
        now + ANSWER_MARGIN - Duration::from_micros(1),
        now
    ));
    assert!(!too_late(now + ANSWER_MARGIN, now));
    assert!(!too_late(now + Duration::from_secs(5), now));
    let mut f = Fixture::as_unit(MIND);
    let brain = claimed(Some("line-1"), "mind", Priority::Skill, soon());
    for (call_id, body) in [("late-today", goal()), ("late-brain", brain.clone())] {
        // The caller may stop waiting before even the refusal comes back:
        // what matters is that nothing is said.
        if let Ok(answer) = f.client.goal(call_id, &body, Duration::from_millis(5)) {
            assert_eq!(answer, Err(TOO_LATE.into()), "{call_id}");
        }
    }
    while f
        .outcomes
        .recv(Duration::from_millis(150))
        .unwrap()
        .is_some()
    {}
    f.says.poll(pai_ipc::monotonic_us());
    assert_eq!(f.says.waiting(), 0);
    assert!(f.client.status().unwrap().is_empty());
    // With seconds left, as today's callers give (5 s), both are taken.
    f.start_with("in-time-today", &goal());
    f.start_with("in-time-brain", &brain);
}

/// A claimed ask's line names its ask, the goal's call id, for
/// `voice/line` (#11928: pai-world's bridge then leaves it to the voice's
/// own outcome); today's lines name none. The ticket of a line played
/// without the model carries it to `voice/line`
/// (`say::tests::a_line_taken_to_play_says_what_it_was_and_who_had_it_said`).
#[test]
fn a_claimed_asks_line_names_its_call_id_and_todays_lines_name_none() {
    let mut f = Fixture::as_unit(MIND);
    let mut caused = goal();
    caused["cause"] = json!("impulse-2");
    for (call_id, body, ask) in [
        (
            "mind.7.say-1",
            claimed(Some("line-1"), "mind", Priority::Person, soon()),
            Some("mind.7.say-1"),
        ),
        ("caused", caused, Some("caused")),
        ("today", goal(), None),
    ] {
        f.start_with(call_id, &body);
        let waiting = f.says.waiting.last().unwrap();
        assert_eq!(waiting.request.line.ask.as_deref(), ask, "{call_id}");
        f.take().answer(Outcome::Spoken);
        if ask.is_some() {
            assert_eq!(told(&f.outcome()).0, call_id);
        }
    }
    f.no_outcome();
}

/// Contract 0.94: a say's `marks` go beside its line, never in it or on
/// `voice/line`; one that doesn't read is left out, and the line is still
/// taken.
#[test]
fn a_says_marks_go_beside_its_line_and_a_bad_one_never_costs_the_line() {
    let mut f = Fixture::as_unit(MIND);
    for (call_id, marks, kept) in [
        (
            "one",
            json!([{"id": "m1", "at": 0}, {"id": "m2", "at": 10}]),
            2,
        ),
        (
            "two",
            json!([{"id": "two words", "at": 0}, {"at": 3}, {"id": "m2", "at": 1}]),
            1,
        ),
        ("three", json!("m1"), 0),
    ] {
        let mut body = goal();
        body["cause"] = json!("line-1");
        body["marks"] = marks;
        f.start_with(call_id, &body);
        let line = &f.says.waiting.last().unwrap().request.line;
        assert_eq!(
            line.marks.as_ref().map_or(0, |marks| marks.len()),
            kept,
            "{call_id}"
        );
        // `take` checks that the words are the line's alone.
        f.take().answer(Outcome::Spoken);
        assert_eq!(told(&f.outcome()).0, call_id);
    }
}

/// Contract 0.146: a say names the heard line it answers, for `voice/line`;
/// what is no id is left out, and the line is still taken.
#[test]
fn a_say_names_the_line_it_answers_and_a_bad_name_never_costs_the_line() {
    let mut f = Fixture::as_unit(MIND);
    for (call_id, answers, kept) in [
        ("named", json!("h-1.2-3"), Some("h-1.2-3")),
        ("spaced", json!("two words"), None),
        ("flag", json!(true), None),
        ("none", Value::Null, None),
    ] {
        let mut body = goal();
        body["cause"] = json!("d-1");
        body["answers_line"] = answers;
        f.start_with(call_id, &body);
        let line = &f.says.waiting.last().unwrap().request.line;
        assert_eq!(line.answers.as_deref(), kept, "{call_id}");
        f.take().answer(Outcome::Spoken);
        assert_eq!(told(&f.outcome()).0, call_id);
    }
}

/// Brain v3: the lamp's own say is not taken while `gate/hold` holds its
/// speech (`own`, `all` or `speak`): refused `held`, and a Brain v3 ask told
/// `dropped` by the gate, once. A move's or a light's hold doesn't hold it.
#[test]
fn the_gate_holds_the_lamps_own_say_and_tells_it_dropped_by_the_gate() {
    let mut f = Fixture::as_unit("pai-body.service");
    for scope in ["own", "all", "speak"] {
        f.gate(&[scope]);
        assert_eq!(
            f.client.goal(scope, &goal(), WAIT).unwrap(),
            Err("held".into()),
            "{scope}"
        );
        // Today's goal, with no cause or claim, tells nothing.
        f.no_outcome();
        let mut caused = goal();
        caused["cause"] = json!("seat-1");
        let call = format!("{scope}-caused");
        assert_eq!(
            f.client.goal(&call, &caused, WAIT).unwrap(),
            Err("held".into())
        );
        assert_eq!(
            told(&f.outcome()),
            (
                call.as_str(),
                Some("seat-1"),
                Went::Dropped,
                Some("held"),
                Some("pai-gate")
            )
        );
        f.no_outcome();
    }
    f.says.poll(pai_ipc::monotonic_us());
    assert_eq!(f.says.waiting(), 0, "nothing held was queued");
    // A hold of other outputs, of a scope this voice doesn't know, or none.
    for (call, scopes) in [
        ("move", &["move", "light"][..]),
        ("dream", &["dream"][..]),
        ("none", &[][..]),
    ] {
        f.gate(scopes);
        f.start_with(call, &goal());
    }
    // The mind's own say at `conversation` is the lamp's own too.
    let mut f = Fixture::as_unit(MIND);
    f.gate(&["own"]);
    let own = claimed(Some("moment-1"), "mind", Priority::Conversation, soon());
    assert_eq!(
        f.client.goal("mind-own", &own, WAIT).unwrap(),
        Err("held".into())
    );
    assert_eq!(
        told(&f.outcome()),
        (
            "mind-own",
            Some("moment-1"),
            Went::Dropped,
            Some("held"),
            Some("pai-gate")
        )
    );
}

/// No hold, a hold another program said, or none of the gate's: every say
/// is taken as today.
#[test]
fn without_the_gates_hold_every_say_is_taken_as_today() {
    let mut f = Fixture::as_unit("pai-body.service");
    // A lamp without the gate.
    f.start_with("no-gate", &goal());
    // Only pai-gate holds.
    f.gate_by("mood", &["all"]);
    f.start_with("not-the-gate", &goal());
    f.no_outcome();
}

/// What a person asked, what is owed and what was weighed already are
/// never held, under any scope: the mind's line for a line said to the
/// lamp, its go from the choice at `skill`, a skill's say, the app's, and
/// the opt-in said back.
#[test]
fn a_persons_an_owed_and_a_weighed_say_are_never_held() {
    for (unit, body) in [
        (
            MIND,
            claimed(Some("line-1"), "mind", Priority::Person, soon()),
        ),
        (MIND, claimed(Some("go-1"), "mind", Priority::Skill, soon())),
        ("pai-skills.service", goal()),
        (
            "pai-skills.service",
            claimed(Some("run-1"), "skill:water", Priority::Skill, soon()),
        ),
        ("pai-cloud.service", goal()),
        ("pai-control.service", goal()),
        ("pai-seen.service", goal()),
        (UNIT, goal()),
    ] {
        let mut f = Fixture::as_unit(unit);
        f.gate(&["own", "all", "speak", "move", "light"]);
        f.start_with("asked", &body);
        f.no_outcome();
    }
}

/// The talker's own ask, as `pai-mind` makes it, read by the voice's own reader: a field one side
/// adds and the other doesn't know refuses the whole line, and the lamp says nothing (Reviewer 4
/// on #12775).
#[test]
fn the_talkers_own_say_is_one_the_voice_reads() {
    use pai_mind::acts::Actors as _;
    let path = PathBuf::from(format!("/tmp/vsaym{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let _root = Root(path.clone());
    let bus = Bus::new(&path).unwrap();
    let mut server = pai_bus::action::Server::bind_private_for_test(
        &bus,
        pai_msgs::SAY_ACTION,
        "pai_msgs/Say",
        "voice",
        &[pai_bus::service::Writer::new("pai-mind.service", "root")],
        pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let actors = pai_mind::acts::BusActors::with_outcomes(bus, Default::default());
    let asked = std::thread::spawn(move || {
        actors.say(
            "d-1-s1",
            "d-1",
            "It smells great.",
            &[pai_msgs::WordMark {
                id: "m1".into(),
                at: 3,
                voice: None,
                holds: false,
            }],
            pai_mind::acts::SaidFor::Line("h-1.2-3"),
            Duration::from_secs(3),
        )
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let goal = loop {
        if let Some(goal) = server.recv_goal(Duration::from_millis(100)).unwrap() {
            break goal;
        }
        assert!(Instant::now() < deadline, "no ask came");
    };
    let (mut body, _, _) = ask::split(&goal.body).unwrap();
    assert_eq!(marks(&mut body).unwrap().len(), 1);
    assert_eq!(answers_line(&mut body).as_deref(), Some("h-1.2-3"));
    assert!(line(&body, "pai-mind.service").is_ok(), "{body}");
    server.accept(goal).unwrap();
    assert!(asked.join().unwrap().is_ok());
}
