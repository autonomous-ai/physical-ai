//! Real service and outcome bus around the body's five simulated servos.
//! Only the kernel's caller identity and the servo transport are fixtures.
use super::*;
use crate::claims::Door;
use pai_bus::{
    Bus as TestBus, Writer,
    service::{Caller, Client, Server},
};
use pai_msgs::{
    ActProgress, ActStatus, Actor, BodyMoveReply, BodyMoveRequest as Request, RobotOutcome, Went,
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Fixture {
    client: Client,
    outcomes: pai_bus::Subscriber,
    door: RefCell<Door>,
    _cleanup: Cleanup,
}
impl Fixture {
    fn new(unit: &'static str) -> Self {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let bus = TestBus::new(format!(
            "/tmp/bm-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::Relaxed)
        ))
        .unwrap();
        // Every caller runs as pai. The development host lacks the product's
        // pai account, so each asks as root here, the only one in the list.
        assert!(crate::claims::CALLERS.contains(&Writer::new(unit, "pai")));
        let pai_fixture = [Writer::new(unit, "root")];
        let allowed = &pai_fixture[..];
        let server = Server::bind_for_test(
            &bus,
            Request::SERVICE,
            Request::STEM,
            "body",
            allowed,
            Caller {
                pid: 1,
                uid: 0,
                unit: Some(unit.to_owned()),
            },
        )
        .unwrap();
        let door = RefCell::new(Door::start(&bus, server, Default::default(), false).unwrap());
        let client = Client::new(&bus, Request::SERVICE, Request::STEM, "mind").unwrap();
        let outcomes = bus
            .subscribe_typed(RobotOutcome::TOPIC, "observer", RobotOutcome::TYPE)
            .unwrap();
        Self {
            _cleanup: Cleanup(bus),
            client,
            outcomes,
            door,
        }
    }
    fn ask(&mut self, id: &str, name: &str, priority: Priority, clock: &str, until: u64) -> bool {
        self.ask_at(id, name, None, priority, clock, until)
    }
    /// The same, at the asker's `level`.
    fn ask_at(
        &mut self,
        id: &str,
        name: &str,
        level: Option<u8>,
        priority: Priority,
        clock: &str,
        until: u64,
    ) -> bool {
        let mut body = serde_json::json!({"id":id,"cause":"line-1","move":name,
        "claim":{"source":"mind","priority":priority,"clock_id":clock,"until_us":until}});
        if let Some(level) = level {
            body["level"] = level.into();
        }
        let reply: BodyMoveReply =
            serde_json::from_value(self.client.call(id, &body, Duration::from_secs(2)).unwrap())
                .unwrap();
        reply.check().unwrap();
        reply.accepted
    }
    /// A move sent whole, with what the test adds to the ask.
    fn draw(&mut self, id: &str, name: &str, drawn: &Value, more: Value) -> BodyMoveReply {
        let mut body = serde_json::json!({"id":id,"cause":"run-7","move":name,"drawn":drawn,
        "claim":{"source":"skill:feelings","priority":"skill",
            "clock_id":pai_bus::kernel_boot_id().unwrap(),
            "until_us":pai_bus::monotonic_us() + 10_000_000}});
        for (key, value) in more.as_object().unwrap() {
            body[key] = value.clone();
        }
        let reply: BodyMoveReply =
            serde_json::from_value(self.client.call(id, &body, Duration::from_secs(2)).unwrap())
                .unwrap();
        reply.check().unwrap();
        reply
    }
    fn next(&mut self) -> RobotOutcome {
        let end: RobotOutcome = self
            .outcomes
            .recv(Duration::from_secs(2))
            .unwrap()
            .expect("outcome")
            .parse()
            .unwrap();
        end.check().unwrap();
        assert_eq!(end.who, Actor::Body);
        end
    }
}
struct Cleanup(TestBus);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.root());
    }
}

#[test]
fn claimed_looks_ease_back_on_one_axis_and_leave_idle_alone() {
    assert!(idle::is_move(&clips::LOOK_UP));
    for clip in &clips::LOOKS {
        let (axis, peak) = match clip.name {
            "look_left" => (2, -60),
            "look_right" => (2, 60),
            "look_up" => (0, -40),
            "look_down" => (0, 40),
            other => panic!("unexpected look {other}"),
        };
        assert!(clips::named(clip.name).is_none());
        assert_eq!(clip.duration_us(), 1_200_000);
        assert_eq!(clip.frames[0], [0; 5]);
        assert_eq!(clip.frames[6][axis], peak);
        for (frame, back) in clip.frames.iter().zip(clip.frames.iter().rev()) {
            assert_eq!(frame, back);
            let mut expected = [0; 5];
            expected[axis] = frame[axis].clamp(peak.min(0), peak.max(0));
            assert_eq!(frame, &expected);
        }
    }
}

/// The named lean is the speaking lean's posture (`body::LEAN`) on the arm
/// alone, eased in and back to nothing, and never one of the idle shifts.
#[test]
fn the_named_lean_is_the_speaking_lean_on_the_arm_alone() {
    let lean = &clips::LEAN;
    assert!(clips::named(lean.name).is_none());
    assert!(!idle::is_move(lean));
    assert_eq!(lean.frames[0], [0; 5]);
    assert_eq!(lean.frames[lean.frames.len() - 1], [0; 5]);
    let peak = [crate::body::LEAN[0] as i16, crate::body::LEAN[1] as i16];
    assert!(lean.frames.iter().any(|f| [f[3], f[4]] == peak));
    for frame in lean.frames {
        assert_eq!(&frame[..3], &[0, 0, 0]);
        assert!(frame[3] <= 0 && frame[3] >= peak[0] && frame[4] <= 0 && frame[4] >= peak[1]);
    }
    for pair in lean.frames.windows(2) {
        let fastest =
            u64::from((pair[1][4] - pair[0][4]).unsigned_abs()) * 1_000 / lean.step_ms as u64;
        assert!(fastest <= 120, "{fastest} counts a second");
    }
    assert!((2_500_000..=3_000_000).contains(&lean.duration_us()));
    // It hands over 60 % in, and is said done all the way in: past the
    // hand-over point at a pace half as slow again, and before 0.8 s.
    let over = crate::blend::hand_over_at(lean).unwrap();
    assert_eq!(over, Duration::from_micros(lean.duration_us() * 4 / 29));
    let done = crate::body::TICK * clips::LEAN_IN_STEPS as u32;
    assert!(
        done >= over.mul_f32(1.5) && done <= Duration::from_millis(800),
        "{done:?}"
    );
    assert!(crate::blend::hand_over_at(&clips::LOOKS[0]).is_none());
}

/// A look at a thing is one someone in the room sees: farther than a glance
/// and held over a second; level 1 is the glance (`pai-act`'s).
#[test]
fn a_look_to_a_side_is_a_real_one_and_level_1_a_glance() {
    for (name, axis, far, near) in [
        ("look_left", 2, -200, -60),
        ("look_right", 2, 200, 60),
        ("look_down", 0, 100, 40),
    ] {
        let most = |clip: &clips::Clip| {
            let at = |frame: &&[i16; 5]| frame[axis].abs();
            clip.frames.iter().max_by_key(at).unwrap()[axis]
        };
        let (look, glance) = (
            clips::look(name, None).unwrap(),
            clips::look(name, Some(1)).unwrap(),
        );
        assert_eq!((most(look), most(glance)), (far, near), "{name}");
        assert_eq!((look.name, glance.name), (name, name));
        assert_eq!(look.frames[0], [0; 5]);
        assert_eq!(look.frames.last(), Some(&[0; 5]));
        let there = look.frames.iter().filter(|frame| frame[axis] == far);
        assert!(there.count() * 100 >= 1_200, "{name}");
    }
    assert!(clips::look("nod", None).is_none());
}

/// A look up is seen though a standing head has no room above it: by the
/// lamp's own geometry the arm alone tilts the camera more than 7 degrees up
/// and lifts it, without taking it back by more than a centimetre; and it is
/// held over a second. Level 1 stays the head's glance.
#[test]
fn a_look_up_is_made_by_the_arm() {
    let (look, glance) = (
        clips::look("look_up", None).unwrap(),
        clips::look("look_up", Some(1)).unwrap(),
    );
    assert_eq!((look.name, glance.name), ("look_up", "look_up"));
    assert!(clips::LOOKS.contains(glance));
    assert_eq!(look.frames[0], [0; 5]);
    assert_eq!(look.frames.last(), Some(&[0; 5]));
    let most = look.frames[look.frames.len() / 2];
    let there = look.frames.iter().filter(|frame| **frame == most);
    assert!(there.count() * 100 >= 1_200);
    let stand = crate::aim::SHAPES[0].1.map(f32::from);
    let mut arm = stand;
    arm[1] += f32::from(most[3]);
    arm[2] += f32::from(most[4]);
    let (way, at) = crate::aim::camera(stand);
    let (up, there) = crate::aim::camera(arm);
    let degrees = |way: [f64; 3]| way[2].asin().to_degrees();
    assert!(degrees(up) - degrees(way) > 7.0, "{up:?} from {way:?}");
    assert!(there[2] > at[2], "{there:?} from {at:?}");
    assert!(at[0] - there[0] < 0.01, "{there:?} from {at:?}");
}

/// A lean asked through `body/move` is said done once it is in
/// (`clips::LEAN_IN_STEPS`), so `pai-act`'s next move follows over its
/// way back. Its own end, when the look takes over, is not said again.
#[test]
fn a_lean_is_said_done_once_in_and_its_end_is_not_said_again() {
    let mut f = Fixture::new("pai-act.service");
    let (topic, kind) = (ActProgress::TOPIC, ActProgress::TYPE);
    let mut progress = f
        ._cleanup
        .0
        .subscribe_typed(topic, "progress", kind)
        .unwrap();
    let mut told = |wait| -> Option<ActProgress> {
        let message = progress.recv(Duration::from_millis(wait)).unwrap()?;
        let act: ActProgress = message.parse().unwrap();
        act.check().unwrap();
        assert_eq!(
            (act.id.as_str(), act.what.as_str()),
            ("lean-1", "move.lean")
        );
        Some(act)
    };
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 10_000_000;
    let at = |step, gesture, source| crate::body::Glimpse {
        step,
        gesture,
        gesture_source: source,
        ..Default::default()
    };
    assert!(f.ask("lean-1", "lean", Priority::Conversation, boot, until));
    let (_, _, lean) = f.door.borrow().take().unwrap();
    let began = 100;
    for step in began..began + clips::LEAN_IN_STEPS {
        f.door
            .borrow_mut()
            .step(&at(step, Some("lean"), Some(lean)), &[]);
    }
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
    f.door.borrow_mut().step(
        &at(began + clips::LEAN_IN_STEPS, Some("lean"), Some(lean)),
        &[],
    );
    let done = f.next();
    assert_eq!(
        (done.ask.as_str(), done.what.as_str(), done.outcome),
        ("lean-1", "move.lean", Went::Did)
    );
    // Told to have started once, as it began to play, then its one end.
    let (started, done) = (told(2_000).unwrap(), told(2_000).unwrap());
    assert_eq!(
        (started.status, done.status),
        (ActStatus::Started, ActStatus::Done)
    );
    assert!(started.at_us <= done.at_us && started.took_ms <= done.took_ms);
    assert!(told(40).is_none());
    // The look takes over the lean's way back, and plays to its end.
    assert!(f.ask("look-1", "look_right", Priority::Conversation, boot, until));
    let (_, _, look) = f.door.borrow().take().unwrap();
    for step in 140..150 {
        f.door
            .borrow_mut()
            .step(&at(step, Some("look_right"), Some(look)), &[]);
    }
    let mut over = at(150, None, None);
    over.gesture_finished = true;
    f.door.borrow_mut().step(&over, &[]);
    let end = f.next();
    assert_eq!(
        (end.ask.as_str(), end.outcome),
        ("look-1", Went::Did),
        "{end:?}"
    );
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

/// Contract 0.194: who asked a move comes by `body/move` too, from `pai-act` alone, and counts as it
/// did from the sender itself.
#[test]
fn an_ask_says_who_asked_it() {
    let ask = |more: Value| {
        let mut ask = json!({"claim": {
            "source": "pai-act", "priority": Priority::Skill,
            "clock_id": pai_bus::kernel_boot_id().unwrap(),
            "until_us": pai_bus::monotonic_us() + 5_000_000}});
        for (key, value) in more.as_object().unwrap() {
            ask[key] = value.clone();
        }
        ask
    };
    let mut act = Fixture::new("pai-act.service");
    // Each as (a program's, the height waits).
    for (id, more, told) in [
        ("plain", json!({}), (false, false)),
        ("thought", json!({"from": "thought"}), (false, false)),
        ("skill", json!({"from": "skill"}), (false, false)),
        ("computer", json!({"from": "computer"}), (true, true)),
        ("agent", json!({"from": "agent"}), (true, false)),
    ] {
        let reply = act.draw(id, "nod", &Value::Null, ask(more));
        assert!(reply.accepted, "{id}: {reply:?}");
        let (_, _, source) = act.door.borrow().take().unwrap();
        let asker = crate::claims::asker(Some(source));
        assert_eq!((asker.program, asker.app), told, "{id}");
        assert!(!asker.replace, "{id}");
    }
    // A paired computer's comes under its own name, which nobody else's may say.
    let paired = |from: &str| {
        let mut paired = ask(json!({"from": from}));
        paired["claim"]["source"] = json!("control:c_1");
        paired
    };
    let reply = act.draw("paired", "nod", &Value::Null, paired("computer"));
    assert!(reply.accepted, "{reply:?}");
    let (_, _, source) = act.door.borrow().take().unwrap();
    assert!(crate::claims::asker(Some(source)).replace);
    assert!(
        !act.draw("not", "nod", &Value::Null, paired("skill"))
            .accepted
    );
}

/// Each of the lamp's recordings, sent as an act will send it: its file's positions over the bus from
/// `pai-act`, taken frame for frame and said done at its end.
#[test]
fn every_recording_goes_through_the_door_as_an_act_sends_it() {
    let mut act = Fixture::new("pai-act.service");
    let ask = json!({"claim": {
        "source": "pai-act", "priority": Priority::Skill,
        "clock_id": pai_bus::kernel_boot_id().unwrap(),
        "until_us": pai_bus::monotonic_us() + 25_000_000}});
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../acts/recordings");
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for file in names {
        let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let name = format!("act-{}", file["name"].as_str().unwrap().replace('_', "-"));
        let drawn =
            json!({"step_ms": file["step_ms"], "frames": file["frames"], "path": "straight"});
        let reply = act.draw(&name, &name, &drawn, ask.clone());
        assert!(reply.accepted, "{name}: {reply:?}");
        let (clip, _, source) = act.door.borrow().take().unwrap();
        assert_eq!(json!(clip.frames), file["frames"], "{name}");
        // As recorded: not along the smooth path of a move somebody drew.
        assert_eq!(clip.path(), clips::Path::Straight, "{name}");
        let at = |step, gesture, finished| crate::body::Glimpse {
            step,
            gesture,
            gesture_source: gesture.and(Some(source)),
            gesture_finished: finished,
            ..Default::default()
        };
        let mut door = act.door.borrow_mut();
        door.step(&at(1, Some(clip.name), false), &[]);
        door.step(&at(2, None, true), &[]);
        drop(door);
        let end = act.next();
        assert_eq!((end.ask, end.outcome), (name, Went::Did));
    }
}

/// A look is said done as it is there (`Glimpse::gesture_there`), and `body/now` goes on naming its
/// ask while it holds; its own end is not said again.
#[test]
fn a_look_is_said_done_once_there_and_still_plays_under_its_ask() {
    use pai_msgs::BodyNow;
    let mut f = Fixture::new("pai-act.service");
    let mut now = f
        ._cleanup
        .0
        .subscribe_typed(BodyNow::TOPIC, "act", BodyNow::TYPE)
        .unwrap();
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    assert!(f.ask("look-1", "aim_left", Priority::Conversation, boot, until));
    let (_, _, look) = f.door.borrow().take().unwrap();
    let at = |there| Glimpse {
        gesture: Some("aim_left"),
        gesture_source: Some(look),
        gesture_asked: true,
        gesture_there: there,
        ..Default::default()
    };
    f.door.borrow_mut().step(&at(false), &[]);
    let early = f.outcomes.recv(Duration::from_millis(40)).unwrap();
    assert!(early.is_none(), "said before it was there");
    f.door.borrow_mut().step(&at(true), &[]);
    let done = f.next();
    assert_eq!(
        (done.ask.as_str(), done.what.as_str(), done.outcome),
        ("look-1", "move.aim_left", Went::Did)
    );
    // Said again each second: every word after the end, while it holds, still names it.
    let mut held = 0;
    while held < 2 {
        let message = now.recv(Duration::from_secs(3)).unwrap().expect("body/now");
        let said: BodyNow = message.parse().unwrap();
        if message.header.at_us > done.at_us {
            assert_eq!(said.ask.as_deref(), Some("look-1"), "{said:?}");
            held += 1;
        }
    }
    f.door.borrow_mut().step(
        &Glimpse {
            gesture_finished: true,
            ..Default::default()
        },
        &[],
    );
    let message = now.recv(Duration::from_secs(3)).unwrap().expect("body/now");
    assert_eq!(message.parse::<BodyNow>().unwrap().ask, None);
    let again = f.outcomes.recv(Duration::from_millis(60)).unwrap();
    assert!(again.is_none(), "its end is said twice");
}

/// One step of [`looks`]: when, what plays, whether it is there, the head's and base's goals, and
/// the arm's own (its lead taken off).
struct Looked {
    at: Duration,
    plays: Option<&'static str>,
    there: bool,
    goals: [u16; 3],
    arm: [f32; 2],
    /// The head's pitch, where its look has it and where its motor is.
    pitch: [u16; 2],
    /// Where the arm's motors are.
    arm_at: [u16; 2],
}

/// The whole-arm looks of `asks` in `pai-act`'s turns, each asked once the one before it was said
/// done, through the door and the motor loop, on a lamp whose servos' ranges are read. Talking, so
/// that the lamp leans as it does then.
fn looks(asks: &[(Duration, &'static str)]) -> (BodyReport, Vec<Looked>, Vec<RobotOutcome>) {
    let looked = looks_lifting(asks, None);
    assert_eq!(looked.0.stop, Stop::Cancelled, "{:?}", looked.0);
    looked
}

/// The same, of a lamp with a joint that lifts no faster than so many counts a second, against its
/// weight.
fn looks_lifting(
    asks: &[(Duration, &'static str)],
    lifts: Option<(usize, f32)>,
) -> (BodyReport, Vec<Looked>, Vec<RobotOutcome>) {
    let mut f = Fixture::new("pai-act.service");
    let mut due = std::collections::VecDeque::new();
    for (at, name) in asks {
        let ask = json!({"instead": null, "drawn": null, "claim": {
            "source": "mind", "priority": Priority::Conversation,
            "clock_id": pai_bus::kernel_boot_id().unwrap(),
            "until_us": pai_bus::monotonic_us() + 25_000_000}});
        let reply = f.draw(name, name, &Value::Null, ask);
        assert!(reply.accepted, "{name}: {reply:?}");
        due.push_back((*at, f.door.borrow().take().unwrap()));
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(30));
    for (servo, range) in lamp.servos.iter_mut().zip(PAI_75C9_RANGES) {
        servo.range = range;
    }
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.climb = lifts;
    let limits = Limits {
        own_ranges: true,
        app_reach: true,
        ..Limits::folded_with(Tuning {
            reach: [150, 15, 1, 250],
            speed: 120,
            servo_speed: 1_000,
            servo_acceleration: 60,
        })
        .unwrap()
    };
    let (time, seen_at) = (clock.time.clone(), clock.time.clone());
    let mut seen = Vec::new();
    let report = run_told(
        &mut lamp,
        &mut clock,
        limits,
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Speaking, 60)),
        || {
            let next = due.front().is_some_and(|(at, _)| time.get() >= *at);
            let (gesture, by, source) = match next.then(|| due.pop_front()).flatten() {
                Some((_, (clip, by, source))) => (Some(clip), by, Some(source)),
                None => (None, Priority::Conversation, None),
            };
            let asked = Asked {
                gesture,
                deadlines: f.door.borrow().deadlines(),
                ..Asked::default()
            };
            (asked, by, source)
        },
        |g| {
            seen.push(Looked {
                at: seen_at.get(),
                plays: g.gesture,
                there: g.gesture_there,
                goals: g.goals,
                arm: std::array::from_fn(|index| f32::from(g.arm_goals[index]) - g.arm_led[index]),
                pitch: [g.goals[0], g.positions[0]],
                arm_at: g.arm_positions,
            });
            f.door.borrow_mut().step(g, &[]);
        },
    );
    let ends = asks.iter().map(|_| f.next()).collect();
    let more = f.outcomes.recv(Duration::from_millis(60)).unwrap();
    assert!(more.is_none(), "an end is said twice");
    (report, seen, ends)
}

/// Peter-actor's HOLD on #12831 (8054368243): a look was said done as its goals were there, with a
/// slowly lifting head still 32 to 87 counts below them. It is done once the head is there, however
/// slowly it lifts, and before the look is over.
#[test]
fn a_look_is_said_done_only_once_a_slow_head_is_there() {
    let within = crate::lease::REST_SLACK;
    for (name, _) in crate::aim::MOVES {
        for lifts in [None, Some(60.0), Some(30.0)] {
            let slow = lifts.map(|most| (PITCH, most));
            let (report, seen, ends) = looks_lifting(&[(Duration::from_secs(12), name)], slow);
            assert_eq!(report.stop, Stop::Cancelled, "{report:?}");
            assert_eq!((ends[0].outcome, &ends[0].why), (Went::Did, &None));
            let from = seen.iter().position(|step| step.there);
            let from = from.unwrap_or_else(|| panic!("{name}, {lifts:?}: never there"));
            let holds = seen[from..]
                .iter()
                .take_while(|step| step.there)
                .collect::<Vec<_>>();
            let off = |step: &Looked| step.pitch[0].abs_diff(step.pitch[1]);
            let (first, last) = (holds[0], holds[holds.len() - 1]);
            eprintln!(
                "slow head: {name}, lifts {lifts:?}: there {:?}, {} counts off, holds {:?}",
                first.at,
                off(first),
                last.at - first.at
            );
            assert!(off(first) <= within, "{name}, {lifts:?}: {:?}", first.pitch);
            assert!(
                holds
                    .iter()
                    .all(|step| step.pitch[1].abs_diff(first.pitch[1]) <= within),
                "{name}, {lifts:?}: the head goes on after it is said there"
            );
            // Time for a picture in the hold, but for a head that needs nearly all of it to come up.
            let left = last.at - first.at;
            assert!(
                lifts == Some(30.0) || left >= Duration::from_secs(1),
                "{name}: {left:?}"
            );
        }
    }
}

/// Peter-actor's HOLD on #12831 (8055208205): of the looks `aim_desk` alone lifts the elbow, and an
/// elbow that lifts at 30 counts a second was called stopped 36 counts short of where it stops.
/// (What the body makes of so slow an arm on the way home is its guards', not the look's.)
#[test]
fn a_look_is_said_done_only_once_a_slow_arm_is_there() {
    const ELBOW: usize = 2;
    for lifts in [None, Some(60.0), Some(30.0)] {
        let slow = lifts.map(|most| (ELBOW, most));
        let (_, seen, ends) = looks_lifting(&[(Duration::from_secs(12), "aim_desk")], slow);
        assert_eq!((ends[0].outcome, &ends[0].why), (Went::Did, &None));
        let from = seen.iter().position(|step| step.there).unwrap();
        let holds = seen[from..]
            .iter()
            .take_while(|step| step.there)
            .collect::<Vec<_>>();
        let (first, last) = (holds[0], holds[holds.len() - 1]);
        eprintln!(
            "slow arm: lifts {lifts:?}: there {:?}, elbow {}, holds {:?}, ends at {}",
            first.at,
            first.arm_at[1],
            last.at - first.at,
            last.arm_at[1]
        );
        assert!(
            first.arm_at[1].abs_diff(last.arm_at[1]) <= crate::lease::THERE_WITHIN as u16,
            "{lifts:?}: the elbow goes on after it is said there: {:?} to {:?}",
            first.arm_at,
            last.arm_at
        );
        assert!(last.at - first.at >= Duration::from_secs(1), "{lifts:?}");
    }
}

/// Peter-actor's two finds on #12831 (8052533673): asked for in a row, the second look plays from
/// where the first holds the lamp, never `busy`, and its arm comes to where the same look alone
/// brings it, whenever it is asked: in the first one's hold, on its way back, or just after it, with
/// what that one's lead added still easing out.
#[test]
fn two_looks_in_a_row_each_come_to_where_they_look() {
    let secs = Duration::from_secs_f32;
    let there = |seen: &[Looked], name| -> (Duration, [u16; 3], [f32; 2]) {
        let first = seen
            .iter()
            .find(|step| step.plays == Some(name) && step.there);
        let from = first.unwrap_or_else(|| panic!("{name} is never there")).at;
        // Well into its hold, the talk's lean long gone.
        let held = seen.iter().find(|step| step.at >= from + secs(0.5));
        let held = held.unwrap();
        assert_eq!(held.plays, Some(name), "{name} doesn't hold");
        (from, held.goals, held.arm)
    };
    let (_, alone, ends) = looks(&[(secs(12.0), "aim_right")]);
    assert_eq!((ends[0].outcome, &ends[0].why), (Went::Did, &None));
    let (from, goals, arm) = there(&alone, "aim_right");
    let over = alone.iter().rfind(|step| step.plays == Some("aim_right"));
    let held_on = over.unwrap().at - from;
    eprintln!("aim_right alone: there at {from:?}, {goals:?} {arm:?}, plays on {held_on:?}");
    assert!(
        held_on >= secs(3.0),
        "nothing follows, and it held {held_on:?}"
    );

    for at in [15.0, 17.5, 18.5, 19.2] {
        let (report, seen, ends) = looks(&[(secs(12.0), "aim_left"), (secs(at), "aim_right")]);
        for (end, name) in ends.iter().zip(["aim_left", "aim_right"]) {
            assert_eq!(
                (end.ask.as_str(), end.outcome, &end.why),
                (name, Went::Did, &None),
                "asked at {at}: {end:?}"
            );
        }
        let (left_there, left, _) = there(&seen, "aim_left");
        let (right_there, now_goals, now_arm) = there(&seen, "aim_right");
        let began = seen.iter().find(|step| step.plays == Some("aim_right"));
        let began = began.unwrap().at;
        eprintln!(
            "aim_left at 12 s, there {left_there:?}; aim_right at {at} s: begins {began:?}, there {right_there:?}, {now_goals:?} {now_arm:?}, blends {:?}",
            report.blends
        );
        for joint in 0..2 {
            assert!(
                (now_arm[joint] - arm[joint]).abs() <= 2.0,
                "asked at {at}: the arm holds {now_arm:?}, alone {arm:?}"
            );
        }
        for joint in 0..3 {
            assert!(
                now_goals[joint].abs_diff(goals[joint]) <= 6,
                "asked at {at}: the head holds {now_goals:?}, alone {goals:?}"
            );
        }
        if at == 15.0 {
            // From the hold: straight over, without a stop at home and back.
            assert_eq!(report.blends.taken, 1, "{:?}", report.blends);
            assert!(began - secs(at) <= secs(1.0), "it begins at {began:?}");
            let way = i32::from(now_goals[2]) - i32::from(left[2]);
            let yaw: Vec<i32> = seen
                .iter()
                .filter(|step| (secs(at)..=right_there).contains(&step.at))
                .map(|step| i32::from(step.goals[2]) * way.signum())
                .collect();
            let mut most = yaw[0];
            for at in yaw {
                assert!(at >= most - 10, "the base turns back on its way");
                most = most.max(at);
            }
        }
    }
}

#[test]
fn every_named_move_plays_and_reports_once() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    for (id, name) in Request::NAMED
        .into_iter()
        .map(|name| (name, name))
        .chain([("absent", "look_at_face")])
    {
        let face = name == "look_at_face" && id != "absent";
        let mut yaw = Vec::new();
        let until = pai_bus::monotonic_us() + 10_000_000;
        assert!(
            f.ask(id, name, Priority::Conversation, boot, until),
            "{name}"
        );
        let (clip, priority, source) = f.door.borrow().take().unwrap();
        assert!(!idle::is_move(clip));
        // v1's moves play whole, as recorded (up to 18 s), and `droop` takes 10 s: a longer run.
        let v1 = crate::v1_moves::NAMES.iter().any(|(v1, _)| *v1 == name);
        let aim = crate::aim::named(name).is_some();
        let long = v1 || aim || Request::FELT.contains(&name);
        let (mut lamp, mut clock) = folded(Duration::from_secs(if long { 45 } else { 22 }));
        lamp.arm_moves = true;
        lamp.overload_clears = 1;
        let time = clock.time.clone();
        let mut pending = Some(clip);
        let report = run_told(
            &mut lamp,
            &mut clock,
            gesture_limits(),
            Some(HOME),
            Some(standing(100, 60)),
            Some(Looking::new([342, 200], [250, 120]).unwrap()),
            || Some((Mood::Resting, 0)),
            || {
                if time.get() >= Duration::from_secs(10)
                    && let Some(clip) = pending.take()
                {
                    return (
                        Asked {
                            gesture: Some(clip),
                            seen: Some(Seen {
                                face: face.then_some(crate::gaze::Sight {
                                    x: 0.5,
                                    y: 0.0,
                                    size: 0.2,
                                    turned: 0.0,
                                }),
                            }),
                            ..Asked::default()
                        },
                        priority,
                        Some(source),
                    );
                }
                (Asked::default(), priority, None)
            },
            |g| {
                if g.gesture == Some("look_at_face") {
                    yaw.push(g.goals[2]);
                }
                f.door.borrow_mut().step(g, &[]);
            },
        );
        assert_eq!(report.stop, Stop::Cancelled);
        let end = f.next();
        assert_eq!(end.ask, id);
        assert_eq!(end.what, format!("move.{name}"));
        assert_eq!(end.cause.as_deref(), Some("line-1"));
        if id == "absent" {
            assert_eq!(end.outcome, Went::Dropped);
            assert_eq!(end.why.as_deref(), Some("no_face"));
            assert!(yaw.is_empty());
        } else if name == Request::SHIFT {
            // Every other move stands this folded lamp up first.
            assert_eq!(end.outcome, Went::Dropped);
            assert_eq!(end.why.as_deref(), Some("not_standing"));
        } else if (v1 || crate::aim::named(name).is_some()) && end.outcome == Went::Dropped {
            // As recorded, an arm-heavy v1 move may be refused whole by V1's
            // anti-tip rule from this pose; never played cut.
            assert_eq!(end.why.as_deref(), Some("anti_tip"), "{end:?}");
            eprintln!("{name}: refused whole by the anti-tip rule from this pose");
        } else {
            assert_eq!(end.outcome, Went::Did, "{end:?}");
            if face {
                assert!(yaw.iter().any(|&goal| goal > yaw[0] + 60), "{yaw:?}");
            }
        }
    }
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

/// v1's `idle` asked by name (contract 0.86) under the energy level, as the product runs: it is played
/// as asked and told `did`, though the body's own shift at rest, which has
/// the same name, is told to nobody.
#[test]
fn an_asked_idle_is_told_under_the_energy_level_and_the_bodys_own_shift_is_not() {
    let limits = Limits {
        energy: true,
        ..gesture_limits()
    };
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 25_000_000;
    assert!(f.ask("calm", "idle", Priority::Conversation, boot, until));
    let (clip, priority, source) = f.door.borrow().take().unwrap();
    let (mut lamp, mut clock) = folded(Duration::from_secs(45));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut pending = Some(clip);
    let report = run_told(
        &mut lamp,
        &mut clock,
        limits,
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let one = (time.get() >= Duration::from_secs(12))
                .then(|| pending.take())
                .flatten();
            (
                Asked {
                    gesture: one,
                    ..Asked::default()
                },
                priority,
                one.map(|_| source),
            )
        },
        |g| f.door.borrow_mut().step(g, &[]),
    );
    assert_eq!(report.stop, Stop::Cancelled, "{report:?}");
    let end = f.next();
    assert_eq!((end.ask.as_str(), end.what.as_str()), ("calm", "move.idle"));
    assert_eq!((end.outcome, end.why), (Went::Did, None));
    assert!(idle::is_move(&clips::IDLE));
    for level in 1..=5 {
        let asked = crate::v1_moves::played("idle", Some(level)).unwrap();
        assert!(!idle::is_move(asked), "{level}");
        assert!(idle::is_move(crate::energy::livelier(&clips::IDLE, level)));
    }
}

/// A curious move (piece Q) plays at the level its asker chose: the body
/// takes that level's clip of it (`crate::curious`), and no level is level 1.
#[test]
fn a_curious_move_plays_at_the_level_asked() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    for (id, level) in [
        ("perk-1", None),
        ("perk-5", Some(5_u8)),
        ("perk-2", Some(2)),
    ] {
        let mut body = serde_json::json!({"id":id,"cause":"step-1","move":"perk_up",
        "claim":{"source":"mind","priority":"conversation","clock_id":boot,
            "until_us":pai_bus::monotonic_us() + 10_000_000}});
        if let Some(level) = level {
            body["level"] = level.into();
        }
        let reply: BodyMoveReply =
            serde_json::from_value(f.client.call(id, &body, Duration::from_secs(2)).unwrap())
                .unwrap();
        assert!(reply.accepted, "{id}: {reply:?}");
        let (clip, ..) = f.door.borrow().take().unwrap();
        let wanted = crate::curious::played("perk_up", level.unwrap_or(1)).unwrap();
        assert!(std::ptr::eq(clip, wanted), "{id}");
    }
}

/// `nod` and `headshake` asked by name with no `level` play as recorded, as v1's others do (the
/// product owner, 26 Dec); level 1 is still the small one.
#[test]
fn a_nod_asked_with_no_level_plays_as_recorded() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    for (name, own) in [("nod", &clips::NOD), ("headshake", &clips::HEADSHAKE)] {
        let body = serde_json::json!({"id":name,"cause":"step-1","move":name,
        "claim":{"source":"mind","priority":"conversation","clock_id":boot,
            "until_us":pai_bus::monotonic_us() + 10_000_000}});
        let reply: BodyMoveReply =
            serde_json::from_value(f.client.call(name, &body, Duration::from_secs(2)).unwrap())
                .unwrap();
        assert!(reply.accepted, "{name}: {reply:?}");
        let (clip, ..) = f.door.borrow().take().unwrap();
        let recorded = crate::energy::livelier(own, 5);
        assert_eq!(
            (clip.name, clip.step_ms, clip.frames),
            (own.name, recorded.step_ms, recorded.frames),
            "{name}"
        );
        assert_ne!(clip.frames, own.frames, "{name}");
        let small = crate::v1_moves::played(name, Some(1)).unwrap();
        assert_eq!(small.frames, own.frames, "{name}");
    }
}

/// The moves the shipped skills drew, by file name.
fn shipped() -> Vec<(String, Value)> {
    let skills = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../skills");
    let mut found = Vec::new();
    for skill in std::fs::read_dir(skills).unwrap() {
        let Ok(moves) = std::fs::read_dir(skill.unwrap().path().join("moves")) else {
            continue;
        };
        for file in moves {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let mut drawn: Value = serde_json::from_str(&text).unwrap();
            let name = drawn.as_object_mut().unwrap().remove("name").unwrap();
            found.push((name.as_str().unwrap().to_owned(), drawn));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[test]
fn every_move_the_shipped_skills_drew_is_taken() {
    let moves = shipped();
    assert!(moves.len() >= 12, "{}", moves.len());
    // Eight asks may be open at once, and none of these is played here.
    for few in moves.chunks(8) {
        let mut f = Fixture::new("pai-act.service");
        for (name, drawn) in few {
            let reply = f.draw(name, name, drawn, json!({}));
            assert!(reply.accepted, "{name}: {reply:?}");
            let (clip, priority, source) = f.door.borrow().take().unwrap();
            assert_eq!((clip.name, priority), (name.as_str(), Priority::Skill));
            assert_eq!(source.as_str(), "skill:feelings");
            assert_eq!(json!(clip.frames), drawn["frames"]);
        }
    }
}

#[test]
fn a_move_a_skill_drew_plays_and_ends_once_under_its_own_ask() {
    let mut f = Fixture::new("pai-act.service");
    let (_, drawn) = shipped()
        .into_iter()
        .find(|(name, _)| name == "perk")
        .unwrap();
    assert!(f.draw("run-7.a1", "perk", &drawn, json!({})).accepted);
    let (clip, priority, source) = f.door.borrow().take().unwrap();
    let (mut lamp, mut clock) = folded(Duration::from_secs(22));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut pending = Some(clip);
    let mut pitch = Vec::new();
    let report = run_told(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let gesture = (time.get() >= Duration::from_secs(10))
                .then(|| pending.take())
                .flatten();
            let from = gesture.map(|_| source);
            (
                Asked {
                    gesture,
                    ..Asked::default()
                },
                priority,
                from,
            )
        },
        |g| {
            if g.gesture == Some("perk") {
                pitch.push(g.goals[0]);
            }
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!(report.stop, Stop::Cancelled);
    assert!(pitch.iter().any(|&goal| goal + 60 < pitch[0]), "{pitch:?}");
    let end = f.next();
    assert_eq!(
        (end.ask.as_str(), end.what.as_str()),
        ("run-7.a1", "move.perk")
    );
    assert_eq!(
        (end.cause.as_deref(), end.outcome),
        (Some("run-7"), Went::Did)
    );
    let more = f.outcomes.recv(Duration::from_millis(40)).unwrap();
    assert!(more.is_none(), "one outcome for one ask");
}

#[test]
fn a_drawn_move_is_held_to_the_bodys_own_checks_and_to_who_may_draw() {
    let frames = vec![[0; 5]; 21];
    let still = json!({"step_ms": 100, "frames": frames});
    let mut far = still.clone();
    far["frames"][10] = json!([0, 0, 0, 0, 4_000]);
    let mut f = Fixture::new("pai-act.service");
    let why = |reply: BodyMoveReply| reply.why.unwrap_or_default();
    assert_eq!(why(f.draw("far", "wave", &far, json!({}))), "unplayable");
    // Never under a name the body plays itself.
    for name in ["nod", "look_left", "look_at_face", "called", "settle"] {
        let reply = f.draw(name, name, &still, json!({}));
        assert_eq!(why(reply), "unplayable", "{name}");
    }
    let one = json!({"step_ms": 100, "frames": [[0, 0, 0, 0, 0]]});
    assert_eq!(why(f.draw("one", "wave", &one, json!({}))), "refused");
    assert!(f.door.borrow().take().is_none(), "none reached the servos");
    // The same move goes on under a renewal; another one of its name does not.
    let until = pai_bus::monotonic_us() + 20_000_000;
    let mut claim = json!({"source": "skill:feelings", "priority": "skill",
        "clock_id": pai_bus::kernel_boot_id().unwrap(), "until_us": until});
    assert!(f.draw("wave-1", "wave", &still, json!({})).accepted);
    let renews = json!({"renews": "wave-1", "claim": claim});
    assert!(f.draw("wave-2", "wave", &still, renews).accepted);
    let mut other = still.clone();
    other["frames"][10] = json!([5, 0, 0, 0, 0]);
    claim["until_us"] = json!(until + 1_000_000);
    let renews = json!({"renews": "wave-1", "claim": claim});
    assert_eq!(
        why(f.draw("wave-3", "wave", &other, renews.clone())),
        "refused"
    );
    // A refused ask keeps no move, and the next one is still taken.
    for n in 0..3 {
        let name = format!("other-{n}");
        assert_eq!(why(f.draw(&name, &name, &still, renews.clone())), "refused");
    }
    assert!(f.draw("last", "last", &still, json!({})).accepted);
}

#[test]
fn a_face_turn_uses_the_measured_camera_and_forgets_old_faces() {
    let lens = Looking::new([342, 200], [250, 120]).unwrap();
    let mut target = crate::gaze::FaceTarget::default();
    let seen = Some(Seen {
        face: Some(crate::gaze::Sight {
            x: -0.5,
            y: 0.5,
            size: 0.2,
            turned: 0.0,
        }),
    });
    let now = Duration::from_secs(1);
    target.observe(now, seen, Some(lens), [20., 0.]);
    let turn = target.turn(now, lens, [0., 0.]).unwrap();
    assert_eq!(turn, [-151., 100.]);
    assert!(
        target
            .turn(
                now + crate::lease::FACE_IN_VIEW + Duration::from_millis(1),
                lens,
                [0.; 2]
            )
            .is_none()
    );
    // An empty sight keeps it until its sight limit (pai-attention says one
    // after any look that misses its focused face); a lamp with no lens
    // keeps none.
    target.observe(now, Some(Seen { face: None }), Some(lens), [20., 0.]);
    assert_eq!(target.turn(now, lens, [0.; 2]), Some([-151., 100.]));
    target.observe(now, Some(Seen { face: None }), None, [20., 0.]);
    assert!(target.turn(now, lens, [0.; 2]).is_none());
}

#[test]
fn expired_or_unknown_moves_never_reach_a_servo() {
    let mut f = Fixture::new("pai-act.service");
    let clock = pai_bus::kernel_boot_id().unwrap();
    let now = pai_bus::monotonic_us();
    let until = now + 20_000_000;
    assert!(!f.ask("unknown", "not_a_clip", Priority::Skill, clock, until));
    assert!(!f.ask("old", "nod", Priority::Skill, clock, now));
    assert!(!f.ask("far", "nod", Priority::Skill, clock, now + 40_000_000));
    assert!(!f.ask("boot", "nod", Priority::Skill, "other", until));
    assert!(f.door.borrow().take().is_none());
    assert!(f.ask("skill", "nod", Priority::Skill, clock, until));
    assert!(f.ask("skill", "nod", Priority::Skill, clock, until));
    assert!(f.door.borrow().take().is_some());
    assert!(f.door.borrow().take().is_none());
}

/// The stream's step actions come by pai-act, which ranks the lamp's own
/// minds' moves (the PM's 09:39 and 10:05 on #12464): a move by name up to
/// conversation, never person (a step's cause is no person's ask), never a
/// drawn move, and each ends once as the body's outcome. The retired choice's
/// unit asks nothing.
#[test]
fn pai_act_asks_up_to_a_persons_own_ask_and_never_as_safety() {
    assert!(!crate::claims::CALLERS.contains(&Writer::new("pai-choice.service", "pai")));
    let mut f = Fixture::new("pai-act.service");
    let clock = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    assert!(!f.ask("safety", "nod", Priority::Safety, clock, until));
    assert!(f.door.borrow().take().is_none(), "none reached the servos");
    assert!(f.ask("step-1", "nod", Priority::Conversation, clock, until));
    assert!(f.door.borrow().take().is_some());
    assert!(f.ask("step-2", "nod", Priority::Skill, clock, until));
    // What a person asked for, under the line it came from (each ask here has a cause).
    assert!(f.ask("person", "nod", Priority::Person, clock, until));
}

/// Stage 1, seam 1: a skill's step comes through `pai-act`, which passes the skill's own drawn move
/// on unread. The body's checks are the same whoever sends it.
#[test]
fn a_skills_drawn_move_passed_on_by_pai_act_is_taken_under_the_same_checks() {
    let still = json!({"step_ms": 100, "frames": vec![[0; 5]; 21]});
    let mut far = still.clone();
    far["frames"][10] = json!([0, 0, 0, 0, 4_000]);
    let mut f = Fixture::new("pai-act.service");
    let far = f.draw("far", "wave", &far, json!({}));
    assert_eq!(far.why.as_deref(), Some("unplayable"));
    let own = f.draw("own", "nod", &still, json!({}));
    assert_eq!(own.why.as_deref(), Some("unplayable"));
    assert!(f.door.borrow().take().is_none(), "none reached the servos");
    assert!(f.draw("wave", "wave", &still, json!({})).accepted);
    assert_eq!(f.door.borrow().take().unwrap().0.name, "wave");
}

/// Stage 1, seam 1: a move already on its way as the person said stop isn't played after it. One
/// asked since is, and so is one that doesn't say when it was asked.
#[test]
fn a_move_asked_before_a_stop_is_told_from_one_asked_after_it() {
    let still = json!({"step_ms": 100, "frames": vec![[0; 5]; 21]});
    let mut f = Fixture::new("pai-act.service");
    // The words at 700, and the gate's stop at 1,000.
    let stop = |at_us| crate::stop_in::When {
        at_us,
        said_us: 700,
    };
    let mut late = |id: &str, more: Value, stopped: Option<u64>| {
        assert!(f.draw(id, "wave", &still, more).accepted);
        let source = f.door.borrow().take().unwrap().2;
        crate::claims::asked_before(source, stopped.map(stop))
    };
    assert!(late("before", json!({"asked_at_us": 999}), Some(1_000)));
    assert!(!late("as", json!({"asked_at_us": 1_000}), Some(1_000)));
    assert!(!late("after", json!({"asked_at_us": 1_001}), Some(1_000)));
    assert!(!late("no-stop", json!({"asked_at_us": 999}), None));
    assert!(!late("unsaid", json!({}), Some(1_000)));
    // A person asked for it: by when they did, not by when the ask was made (contract 0.122).
    let said = |said_us: u64| json!({"asked_at_us": 900, "said_us": said_us});
    assert!(late("said-before", said(699), Some(1_000)));
    assert!(!late("said-after", said(700), Some(1_000)));
}

#[test]
fn same_named_asks_get_distinct_results_and_the_person_wins() {
    let mut f = Fixture::new("pai-act.service");
    let clock = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    for (id, priority) in [
        ("first", Priority::Skill),
        ("person", Priority::Person),
        ("last", Priority::Skill),
    ] {
        assert!(f.ask(id, "nod", priority, clock, until));
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(22));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut due = VecDeque::from([10000, 10120, 10240]);
    let mut called = false;
    let report = run_told(
        &mut lamp,
        &mut clock,
        Limits {
            look_at_name: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let ms = time.get().as_millis();
            if due.front().is_some_and(|&at| ms >= at) {
                due.pop_front();
                let (clip, priority, source) = f.door.borrow().take().unwrap();
                return (
                    Asked {
                        gesture: Some(clip),
                        ..Asked::default()
                    },
                    priority,
                    Some(source),
                );
            }
            let call = !called && ms >= 1000;
            called |= call;
            (
                Asked {
                    called: call,
                    ..Asked::default()
                },
                Priority::Conversation,
                None,
            )
        },
        |g| f.door.borrow_mut().step(g, &[]),
    );
    assert_eq!(report.stop, Stop::Cancelled);
    let mut ends: Vec<_> = (0..4).map(|_| f.next()).collect();
    ends.sort_by_key(|e| e.ask.clone());
    let summary: Vec<_> = ends
        .iter()
        .map(|e| (e.ask.as_str(), e.outcome, e.by.as_deref()))
        .collect();
    assert_eq!(ends[0].what, "move.called", "{summary:?}");
    assert_eq!(ends[0].from, Some(pai_msgs::OutcomeFrom::Reflex));
    assert!(ends[1..].iter().all(|end| end.from.is_none()));
    assert_eq!(ends[0].outcome, Went::Did);
    assert_eq!(
        summary[1..],
        [
            ("first", Went::Cut, Some("mind")),
            ("last", Went::Dropped, Some("mind")),
            ("person", Went::Did, None)
        ]
    );
    assert!(
        ends[1..]
            .iter()
            .all(|e| e.cause.as_deref() == Some("line-1"))
    );
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

/// Turning to someone (the PM's 14:50 on #12464, Peter-actor's A): `pai-act` grants
/// attention's turn and cuts a move of the stream's under way by asking `look_at_face` at
/// `conversation`, over the `skill` it sends the stream's moves at. The body's own rule does
/// it: the stronger claim wins, and the lean is told `cut`. Another move at `conversation`,
/// such as one of `pai-act`'s own, ties the turn and keeps the body: the turn is the one
/// dropped. (A move a person asked for by voice comes from the mind at `person`, above the
/// turn, and plays on.) And a turn with no face to turn to is dropped `no_face` as it comes,
/// so it cuts nothing.
#[test]
fn pai_acts_turn_to_someone_cuts_the_streams_move_but_not_a_tie_nor_with_no_face() {
    // (what plays, a face in view, the lean's end, the turn's end and why)
    let cases = [
        (Priority::Skill, true, Went::Cut, None),
        (
            Priority::Conversation,
            true,
            Went::Did,
            Some((Went::Dropped, None)),
        ),
        (
            Priority::Skill,
            false,
            Went::Did,
            Some((Went::Dropped, Some("no_face"))),
        ),
    ];
    for (playing, face, lean_ends, turn_ends) in cases {
        let mut f = Fixture::new("pai-act.service");
        let clock = pai_bus::kernel_boot_id().unwrap();
        let until = pai_bus::monotonic_us() + 20_000_000;
        assert!(f.ask("stream", "lean", playing, clock, until));
        assert!(f.ask("turn", "look_at_face", Priority::Conversation, clock, until));
        let (mut lamp, mut clock) = folded(Duration::from_secs(22));
        lamp.arm_moves = true;
        lamp.overload_clears = 1;
        let time = clock.time.clone();
        // The lean is about 2.9 s; the turn comes half a second into it.
        let mut due = VecDeque::from([10_000, 10_500]);
        // Someone sits to one side the whole time, or nobody, and the eyes look every 150 ms.
        let mut last = Duration::ZERO;
        let report = run_told(
            &mut lamp,
            &mut clock,
            gesture_limits(),
            Some(HOME),
            Some(standing(100, 60)),
            Some(Looking::new([342, 200], [250, 120]).unwrap()),
            || Some((Mood::Resting, 0)),
            || {
                let now = time.get();
                let seen = (now.saturating_sub(last) >= Duration::from_millis(150)).then(|| {
                    last = now;
                    Seen {
                        face: face.then_some(crate::gaze::Sight {
                            x: 0.4,
                            y: 0.0,
                            size: 0.2,
                            turned: 0.0,
                        }),
                    }
                });
                let ms = now.as_millis();
                if due.front().is_some_and(|&at| ms >= at) {
                    due.pop_front();
                    let (clip, priority, source) = f.door.borrow().take().unwrap();
                    return (
                        Asked {
                            gesture: Some(clip),
                            seen,
                            ..Asked::default()
                        },
                        priority,
                        Some(source),
                    );
                }
                (
                    Asked {
                        seen,
                        ..Asked::default()
                    },
                    Priority::Conversation,
                    None,
                )
            },
            |g| f.door.borrow_mut().step(g, &[]),
        );
        assert_eq!(report.stop, Stop::Cancelled);
        let mut ends: Vec<_> = (0..2).map(|_| f.next()).collect();
        ends.sort_by_key(|e| e.ask.clone());
        let summary: Vec<_> = ends
            .iter()
            .map(|e| (e.ask.as_str(), e.outcome, e.why.as_deref(), e.by.as_deref()))
            .collect();
        let (stream, turn) = (&ends[0], &ends[1]);
        assert_eq!((stream.ask.as_str(), turn.ask.as_str()), ("stream", "turn"));
        assert_eq!(
            stream.outcome, lean_ends,
            "{playing:?} face {face}: {summary:?}"
        );
        match turn_ends {
            // The stronger claim wins: the lean is cut by the turn, which goes on.
            None => {
                assert_eq!(stream.by.as_deref(), Some("mind"), "{summary:?}");
                assert_eq!(stream.by_ask.as_deref(), Some("turn"), "{summary:?}");
                assert_ne!(turn.outcome, Went::Dropped, "{summary:?}");
            }
            Some((outcome, why)) => {
                assert_eq!(
                    turn.outcome, outcome,
                    "{playing:?} face {face}: {summary:?}"
                );
                if let Some(why) = why {
                    assert_eq!(turn.why.as_deref(), Some(why), "{summary:?}");
                } else {
                    // A tie keeps the holder: the turn never began, and says who held it.
                    assert_eq!(turn.by.as_deref(), Some("mind"), "{summary:?}");
                    assert_eq!(turn.by_ask.as_deref(), Some("stream"), "{summary:?}");
                }
            }
        }
        assert!(ends.iter().all(|e| e.cause.as_deref() == Some("line-1")));
    }
}

#[test]
fn queued_expiry_and_shutdown_each_finish_an_accepted_ask_once() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    for id in ["expires", "shutdown"] {
        assert!(f.ask(id, "nod", Priority::Conversation, boot, until));
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(12));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut sent = false;
    run_told(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            if !sent && time.get() >= Duration::from_secs(9) {
                sent = true;
                let (clip, priority, mut source) = f.door.borrow().take().unwrap();
                // Advance just the claim past its deadline, without a sleep.
                source.claim.as_mut().unwrap().until_us = 0;
                return (
                    Asked {
                        gesture: Some(clip),
                        ..Asked::default()
                    },
                    priority,
                    Some(source),
                );
            }
            (Asked::default(), Priority::Conversation, None)
        },
        |g| {
            assert_ne!(g.gesture, Some("nod"));
            f.door.borrow_mut().step(g, &[])
        },
    );
    let expired = f.next();
    assert_eq!(
        (
            expired.ask.as_str(),
            expired.outcome,
            expired.why.as_deref()
        ),
        ("expires", Went::Dropped, Some("expired"))
    );
    drop(f.door);
    let stopped: RobotOutcome = f
        .outcomes
        .recv(Duration::from_secs(2))
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        (
            stopped.ask.as_str(),
            stopped.outcome,
            stopped.why.as_deref()
        ),
        ("shutdown", Went::Dropped, Some("stopped"))
    );
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

#[test]
fn waiting_and_unplugging_release_all_eight_tickets_without_moving() {
    for unplug in [false, true] {
        let mut f = Fixture::new("pai-act.service");
        let boot = pai_bus::kernel_boot_id().unwrap();
        let until = pai_bus::monotonic_us() + 20_000_000;
        for i in 0..8 {
            assert!(f.ask(&format!("held-{i}"), "nod", Priority::Skill, boot, until));
        }
        let duration = Duration::from_secs(5);
        let (mut lamp, mut clock) = if unplug {
            folded(duration)
        } else {
            knocked(duration, None)
        };
        let report = run_told(
            &mut lamp,
            &mut clock,
            if unplug {
                gesture_limits()
            } else {
                let_go_when_refused()
            },
            Some(HOME),
            unplug.then(|| standing(100, 90)),
            None,
            || None,
            || {
                let mut request = Asked {
                    unplug,
                    ..Asked::default()
                };
                if let Some((clip, rank, source)) = f.door.borrow().take() {
                    request.gesture = Some(clip);
                    return (request, rank, Some(source));
                }
                (request, Priority::Conversation, None)
            },
            |g| {
                assert!(g.gesture.is_none());
                if !unplug {
                    assert!(g.waiting.is_some());
                }
                f.door.borrow_mut().step(g, &[]);
            },
        );
        assert_eq!(report.stop, Stop::Cancelled);
        for i in 0..8 {
            let result = f.next();
            assert_eq!(result.ask, format!("held-{i}"));
            assert_eq!(result.cause.as_deref(), Some("line-1"));
            assert_eq!(result.outcome, Went::Dropped);
            assert_eq!(
                result.why.as_deref(),
                Some(if unplug { "paused" } else { "waiting" })
            );
        }
        assert!(f.ask("next", "nod", Priority::Skill, boot, until));
    }
}

#[test]
fn a_socket_cannot_claim_person_and_a_stop_mid_move_is_a_cut() {
    let mut f = Fixture::new("pai-act.service");
    assert!(f.ask(
        "stretch",
        "stretching",
        Priority::Conversation,
        pai_bus::kernel_boot_id().unwrap(),
        pai_bus::monotonic_us() + 20_000_000
    ));
    let (mut lamp, mut clock) = folded(Duration::from_millis(11200));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.may_take_hold = true;
    let time = clock.time.clone();
    let mut sent = false;
    let mut second = false;
    let report = run_told(
        &mut lamp,
        &mut clock,
        Limits {
            arbitration: false,
            ..gesture_limits()
        },
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Reading, 60)),
        || {
            if !sent && time.get() >= Duration::from_secs(8) {
                sent = true;
                let (clip, rank, source) = f.door.borrow().take().unwrap();
                return (
                    Asked {
                        gesture: Some(clip),
                        ..Asked::default()
                    },
                    rank,
                    Some(source),
                );
            }
            if !second && time.get() >= Duration::from_secs(9) {
                second = true;
                return (
                    Asked {
                        gesture: Some(&crate::clips::NOD),
                        ..Asked::default()
                    },
                    Priority::Person,
                    Source::new("person"),
                );
            }
            (Asked::default(), Priority::Conversation, None)
        },
        |g| {
            assert_ne!(g.gesture, Some("nod"));
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!(report.stop, Stop::Cancelled);
    // Claimed and legacy results have independent queues.
    let mut ends = [f.next(), f.next()];
    ends.sort_by(|a, b| a.what.cmp(&b.what));
    let [nod, stopped] = ends;
    assert_eq!(
        (nod.what.as_str(), nod.outcome, nod.by.as_deref()),
        ("move.nod", Went::Dropped, Some("mind"))
    );

    assert_eq!(
        (stopped.ask.as_str(), stopped.outcome),
        ("stretch", Went::Cut)
    );
}

#[test]
fn renewal_extends_the_original_even_at_capacity_without_replaying_it() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 10_000_000;
    for i in 0..8 {
        assert!(f.ask(&format!("ask-{i}"), "nod", Priority::Skill, boot, until));
    }
    let (clip, _, source) = f.door.borrow().take().unwrap();
    let mut renewal = serde_json::json!({"id":"renew","renews":"ask-0","move":"nod","cause":"line-1",
    "claim":{"source":"mind","clock_id":boot,"priority":"skill","until_us":until+10_000_000}});
    let call = |client: &mut Client, id: &str, mut body: serde_json::Value| {
        body["id"] = id.into();
        client.call(id, &body, Duration::from_secs(2)).unwrap()["accepted"]
            .as_bool()
            .unwrap()
    };
    for (id, path, value) in [
        ("other", "/cause", "line-2"),
        ("source", "/claim/source", "other"),
        ("raised", "/claim/priority", "person"),
        ("changed", "/move", "stretching"),
        ("missing", "/renews", "missing-ask"),
    ] {
        let mut bad = renewal.clone();
        *bad.pointer_mut(path).unwrap() = value.into();
        assert!(!call(&mut f.client, id, bad));
    }
    assert!(call(&mut f.client, "renew", renewal.clone()));
    assert!(!call(&mut f.client, "unchanged", renewal.clone()));
    let mut door = f.door.borrow_mut();
    assert_eq!(door.deadlines().until(source), Some(until + 10_000_000));
    for _ in 1..8 {
        assert!(door.take().is_some());
    }
    assert!(door.take().is_none());
    door.step(
        &Glimpse {
            gesture: Some(clip.name),
            gesture_source: Some(source),
            ..Default::default()
        },
        &[],
    );
    door.step(
        &Glimpse {
            gesture_finished: true,
            ..Default::default()
        },
        &[],
    );
    drop(door);
    let result = f.next();
    assert_eq!((result.ask.as_str(), result.outcome), ("ask-0", Went::Did));
    renewal["claim"]["until_us"] = (until + 11_000_000).into();
    assert!(!call(&mut f.client, "late", renewal));
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

/// Stage 1, seam 1: whoever asked a move can end that one and nothing else, playing or waiting. It
/// eases out as any other cut, long before its claim would lapse.
#[test]
fn an_asker_ends_the_one_move_it_names_and_no_other() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 25_000_000;
    let end = |f: &mut Fixture, id: &str, what: &str| -> BodyMoveReply {
        let body = json!({"id": id, "end": what});
        let reply = f.client.call(id, &body, Duration::from_secs(2)).unwrap();
        serde_json::from_value(reply).unwrap()
    };
    assert!(f.ask("nod-1", "nod", Priority::Conversation, boot, until));
    let nod = f.door.borrow().take().unwrap();
    assert!(f.ask("dance", "stretching", Priority::Conversation, boot, until));
    assert!(f.ask("nod-2", "nod", Priority::Conversation, boot, until));
    // One waiting at the door goes before a servo hears of it.
    assert!(end(&mut f, "end-1", "nod-2").accepted);
    assert_eq!(
        end(&mut f, "end-2", "no-such").why.as_deref(),
        Some(pai_msgs::BodyMoveEnd::OVER)
    );
    let deadlines = f.door.borrow().deadlines();
    assert!(!deadlines.expired(Some(nod.2)), "the others play on");

    let (mut lamp, mut clock) = folded(Duration::from_secs(24));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let (mut asked, mut ended) = (false, false);
    let mut began = None;
    let still_there = std::cell::Cell::new(None);
    let report = run_told(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let deadlines = f.door.borrow().deadlines();
            let quiet = Asked {
                deadlines,
                ..Asked::default()
            };
            if !asked && time.get() >= Duration::from_secs(9) {
                asked = true;
                let (clip, priority, source) = f.door.borrow().take().unwrap();
                assert_eq!(clip.name, "stretching");
                return (
                    Asked {
                        gesture: Some(clip),
                        ..quiet
                    },
                    priority,
                    Some(source),
                );
            }
            if began.is_none() && still_there.get().is_some() {
                began = Some(time.get());
            }
            if !ended && began.is_some_and(|at| time.get() >= at + Duration::from_secs(1)) {
                ended = true;
                assert_eq!(still_there.get(), Some("stretching"));
                let body = json!({"id": "end-3", "end": "dance"});
                let reply = f
                    .client
                    .call("end-3", &body, Duration::from_secs(2))
                    .unwrap();
                assert_eq!(reply["accepted"], true);
            }
            (quiet, Priority::Conversation, None)
        },
        |g| {
            still_there.set(g.gesture);
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!((report.stop, still_there.get()), (Stop::Cancelled, None));
    let mut ends = [f.next(), f.next()];
    ends.sort_by_key(|end| end.ask.clone());
    let told: Vec<_> = ends
        .iter()
        .map(|end| (end.ask.as_str(), end.outcome, end.why.as_deref()))
        .collect();
    let why = Some(pai_msgs::BodyMoveEnd::WHY);
    assert_eq!(
        told,
        [("dance", Went::Cut, why), ("nod-2", Went::Dropped, why)]
    );
    // Ended once: there is nothing left to end.
    assert_eq!(
        end(&mut f, "end-4", "dance").why.as_deref(),
        Some(pai_msgs::BodyMoveEnd::OVER)
    );
}

/// Stage 1, seam 1: `body/now` says which ask really plays, or that the look on a call does, and
/// that a move is over only once its outcome is out.
#[test]
fn what_plays_now_is_said_by_its_ask_or_as_the_reflex_it_is() {
    use pai_msgs::BodyNow;
    let mut f = Fixture::new("pai-act.service");
    let mut now = f
        ._cleanup
        .0
        .subscribe_typed(BodyNow::TOPIC, "act", BodyNow::TYPE)
        .unwrap();
    // The next one that differs from the last: it is also said again each second.
    let mut last = None;
    let mut next = |changed: bool| loop {
        let message = now.recv(Duration::from_secs(3)).unwrap().expect("body/now");
        let said: BodyNow = message.parse().unwrap();
        said.check().unwrap();
        let what = (said.ask, said.reflex.or(said.other.then(|| "other".into())));
        if !changed || last.as_ref() != Some(&what) {
            last = Some(what.clone());
            return (what, said.since_us);
        }
    };
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    assert_eq!(next(true).0, (None, None));
    assert!(f.ask("step-1", "nod", Priority::Conversation, boot, until));
    let (clip, _, source) = f.door.borrow().take().unwrap();
    let playing = |name, source| Glimpse {
        gesture: Some(name),
        gesture_source: source,
        ..Default::default()
    };
    let before = pai_bus::monotonic_us();
    f.door
        .borrow_mut()
        .step(&playing(clip.name, Some(source)), &[]);
    let (what, since) = next(true);
    assert_eq!(what, (Some("step-1".into()), None));
    assert!((before..=pai_bus::monotonic_us()).contains(&since));
    // Cut by the look on a call: the reflex has no ask, whatever tag the body still keeps.
    let called = clips::CALLED.name;
    f.door
        .borrow_mut()
        .step(&playing(called, Some(source)), &[]);
    let mut what = next(true).0;
    // Its end may be read a moment before the look is.
    if what == (None, None) {
        what = next(true).0;
    }
    assert_eq!(what, (None, Some(BodyNow::CALLED.into())));
    let cut = f.outcomes.recv(Duration::ZERO).unwrap();
    let cut: RobotOutcome = cut.expect("said first").parse().unwrap();
    assert_eq!((cut.ask.as_str(), cut.outcome), ("step-1", Went::Cut));
    f.door.borrow_mut().step(&Glimpse::default(), &[]);
    assert_eq!(next(true).0, (None, None));
    assert_eq!(next(false).0, (None, None), "said again each second");
    // A move that still comes by the mood socket is nobody's ask, and is said all the same; the
    // body's own shift at rest isn't.
    // Asked, v1's `idle` has the name of a shift, and is told as the asked move it is.
    let asked = |name, source| Glimpse {
        gesture_asked: true,
        ..playing(name, source)
    };
    for (name, source) in [
        ("nod", None),
        ("nod", Source::new("person")),
        ("idle", None),
    ] {
        f.door.borrow_mut().step(&asked(name, source), &[]);
        assert_eq!(next(true).0, (None, Some("other".into())), "{name}");
        f.door.borrow_mut().step(&playing("idle", None), &[]);
        assert_eq!(next(true).0, (None, None));
    }
}

/// #12872, contract 0.148: `body/now` says since when it sits as it sits, whatever its head plays
/// meanwhile, and anew once it has changed how it sits.
#[test]
fn how_long_it_has_sat_so_is_said_beside_what_plays() {
    use pai_msgs::BodyNow;
    let f = Fixture::new("pai-act.service");
    let mut now = f
        ._cleanup
        .0
        .subscribe_typed(BodyNow::TOPIC, "thought", BodyNow::TYPE)
        .unwrap();
    // The first said that is as wanted; each change is said at once and again each second.
    let mut until = |sits: bool, plays: bool| {
        for _ in 0..4 {
            let message = now.recv(Duration::from_secs(3)).unwrap().expect("body/now");
            let said: BodyNow = message.parse().unwrap();
            said.check().unwrap();
            if (said.sits_since_us.is_some(), said.other) == (sits, plays) {
                return said.sits_since_us;
            }
        }
        panic!("never said: sits {sits}, plays {plays}");
    };
    let sits = |sits, nods: bool| Glimpse {
        sits,
        gesture: nods.then_some("nod"),
        gesture_asked: nods,
        ..Default::default()
    };
    assert_eq!(until(false, false), None);
    let before = pai_bus::monotonic_us();
    f.door.borrow_mut().step(&sits(true, false), &[]);
    let since = until(true, false).unwrap();
    assert!((before..=pai_bus::monotonic_us()).contains(&since));
    f.door.borrow_mut().step(&sits(true, true), &[]);
    assert_eq!(
        until(true, true),
        Some(since),
        "a nod is no other way of sitting"
    );
    f.door.borrow_mut().step(&sits(false, true), &[]);
    assert_eq!(until(false, true), None);
    f.door.borrow_mut().step(&sits(true, false), &[]);
    assert!(until(true, false).unwrap() > since);
}

#[test]
fn a_call_with_a_face_has_one_reflex_without_a_glance() {
    let mut f = Fixture::new("pai-act.service");
    let (mut lamp, mut clock) = folded(Duration::from_secs(15));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut called = false;
    let report = run_told(
        &mut lamp,
        &mut clock,
        Limits {
            look_at_name: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(standing(100, 60)),
        Some(Looking::new([342, 200], [250, 120]).unwrap()),
        || Some((Mood::Resting, 0)),
        || {
            let call = !called && time.get() >= Duration::from_secs(1);
            called |= call;
            (
                Asked {
                    called: call,
                    seen: Some(Seen {
                        face: Some(crate::gaze::Sight {
                            x: 0.,
                            y: 0.,
                            size: 0.2,
                            turned: 0.,
                        }),
                    }),
                    ..Asked::default()
                },
                Priority::Conversation,
                None,
            )
        },
        |g| f.door.borrow_mut().step(g, &[]),
    );
    assert_eq!((report.calls, report.gestures), (1, 0));
    let outcome = f.next();
    assert_eq!(
        (outcome.what.as_str(), outcome.outcome),
        ("move.called", Went::Did)
    );
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

#[test]
fn hand_yield_and_stalled_joint_are_not_successful_moves() {
    let mut f = Fixture::new("pai-act.service");
    for id in ["hand", "joint"] {
        assert!(f.ask(
            id,
            "nod",
            Priority::Conversation,
            pai_bus::kernel_boot_id().unwrap(),
            pai_bus::monotonic_us() + 20_000_000
        ));
        let (clip, _, source) = f.door.borrow().take().unwrap();
        let mut door = f.door.borrow_mut();
        door.step(
            &Glimpse {
                gesture: Some(clip.name),
                gesture_source: Some(source),
                ..Glimpse::default()
            },
            &[],
        );
        let mut g = Glimpse {
            hand: id == "hand",
            ..Glimpse::default()
        };
        if !g.hand {
            g.gesture_fates.push_told(
                (clip.name, "ended: joint could not keep up"),
                Told {
                    source: Some(source),
                    by: None,
                },
            );
        }
        door.step(&g, &[]);
    }
    let mut results = [f.next(), f.next(), f.next()];
    results.sort_by_key(|r| r.what == "move.yield");
    let [hand, failed, yielded] = results;
    assert_eq!(
        (hand.ask.as_str(), hand.outcome, hand.by.as_deref()),
        ("hand", Went::Cut, Some("person"))
    );
    assert_eq!(
        (failed.ask.as_str(), failed.outcome, failed.why.as_deref()),
        ("joint", Went::Failed, Some("servo"))
    );
    assert_eq!(
        (yielded.what.as_str(), yielded.outcome),
        ("move.yield", Went::Did)
    );
}

#[test]
fn lapsed_tickets_are_reaped_even_if_the_observer_missed_their_fates() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 400_000;
    for i in 0..8 {
        assert!(f.ask(&format!("lost-{i}"), "nod", Priority::Skill, boot, until));
    }
    let mut stale = Vec::new();
    for _ in 0..8 {
        stale.push(f.door.borrow().take().unwrap().2);
    }
    f.door.borrow_mut().step(
        &Glimpse {
            gesture: Some("nod"),
            gesture_source: Some(stale[0]),
            ..Default::default()
        },
        &[],
    );
    let mut ids = std::collections::HashSet::new();
    for _ in 0..8 {
        let end = f.next();
        assert_eq!(end.why.as_deref(), Some("expired"));
        assert_eq!(
            end.outcome,
            if end.ask == "lost-0" {
                Went::Cut
            } else {
                Went::Dropped
            }
        );
        assert!(ids.insert(end.ask));
    }
    let later = pai_bus::monotonic_us() + 20_000_000;
    for i in 0..8 {
        assert!(f.ask(&format!("new-{i}"), "nod", Priority::Skill, boot, later));
    }
    let mut door = f.door.borrow_mut();
    assert!(door.deadlines().expired(Some(stale[0])));
    door.step(&Glimpse::default(), &[]);
    for _ in 0..8 {
        let (_, _, source) = door.take().unwrap();
        assert_eq!(door.deadlines().until(source), Some(later));
        door.step(
            &Glimpse {
                gesture: Some("nod"),
                gesture_source: Some(source),
                ..Default::default()
            },
            &[],
        );
        door.step(
            &Glimpse {
                gesture_finished: true,
                ..Default::default()
            },
            &[],
        );
    }
    drop(door);
    for i in 0..8 {
        let end = f.next();
        assert_eq!(end.ask, format!("new-{i}"));
        assert_eq!(end.outcome, Went::Did);
    }
}

#[test]
fn the_ask_that_wakes_a_moved_rest_is_dropped_on_restart() {
    let mut f = Fixture::new("pai-act.service");
    assert!(f.ask(
        "wake",
        "nod",
        Priority::Conversation,
        pai_bus::kernel_boot_id().unwrap(),
        pai_bus::monotonic_us() + 20_000_000
    ));
    let secs = Duration::from_secs;
    let (mut lamp, mut clock) = ranged(LAMP_F76A_RANGES, secs(60));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    lamp.may_take_hold = true;
    lamp.goal_turns_torque_on = true;
    lamp.hands = vec![
        (secs(10), secs(15), 2, 2268.0),
        (secs(10), secs(15), PITCH, 1980.0),
        (secs(10), secs(15), 0, 2215.0),
    ];
    let time = clock.time.clone();
    let mut up = v2_stand(false);
    up.awake = secs(8);
    let report = run_told(
        &mut lamp,
        &mut clock,
        Limits {
            rest_lets_go: true,
            rest_glance: true,
            torque_on: true,
            wake: true,
            ..gesture_limits()
        },
        Some(HOME),
        Some(up),
        None,
        || Some((Mood::Resting, 60)),
        || {
            let mut request = breathing(time.get());
            if time.get() >= secs(30)
                && let Some((clip, rank, source)) = f.door.borrow().take()
            {
                request.gesture = Some(clip);
                return (request, rank, Some(source));
            }
            (request, Priority::Conversation, None)
        },
        |g| f.door.borrow_mut().step(g, &[]),
    );
    assert_eq!(report.stop, Stop::Cancelled);
    assert!(report.rest_releases > 0);
    let result = f.next();
    assert_eq!(
        (result.ask.as_str(), result.outcome, result.why.as_deref()),
        ("wake", Went::Dropped, Some("hand"))
    );
}

#[test]
fn a_missed_last_sample_preserves_the_clips_end() {
    let (_, _, last) = nod_with_silence(None);
    let (mut lamp, mut clock) = folded(Duration::from_secs(14));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let mut nod = once(Duration::from_secs(1), false);
    let mut missed = false;
    let mut finished = 0;
    let report = run_alive(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 5)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let mut request = nod(time.get());
            if !missed && time.get() > last {
                missed = true;
                request.missed_by_test = 1;
            }
            request
        },
        |g| {
            if g.gesture_finished {
                finished += 1
            }
        },
    );
    assert_eq!(report.missed_reads, 1);
    assert_eq!(finished, 1);
}

#[test]
fn limp_rest_reports_a_pending_slump_and_an_ask_from_a_missed_read_once() {
    let mut f = Fixture::new("pai-act.service");
    let boot = pai_bus::kernel_boot_id().unwrap();
    let until = pai_bus::monotonic_us() + 20_000_000;
    for id in ["pending", "blind"] {
        assert!(f.ask(id, "nod", Priority::Skill, boot, until));
    }
    let ((mut report, _, _), _, _) = nod_with_silence(None);
    let before = report.missed_reads;
    let (mut lamp, mut clock) = folded(Duration::from_secs(1));
    lamp.silent_from = Some(Duration::ZERO);
    lamp.silent_until = Some(TICK);
    let mut bus = Bus::new(&mut lamp, &mut clock, None);
    let (_, _, pending) = f.door.borrow().take().unwrap();
    bus.deferred.push_told(
        ("nod", "dropped: slump"),
        Told {
            source: Some(pending),
            by: None,
        },
    );
    let_go(
        &mut bus,
        &mut report,
        &[],
        (TICK * 4, None),
        (&mut || None, &mut || {
            if let Some((clip, rank, source)) = f.door.borrow().take() {
                return (
                    Asked {
                        gesture: Some(clip),
                        ..Asked::default()
                    },
                    rank,
                    Some(source),
                );
            }
            (Asked::default(), Priority::Conversation, None)
        }),
        &mut |g| f.door.borrow_mut().step(g, &[]),
        Glimpse::default(),
    )
    .unwrap();
    assert!(report.missed_reads > before);
    for id in ["pending", "blind"] {
        let result = f.next();
        assert_eq!((result.ask.as_str(), result.outcome), (id, Went::Dropped));
    }
    assert!(
        f.outcomes
            .recv(Duration::from_millis(40))
            .unwrap()
            .is_none()
    );
}

/// `name` played three times on a standing lamp, whose head's pitch cannot
/// lift (go under) `stop`: each end, and how far that head went in it.
fn played_against(
    stop: Option<f32>,
    name: &str,
    level: Option<u8>,
) -> Vec<(Went, Option<String>, u16)> {
    played_within(stop, name, level, gesture_limits())
}

/// As [`played_against`], under `limits` (with the product's give-way and
/// limp).
fn played_within(
    stop: Option<f32>,
    name: &str,
    level: Option<u8>,
    limits: Limits,
) -> Vec<(Went, Option<String>, u16)> {
    played_on(name, level, limits, |lamp| {
        lamp.floor = stop.map(|at| (PITCH, at, 60));
    })
}

/// As [`played_within`], on a lamp `set` as the test wants it.
fn played_on(
    name: &str,
    level: Option<u8>,
    limits: Limits,
    set: impl FnOnce(&mut Lamp),
) -> Vec<(Went, Option<String>, u16)> {
    let mut f = Fixture::new("pai-act.service");
    let mut waiting = Vec::new();
    for id in ["third", "second", "first"] {
        assert!(f.ask_at(
            id,
            name,
            level,
            Priority::Conversation,
            pai_bus::kernel_boot_id().unwrap(),
            pai_bus::monotonic_us() + 25_000_000
        ));
        waiting.push(f.door.borrow().take().unwrap());
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(45));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    set(&mut lamp);
    let time = clock.time.clone();
    let mut next = Duration::from_secs(12);
    let mut spans: Vec<(u16, u16)> = Vec::new();
    let mut was = false;
    let report = run_told(
        &mut lamp,
        &mut clock,
        Limits {
            give_way: Some(GiveWay::Return),
            limp: true,
            ..limits
        },
        Some(HOME),
        Some(standing(100, 600)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let one = (time.get() >= next).then(|| waiting.pop()).flatten();
            if one.is_some() {
                next += Duration::from_secs(10);
            }
            (
                Asked {
                    gesture: one.map(|one| one.0),
                    ..Asked::default()
                },
                Priority::Conversation,
                one.map(|one| one.2),
            )
        },
        |g| {
            let on = g.gesture == Some(name);
            let at = g.positions[0];
            if on && !was {
                spans.push((at, at));
            } else if on {
                let span = spans.last_mut().unwrap();
                *span = (span.0.min(at), span.1.max(at));
            }
            was = on;
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!(report.stop, Stop::Cancelled, "{report:?}");
    assert_eq!(spans.len(), 3);
    spans
        .into_iter()
        .map(|(low, high)| {
            let end = f.next();
            (end.outcome, end.why, high - low)
        })
        .collect()
}

/// The main test lamp's head lifts no farther than about 1,904 (21 Dec,
/// #11876), and its body told each `look_up` as done, the head never having
/// moved. A nod there still goes down, a look to the side is the base's, and
/// a look up that isn't a glance is the arm's.
#[test]
fn a_move_the_head_could_not_make_is_not_told_as_done() {
    let servo = Some("servo".to_owned());
    for (outcome, why, went) in played_against(Some(1_904.0), "look_up", Some(1)) {
        assert_eq!((outcome, &why, went), (Went::Failed, &servo, 0));
    }
    for name in ["nod", "look_down", "look_left", "look_up"] {
        for (outcome, why, _) in played_against(Some(1_904.0), name, None) {
            assert_eq!((outcome, why), (Went::Did, None), "{name}");
        }
    }
    for (outcome, why, went) in played_against(None, "look_up", Some(1)) {
        assert_eq!((outcome, why), (Went::Did, None));
        assert!(went >= 35, "{went}");
    }
}

/// A `look_up` the body's own bound holds: stood up, the head's upward floor
/// (`Limits::pitch_floor`) where the head already is, 1,900. The head never
/// moves, as on a servo that can't lift (above), but the body never asked it
/// to, so the move ends `failed`, `why` `reach` (Peter-actor on #12464,
/// c7994411350). A nod there still goes down, and a look to the side is the
/// base's.
#[test]
fn a_move_the_bodys_own_bound_held_is_told_as_the_reach() {
    let reach = Some("reach".to_owned());
    let held = Limits {
        pitch_floor: 1_900,
        ..gesture_limits()
    };
    for (outcome, why, went) in played_within(None, "look_up", Some(1), held) {
        assert_eq!((outcome, &why), (Went::Failed, &reach));
        assert!(went <= 5, "{went}");
    }
    for name in ["nod", "look_left", "look_up"] {
        for (outcome, why, _) in played_within(None, name, None, held) {
            assert_eq!((outcome, why), (Went::Did, None), "{name}");
        }
    }
}

/// A `look_up` whose shoulder and elbow are both blocked where they stand, the
/// head with no room above it. The body wrote the whole look before it told
/// the stalled joints to stop pushing, so it's the servos that didn't follow,
/// never the body's own reach (Peter-actor's read, #12831 c8025395969).
#[test]
fn a_look_up_with_the_arm_blocked_is_not_told_as_the_bodys_reach() {
    let ends = played_on("look_up", None, gesture_limits(), |lamp| {
        lamp.floor = Some((PITCH, 1_904.0, 60));
        lamp.walls = vec![(1, 2_654.0), (2, 2_604.0)];
    });
    for (outcome, why, _) in ends {
        assert_ne!(outcome, Went::Did);
        assert_ne!(why.as_deref(), Some("reach"));
    }
}

/// A look to the side from a base already turned to the end of the lamp's own
/// reach: the body cuts it there, and that is no servo's fault (the two reads
/// of #12214). From home the same look goes all its way.
#[test]
fn a_turn_the_body_cut_at_its_own_reach_is_not_a_servo_that_failed() {
    for (turned, least, most) in [(None, 55, 65), (Some(250.0), 0, 10)] {
        let (mut lamp, mut clock) = folded(Duration::from_secs(22));
        lamp.arm_moves = true;
        lamp.overload_clears = 1;
        let time = clock.time.clone();
        let mut look = clips::LOOKS.iter().find(|clip| clip.name == "look_right");
        let (mut yaws, mut ends) = (Vec::new(), Vec::new());
        let report = run_told(
            &mut lamp,
            &mut clock,
            gesture_limits(),
            Some(HOME),
            Some(standing(100, 60)),
            None,
            || Some((Mood::Speaking, 60)),
            || {
                // The turned look holds the body as a paired computer's
                // does, so the look to the side is that computer's own:
                // under the lease only the holder's ask plays (the PM's
                // 12:04 on #12464).
                let held = turned.is_some() && time.get() >= Duration::from_secs(6);
                (
                    Asked {
                        gesture: (time.get() >= Duration::from_secs(14))
                            .then(|| look.take())
                            .flatten(),
                        held,
                        aim: turned.map(|yaw| [yaw, 0.0]),
                        replace: held,
                        ..Asked::default()
                    },
                    if held {
                        Priority::Skill
                    } else {
                        Priority::Conversation
                    },
                    held.then(|| Source::new("control:c_1")).flatten(),
                )
            },
            |g| {
                if g.gesture == Some("look_right") {
                    yaws.push(g.positions[2]);
                }
                if g.gesture_finished {
                    ends.push(g.gesture_short);
                }
            },
        );
        assert_eq!(report.stop, Stop::Cancelled, "{report:?}");
        let went = yaws.iter().max().unwrap() - yaws.iter().min().unwrap();
        assert!((least..=most).contains(&went), "{turned:?}: {went}");
        assert_eq!(ends, [false], "{turned:?}");
    }
}

/// How a drawn move given the head by `pai-act` and what was asked `after` it began each ended, by
/// ask, and how many blends were made. `next` is what the second says it takes the place of; without
/// one it comes as a person's by the mood socket, and has no ask.
fn after_a_turn(
    after: Duration,
    next: Option<Value>,
) -> (Vec<(String, Went, Option<String>)>, u32) {
    let mut f = Fixture::new("pai-act.service");
    let mut frames = vec![[0i16; 5]; 31];
    for (at, frame) in frames.iter_mut().enumerate() {
        let part = at as f32 / 30.0 * std::f32::consts::PI;
        frame[2] = (part.sin() * 100.0).round() as i16;
    }
    let drawn = json!({"step_ms": 100, "frames": frames, "hand_over_at_ms": 2_000});
    let claim = |by: Priority| {
        json!({"source": "mind", "priority": by,
            "clock_id": pai_bus::kernel_boot_id().unwrap(),
            "until_us": pai_bus::monotonic_us() + 25_000_000})
    };
    // The first at `person`, the second at `skill`: ranked, the second would never play.
    let first = json!({"instead": null, "claim": claim(Priority::Person)});
    assert!(f.draw("dance", "wave", &drawn, first).accepted);
    let mut first = f.door.borrow().take();
    let by_socket = next.is_none();
    let mut second = next.map(|instead| {
        let more = json!({"instead": instead, "claim": claim(Priority::Skill)});
        assert!(f.draw("next", "wave-2", &drawn, more).accepted);
        f.door.borrow().take().unwrap()
    });
    if by_socket {
        second = Some((
            clips::named("nod").unwrap(),
            Priority::Person,
            Source::new("person").unwrap(),
        ));
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(24));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let seen_at = clock.time.clone();
    let began = std::cell::Cell::new(None);
    let report = run_told(
        &mut lamp,
        &mut clock,
        blend_limits(None),
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let quiet = Asked {
                deadlines: f.door.borrow().deadlines(),
                ..Asked::default()
            };
            let due = if time.get() < Duration::from_secs(9) {
                None
            } else if first.is_some() {
                first.take()
            } else if began.get().is_some_and(|at| time.get() >= at + after) {
                second.take()
            } else {
                None
            };
            match due {
                Some((clip, by, source)) => {
                    let asked = Asked {
                        gesture: Some(clip),
                        ..quiet
                    };
                    (asked, by, Some(source))
                }
                None => (quiet, Priority::Conversation, None),
            }
        },
        |g| {
            // The motor loop tells an asked move from the body's own, for `body/now`.
            let asked = matches!(g.gesture, Some("wave" | "wave-2" | "nod"));
            assert_eq!(g.gesture_asked, asked, "{:?}", g.gesture);
            if g.gesture == Some("wave") && began.get().is_none() {
                began.set(Some(seen_at.get()));
            }
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!(report.stop, Stop::Cancelled);
    let mut ends: Vec<_> = (0..2)
        .map(|_| f.next())
        .inspect(|end| {
            // Only one that came with no id of its asker's says what it came from.
            let unasked = !["dance", "next"].contains(&end.ask.as_str());
            let from = unasked.then_some(pai_msgs::OutcomeFrom::Other);
            assert_eq!(end.from, from, "{end:?}");
            // One that lost to the other says which ask that was.
            let lost = [Some("replaced"), Some(Request::PLAYING)].contains(&end.why.as_deref());
            let other = if end.ask == "dance" { "next" } else { "dance" };
            assert_eq!(end.by_ask.as_deref(), lost.then_some(other), "{end:?}");
        })
        .map(|end| (end.ask, end.outcome, end.why))
        .collect();
    ends.sort_by(|a, b| a.0.cmp(&b.0));
    (ends, report.blends.taken)
}

/// Stage 1, seam 1: an ask by `pai-act` says which move it takes the place of, and the body weighs no
/// rank: it checks that this is what plays. On its way home the old one is blended over, before that
/// it eases out. Another's move there, or one from the mood socket, leaves what plays alone.
#[test]
fn an_ask_takes_the_place_of_the_move_it_names_and_of_no_other() {
    // One from the mood socket is another's, whether it says who sent it or not.
    let deadlines = crate::claims::Deadlines::EMPTY;
    let mut f = Fixture::new("pai-act.service");
    let still = json!({"step_ms": 100, "frames": vec![[0; 5]; 21]});
    assert!(
        f.draw("own", "wave", &still, json!({"instead": null}))
            .accepted
    );
    let own = f.door.borrow().take().map(|motion| motion.2);
    for there in [None, Source::new("person")] {
        assert_eq!(deadlines.may_take(own, there), Some(false));
    }
    drop(f);
    let ms = Duration::from_millis;
    let said = |ends: &[(String, Went, Option<String>)]| -> Vec<(String, Went, String)> {
        let end = |(ask, went, why): &(String, Went, Option<String>)| {
            (ask.clone(), *went, why.clone().unwrap_or_default())
        };
        ends.iter().map(end).collect()
    };
    let is = |ask: &str, went: Went, why: &str| (ask.to_owned(), went, why.to_owned());
    // Named, in its middle: eased out, then the next plays whole.
    let (ends, blends) = after_a_turn(ms(1_000), Some(json!("dance")));
    let cut = is("dance", Went::Cut, "replaced");
    let did = is("next", Went::Did, "");
    assert_eq!((said(&ends), blends), (vec![cut.clone(), did.clone()], 0));
    // Named, on its way home: one runs into the other.
    let (ends, blends) = after_a_turn(ms(2_100), Some(json!("dance")));
    assert_eq!((said(&ends), blends), (vec![cut, did.clone()], 1));
    // Asked with nothing there, or for one that is over, while the first plays.
    for instead in [Value::Null, json!("long-gone")] {
        let (ends, _) = after_a_turn(ms(1_000), Some(instead));
        let first = is("dance", Went::Did, "");
        let next = is("next", Went::Dropped, Request::PLAYING);
        assert_eq!(said(&ends), [first, next]);
    }
    // A person's nod by the mood socket has no turn: it is told so, and cuts nothing.
    let (ends, _) = after_a_turn(ms(1_000), None);
    let ends = said(&ends);
    assert!(ends.contains(&is("dance", Went::Did, "")), "{ends:?}");
    let nod = ends.iter().find(|end| end.0 != "dance").unwrap();
    assert_eq!((nod.1, nod.2.as_str()), (Went::Dropped, Request::PLAYING));
    // The same, once the first is really over.
    let (ends, _) = after_a_turn(ms(5_000), Some(json!("dance")));
    assert_eq!(said(&ends), [is("dance", Went::Did, ""), did]);
}

/// An ask the body refuses at its door ends once, as `dropped` with the reply's own why: `pai-act`
/// passes asks on, so nobody else would tell the mind that asked. The same id again is no new ask.
#[test]
fn an_ask_refused_at_the_door_ends_once_as_dropped() {
    let mut f = Fixture::new("pai-act.service");
    let clock = pai_bus::kernel_boot_id().unwrap();
    let now = pai_bus::monotonic_us();
    let until = now + 20_000_000;
    assert!(!f.ask("no-clip", "not_a_clip", Priority::Skill, clock, until));
    assert!(!f.ask("no-clip", "nod", Priority::Skill, clock, until));
    let still = json!({"step_ms": 100, "frames": vec![[0; 5]; 21]});
    assert!(!f.draw("own-name", "nod", &still, json!({})).accepted);
    // A renewal of nothing is part of an ask that has had its end.
    let more = json!({"renews": "no-clip"});
    assert!(!f.draw("again", "wave", &still, more).accepted);
    assert!(f.ask("nod-1", "nod", Priority::Skill, clock, until));
    let told: Vec<_> = (0..2)
        .map(|_| f.next())
        .map(|end| (end.ask, end.what, end.outcome, end.why, end.cause))
        .collect();
    let is = |ask: &str, what: &str, why: &str, cause: &str| {
        let (why, cause) = (Some(why.to_owned()), Some(cause.to_owned()));
        (ask.to_owned(), what.to_owned(), Went::Dropped, why, cause)
    };
    assert_eq!(
        told,
        [
            is("no-clip", "move.not_a_clip", "refused", "line-1"),
            is("own-name", "move.nod", "unplayable", "run-7"),
        ]
    );
    let more = f.outcomes.recv(Duration::from_millis(100)).unwrap();
    assert!(more.is_none(), "one end each, and none for one taken");
}

/// How a nod by `pai-act` ends when, from its ask on, the stand asked of the lamp is `share` at each
/// moment since: `(outcome, why)`.
fn a_nod_as_it_stands(
    instead: bool,
    share: impl Fn(Duration) -> Option<f32>,
) -> (Went, Option<String>) {
    let mut f = Fixture::new("pai-act.service");
    let mut body = json!({"id": "nod-1", "cause": "line-1", "move": "nod", "claim": {
        "source": "mind", "priority": "skill",
        "clock_id": pai_bus::kernel_boot_id().unwrap(),
        "until_us": pai_bus::monotonic_us() + 25_000_000}});
    if instead {
        body["instead"] = Value::Null;
    }
    let reply = f.client.call("nod-1", &body, Duration::from_secs(2));
    assert_eq!(reply.unwrap()["accepted"], true);
    let mut nod = f.door.borrow().take();
    let (mut lamp, mut clock) = folded(Duration::from_secs(28));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let time = clock.time.clone();
    let asked_at = Duration::from_secs(9);
    let report = run_told(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 60)),
        None,
        || Some((Mood::Resting, 0)),
        || {
            let now = time.get();
            let mut asked = Asked {
                deadlines: f.door.borrow().deadlines(),
                stand_share: now.checked_sub(asked_at).and_then(&share),
                ..Asked::default()
            };
            if now >= asked_at
                && let Some((clip, by, source)) = nod.take()
            {
                asked.gesture = Some(clip);
                return (asked, by, Some(source));
            }
            (asked, Priority::Conversation, None)
        },
        |g| f.door.borrow_mut().step(g, &[]),
    );
    assert_eq!(report.stop, Stop::Cancelled);
    let end = f.next();
    assert_eq!(end.ask, "nod-1");
    (end.outcome, end.why)
}

/// Stage 1, seam 1: a move whose turn has come isn't thrown away because the lamp takes long to
/// stand. It waits until it stands, and is told as failed if the lamp isn't to stand at all.
#[test]
fn a_move_whose_turn_came_waits_until_the_lamp_stands() {
    // Up and down for 8 s, never still, then left at its height.
    let restless = |since: Duration| {
        let share = if (since.as_millis() / 400).is_multiple_of(2) {
            0.4
        } else {
            1.0
        };
        (since < Duration::from_secs(8)).then_some(share)
    };
    assert_eq!(a_nod_as_it_stands(true, restless), (Went::Did, None));
    assert_eq!(a_nod_as_it_stands(false, restless).0, Went::Dropped);
    let down = |_| Some(0.0);
    assert_eq!(
        a_nod_as_it_stands(true, down),
        (Went::Failed, Some("not_standing".to_owned()))
    );
}

/// How the lamp stood each step, and how each ask ended: `(ask, went, why, by_ask)`.
struct Stood {
    at: Vec<(Duration, f32)>,
    ends: Vec<(String, Went, Option<String>, Option<String>)>,
}
impl Stood {
    fn when(&self, seconds: u64) -> f32 {
        let at = Duration::from_secs(seconds);
        self.at.iter().find(|(now, _)| *now >= at).unwrap().1
    }
    fn end(&self, ask: &str) -> (Went, Option<&str>, Option<&str>) {
        let mut ends = self.ends.iter().filter(|end| end.0 == ask);
        let (_, went, why, by_ask) = ends
            .next()
            .unwrap_or_else(|| panic!("{ask}: no end in {:?}", self.ends));
        assert!(ends.next().is_none(), "{ask}: told twice");
        (*went, why.as_deref(), by_ask.as_deref())
    }
}

/// A lamp whose own clocks keep it up 10 s, asked by `pai-act` for these moves (when, name, and what
/// each takes the place of, each ask with its move's name), with `more` around it.
fn stood(
    seconds: u64,
    asks: &[(u64, &'static str, Option<&str>)],
    mood: impl Fn(u64) -> Mood,
    more: impl Fn(u64, Asked) -> Asked,
) -> Stood {
    stood_for(Priority::Conversation, seconds, asks, mood, more)
}

/// [`stood`], asked at this priority.
fn stood_for(
    priority: Priority,
    seconds: u64,
    asks: &[(u64, &'static str, Option<&str>)],
    mood: impl Fn(u64) -> Mood,
    more: impl Fn(u64, Asked) -> Asked,
) -> Stood {
    let mut f = Fixture::new("pai-act.service");
    let frames: Vec<[i16; 5]> = (0..=30)
        .map(|at| {
            [
                0,
                0,
                ((at as f32 / 30.0 * std::f32::consts::PI).sin() * 100.0) as i16,
                0,
                0,
            ]
        })
        .collect();
    let drawn = json!({"step_ms": 100, "frames": frames});
    let mut due = std::collections::VecDeque::new();
    for (at, name, instead) in asks {
        let mut ask = json!({"instead": instead, "claim": {
            "source": "mind", "priority": priority,
            "clock_id": pai_bus::kernel_boot_id().unwrap(),
            "until_us": pai_bus::monotonic_us() + 25_000_000}});
        match *name {
            "wave" => {}
            // The same move, for the lamp as it is.
            "glance" => {
                ask["drawn"] = drawn.clone();
                ask["drawn"]["as_it_is"] = json!(true);
            }
            _ => ask["drawn"] = Value::Null,
        }
        let reply = f.draw(name, name, &drawn, ask);
        assert!(reply.accepted, "{name}: {reply:?}");
        due.push_back((Duration::from_secs(*at), f.door.borrow().take().unwrap()));
    }
    let (mut lamp, mut clock) = folded(Duration::from_secs(seconds));
    lamp.arm_moves = true;
    lamp.overload_clears = 1;
    let (time, seen_at) = (clock.time.clone(), clock.time.clone());
    let heard = clock.time.clone();
    let mut at = Vec::new();
    let report = run_told(
        &mut lamp,
        &mut clock,
        gesture_limits(),
        Some(HOME),
        Some(standing(100, 10)),
        Some(Looking::new([342, 200], [250, 120]).unwrap()),
        || Some((mood(heard.get().as_secs()), 0)),
        || {
            let next = due.front().is_some_and(|(at, _)| time.get() >= *at);
            let (clip, by, source) = match next.then(|| due.pop_front()).flatten() {
                Some((_, (clip, by, source))) => (Some(clip), by, Some(source)),
                None => (None, priority, None),
            };
            let asked = Asked {
                gesture: clip,
                deadlines: f.door.borrow().deadlines(),
                ..Asked::default()
            };
            (more(time.get().as_secs(), asked), by, source)
        },
        |g| {
            at.push((seen_at.get(), g.stand));
            f.door.borrow_mut().step(g, &[]);
        },
    );
    assert_eq!(report.stop, Stop::Cancelled, "{report:?}");
    let mut ends: Vec<(String, Went, Option<String>, Option<String>)> = Vec::new();
    // Every ask's end, however far behind a loaded computer tells them, and then any told twice.
    let all = |ends: &[(String, _, _, _)]| {
        let told = |name: &str| ends.iter().any(|end| end.0 == name);
        asks.iter().all(|(_, name, _)| told(name))
    };
    let wait = |ends: &[_]| Duration::from_millis(if all(ends) { 60 } else { 2_000 });
    while let Some(message) = f.outcomes.recv(wait(&ends)).unwrap() {
        let end: RobotOutcome = message.parse().unwrap();
        end.check().unwrap();
        ends.push((end.ask, end.outcome, end.why, end.by_ask));
    }
    Stood { at, ends }
}

fn resting(_: u64) -> Mood {
    Mood::Resting
}

/// Contract 0.119: `stand` is done once the lamp is up, and it then stays up past its own clocks'
/// 10 s; `fold` once it is down, where a face alone doesn't raise it and being spoken to does, for
/// good. One asked for as it is already is done at once.
#[test]
fn a_lamp_stands_and_folds_because_it_was_asked_to_and_stays_so() {
    let face = |now: u64, asked: Asked| Asked {
        seen: Some(Seen {
            face: (35..50).contains(&now).then_some(crate::gaze::Sight {
                x: 0.0,
                y: 0.0,
                size: 0.2,
                turned: 0.0,
            }),
        }),
        ..asked
    };
    let line = |now: u64| match now {
        52..54 => Mood::Listening,
        _ => Mood::Resting,
    };
    let was = stood(80, &[(5, "stand", None), (25, "fold", None)], line, face);
    assert_eq!(was.end("stand"), (Went::Did, None, None));
    assert_eq!(was.end("fold"), (Went::Did, None, None));
    let at = |seconds| was.when(seconds);
    assert_eq!((at(4), at(12), at(24)), (0.0, 1.0, 1.0));
    assert_eq!(
        (at(34), at(49)),
        (0.0, 0.0),
        "a face alone doesn't raise it"
    );
    assert_eq!(
        (at(60), at(79)),
        (1.0, 1.0),
        "spoken to, it stands until asked down"
    );
    // Folded by its own clocks, nobody having asked, the same face raises it as ever.
    let was = stood(51, &[], resting, face);
    assert_eq!((was.when(34), was.when(49)), (0.0, 1.0));
    let was = stood(20, &[(5, "fold", None)], resting, |_, asked| asked);
    assert_eq!(was.end("fold"), (Went::Did, None, None));
    assert!(was.at.iter().all(|(_, stand)| *stand == 0.0));
}

/// A `stand` at another height (contract 0.194) is over once the lamp is at that height, on the way
/// down too. While an app holds the body the height waits, and so does the `stand` a person asked
/// for, the one ask the hold lets in, which ended there before the lamp had gone.
#[test]
fn a_stand_at_a_height_is_done_once_the_lamp_is_there() {
    let talk = |now: u64| match now {
        0..20 => Mood::Speaking,
        _ => Mood::Resting,
    };
    for held in [0..0, 15..30] {
        let lower = |now: u64, asked| Asked {
            stand_share: (now >= 20).then_some(0.6),
            held: held.contains(&now),
            ..asked
        };
        // Asked while the lamp is on its way, or waits: refused, as the `stand` still has the head.
        let after = if held.is_empty() { 21 } else { 28 };
        let asks = [(20, "stand", None), (after, "nod", None)];
        let was = stood_for(Priority::Person, 45, &asks, talk, lower);
        assert_eq!(was.when(19), 1.0);
        assert_eq!(
            was.end("nod"),
            (Went::Dropped, Some("playing"), Some("stand")),
            "{held:?}"
        );
        assert_eq!(was.end("stand"), (Went::Did, None, None), "{held:?}");
        assert_eq!(was.when(44), 0.6);
    }
}

/// With `pai-act` gone the body goes by its own clocks again.
#[test]
fn a_lamp_nobody_can_ask_folds_by_its_own_clocks() {
    let gone = |now: u64, asked| Asked {
        act_gone: now >= 25,
        ..asked
    };
    let was = stood(50, &[(5, "stand", None)], resting, gone);
    assert_eq!((was.when(24), was.when(49)), (1.0, 0.0));
}

/// With `pai-act` there to be asked, no time folds a lamp that is up, whatever stood it: here a line,
/// with nobody seen since.
#[test]
fn no_time_folds_a_lamp_that_can_be_asked_down() {
    let line = |now: u64| match now {
        5..7 => Mood::Listening,
        _ => Mood::Resting,
    };
    let was = stood(120, &[(60, "fold", None)], line, |_, asked| asked);
    assert_eq!((was.when(20), was.when(59)), (1.0, 1.0), "past its 10 s");
    assert_eq!(was.end("fold"), (Went::Did, None, None));
    assert_eq!(was.when(119), 0.0);
    // `pai-act` gone from 30 s on: down by its own clock.
    let gone = |now: u64, asked| Asked {
        act_gone: now >= 30,
        ..asked
    };
    let was = stood(60, &[], line, gone);
    assert_eq!((was.when(29), was.when(59)), (1.0, 0.0));
}

/// Each takes the head's turn as a move does: a `fold` ends what plays, a move ends a `stand` on its
/// way and stands the lamp itself, and then it stays up; an ask that names neither changes nothing.
#[test]
fn a_stand_and_a_fold_take_turns_with_the_moves() {
    let asks = [
        (5, "wave", None),
        (11, "fold", Some("wave")),
        (22, "nod", None),
    ];
    let was = stood(60, &asks, resting, |_, asked| asked);
    assert_eq!(was.end("wave"), (Went::Cut, Some("replaced"), Some("fold")));
    assert_eq!(was.end("fold"), (Went::Did, None, None));
    assert_eq!(was.end("nod"), (Went::Did, None, None));
    assert_eq!((was.when(21), was.when(59)), (0.0, 1.0));
    let asks = [(5, "stand", None), (6, "nod", Some("stand"))];
    let was = stood(30, &asks, resting, |_, asked| asked);
    assert_eq!(was.end("stand"), (Went::Cut, Some("replaced"), Some("nod")));
    assert_eq!(was.end("nod"), (Went::Did, None, None));
    let was = stood(
        30,
        &[(5, "stand", None), (6, "nod", None)],
        resting,
        |_, asked| asked,
    );
    assert_eq!(was.end("stand"), (Went::Did, None, None));
    assert_eq!(
        was.end("nod"),
        (Went::Dropped, Some("playing"), Some("stand"))
    );
}

/// A drawn move for the lamp as it is (`as_it_is`), a glance at a sudden sound: folded, or on its way
/// down by its own clocks or because it was asked to, the lamp goes on as it was and the move is told
/// dropped. Standing, it plays. The same move that doesn't say so stands the lamp up each time.
#[test]
fn a_move_for_the_lamp_as_it_is_never_stands_it_up_nor_turns_a_fold_round() {
    let not_standing = (Went::Dropped, Some("not_standing"), None);
    let up = |was: &Stood, from: u64| {
        was.at
            .iter()
            .any(|(at, s)| at.as_secs() >= from && *s >= 1.0)
    };
    // Folded.
    let was = stood(20, &[(5, "glance", None)], resting, |_, asked| asked);
    assert_eq!(was.end("glance"), not_standing);
    assert!(was.at.iter().all(|(_, stand)| *stand <= 0.0));
    let was = stood(20, &[(5, "wave", None)], resting, |_, asked| asked);
    assert_eq!(was.end("wave"), (Went::Did, None, None));
    assert!(up(&was, 5));
    // On its way down, by its own clocks after a nod, with no `pai-act` to ask it down.
    let alone = |_, asked| Asked {
        act_gone: true,
        ..asked
    };
    let halfway = |was: &Stood, from: u64| {
        let falls =
            |at: &u64| was.when(*at) < was.when(at - 1) && (0.2..0.8).contains(&was.when(*at));
        (from..39).find(falls).unwrap()
    };
    let was = stood(40, &[(2, "nod", None)], resting, alone);
    let at = halfway(&was, 3);
    let was = stood(
        40,
        &[(2, "nod", None), (at, "glance", None)],
        resting,
        alone,
    );
    assert_eq!(was.end("glance"), not_standing);
    assert!(!up(&was, at));
    assert_eq!(was.when(39), 0.0);
    let was = stood(40, &[(2, "nod", None), (at, "wave", None)], resting, alone);
    assert!(up(&was, at));
    // On its way down because it was asked to: the fold ends as asked, and holds.
    let folds = [(2, "stand", None), (15, "fold", None)];
    let at = halfway(&stood(40, &folds, resting, |_, asked| asked), 16);
    let asks = |last| [folds[0], folds[1], (at, last, Some("fold"))];
    let was = stood(40, &asks("glance"), resting, |_, asked| asked);
    assert_eq!(was.end("glance"), not_standing);
    assert_eq!(was.end("fold"), (Went::Did, None, None));
    assert!(!up(&was, at));
    assert_eq!(was.when(39), 0.0);
    let was = stood(40, &asks("wave"), resting, |_, asked| asked);
    assert_eq!(was.end("fold"), (Went::Cut, Some("replaced"), Some("wave")));
    assert!(up(&was, at));
    // Standing.
    let was = stood(
        30,
        &[(2, "stand", None), (12, "glance", None)],
        resting,
        |_, asked| asked,
    );
    assert_eq!(was.end("glance"), (Went::Did, None, None));
}

/// What keeps the lamp down for its own reasons fails a `stand`, with which, and it isn't kept for
/// later; a person's stop cuts it.
#[test]
fn a_stand_that_cannot_be_fails_and_is_not_kept_for_later() {
    // Asked while it is paused, and paused on its way.
    for (asked_at, went) in [(8, "asked"), (5, "on its way")] {
        let paused = |now: u64, asked: Asked| match now {
            6..12 => Asked {
                gesture: asked.gesture,
                ..Asked::PAUSED
            },
            _ => asked,
        };
        let was = stood(40, &[(asked_at, "stand", None)], resting, paused);
        assert_eq!(
            was.end("stand"),
            (Went::Failed, Some("paused"), None),
            "{went}"
        );
        assert_eq!((was.when(20), was.when(39)), (0.0, 0.0), "{went}");
    }
    let stop = |now: u64, asked| Asked {
        stopped: (now == 6).then_some(u64::MAX),
        ..asked
    };
    let was = stood(40, &[(5, "stand", None)], resting, stop);
    assert_eq!(was.end("stand"), (Went::Cut, Some("stop"), None));
    // The turn is over; the arm, already on its way, is up by nobody's choice until it is asked down.
    assert_eq!(was.when(39), 1.0);
}

/// Kept still for someone (#7689), the lamp still nods when its minds ask for the library's act: each
/// piece of an act is named `drawn`, and `pai-act` says of which act (Reviewer 5 on #12964). Any other
/// act is held, and so is a drawn move of no act. A nod under way goes on as the stillness begins.
#[test]
fn kept_still_for_someone_the_librarys_nod_plays_and_no_other_act() {
    let nod = clips::NOD.frames;
    let drawn = json!({"step_ms": clips::NOD.step_ms, "frames": nod});
    // Still from the start, or from a moment into the move.
    for (act, still_from, plays) in [
        (Some("nod"), 0, true),
        (Some("laugh"), 0, false),
        (None, 0, false),
        (Some("nod"), 8_300, true),
        (Some("laugh"), 8_300, false),
    ] {
        let mut f = Fixture::new("pai-act.service");
        // At the rank of an answer: whatever a skill asked ends as the stillness begins, a nod too.
        let mut more = json!({"claim": {"source": "pai-act", "priority": "conversation",
            "clock_id": pai_bus::kernel_boot_id().unwrap(),
            "until_us": pai_bus::monotonic_us() + 25_000_000}});
        if let Some(act) = act {
            more["act"] = json!(act);
        }
        let reply = f.draw("m1", "drawn", &drawn, more);
        assert!(reply.accepted, "{act:?}: {reply:?}");
        let mut due = f.door.borrow().take();
        let (mut lamp, mut clock) = folded(Duration::from_secs(14));
        lamp.arm_moves = true;
        lamp.overload_clears = 1;
        let time = clock.time.clone();
        let mut fates = Vec::new();
        let report = run_told(
            &mut lamp,
            &mut clock,
            gesture_limits(),
            Some(HOME),
            Some(standing(100, 5)),
            None,
            || Some((Mood::Listening, 60)),
            || {
                let now = time.get();
                let asked = Asked {
                    quiet: now >= Duration::from_millis(still_from),
                    ..Asked::default()
                };
                match due.take_if(|_| now >= Duration::from_secs(8)) {
                    Some((clip, by, source)) => (
                        Asked {
                            gesture: Some(clip),
                            ..asked
                        },
                        by,
                        Some(source),
                    ),
                    None => (asked, Priority::Conversation, None),
                }
            },
            |glimpse| fates.extend(glimpse.gesture_fates),
        );
        let held = fates.contains(&("drawn", crate::body::QUIET_HELD));
        assert_eq!(held, !plays, "{act:?} from {still_from}: {fates:?}");
        let began = u32::from(plays || still_from > 0);
        assert_eq!(u32::from(report.gestures), began, "{act:?} {fates:?}");
    }
}
